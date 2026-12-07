use std::{
    mem::ManuallyDrop,
    ops::Range,
    sync::{Arc, OnceLock},
    time::Instant,
};

use ::util::ResultExt;
use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            DirectComposition::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
        },
    },
    core::Interface,
};

use crate::{
    platform::windows::directx_renderer::shader_resources::{
        RawShaderBytes, ShaderModule, ShaderTarget,
    },
    *,
};

pub(crate) const DISABLE_DIRECT_COMPOSITION: &str = "GPUI_DISABLE_DIRECT_COMPOSITION";
const RENDER_TARGET_FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
// This configuration is used for MSAA rendering on paths only, and it's guaranteed to be supported by DirectX 11.
const PATH_MULTISAMPLE_COUNT: u32 = 4;
/// SealScreen patch: the viewport paths are rasterized into the path atlas with (see
/// `path_rasterization_vertex`; `PATH_ATLAS_VIEWPORT` in shaders.hlsl must match).
const PATH_ATLAS_VIEWPORT: f32 = 16384.;
/// The largest the path atlas gets, across and down (Direct3D 11's largest texture).
const MAX_PATH_ATLAS_SIZE: i32 = 16384;

pub(crate) struct FontInfo {
    pub gamma_ratios: [f32; 4],
    pub grayscale_enhanced_contrast: f32,
}

pub(crate) struct DirectXRenderer {
    hwnd: HWND,
    atlas: Arc<DirectXAtlas>,
    devices: ManuallyDrop<DirectXRendererDevices>,
    resources: ManuallyDrop<DirectXResources>,
    globals: DirectXGlobalElements,
    pipelines: DirectXRenderPipelines,
    direct_composition: Option<DirectComposition>,
    font_info: &'static FontInfo,
    /// A picture of an earlier frame, kept while scenes lay it over themselves.
    snapshot: Option<Snapshot>,
    /// The frame as drawn up to a backdrop, which blurs it (see `draw_backdrops`).
    backdrop_copy: Option<BackdropCopy>,
    /// SealScreen patch: where the paths of a frame are rasterized (see `rasterize_paths`).
    path_atlas: Option<PathAtlas>,
    /// To clear only the slots of the path atlas used, when the driver can.
    clear_view: Option<ID3D11DeviceContext1>,
    /// SealScreen patch: with `TELINHA_STATS` set (see `frame_stats`).
    gpu_timer: Option<frame_stats::GpuTimer>,
}

/// A frame copied out of the swap chain (see `Scene::capture_snapshot`).
struct Snapshot {
    texture: ID3D11Texture2D,
    view: [Option<ID3D11ShaderResourceView>; 1],
    width: u32,
    height: u32,
}

/// A frame copied out of the swap chain with smaller copies of itself, for the backdrop
/// blur (see `draw_backdrops`).
struct BackdropCopy {
    texture: ID3D11Texture2D,
    /// Views of the levels down to 0, 1, 2...: the blurs read no deeper than they need.
    views: Vec<[Option<ID3D11ShaderResourceView>; 1]>,
    width: u32,
    height: u32,
}

/// SealScreen patch: a multisampled texture the paths of a frame are rasterized into,
/// each unit of them (see `Scene::path_units`) in a slot of its own, so that one switch
/// of render target serves them all. Composited from straight from its samples (no
/// resolve). It does not depend on the window's size: it grows as frames need.
struct PathAtlas {
    target: [Option<ID3D11RenderTargetView>; 1],
    samples: [Option<ID3D11ShaderResourceView>; 1],
    width: i32,
    height: i32,
    /// The units it holds, from `first`, by how far each was moved into its slot.
    first: usize,
    offsets: Vec<[i32; 2]>,
    /// Kept for the next frames: the slots to clear, what is rasterized, and composited.
    clears: Vec<windows::Win32::Foundation::RECT>,
    vertices: Vec<PathRasterizationVertex>,
    infos: Vec<PathInfo>,
    sprites: Vec<PathSprite>,
}

/// Direct3D objects
#[derive(Clone)]
pub(crate) struct DirectXRendererDevices {
    pub(crate) adapter: IDXGIAdapter1,
    pub(crate) dxgi_factory: IDXGIFactory6,
    pub(crate) device: ID3D11Device,
    pub(crate) device_context: ID3D11DeviceContext,
    dxgi_device: Option<IDXGIDevice>,
}

struct DirectXResources {
    // Direct3D rendering objects
    swap_chain: IDXGISwapChain1,
    render_target: ManuallyDrop<ID3D11Texture2D>,
    render_target_view: [Option<ID3D11RenderTargetView>; 1],

    // Cached window size and viewport
    width: u32,
    height: u32,
    viewport: [D3D11_VIEWPORT; 1],
}

struct DirectXRenderPipelines {
    shadow_pipeline: PipelineState<Shadow>,
    quad_pipeline: PipelineState<Quad>,
    path_rasterization_pipeline: PipelineState<PathRasterizationVertex>,
    /// What the vertices of each path share (see `path_rasterization_vertex`).
    path_infos: StructuredBuffer<PathInfo>,
    path_sprite_pipeline: PipelineState<PathSprite>,
    underline_pipeline: PipelineState<Underline>,
    mono_sprites: PipelineState<MonochromeSprite>,
    poly_sprites: PipelineState<PolychromeSprite>,
    snapshot_pipeline: PipelineState<SnapshotLayer>,
    backdrop_pipeline: PipelineState<crate::scene::Backdrop>,
}

struct DirectXGlobalElements {
    global_params_buffer: [Option<ID3D11Buffer>; 1],
    sampler: [Option<ID3D11SamplerState>; 1],
}

struct DirectComposition {
    comp_device: IDCompositionDevice,
    comp_target: IDCompositionTarget,
    comp_visual: IDCompositionVisual,
}

impl DirectXRendererDevices {
    pub(crate) fn new(
        directx_devices: &DirectXDevices,
        disable_direct_composition: bool,
    ) -> Result<ManuallyDrop<Self>> {
        let DirectXDevices {
            adapter,
            dxgi_factory,
            device,
            device_context,
        } = directx_devices;
        let dxgi_device = if disable_direct_composition {
            None
        } else {
            Some(device.cast().context("Creating DXGI device")?)
        };

        Ok(ManuallyDrop::new(Self {
            adapter: adapter.clone(),
            dxgi_factory: dxgi_factory.clone(),
            device: device.clone(),
            device_context: device_context.clone(),
            dxgi_device,
        }))
    }
}

impl DirectXRenderer {
    pub(crate) fn new(
        hwnd: HWND,
        directx_devices: &DirectXDevices,
        disable_direct_composition: bool,
    ) -> Result<Self> {
        if disable_direct_composition {
            log::info!("Direct Composition is disabled.");
        }

        let devices = DirectXRendererDevices::new(directx_devices, disable_direct_composition)
            .context("Creating DirectX devices")?;
        let atlas = Arc::new(DirectXAtlas::new(&devices.device, &devices.device_context));

        let resources = DirectXResources::new(&devices, 1, 1, hwnd, disable_direct_composition)
            .context("Creating DirectX resources")?;
        let globals = DirectXGlobalElements::new(&devices.device)
            .context("Creating DirectX global elements")?;
        let pipelines = DirectXRenderPipelines::new(&devices.device)
            .context("Creating DirectX render pipelines")?;

        let direct_composition = if disable_direct_composition {
            None
        } else {
            let composition = DirectComposition::new(devices.dxgi_device.as_ref().unwrap(), hwnd)
                .context("Creating DirectComposition")?;
            composition
                .set_swap_chain(&resources.swap_chain)
                .context("Setting swap chain for DirectComposition")?;
            Some(composition)
        };

        Ok(DirectXRenderer {
            hwnd,
            atlas,
            devices,
            resources,
            globals,
            pipelines,
            direct_composition,
            font_info: Self::get_font_info(),
            snapshot: None,
            backdrop_copy: None,
            path_atlas: None,
            clear_view: None,
            gpu_timer: None,
        })
    }

    /// The device context that can clear part of a view, when the driver supports it.
    fn clear_view_context(devices: &DirectXRendererDevices) -> Option<ID3D11DeviceContext1> {
        let mut options = D3D11_FEATURE_DATA_D3D11_OPTIONS::default();
        unsafe {
            devices
                .device
                .CheckFeatureSupport(
                    D3D11_FEATURE_D3D11_OPTIONS,
                    &mut options as *mut _ as *mut _,
                    std::mem::size_of::<D3D11_FEATURE_DATA_D3D11_OPTIONS>() as u32,
                )
                .ok()?;
        }
        options.ClearView.as_bool().then(|| devices.device_context.cast().ok()).flatten()
    }

    pub(crate) fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        self.atlas.clone()
    }

    fn pre_draw(&self) -> Result<()> {
        update_buffer(
            &self.devices.device_context,
            self.globals.global_params_buffer[0].as_ref().unwrap(),
            &[GlobalParams {
                gamma_ratios: self.font_info.gamma_ratios,
                viewport_size: [
                    self.resources.viewport[0].Width,
                    self.resources.viewport[0].Height,
                ],
                grayscale_enhanced_contrast: self.font_info.grayscale_enhanced_contrast,
                _pad: 0,
            }],
        )?;
        unsafe {
            self.devices.device_context.ClearRenderTargetView(
                self.resources.render_target_view[0].as_ref().unwrap(),
                &[0.0; 4],
            );
            self.devices
                .device_context
                .OMSetRenderTargets(Some(&self.resources.render_target_view), None);
            self.devices
                .device_context
                .RSSetViewports(Some(&self.resources.viewport));
        }
        Ok(())
    }

    #[inline]
    fn present(&mut self) -> Result<()> {
        frame_stats::presented();
        let result = unsafe { self.resources.swap_chain.Present(0, DXGI_PRESENT(0)) };
        result.ok().context("Presenting swap chain failed")
    }

    pub(crate) fn handle_device_lost(&mut self, directx_devices: &DirectXDevices) {
        try_to_recover_from_device_lost(
            || {
                self.handle_device_lost_impl(directx_devices)
                    .context("DirectXRenderer handling device lost")
            },
            |_| {},
            || {
                log::error!(
                    "DirectXRenderer failed to recover from device lost after multiple attempts"
                );
                // Do something here?
                // At this point, the device loss is considered unrecoverable.
            },
        );
    }

    fn handle_device_lost_impl(&mut self, directx_devices: &DirectXDevices) -> Result<()> {
        let disable_direct_composition = self.direct_composition.is_none();
        self.snapshot = None;

        unsafe {
            #[cfg(debug_assertions)]
            report_live_objects(&self.devices.device)
                .context("Failed to report live objects after device lost")
                .log_err();

            ManuallyDrop::drop(&mut self.resources);
            self.devices.device_context.OMSetRenderTargets(None, None);
            self.devices.device_context.ClearState();
            self.devices.device_context.Flush();

            #[cfg(debug_assertions)]
            report_live_objects(&self.devices.device)
                .context("Failed to report live objects after device lost")
                .log_err();

            drop(self.direct_composition.take());
            ManuallyDrop::drop(&mut self.devices);
        }

        let devices = DirectXRendererDevices::new(directx_devices, disable_direct_composition)
            .context("Recreating DirectX devices")?;
        let resources = DirectXResources::new(
            &devices,
            self.resources.width,
            self.resources.height,
            self.hwnd,
            disable_direct_composition,
        )?;
        let globals = DirectXGlobalElements::new(&devices.device)?;
        let pipelines = DirectXRenderPipelines::new(&devices.device)?;

        let direct_composition = if disable_direct_composition {
            None
        } else {
            let composition =
                DirectComposition::new(devices.dxgi_device.as_ref().unwrap(), self.hwnd)?;
            composition.set_swap_chain(&resources.swap_chain)?;
            Some(composition)
        };

        self.atlas
            .handle_device_lost(&devices.device, &devices.device_context);
        self.devices = devices;
        self.resources = resources;
        // Views of the old device go with it.
        self.path_atlas = None;
        self.clear_view = None;
        self.snapshot = None;
        self.backdrop_copy = None;
        self.gpu_timer = None;
        self.globals = globals;
        self.pipelines = pipelines;
        self.direct_composition = direct_composition;

        unsafe {
            self.devices
                .device_context
                .OMSetRenderTargets(Some(&self.resources.render_target_view), None);
        }
        Ok(())
    }

    pub(crate) fn draw(&mut self, scene: &Scene) -> Result<()> {
        let started = frame_stats::on().then(Instant::now);
        if started.is_some() {
            if self.gpu_timer.is_none() {
                self.gpu_timer = frame_stats::GpuTimer::new(&self.devices.device).log_err();
            }
            if let Some(gpu_timer) = &mut self.gpu_timer {
                gpu_timer.begin(&self.devices.device_context);
            }
        }
        self.pre_draw()?;
        // What the atlas held is of the last frame.
        if let Some(atlas) = &mut self.path_atlas {
            atlas.offsets.clear();
        }
        // By `PrimitiveKind`, and the passes that rasterize paths, for the stats.
        let mut batches = [0u32; 8];
        let mut path_passes = 0;
        // The paths drawn so far, and their units.
        let (mut paths_drawn, mut units_drawn) = (0, 0);
        for batch in scene.batches() {
            match batch {
                PrimitiveBatch::Shadows(_) => batches[PrimitiveKind::Shadow as usize] += 1,
                PrimitiveBatch::Quads(_) => batches[PrimitiveKind::Quad as usize] += 1,
                PrimitiveBatch::Paths(_) => {}
                PrimitiveBatch::Underlines(_) => batches[PrimitiveKind::Underline as usize] += 1,
                PrimitiveBatch::MonochromeSprites { .. } => {
                    batches[PrimitiveKind::MonochromeSprite as usize] += 1
                }
                PrimitiveBatch::PolychromeSprites { .. } => {
                    batches[PrimitiveKind::PolychromeSprite as usize] += 1
                }
                PrimitiveBatch::Surfaces(_) => batches[PrimitiveKind::Surface as usize] += 1,
                PrimitiveBatch::Backdrops(_) => batches[PrimitiveKind::Backdrop as usize] += 1,
            }
            match batch {
                PrimitiveBatch::Shadows(shadows) => self.draw_shadows(shadows),
                PrimitiveBatch::Quads(quads) => self.draw_quads(quads),
                PrimitiveBatch::Paths(paths) => {
                    paths_drawn += paths.len();
                    let first = units_drawn;
                    while scene
                        .path_units
                        .get(units_drawn)
                        .is_some_and(|unit| unit.paths.start < paths_drawn)
                    {
                        units_drawn += 1;
                    }
                    self.draw_paths(scene, first..units_drawn, &mut batches, &mut path_passes)
                }
                PrimitiveBatch::Underlines(underlines) => self.draw_underlines(underlines),
                PrimitiveBatch::MonochromeSprites {
                    texture_id,
                    sprites,
                } => self.draw_monochrome_sprites(texture_id, sprites),
                PrimitiveBatch::PolychromeSprites {
                    texture_id,
                    sprites,
                } => self.draw_polychrome_sprites(texture_id, sprites),
                PrimitiveBatch::Surfaces(surfaces) => self.draw_surfaces(surfaces),
                PrimitiveBatch::Backdrops(backdrops) => self.draw_backdrops(backdrops),
            }.with_context(|| format!("scene too large: {} paths, {} shadows, {} quads, {} underlines, {} mono, {} poly, {} surfaces",
                    scene.paths.len(),
                    scene.shadows.len(),
                    scene.quads.len(),
                    scene.underlines.len(),
                    scene.monochrome_sprites.len(),
                    scene.polychrome_sprites.len(),
                    scene.surfaces.len(),))?;
        }
        if !scene.snapshot_layers.is_empty() {
            self.draw_snapshot(&scene.snapshot_layers).log_err();
        }
        // After the layers, so a snapshot taken mid-transition matches the screen.
        if scene.capture_snapshot {
            self.capture_snapshot().log_err();
        } else if scene.snapshot_layers.is_empty() {
            self.snapshot = None;
        }
        if let Some(started) = started {
            if let Some(gpu_timer) = &mut self.gpu_timer {
                gpu_timer.end(&self.devices.device_context);
            }
            frame_stats::record(scene, &batches, path_passes, started.elapsed());
        }
        self.present()
    }

    /// Blurs the frame drawn so far under each backdrop.
    fn draw_backdrops(&mut self, backdrops: &[crate::scene::Backdrop]) -> Result<()> {
        let (width, height) = (self.resources.width, self.resources.height);
        if self
            .backdrop_copy
            .as_ref()
            .is_none_or(|copy| (copy.width, copy.height) != (width, height))
        {
            self.backdrop_copy = Some(BackdropCopy::new(&self.devices.device, width, height)?);
        }
        let Some(copy) = &self.backdrop_copy else {
            return Ok(());
        };
        // Smaller and smaller copies of the frame: the blur reads the one that matches
        // its reach, with a few taps instead of many on the full-size picture. Only the
        // levels these blurs read are made, from only the part of the frame they read
        // (with a margin for what each texel of their deepest level is made of).
        let deepest = backdrops
            .iter()
            .map(|backdrop| backdrop_level(backdrop.blur.0))
            .max()
            .unwrap_or(0)
            .min(copy.views.len() - 1);
        let view = &copy.views[deepest];
        let reach = 8 << deepest;
        let align = |value: f32, up: bool| {
            let texels = value / (2 << deepest) as f32;
            (if up { texels.ceil() } else { texels.floor() }) as i32 * (2 << deepest)
        };
        let read = backdrops.iter().fold(None, |read: Option<[i32; 4]>, backdrop| {
            let bounds = backdrop.bounds;
            let part = [
                align(bounds.origin.x.0, false) - reach,
                align(bounds.origin.y.0, false) - reach,
                align(bounds.origin.x.0 + bounds.size.width.0, true) + reach,
                align(bounds.origin.y.0 + bounds.size.height.0, true) + reach,
            ];
            Some(read.map_or(part, |read| {
                [
                    read[0].min(part[0]),
                    read[1].min(part[1]),
                    read[2].max(part[2]),
                    read[3].max(part[3]),
                ]
            }))
        });
        let [left, top, right, bottom] = read.unwrap_or_default().map(|edge| edge.max(0));
        let (right, bottom) = (right.min(width as i32), bottom.min(height as i32));
        let part = (left < right && top < bottom
            && 2 * (right - left) as i64 * ((bottom - top) as i64) < width as i64 * height as i64)
            .then_some(D3D11_BOX {
                left: left as u32,
                top: top as u32,
                front: 0,
                right: right as u32,
                bottom: bottom as u32,
                back: 1,
            });
        unsafe {
            self.devices.device_context.CopySubresourceRegion(
                &copy.texture,
                0,
                part.map_or(0, |part| part.left),
                part.map_or(0, |part| part.top),
                0,
                &*self.resources.render_target,
                0,
                part.as_ref().map(|part| part as *const _),
            );
            if deepest > 0
                && let Some(view) = &view[0]
            {
                self.devices.device_context.GenerateMips(view);
            }
        }
        self.pipelines.backdrop_pipeline.update_buffer(
            &self.devices.device,
            &self.devices.device_context,
            backdrops,
        )?;
        self.pipelines.backdrop_pipeline.draw_with_texture(
            &self.devices.device_context,
            view,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            &self.globals.sampler,
            backdrops.len() as u32,
        )?;
        // Unbound, so the frame can be copied again for the next backdrop.
        unsafe {
            self.devices.device_context.VSSetShaderResources(0, Some(&[None]));
            self.devices.device_context.PSSetShaderResources(0, Some(&[None]));
        }
        Ok(())
    }

    /// Lays parts of the snapshot over the frame drawn so far, as `layers` place them.
    fn draw_snapshot(&mut self, layers: &[SnapshotLayer]) -> Result<()> {
        let Some(snapshot) = &self.snapshot else {
            return Ok(());
        };
        if (snapshot.width, snapshot.height) != (self.resources.width, self.resources.height) {
            return Ok(());
        }
        self.pipelines.snapshot_pipeline.update_buffer(
            &self.devices.device,
            &self.devices.device_context,
            layers,
        )?;
        self.pipelines.snapshot_pipeline.draw_with_texture(
            &self.devices.device_context,
            &snapshot.view,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            &self.globals.sampler,
            layers.len() as u32,
        )?;
        // Unbound, so the snapshot can be copied over in this same frame.
        unsafe {
            self.devices.device_context.VSSetShaderResources(0, Some(&[None]));
            self.devices.device_context.PSSetShaderResources(0, Some(&[None]));
        }
        Ok(())
    }

    /// Copies the frame drawn so far into the snapshot.
    fn capture_snapshot(&mut self) -> Result<()> {
        let (width, height) = (self.resources.width, self.resources.height);
        if self
            .snapshot
            .as_ref()
            .is_none_or(|snapshot| (snapshot.width, snapshot.height) != (width, height))
        {
            let (texture, view) = create_snapshot_texture(&self.devices.device, width, height)?;
            self.snapshot = Some(Snapshot {
                texture,
                view,
                width,
                height,
            });
        }
        if let Some(snapshot) = &self.snapshot {
            unsafe {
                self.devices
                    .device_context
                    .CopyResource(&snapshot.texture, &*self.resources.render_target);
            }
        }
        Ok(())
    }

    pub(crate) fn resize(&mut self, new_size: Size<DevicePixels>) -> Result<()> {
        let width = new_size.width.0.max(1) as u32;
        let height = new_size.height.0.max(1) as u32;
        if self.resources.width == width && self.resources.height == height {
            return Ok(());
        }
        self.resources.width = width;
        self.resources.height = height;
        // A picture of the old size no longer lines up with the window.
        self.snapshot = None;
        self.backdrop_copy = None;

        // Clear the render target before resizing
        unsafe { self.devices.device_context.OMSetRenderTargets(None, None) };
        unsafe { ManuallyDrop::drop(&mut self.resources.render_target) };
        drop(self.resources.render_target_view[0].take().unwrap());

        // Resizing the swap chain requires a call to the underlying DXGI adapter, which can return the device removed error.
        // The app might have moved to a monitor that's attached to a different graphics device.
        // When a graphics device is removed or reset, the desktop resolution often changes, resulting in a window size change.
        // But here we just return the error, because we are handling device lost scenarios elsewhere.
        unsafe {
            self.resources
                .swap_chain
                .ResizeBuffers(
                    BUFFER_COUNT as u32,
                    width,
                    height,
                    RENDER_TARGET_FORMAT,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )
                .context("Failed to resize swap chain")?;
        }

        self.resources
            .recreate_resources(&self.devices, width, height)?;
        unsafe {
            self.devices
                .device_context
                .OMSetRenderTargets(Some(&self.resources.render_target_view), None);
        }

        Ok(())
    }

    fn draw_shadows(&mut self, shadows: &[Shadow]) -> Result<()> {
        if shadows.is_empty() {
            return Ok(());
        }
        self.pipelines.shadow_pipeline.update_buffer(
            &self.devices.device,
            &self.devices.device_context,
            shadows,
        )?;
        self.pipelines.shadow_pipeline.draw(
            &self.devices.device_context,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            4,
            shadows.len() as u32,
        )
    }

    fn draw_quads(&mut self, quads: &[Quad]) -> Result<()> {
        if quads.is_empty() {
            return Ok(());
        }
        self.pipelines.quad_pipeline.update_buffer(
            &self.devices.device,
            &self.devices.device_context,
            quads,
        )?;
        self.pipelines.quad_pipeline.draw(
            &self.devices.device_context,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            4,
            quads.len() as u32,
        )
    }

    /// Draws the paths of `units`, level by level. They are rasterized into the path atlas
    /// as needed (usually all the paths of a frame in one pass), then composited.
    fn draw_paths(
        &mut self,
        scene: &Scene,
        units: Range<usize>,
        batches: &mut [u32; 8],
        passes: &mut u32,
    ) -> Result<()> {
        let held = |renderer: &Self| {
            renderer
                .path_atlas
                .as_ref()
                .map_or(0..0, |atlas| atlas.first..atlas.first + atlas.offsets.len())
        };
        let mut start = units.start;
        while start < units.end {
            if !held(self).contains(&start) {
                self.rasterize_paths(scene, start)?;
                *passes += 1;
                if !held(self).contains(&start) {
                    log::error!("paths too large to draw: {:?}", scene.path_units[start].bounds);
                    start += 1;
                    continue;
                }
            }
            let end = units.end.min(held(self).end);
            let order = scene.path_units[start].order;
            let end = (start..end)
                .find(|unit| scene.path_units[*unit].order != order)
                .unwrap_or(end);
            self.composite_paths(scene, start..end)?;
            batches[PrimitiveKind::Path as usize] += 1;
            start = end;
        }
        Ok(())
    }

    /// Rasterizes the paths of the units from `first` on, as many as fit, each unit in a
    /// slot of the path atlas: one switch of render target and one draw for all of them.
    fn rasterize_paths(&mut self, scene: &Scene, first: usize) -> Result<()> {
        self.fit_path_atlas(&scene.path_units[first..])?;
        if self.clear_view.is_none() {
            self.clear_view = Self::clear_view_context(&self.devices);
        }
        let Some(atlas) = &mut self.path_atlas else {
            return Ok(());
        };
        atlas.first = first;
        atlas.offsets.clear();
        atlas.clears.clear();
        atlas.vertices.clear();
        atlas.infos.clear();
        let mut shelves = Shelves::new(atlas.width, atlas.height);
        let mut cleared = 0;
        for unit in &scene.path_units[first..] {
            let bounds = unit.bounds;
            let Some(slot) = shelves.place(slot_size(&bounds)) else {
                break;
            };
            // Of the parity of the unit's origin, so the offset is even.
            let offset = [
                slot[0] + (bounds.origin.x.0 & 1) - bounds.origin.x.0,
                slot[1] + (bounds.origin.y.0 & 1) - bounds.origin.y.0,
            ];
            atlas.offsets.push(offset);
            let left = bounds.origin.x.0 + offset[0];
            let top = bounds.origin.y.0 + offset[1];
            atlas.clears.push(windows::Win32::Foundation::RECT {
                left,
                top,
                right: left + bounds.size.width.0,
                bottom: top + bounds.size.height.0,
            });
            cleared += bounds.size.width.0 as i64 * bounds.size.height.0 as i64;
            for path in &scene.paths[unit.paths.clone()] {
                let path_id = atlas.infos.len() as u32;
                atlas.infos.push(PathInfo {
                    color: path.color,
                    bounds: path.clipped_bounds(),
                    offset: offset.map(|offset| offset as f32),
                });
                atlas.vertices.extend(path.vertices.iter().map(|vertex| {
                    PathRasterizationVertex {
                        xy_position: vertex.xy_position,
                        st_position: vertex.st_position,
                        path_id,
                    }
                }));
            }
        }
        if atlas.offsets.is_empty() {
            return Ok(());
        }

        // Each slot is cleared, or the whole atlas when that is about as much.
        let context = &self.devices.device_context;
        unsafe {
            match &self.clear_view {
                Some(clear_view) if cleared * 2 < atlas.width as i64 * atlas.height as i64 => {
                    clear_view.ClearView(
                        atlas.target[0].as_ref().unwrap(),
                        &[0.0; 4],
                        Some(&atlas.clears),
                    )
                }
                _ => context.ClearRenderTargetView(atlas.target[0].as_ref().unwrap(), &[0.0; 4]),
            }
            context.OMSetRenderTargets(Some(&atlas.target), None);
        }
        self.pipelines
            .path_infos
            .update(&self.devices.device, context, &atlas.infos)?;
        self.pipelines.path_rasterization_pipeline.update_buffer(
            &self.devices.device,
            context,
            &atlas.vertices,
        )?;
        unsafe {
            context.VSSetShaderResources(3, Some(&self.pipelines.path_infos.view));
            context.PSSetShaderResources(3, Some(&self.pipelines.path_infos.view));
        }
        let viewport = [D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: PATH_ATLAS_VIEWPORT,
            Height: PATH_ATLAS_VIEWPORT,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        }];
        self.pipelines.path_rasterization_pipeline.draw(
            context,
            &viewport,
            &self.globals.global_params_buffer,
            D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
            atlas.vertices.len() as u32,
            1,
        )?;
        unsafe { context.OMSetRenderTargets(Some(&self.resources.render_target_view), None) };
        Ok(())
    }

    /// Makes the path atlas large enough for `units`: for the largest of them at least, and
    /// for all of them if that does not take much more memory than the window would.
    fn fit_path_atlas(&mut self, units: &[PathUnit]) -> Result<()> {
        let (width, height) = self
            .path_atlas
            .as_ref()
            .map_or((0, 0), |atlas| (atlas.width, atlas.height));
        let widest = units.iter().map(|unit| slot_size(&unit.bounds)[0]).max();
        let tallest = units.iter().map(|unit| slot_size(&unit.bounds)[1]).max();
        let round = |size: i32| ((size + 255) & !255).min(MAX_PATH_ATLAS_SIZE);
        let new_width = round(widest.unwrap_or(0).max(1024)).max(width);
        let mut shelves = Shelves::new(new_width, i32::MAX);
        for unit in units {
            shelves.place(slot_size(&unit.bounds));
        }
        let window = (self.resources.width as i64 + 8) * (self.resources.height as i64 + 8);
        let most = (window.max(1024 * 1024) / new_width as i64) as i32;
        let new_height = round(shelves.height().min(most).max(tallest.unwrap_or(0))).max(height);
        if (new_width, new_height) != (width, height) {
            self.path_atlas = Some(PathAtlas::new(&self.devices.device, new_width, new_height)?);
        }
        Ok(())
    }

    /// Composites the paths of `units` (of one level, rasterized into the path atlas)
    /// through their composites, which do not overlap within a unit: each pixel must only
    /// be copied once per unit, in case of transparent paths.
    fn composite_paths(&mut self, scene: &Scene, units: Range<usize>) -> Result<()> {
        let Some(atlas) = &mut self.path_atlas else {
            return Ok(());
        };
        atlas.sprites.clear();
        for index in units {
            let unit = &scene.path_units[index];
            let offset = atlas.offsets[index - atlas.first].map(|offset| offset as f32);
            atlas.sprites.extend(
                scene.path_composites[unit.composites.clone()]
                    .iter()
                    .map(|bounds| PathSprite {
                        bounds: *bounds,
                        offset,
                    }),
            );
        }
        let context = &self.devices.device_context;
        self.pipelines.path_sprite_pipeline.update_buffer(
            &self.devices.device,
            context,
            &atlas.sprites,
        )?;
        // Draw the sprites with the path samples (slot 2, see `path_sprite_fragment`).
        unsafe { context.PSSetShaderResources(2, Some(&atlas.samples)) };
        let drawn = self.pipelines.path_sprite_pipeline.draw(
            context,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            4,
            atlas.sprites.len() as u32,
        );
        // Unbound, so the atlas can be drawn into again.
        unsafe { context.PSSetShaderResources(2, Some(&[None])) };
        drawn
    }

    fn draw_underlines(&mut self, underlines: &[Underline]) -> Result<()> {
        if underlines.is_empty() {
            return Ok(());
        }
        self.pipelines.underline_pipeline.update_buffer(
            &self.devices.device,
            &self.devices.device_context,
            underlines,
        )?;
        self.pipelines.underline_pipeline.draw(
            &self.devices.device_context,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            4,
            underlines.len() as u32,
        )
    }

    fn draw_monochrome_sprites(
        &mut self,
        texture_id: AtlasTextureId,
        sprites: &[MonochromeSprite],
    ) -> Result<()> {
        if sprites.is_empty() {
            return Ok(());
        }
        self.pipelines.mono_sprites.update_buffer(
            &self.devices.device,
            &self.devices.device_context,
            sprites,
        )?;
        let texture_view = self.atlas.get_texture_view(texture_id);
        self.pipelines.mono_sprites.draw_with_texture(
            &self.devices.device_context,
            &texture_view,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            &self.globals.sampler,
            sprites.len() as u32,
        )
    }

    fn draw_polychrome_sprites(
        &mut self,
        texture_id: AtlasTextureId,
        sprites: &[PolychromeSprite],
    ) -> Result<()> {
        if sprites.is_empty() {
            return Ok(());
        }
        self.pipelines.poly_sprites.update_buffer(
            &self.devices.device,
            &self.devices.device_context,
            sprites,
        )?;
        let texture_view = self.atlas.get_texture_view(texture_id);
        self.pipelines.poly_sprites.draw_with_texture(
            &self.devices.device_context,
            &texture_view,
            &self.resources.viewport,
            &self.globals.global_params_buffer,
            &self.globals.sampler,
            sprites.len() as u32,
        )
    }

    fn draw_surfaces(&mut self, surfaces: &[PaintSurface]) -> Result<()> {
        if surfaces.is_empty() {
            return Ok(());
        }
        Ok(())
    }

    pub(crate) fn gpu_specs(&self) -> Result<GpuSpecs> {
        let desc = unsafe { self.devices.adapter.GetDesc1() }?;
        let is_software_emulated = (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0;
        let device_name = String::from_utf16_lossy(&desc.Description)
            .trim_matches(char::from(0))
            .to_string();
        let driver_name = match desc.VendorId {
            0x10DE => "NVIDIA Corporation".to_string(),
            0x1002 => "AMD Corporation".to_string(),
            0x8086 => "Intel Corporation".to_string(),
            id => format!("Unknown Vendor (ID: {:#X})", id),
        };
        let driver_version = match desc.VendorId {
            0x10DE => nvidia::get_driver_version(),
            0x1002 => amd::get_driver_version(),
            // For Intel and other vendors, we use the DXGI API to get the driver version.
            _ => dxgi::get_driver_version(&self.devices.adapter),
        }
        .context("Failed to get gpu driver info")
        .log_err()
        .unwrap_or("Unknown Driver".to_string());
        Ok(GpuSpecs {
            is_software_emulated,
            device_name,
            driver_name,
            driver_info: driver_version,
        })
    }

    pub(crate) fn get_font_info() -> &'static FontInfo {
        static CACHED_FONT_INFO: OnceLock<FontInfo> = OnceLock::new();
        CACHED_FONT_INFO.get_or_init(|| unsafe {
            let factory: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let render_params: IDWriteRenderingParams1 =
                factory.CreateRenderingParams().unwrap().cast().unwrap();
            FontInfo {
                gamma_ratios: Self::get_gamma_ratios(render_params.GetGamma()),
                grayscale_enhanced_contrast: render_params.GetGrayscaleEnhancedContrast(),
            }
        })
    }

    // Gamma ratios for brightening/darkening edges for better contrast
    // https://github.com/microsoft/terminal/blob/1283c0f5b99a2961673249fa77c6b986efb5086c/src/renderer/atlas/dwrite.cpp#L50
    fn get_gamma_ratios(gamma: f32) -> [f32; 4] {
        const GAMMA_INCORRECT_TARGET_RATIOS: [[f32; 4]; 13] = [
            [0.0000 / 4.0, 0.0000 / 4.0, 0.0000 / 4.0, 0.0000 / 4.0], // gamma = 1.0
            [0.0166 / 4.0, -0.0807 / 4.0, 0.2227 / 4.0, -0.0751 / 4.0], // gamma = 1.1
            [0.0350 / 4.0, -0.1760 / 4.0, 0.4325 / 4.0, -0.1370 / 4.0], // gamma = 1.2
            [0.0543 / 4.0, -0.2821 / 4.0, 0.6302 / 4.0, -0.1876 / 4.0], // gamma = 1.3
            [0.0739 / 4.0, -0.3963 / 4.0, 0.8167 / 4.0, -0.2287 / 4.0], // gamma = 1.4
            [0.0933 / 4.0, -0.5161 / 4.0, 0.9926 / 4.0, -0.2616 / 4.0], // gamma = 1.5
            [0.1121 / 4.0, -0.6395 / 4.0, 1.1588 / 4.0, -0.2877 / 4.0], // gamma = 1.6
            [0.1300 / 4.0, -0.7649 / 4.0, 1.3159 / 4.0, -0.3080 / 4.0], // gamma = 1.7
            [0.1469 / 4.0, -0.8911 / 4.0, 1.4644 / 4.0, -0.3234 / 4.0], // gamma = 1.8
            [0.1627 / 4.0, -1.0170 / 4.0, 1.6051 / 4.0, -0.3347 / 4.0], // gamma = 1.9
            [0.1773 / 4.0, -1.1420 / 4.0, 1.7385 / 4.0, -0.3426 / 4.0], // gamma = 2.0
            [0.1908 / 4.0, -1.2652 / 4.0, 1.8650 / 4.0, -0.3476 / 4.0], // gamma = 2.1
            [0.2031 / 4.0, -1.3864 / 4.0, 1.9851 / 4.0, -0.3501 / 4.0], // gamma = 2.2
        ];

        const NORM13: f32 = ((0x10000 as f64) / (255.0 * 255.0) * 4.0) as f32;
        const NORM24: f32 = ((0x100 as f64) / (255.0) * 4.0) as f32;

        let index = ((gamma * 10.0).round() as usize).clamp(10, 22) - 10;
        let ratios = GAMMA_INCORRECT_TARGET_RATIOS[index];

        [
            ratios[0] * NORM13,
            ratios[1] * NORM24,
            ratios[2] * NORM13,
            ratios[3] * NORM24,
        ]
    }
}

impl DirectXResources {
    pub fn new(
        devices: &DirectXRendererDevices,
        width: u32,
        height: u32,
        hwnd: HWND,
        disable_direct_composition: bool,
    ) -> Result<ManuallyDrop<Self>> {
        let swap_chain = if disable_direct_composition {
            create_swap_chain(&devices.dxgi_factory, &devices.device, hwnd, width, height)?
        } else {
            create_swap_chain_for_composition(
                &devices.dxgi_factory,
                &devices.device,
                width,
                height,
            )?
        };

        let (render_target, render_target_view, viewport) =
            create_resources(devices, &swap_chain, width, height)?;
        set_rasterizer_state(&devices.device, &devices.device_context)?;

        Ok(ManuallyDrop::new(Self {
            swap_chain,
            render_target,
            render_target_view,
            viewport,
            width,
            height,
        }))
    }

    #[inline]
    fn recreate_resources(
        &mut self,
        devices: &DirectXRendererDevices,
        width: u32,
        height: u32,
    ) -> Result<()> {
        let (render_target, render_target_view, viewport) =
            create_resources(devices, &self.swap_chain, width, height)?;
        self.render_target = render_target;
        self.render_target_view = render_target_view;
        self.viewport = viewport;
        Ok(())
    }
}

impl DirectXRenderPipelines {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        let shadow_pipeline = PipelineState::new(
            device,
            "shadow_pipeline",
            ShaderModule::Shadow,
            4,
            create_blend_state(device)?,
        )?;
        let quad_pipeline = PipelineState::new(
            device,
            "quad_pipeline",
            ShaderModule::Quad,
            64,
            create_blend_state(device)?,
        )?;
        let path_rasterization_pipeline = PipelineState::new(
            device,
            "path_rasterization_pipeline",
            ShaderModule::PathRasterization,
            32,
            create_blend_state_for_path_rasterization(device)?,
        )?;
        let path_infos = StructuredBuffer::new(device, "path_infos", 32)?;
        let path_sprite_pipeline = PipelineState::new(
            device,
            "path_sprite_pipeline",
            ShaderModule::PathSprite,
            4,
            create_blend_state_for_path_sprite(device)?,
        )?;
        let underline_pipeline = PipelineState::new(
            device,
            "underline_pipeline",
            ShaderModule::Underline,
            4,
            create_blend_state(device)?,
        )?;
        let mono_sprites = PipelineState::new(
            device,
            "monochrome_sprite_pipeline",
            ShaderModule::MonochromeSprite,
            512,
            create_blend_state(device)?,
        )?;
        let poly_sprites = PipelineState::new(
            device,
            "polychrome_sprite_pipeline",
            ShaderModule::PolychromeSprite,
            16,
            create_blend_state(device)?,
        )?;
        let snapshot_pipeline = PipelineState::new(
            device,
            "snapshot_pipeline",
            ShaderModule::Snapshot,
            4,
            create_blend_state_for_snapshot(device)?,
        )?;
        let backdrop_pipeline = PipelineState::new(
            device,
            "backdrop_pipeline",
            ShaderModule::Backdrop,
            4,
            create_blend_state(device)?,
        )?;

        Ok(Self {
            shadow_pipeline,
            quad_pipeline,
            path_rasterization_pipeline,
            path_infos,
            path_sprite_pipeline,
            underline_pipeline,
            mono_sprites,
            poly_sprites,
            snapshot_pipeline,
            backdrop_pipeline,
        })
    }
}

impl DirectComposition {
    pub fn new(dxgi_device: &IDXGIDevice, hwnd: HWND) -> Result<Self> {
        let comp_device = get_comp_device(dxgi_device)?;
        let comp_target = unsafe { comp_device.CreateTargetForHwnd(hwnd, true) }?;
        let comp_visual = unsafe { comp_device.CreateVisual() }?;

        Ok(Self {
            comp_device,
            comp_target,
            comp_visual,
        })
    }

    pub fn set_swap_chain(&self, swap_chain: &IDXGISwapChain1) -> Result<()> {
        unsafe {
            self.comp_visual.SetContent(swap_chain)?;
            self.comp_target.SetRoot(&self.comp_visual)?;
            self.comp_device.Commit()?;
        }
        Ok(())
    }
}

impl DirectXGlobalElements {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        let global_params_buffer = unsafe {
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: std::mem::size_of::<GlobalParams>() as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut buffer = None;
            device.CreateBuffer(&desc, None, Some(&mut buffer))?;
            [buffer]
        };

        let sampler = unsafe {
            let desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                MipLODBias: 0.0,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_ALWAYS,
                BorderColor: [0.0; 4],
                MinLOD: 0.0,
                MaxLOD: D3D11_FLOAT32_MAX,
            };
            let mut output = None;
            device.CreateSamplerState(&desc, Some(&mut output))?;
            [output]
        };

        Ok(Self {
            global_params_buffer,
            sampler,
        })
    }
}

#[derive(Debug, Default)]
#[repr(C)]
struct GlobalParams {
    gamma_ratios: [f32; 4],
    viewport_size: [f32; 2],
    grayscale_enhanced_contrast: f32,
    _pad: u32,
}

struct PipelineState<T> {
    vertex: ID3D11VertexShader,
    fragment: ID3D11PixelShader,
    data: StructuredBuffer<T>,
    blend_state: ID3D11BlendState,
}

impl<T> PipelineState<T> {
    fn new(
        device: &ID3D11Device,
        label: &'static str,
        shader_module: ShaderModule,
        buffer_size: usize,
        blend_state: ID3D11BlendState,
    ) -> Result<Self> {
        let vertex = {
            let raw_shader = RawShaderBytes::new(shader_module, ShaderTarget::Vertex)?;
            create_vertex_shader(device, raw_shader.as_bytes())?
        };
        let fragment = {
            let raw_shader = RawShaderBytes::new(shader_module, ShaderTarget::Fragment)?;
            create_fragment_shader(device, raw_shader.as_bytes())?
        };
        Ok(PipelineState {
            vertex,
            fragment,
            data: StructuredBuffer::new(device, label, buffer_size)?,
            blend_state,
        })
    }

    fn update_buffer(
        &mut self,
        device: &ID3D11Device,
        device_context: &ID3D11DeviceContext,
        data: &[T],
    ) -> Result<()> {
        self.data.update(device, device_context, data)
    }

    fn draw(
        &self,
        device_context: &ID3D11DeviceContext,
        viewport: &[D3D11_VIEWPORT],
        global_params: &[Option<ID3D11Buffer>],
        topology: D3D_PRIMITIVE_TOPOLOGY,
        vertex_count: u32,
        instance_count: u32,
    ) -> Result<()> {
        set_pipeline_state(
            device_context,
            &self.data.view,
            topology,
            viewport,
            &self.vertex,
            &self.fragment,
            global_params,
            &self.blend_state,
        );
        unsafe {
            device_context.DrawInstanced(vertex_count, instance_count, 0, 0);
        }
        Ok(())
    }

    fn draw_with_texture(
        &self,
        device_context: &ID3D11DeviceContext,
        texture: &[Option<ID3D11ShaderResourceView>],
        viewport: &[D3D11_VIEWPORT],
        global_params: &[Option<ID3D11Buffer>],
        sampler: &[Option<ID3D11SamplerState>],
        instance_count: u32,
    ) -> Result<()> {
        set_pipeline_state(
            device_context,
            &self.data.view,
            D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            viewport,
            &self.vertex,
            &self.fragment,
            global_params,
            &self.blend_state,
        );
        unsafe {
            device_context.PSSetSamplers(0, Some(sampler));
            device_context.VSSetShaderResources(0, Some(texture));
            device_context.PSSetShaderResources(0, Some(texture));

            device_context.DrawInstanced(4, instance_count, 0, 0);
        }
        Ok(())
    }
}

/// A structured buffer the shaders read, grown as needed.
struct StructuredBuffer<T> {
    label: &'static str,
    buffer: ID3D11Buffer,
    view: [Option<ID3D11ShaderResourceView>; 1],
    size: usize,
    _marker: std::marker::PhantomData<T>,
}

impl<T> StructuredBuffer<T> {
    fn new(device: &ID3D11Device, label: &'static str, size: usize) -> Result<Self> {
        let buffer = create_buffer(device, std::mem::size_of::<T>(), size)?;
        let view = create_buffer_view(device, &buffer)?;
        Ok(Self {
            label,
            buffer,
            view,
            size,
            _marker: std::marker::PhantomData,
        })
    }

    fn update(
        &mut self,
        device: &ID3D11Device,
        device_context: &ID3D11DeviceContext,
        data: &[T],
    ) -> Result<()> {
        if self.size < data.len() {
            let new_size = data.len().next_power_of_two();
            log::info!(
                "Updating {} buffer size from {} to {}",
                self.label,
                self.size,
                new_size
            );
            let buffer = create_buffer(device, std::mem::size_of::<T>(), new_size)?;
            let view = create_buffer_view(device, &buffer)?;
            self.buffer = buffer;
            self.view = view;
            self.size = new_size;
        }
        update_buffer(device_context, &self.buffer, data)
    }
}

/// A vertex of a path, as `path_rasterization_vertex` reads it.
#[derive(Clone, Copy)]
#[repr(C)]
struct PathRasterizationVertex {
    xy_position: Point<ScaledPixels>,
    st_position: Point<f32>,
    path_id: u32,
}

/// What the vertices of a path share.
#[derive(Clone, Copy)]
#[repr(C)]
struct PathInfo {
    color: Background,
    bounds: Bounds<ScaledPixels>,
    /// How far its unit was moved into its slot of the path atlas.
    offset: [f32; 2],
}

#[derive(Clone, Copy)]
#[repr(C)]
struct PathSprite {
    bounds: Bounds<ScaledPixels>,
    /// Where the samples of these pixels are in the path atlas (see `PathInfo::offset`).
    offset: [f32; 2],
}

impl Drop for DirectXRenderer {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        report_live_objects(&self.devices.device).ok();
        unsafe {
            ManuallyDrop::drop(&mut self.devices);
            ManuallyDrop::drop(&mut self.resources);
        }
    }
}

impl Drop for DirectXResources {
    fn drop(&mut self) {
        unsafe {
            ManuallyDrop::drop(&mut self.render_target);
        }
    }
}

#[inline]
fn get_comp_device(dxgi_device: &IDXGIDevice) -> Result<IDCompositionDevice> {
    Ok(unsafe { DCompositionCreateDevice(dxgi_device)? })
}

fn create_swap_chain_for_composition(
    dxgi_factory: &IDXGIFactory6,
    device: &ID3D11Device,
    width: u32,
    height: u32,
) -> Result<IDXGISwapChain1> {
    let desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: width,
        Height: height,
        Format: RENDER_TARGET_FORMAT,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: BUFFER_COUNT as u32,
        // Composition SwapChains only support the DXGI_SCALING_STRETCH Scaling.
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
        Flags: 0,
    };
    Ok(unsafe { dxgi_factory.CreateSwapChainForComposition(device, &desc, None)? })
}

fn create_swap_chain(
    dxgi_factory: &IDXGIFactory6,
    device: &ID3D11Device,
    hwnd: HWND,
    width: u32,
    height: u32,
) -> Result<IDXGISwapChain1> {
    use windows::Win32::Graphics::Dxgi::DXGI_MWA_NO_ALT_ENTER;

    let desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: width,
        Height: height,
        Format: RENDER_TARGET_FORMAT,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: BUFFER_COUNT as u32,
        Scaling: DXGI_SCALING_NONE,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_IGNORE,
        Flags: 0,
    };
    let swap_chain =
        unsafe { dxgi_factory.CreateSwapChainForHwnd(device, hwnd, &desc, None, None) }?;
    unsafe { dxgi_factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER) }?;
    Ok(swap_chain)
}

#[inline]
fn create_resources(
    devices: &DirectXRendererDevices,
    swap_chain: &IDXGISwapChain1,
    width: u32,
    height: u32,
) -> Result<(
    ManuallyDrop<ID3D11Texture2D>,
    [Option<ID3D11RenderTargetView>; 1],
    [D3D11_VIEWPORT; 1],
)> {
    let (render_target, render_target_view) =
        create_render_target_and_its_view(swap_chain, &devices.device)?;
    let viewport = set_viewport(&devices.device_context, width as f32, height as f32);
    Ok((render_target, render_target_view, viewport))
}

#[inline]
fn create_render_target_and_its_view(
    swap_chain: &IDXGISwapChain1,
    device: &ID3D11Device,
) -> Result<(
    ManuallyDrop<ID3D11Texture2D>,
    [Option<ID3D11RenderTargetView>; 1],
)> {
    let render_target: ID3D11Texture2D = unsafe { swap_chain.GetBuffer(0) }?;
    let mut render_target_view = None;
    unsafe { device.CreateRenderTargetView(&render_target, None, Some(&mut render_target_view))? };
    Ok((
        ManuallyDrop::new(render_target),
        [Some(render_target_view.unwrap())],
    ))
}

/// A texture of the window's size to copy frames into (see `capture_snapshot`).
#[inline]
fn create_snapshot_texture(
    device: &ID3D11Device,
    width: u32,
    height: u32,
) -> Result<(ID3D11Texture2D, [Option<ID3D11ShaderResourceView>; 1])> {
    let texture = unsafe {
        let mut output = None;
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: RENDER_TARGET_FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        device.CreateTexture2D(&desc, None, Some(&mut output))?;
        output.unwrap()
    };

    let mut shader_resource_view = None;
    unsafe { device.CreateShaderResourceView(&texture, None, Some(&mut shader_resource_view))? };

    Ok((texture, [Some(shader_resource_view.unwrap())]))
}

/// The deepest mip level a backdrop blur reads (see `backdrop_fragment`, which samples
/// between the levels around `log2(blur / 3)`, at most 7), with a margin for rounding.
fn backdrop_level(blur: f32) -> usize {
    ((blur.max(1.) / 3.).log2().clamp(0., 7.) + 1. / 64.) as usize + 1
}

impl BackdropCopy {
    /// A texture of the window's size with the mip levels the backdrop blur can read.
    fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self> {
        let levels = (u32::BITS - width.max(height).leading_zeros()).min(8);
        let texture = unsafe {
            let mut output = None;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: levels,
                ArraySize: 1,
                Format: RENDER_TARGET_FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
            };
            device.CreateTexture2D(&desc, None, Some(&mut output))?;
            output.unwrap()
        };
        let views = (1..=levels)
            .map(|mip_levels| {
                let desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                    Format: RENDER_TARGET_FORMAT,
                    ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_SRV {
                            MostDetailedMip: 0,
                            MipLevels: mip_levels,
                        },
                    },
                };
                let mut view = None;
                unsafe { device.CreateShaderResourceView(&texture, Some(&desc), Some(&mut view))? };
                Ok([view])
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            texture,
            views,
            width,
            height,
        })
    }
}

impl PathAtlas {
    fn new(device: &ID3D11Device, width: i32, height: i32) -> Result<Self> {
        let texture = unsafe {
            let mut output = None;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: width as u32,
                Height: height as u32,
                MipLevels: 1,
                ArraySize: 1,
                Format: RENDER_TARGET_FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: PATH_MULTISAMPLE_COUNT,
                    Quality: D3D11_STANDARD_MULTISAMPLE_PATTERN.0 as u32,
                },
                Usage: D3D11_USAGE_DEFAULT,
                // Read back sample by sample when the paths are composited.
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            device.CreateTexture2D(&desc, None, Some(&mut output))?;
            output.unwrap()
        };
        let (mut target, mut samples) = (None, None);
        unsafe {
            device.CreateRenderTargetView(&texture, None, Some(&mut target))?;
            device.CreateShaderResourceView(&texture, None, Some(&mut samples))?;
        }
        Ok(Self {
            target: [target],
            samples: [samples],
            width,
            height,
            first: 0,
            offsets: Vec::new(),
            clears: Vec::new(),
            vertices: Vec::new(),
            infos: Vec::new(),
            sprites: Vec::new(),
        })
    }
}

/// The room a unit of paths on `bounds` takes in the path atlas: even, so that slots keep
/// the parity of the units in them, with a pixel at least between them.
fn slot_size(bounds: &Bounds<DevicePixels>) -> [i32; 2] {
    [
        (bounds.size.width.0 + 3) & !1,
        (bounds.size.height.0 + 3) & !1,
    ]
}

/// Places slots in rows ("shelves") as high as their highest slot, left to right.
struct Shelves {
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    shelf: i32,
}

impl Shelves {
    fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            x: 0,
            y: 0,
            shelf: 0,
        }
    }

    /// Where a slot of `size` goes, if it still fits.
    fn place(&mut self, [width, height]: [i32; 2]) -> Option<[i32; 2]> {
        if self.x + width > self.width {
            self.y += self.shelf;
            (self.x, self.shelf) = (0, 0);
        }
        if width > self.width || height > self.height - self.y {
            return None;
        }
        let slot = [self.x, self.y];
        self.x += width;
        self.shelf = self.shelf.max(height);
        Some(slot)
    }

    /// How high the slots placed so far reach.
    fn height(&self) -> i32 {
        self.y + self.shelf
    }
}

#[inline]
fn set_viewport(
    device_context: &ID3D11DeviceContext,
    width: f32,
    height: f32,
) -> [D3D11_VIEWPORT; 1] {
    let viewport = [D3D11_VIEWPORT {
        TopLeftX: 0.0,
        TopLeftY: 0.0,
        Width: width,
        Height: height,
        MinDepth: 0.0,
        MaxDepth: 1.0,
    }];
    unsafe { device_context.RSSetViewports(Some(&viewport)) };
    viewport
}

#[inline]
fn set_rasterizer_state(device: &ID3D11Device, device_context: &ID3D11DeviceContext) -> Result<()> {
    let desc = D3D11_RASTERIZER_DESC {
        FillMode: D3D11_FILL_SOLID,
        CullMode: D3D11_CULL_NONE,
        FrontCounterClockwise: false.into(),
        DepthBias: 0,
        DepthBiasClamp: 0.0,
        SlopeScaledDepthBias: 0.0,
        DepthClipEnable: true.into(),
        ScissorEnable: false.into(),
        MultisampleEnable: true.into(),
        AntialiasedLineEnable: false.into(),
    };
    let rasterizer_state = unsafe {
        let mut state = None;
        device.CreateRasterizerState(&desc, Some(&mut state))?;
        state.unwrap()
    };
    unsafe { device_context.RSSetState(&rasterizer_state) };
    Ok(())
}

// https://learn.microsoft.com/en-us/windows/win32/api/d3d11/ns-d3d11-d3d11_blend_desc
#[inline]
fn create_blend_state(device: &ID3D11Device) -> Result<ID3D11BlendState> {
    // If the feature level is set to greater than D3D_FEATURE_LEVEL_9_3, the display
    // device performs the blend in linear space, which is ideal.
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0].BlendEnable = true.into();
    desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].SrcBlend = D3D11_BLEND_SRC_ALPHA;
    desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
    desc.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
    desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_ONE;
    desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
    unsafe {
        let mut state = None;
        device.CreateBlendState(&desc, Some(&mut state))?;
        Ok(state.unwrap())
    }
}

#[inline]
fn create_blend_state_for_path_rasterization(device: &ID3D11Device) -> Result<ID3D11BlendState> {
    // If the feature level is set to greater than D3D_FEATURE_LEVEL_9_3, the display
    // device performs the blend in linear space, which is ideal.
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0].BlendEnable = true.into();
    desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].SrcBlend = D3D11_BLEND_ONE;
    desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
    desc.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
    desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_INV_SRC_ALPHA;
    desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
    unsafe {
        let mut state = None;
        device.CreateBlendState(&desc, Some(&mut state))?;
        Ok(state.unwrap())
    }
}

#[inline]
fn create_blend_state_for_path_sprite(device: &ID3D11Device) -> Result<ID3D11BlendState> {
    // If the feature level is set to greater than D3D_FEATURE_LEVEL_9_3, the display
    // device performs the blend in linear space, which is ideal.
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0].BlendEnable = true.into();
    desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].SrcBlend = D3D11_BLEND_ONE;
    desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
    desc.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
    desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_ONE;
    desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
    unsafe {
        let mut state = None;
        device.CreateBlendState(&desc, Some(&mut state))?;
        Ok(state.unwrap())
    }
}

/// A snapshot replacing the frame under it by the share its shader gives as the second
/// output (dual-source blending): `frame * (1 - cover) + snapshot * cover`, alpha too,
/// so translucent pixels of the snapshot hide the frame like opaque ones.
#[inline]
fn create_blend_state_for_snapshot(device: &ID3D11Device) -> Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0].BlendEnable = true.into();
    desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
    desc.RenderTarget[0].SrcBlend = D3D11_BLEND_ONE;
    desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
    desc.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC1_COLOR;
    desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_INV_SRC1_ALPHA;
    desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
    unsafe {
        let mut state = None;
        device.CreateBlendState(&desc, Some(&mut state))?;
        Ok(state.unwrap())
    }
}

#[inline]
fn create_vertex_shader(device: &ID3D11Device, bytes: &[u8]) -> Result<ID3D11VertexShader> {
    unsafe {
        let mut shader = None;
        device.CreateVertexShader(bytes, None, Some(&mut shader))?;
        Ok(shader.unwrap())
    }
}

#[inline]
fn create_fragment_shader(device: &ID3D11Device, bytes: &[u8]) -> Result<ID3D11PixelShader> {
    unsafe {
        let mut shader = None;
        device.CreatePixelShader(bytes, None, Some(&mut shader))?;
        Ok(shader.unwrap())
    }
}

#[inline]
fn create_buffer(
    device: &ID3D11Device,
    element_size: usize,
    buffer_size: usize,
) -> Result<ID3D11Buffer> {
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: (element_size * buffer_size) as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
        StructureByteStride: element_size as u32,
    };
    let mut buffer = None;
    unsafe { device.CreateBuffer(&desc, None, Some(&mut buffer)) }?;
    Ok(buffer.unwrap())
}

#[inline]
fn create_buffer_view(
    device: &ID3D11Device,
    buffer: &ID3D11Buffer,
) -> Result<[Option<ID3D11ShaderResourceView>; 1]> {
    let mut view = None;
    unsafe { device.CreateShaderResourceView(buffer, None, Some(&mut view)) }?;
    Ok([view])
}

#[inline]
fn update_buffer<T>(
    device_context: &ID3D11DeviceContext,
    buffer: &ID3D11Buffer,
    data: &[T],
) -> Result<()> {
    unsafe {
        let mut dest = std::mem::zeroed();
        device_context.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut dest))?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), dest.pData as _, data.len());
        device_context.Unmap(buffer, 0);
    }
    Ok(())
}

#[inline]
fn set_pipeline_state(
    device_context: &ID3D11DeviceContext,
    buffer_view: &[Option<ID3D11ShaderResourceView>],
    topology: D3D_PRIMITIVE_TOPOLOGY,
    viewport: &[D3D11_VIEWPORT],
    vertex_shader: &ID3D11VertexShader,
    fragment_shader: &ID3D11PixelShader,
    global_params: &[Option<ID3D11Buffer>],
    blend_state: &ID3D11BlendState,
) {
    unsafe {
        device_context.VSSetShaderResources(1, Some(buffer_view));
        device_context.PSSetShaderResources(1, Some(buffer_view));
        device_context.IASetPrimitiveTopology(topology);
        device_context.RSSetViewports(Some(viewport));
        device_context.VSSetShader(vertex_shader, None);
        device_context.PSSetShader(fragment_shader, None);
        device_context.VSSetConstantBuffers(0, Some(global_params));
        device_context.PSSetConstantBuffers(0, Some(global_params));
        device_context.OMSetBlendState(blend_state, None, 0xFFFFFFFF);
    }
}

#[cfg(debug_assertions)]
fn report_live_objects(device: &ID3D11Device) -> Result<()> {
    let debug_device: ID3D11Debug = device.cast()?;
    unsafe {
        debug_device.ReportLiveDeviceObjects(D3D11_RLDO_DETAIL)?;
    }
    Ok(())
}

const BUFFER_COUNT: usize = 3;

pub(crate) mod shader_resources {
    use anyhow::Result;

    #[cfg(debug_assertions)]
    use windows::{
        Win32::Graphics::Direct3D::{
            Fxc::{D3DCOMPILE_DEBUG, D3DCOMPILE_SKIP_OPTIMIZATION, D3DCompileFromFile},
            ID3DBlob,
        },
        core::{HSTRING, PCSTR},
    };

    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    pub(crate) enum ShaderModule {
        Quad,
        Shadow,
        Underline,
        PathRasterization,
        PathSprite,
        MonochromeSprite,
        PolychromeSprite,
        EmojiRasterization,
        Snapshot,
        Backdrop,
    }

    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    pub(crate) enum ShaderTarget {
        Vertex,
        Fragment,
    }

    pub(crate) struct RawShaderBytes<'t> {
        inner: &'t [u8],

        #[cfg(debug_assertions)]
        _blob: ID3DBlob,
    }

    impl<'t> RawShaderBytes<'t> {
        pub(crate) fn new(module: ShaderModule, target: ShaderTarget) -> Result<Self> {
            #[cfg(not(debug_assertions))]
            {
                Ok(Self::from_bytes(module, target))
            }
            #[cfg(debug_assertions)]
            {
                let blob = build_shader_blob(module, target)?;
                let inner = unsafe {
                    std::slice::from_raw_parts(
                        blob.GetBufferPointer() as *const u8,
                        blob.GetBufferSize(),
                    )
                };
                Ok(Self { inner, _blob: blob })
            }
        }

        pub(crate) fn as_bytes(&'t self) -> &'t [u8] {
            self.inner
        }

        #[cfg(not(debug_assertions))]
        fn from_bytes(module: ShaderModule, target: ShaderTarget) -> Self {
            let bytes = match module {
                ShaderModule::Quad => match target {
                    ShaderTarget::Vertex => QUAD_VERTEX_BYTES,
                    ShaderTarget::Fragment => QUAD_FRAGMENT_BYTES,
                },
                ShaderModule::Shadow => match target {
                    ShaderTarget::Vertex => SHADOW_VERTEX_BYTES,
                    ShaderTarget::Fragment => SHADOW_FRAGMENT_BYTES,
                },
                ShaderModule::Underline => match target {
                    ShaderTarget::Vertex => UNDERLINE_VERTEX_BYTES,
                    ShaderTarget::Fragment => UNDERLINE_FRAGMENT_BYTES,
                },
                ShaderModule::PathRasterization => match target {
                    ShaderTarget::Vertex => PATH_RASTERIZATION_VERTEX_BYTES,
                    ShaderTarget::Fragment => PATH_RASTERIZATION_FRAGMENT_BYTES,
                },
                ShaderModule::PathSprite => match target {
                    ShaderTarget::Vertex => PATH_SPRITE_VERTEX_BYTES,
                    ShaderTarget::Fragment => PATH_SPRITE_FRAGMENT_BYTES,
                },
                ShaderModule::MonochromeSprite => match target {
                    ShaderTarget::Vertex => MONOCHROME_SPRITE_VERTEX_BYTES,
                    ShaderTarget::Fragment => MONOCHROME_SPRITE_FRAGMENT_BYTES,
                },
                ShaderModule::PolychromeSprite => match target {
                    ShaderTarget::Vertex => POLYCHROME_SPRITE_VERTEX_BYTES,
                    ShaderTarget::Fragment => POLYCHROME_SPRITE_FRAGMENT_BYTES,
                },
                ShaderModule::EmojiRasterization => match target {
                    ShaderTarget::Vertex => EMOJI_RASTERIZATION_VERTEX_BYTES,
                    ShaderTarget::Fragment => EMOJI_RASTERIZATION_FRAGMENT_BYTES,
                },
                ShaderModule::Snapshot => match target {
                    ShaderTarget::Vertex => SNAPSHOT_VERTEX_BYTES,
                    ShaderTarget::Fragment => SNAPSHOT_FRAGMENT_BYTES,
                },
                ShaderModule::Backdrop => match target {
                    ShaderTarget::Vertex => BACKDROP_VERTEX_BYTES,
                    ShaderTarget::Fragment => BACKDROP_FRAGMENT_BYTES,
                },
            };
            Self { inner: bytes }
        }
    }

    #[cfg(debug_assertions)]
    pub(super) fn build_shader_blob(entry: ShaderModule, target: ShaderTarget) -> Result<ID3DBlob> {
        unsafe {
            use windows::Win32::Graphics::{
                Direct3D::ID3DInclude, Hlsl::D3D_COMPILE_STANDARD_FILE_INCLUDE,
            };

            let shader_name = if matches!(entry, ShaderModule::EmojiRasterization) {
                "color_text_raster.hlsl"
            } else {
                "shaders.hlsl"
            };

            let entry = format!(
                "{}_{}\0",
                entry.as_str(),
                match target {
                    ShaderTarget::Vertex => "vertex",
                    ShaderTarget::Fragment => "fragment",
                }
            );
            let target = match target {
                ShaderTarget::Vertex => "vs_4_1\0",
                ShaderTarget::Fragment => "ps_4_1\0",
            };

            let mut compile_blob = None;
            let mut error_blob = None;
            let shader_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join(&format!("src/platform/windows/{}", shader_name))
                .canonicalize()?;

            let entry_point = PCSTR::from_raw(entry.as_ptr());
            let target_cstr = PCSTR::from_raw(target.as_ptr());

            // really dirty trick because winapi bindings are unhappy otherwise
            let include_handler = &std::mem::transmute::<usize, ID3DInclude>(
                D3D_COMPILE_STANDARD_FILE_INCLUDE as usize,
            );

            let ret = D3DCompileFromFile(
                &HSTRING::from(shader_path.to_str().unwrap()),
                None,
                include_handler,
                entry_point,
                target_cstr,
                D3DCOMPILE_DEBUG | D3DCOMPILE_SKIP_OPTIMIZATION,
                0,
                &mut compile_blob,
                Some(&mut error_blob),
            );
            if ret.is_err() {
                let Some(error_blob) = error_blob else {
                    return Err(anyhow::anyhow!("{ret:?}"));
                };

                let error_string =
                    std::ffi::CStr::from_ptr(error_blob.GetBufferPointer() as *const i8)
                        .to_string_lossy();
                log::error!("Shader compile error: {}", error_string);
                return Err(anyhow::anyhow!("Compile error: {}", error_string));
            }
            Ok(compile_blob.unwrap())
        }
    }

    #[cfg(not(debug_assertions))]
    include!(concat!(env!("OUT_DIR"), "/shaders_bytes.rs"));

    #[cfg(debug_assertions)]
    impl ShaderModule {
        pub fn as_str(&self) -> &str {
            match self {
                ShaderModule::Quad => "quad",
                ShaderModule::Shadow => "shadow",
                ShaderModule::Underline => "underline",
                ShaderModule::PathRasterization => "path_rasterization",
                ShaderModule::PathSprite => "path_sprite",
                ShaderModule::MonochromeSprite => "monochrome_sprite",
                ShaderModule::PolychromeSprite => "polychrome_sprite",
                ShaderModule::EmojiRasterization => "emoji_rasterization",
                ShaderModule::Snapshot => "snapshot",
                ShaderModule::Backdrop => "backdrop",
            }
        }
    }
}

mod nvidia {
    use std::{
        ffi::CStr,
        os::raw::{c_char, c_int, c_uint},
    };

    use anyhow::Result;
    use windows::{Win32::System::LibraryLoader::GetProcAddress, core::s};

    use crate::with_dll_library;

    // https://github.com/NVIDIA/nvapi/blob/7cb76fce2f52de818b3da497af646af1ec16ce27/nvapi_lite_common.h#L180
    const NVAPI_SHORT_STRING_MAX: usize = 64;

    // https://github.com/NVIDIA/nvapi/blob/7cb76fce2f52de818b3da497af646af1ec16ce27/nvapi_lite_common.h#L235
    #[allow(non_camel_case_types)]
    type NvAPI_ShortString = [c_char; NVAPI_SHORT_STRING_MAX];

    // https://github.com/NVIDIA/nvapi/blob/7cb76fce2f52de818b3da497af646af1ec16ce27/nvapi_lite_common.h#L447
    #[allow(non_camel_case_types)]
    type NvAPI_SYS_GetDriverAndBranchVersion_t = unsafe extern "C" fn(
        driver_version: *mut c_uint,
        build_branch_string: *mut NvAPI_ShortString,
    ) -> c_int;

    pub(super) fn get_driver_version() -> Result<String> {
        #[cfg(target_pointer_width = "64")]
        let nvidia_dll_name = s!("nvapi64.dll");
        #[cfg(target_pointer_width = "32")]
        let nvidia_dll_name = s!("nvapi.dll");

        with_dll_library(nvidia_dll_name, |nvidia_dll| unsafe {
            let nvapi_query_addr = GetProcAddress(nvidia_dll, s!("nvapi_QueryInterface"))
                .ok_or_else(|| anyhow::anyhow!("Failed to get nvapi_QueryInterface address"))?;
            let nvapi_query: extern "C" fn(u32) -> *mut () = std::mem::transmute(nvapi_query_addr);

            // https://github.com/NVIDIA/nvapi/blob/7cb76fce2f52de818b3da497af646af1ec16ce27/nvapi_interface.h#L41
            let nvapi_get_driver_version_ptr = nvapi_query(0x2926aaad);
            if nvapi_get_driver_version_ptr.is_null() {
                anyhow::bail!("Failed to get NVIDIA driver version function pointer");
            }
            let nvapi_get_driver_version: NvAPI_SYS_GetDriverAndBranchVersion_t =
                std::mem::transmute(nvapi_get_driver_version_ptr);

            let mut driver_version: c_uint = 0;
            let mut build_branch_string: NvAPI_ShortString = [0; NVAPI_SHORT_STRING_MAX];
            let result = nvapi_get_driver_version(
                &mut driver_version as *mut c_uint,
                &mut build_branch_string as *mut NvAPI_ShortString,
            );

            if result != 0 {
                anyhow::bail!(
                    "Failed to get NVIDIA driver version, error code: {}",
                    result
                );
            }
            let major = driver_version / 100;
            let minor = driver_version % 100;
            let branch_string = CStr::from_ptr(build_branch_string.as_ptr());
            Ok(format!(
                "{}.{} {}",
                major,
                minor,
                branch_string.to_string_lossy()
            ))
        })
    }
}

mod amd {
    use std::os::raw::{c_char, c_int, c_void};

    use anyhow::Result;
    use windows::{Win32::System::LibraryLoader::GetProcAddress, core::s};

    use crate::with_dll_library;

    // https://github.com/GPUOpen-LibrariesAndSDKs/AGS_SDK/blob/5d8812d703d0335741b6f7ffc37838eeb8b967f7/ags_lib/inc/amd_ags.h#L145
    const AGS_CURRENT_VERSION: i32 = (6 << 22) | (3 << 12);

    // https://github.com/GPUOpen-LibrariesAndSDKs/AGS_SDK/blob/5d8812d703d0335741b6f7ffc37838eeb8b967f7/ags_lib/inc/amd_ags.h#L204
    // This is an opaque type, using struct to represent it properly for FFI
    #[repr(C)]
    struct AGSContext {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub struct AGSGPUInfo {
        pub driver_version: *const c_char,
        pub radeon_software_version: *const c_char,
        pub num_devices: c_int,
        pub devices: *mut c_void,
    }

    // https://github.com/GPUOpen-LibrariesAndSDKs/AGS_SDK/blob/5d8812d703d0335741b6f7ffc37838eeb8b967f7/ags_lib/inc/amd_ags.h#L429
    #[allow(non_camel_case_types)]
    type agsInitialize_t = unsafe extern "C" fn(
        version: c_int,
        config: *const c_void,
        context: *mut *mut AGSContext,
        gpu_info: *mut AGSGPUInfo,
    ) -> c_int;

    // https://github.com/GPUOpen-LibrariesAndSDKs/AGS_SDK/blob/5d8812d703d0335741b6f7ffc37838eeb8b967f7/ags_lib/inc/amd_ags.h#L436
    #[allow(non_camel_case_types)]
    type agsDeInitialize_t = unsafe extern "C" fn(context: *mut AGSContext) -> c_int;

    pub(super) fn get_driver_version() -> Result<String> {
        #[cfg(target_pointer_width = "64")]
        let amd_dll_name = s!("amd_ags_x64.dll");
        #[cfg(target_pointer_width = "32")]
        let amd_dll_name = s!("amd_ags_x86.dll");

        with_dll_library(amd_dll_name, |amd_dll| unsafe {
            let ags_initialize_addr = GetProcAddress(amd_dll, s!("agsInitialize"))
                .ok_or_else(|| anyhow::anyhow!("Failed to get agsInitialize address"))?;
            let ags_deinitialize_addr = GetProcAddress(amd_dll, s!("agsDeInitialize"))
                .ok_or_else(|| anyhow::anyhow!("Failed to get agsDeInitialize address"))?;

            let ags_initialize: agsInitialize_t = std::mem::transmute(ags_initialize_addr);
            let ags_deinitialize: agsDeInitialize_t = std::mem::transmute(ags_deinitialize_addr);

            let mut context: *mut AGSContext = std::ptr::null_mut();
            let mut gpu_info: AGSGPUInfo = AGSGPUInfo {
                driver_version: std::ptr::null(),
                radeon_software_version: std::ptr::null(),
                num_devices: 0,
                devices: std::ptr::null_mut(),
            };

            let result = ags_initialize(
                AGS_CURRENT_VERSION,
                std::ptr::null(),
                &mut context,
                &mut gpu_info,
            );
            if result != 0 {
                anyhow::bail!("Failed to initialize AMD AGS, error code: {}", result);
            }

            // Vulkan actually returns this as the driver version
            let software_version = if !gpu_info.radeon_software_version.is_null() {
                std::ffi::CStr::from_ptr(gpu_info.radeon_software_version)
                    .to_string_lossy()
                    .into_owned()
            } else {
                "Unknown Radeon Software Version".to_string()
            };

            let driver_version = if !gpu_info.driver_version.is_null() {
                std::ffi::CStr::from_ptr(gpu_info.driver_version)
                    .to_string_lossy()
                    .into_owned()
            } else {
                "Unknown Radeon Driver Version".to_string()
            };

            ags_deinitialize(context);
            Ok(format!("{} ({})", software_version, driver_version))
        })
    }
}

mod dxgi {
    use windows::{
        Win32::Graphics::Dxgi::{IDXGIAdapter1, IDXGIDevice},
        core::Interface,
    };

    pub(super) fn get_driver_version(adapter: &IDXGIAdapter1) -> anyhow::Result<String> {
        let number = unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID as _) }?;
        Ok(format!(
            "{}.{}.{}.{}",
            number >> 48,
            (number >> 32) & 0xFFFF,
            (number >> 16) & 0xFFFF,
            number & 0xFFFF
        ))
    }
}

/// SealScreen patch: with `TELINHA_STATS` set, a line a second in %TEMP%\telinha-stats.log
/// of what the frames drawn in it held and cost, to find what costs the GPU.
pub(crate) mod frame_stats {
    use crate::scene::{PrimitiveKind, Scene};
    use std::{
        cell::RefCell,
        io::Write,
        time::{Duration, Instant},
    };
    use windows::{
        Win32::{Foundation::S_OK, Graphics::Direct3D11::*},
        core::Interface,
    };

    #[derive(Default)]
    struct Totals {
        frames: u32,
        paths: usize,
        path_vertices: usize,
        shadows: usize,
        quads: usize,
        sprites: usize,
        backdrops: usize,
        presents: u32,
        /// `Window::draw`s (layout and paint), and the time they took.
        scenes: u32,
        scene_time: Duration,
        /// The time `Scene::relevel` took in them.
        relevel_time: Duration,
        /// The passes that rasterized paths into the path atlas.
        path_passes: u32,
        /// The time `DirectXRenderer::draw` took, but for presenting.
        render_time: Duration,
        /// Frames whose GPU time was read back, and that time in milliseconds.
        gpu_frames: u32,
        gpu_time: f64,
        /// By `PrimitiveKind`.
        batches: [u32; 8],
    }

    thread_local! {
        static STATE: RefCell<Option<(Instant, Totals)>> = const { RefCell::new(None) };
        static ON: bool = std::env::var_os("TELINHA_STATS").is_some();
    }

    pub(crate) fn on() -> bool {
        ON.with(|on| *on)
    }

    fn add(add: impl FnOnce(&mut Totals)) {
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            add(&mut state.get_or_insert_with(|| (Instant::now(), Totals::default())).1);
        });
    }

    /// Starts timing something, when the stats are on.
    pub(crate) fn started() -> Option<Instant> {
        on().then(Instant::now)
    }

    /// A `Window::draw` is over.
    pub(crate) fn scene_finished(started: Option<Instant>) {
        if let Some(started) = started {
            add(|totals| {
                totals.scenes += 1;
                totals.scene_time += started.elapsed();
            });
        }
    }

    /// A `Scene::relevel` is over.
    pub(crate) fn releveled(started: Option<Instant>) {
        if let Some(started) = started {
            add(|totals| totals.relevel_time += started.elapsed());
        }
    }

    pub(super) fn presented() {
        if on() {
            add(|totals| totals.presents += 1);
        }
    }

    /// Adds a frame the renderer drew, with its batches by kind, and its passes that
    /// rasterized paths.
    pub(super) fn record(
        scene: &Scene,
        batches: &[u32; 8],
        path_passes: u32,
        render_time: Duration,
    ) {
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            let (since, totals) = state.get_or_insert_with(|| (Instant::now(), Totals::default()));
            totals.frames += 1;
            totals.paths += scene.paths.len();
            totals.path_vertices += scene.paths.iter().map(|p| p.vertices.len()).sum::<usize>();
            totals.shadows += scene.shadows.len();
            totals.quads += scene.quads.len();
            totals.sprites += scene.monochrome_sprites.len() + scene.polychrome_sprites.len();
            totals.backdrops += scene.backdrops.len();
            totals.render_time += render_time;
            totals.path_passes += path_passes;
            for (total, batches) in totals.batches.iter_mut().zip(batches) {
                *total += batches;
            }
            if since.elapsed().as_secs_f32() >= 1. {
                let t = std::mem::take(totals);
                let f = t.frames.max(1) as usize;
                let ms = |time: Duration, count: u32| time.as_secs_f64() * 1000. / count.max(1) as f64;
                let batches = |kind: PrimitiveKind| t.batches[kind as usize] as f32 / f as f32;
                let line = format!(
                    "fps {} | per frame: path batches {} paths {} verts {} shadows {} quads {} sprites {} backdrops {} \
                     | presents {} scenes {} | ms per frame: scene {:.2} render {:.2} gpu {:.2} \
                     | batches per frame: shadow {:.1} quad {:.1} path {:.1} underline {:.1} mono {:.1} poly {:.1} backdrop {:.1} \
                     | relevel ms {:.3} path passes {:.1}\n",
                    t.frames,
                    t.batches[PrimitiveKind::Path as usize] as usize / f,
                    t.paths / f,
                    t.path_vertices / f,
                    t.shadows / f,
                    t.quads / f,
                    t.sprites / f,
                    t.backdrops / f,
                    t.presents,
                    t.scenes,
                    ms(t.scene_time, t.scenes),
                    ms(t.render_time, t.frames),
                    t.gpu_time / t.gpu_frames.max(1) as f64,
                    batches(PrimitiveKind::Shadow),
                    batches(PrimitiveKind::Quad),
                    batches(PrimitiveKind::Path),
                    batches(PrimitiveKind::Underline),
                    batches(PrimitiveKind::MonochromeSprite),
                    batches(PrimitiveKind::PolychromeSprite),
                    batches(PrimitiveKind::Backdrop),
                    ms(t.relevel_time, t.scenes),
                    t.path_passes as f32 / f as f32,
                );
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(std::env::temp_dir().join("telinha-stats.log"))
                {
                    let _ = file.write_all(line.as_bytes());
                }
                *since = Instant::now();
            }
        });
    }

    /// The GPU time of frames, from timestamps read back once the GPU is done with them
    /// (a few frames later; never waited for).
    pub(super) struct GpuTimer {
        frames: Vec<Timestamps>,
        next: usize,
        timing: bool,
    }

    struct Timestamps {
        disjoint: ID3D11Query,
        start: ID3D11Query,
        end: ID3D11Query,
        pending: bool,
    }

    impl GpuTimer {
        pub(super) fn new(device: &ID3D11Device) -> windows::core::Result<Self> {
            let query = |kind| -> windows::core::Result<ID3D11Query> {
                let mut query = None;
                let desc = D3D11_QUERY_DESC {
                    Query: kind,
                    MiscFlags: 0,
                };
                unsafe { device.CreateQuery(&desc, Some(&mut query))? };
                Ok(query.unwrap())
            };
            let frames = (0..4)
                .map(|_| {
                    Ok(Timestamps {
                        disjoint: query(D3D11_QUERY_TIMESTAMP_DISJOINT)?,
                        start: query(D3D11_QUERY_TIMESTAMP)?,
                        end: query(D3D11_QUERY_TIMESTAMP)?,
                        pending: false,
                    })
                })
                .collect::<windows::core::Result<_>>()?;
            Ok(Self {
                frames,
                next: 0,
                timing: false,
            })
        }

        /// Adds the frames the GPU is done with, and starts timing this one (unless the
        /// GPU is so far behind that its timestamps are all in use).
        pub(super) fn begin(&mut self, context: &ID3D11DeviceContext) {
            for timestamps in &mut self.frames {
                if timestamps.pending
                    && let Some(time) = timestamps.read(context)
                {
                    timestamps.pending = false;
                    if let Some(time) = time {
                        add(|totals| {
                            totals.gpu_frames += 1;
                            totals.gpu_time += time;
                        });
                    }
                }
            }
            let timestamps = &self.frames[self.next];
            self.timing = !timestamps.pending;
            if self.timing {
                unsafe {
                    context.Begin(&timestamps.disjoint);
                    context.End(&timestamps.start);
                }
            }
        }

        pub(super) fn end(&mut self, context: &ID3D11DeviceContext) {
            if !self.timing {
                return;
            }
            let timestamps = &mut self.frames[self.next];
            unsafe {
                context.End(&timestamps.end);
                context.End(&timestamps.disjoint);
            }
            timestamps.pending = true;
            self.next = (self.next + 1) % self.frames.len();
        }
    }

    impl Timestamps {
        /// The milliseconds between the timestamps (none when they cannot be trusted), or
        /// nothing yet when the GPU is not done with them.
        fn read(&self, context: &ID3D11DeviceContext) -> Option<Option<f64>> {
            // Through the vtable: the wrapper takes "not done yet" (S_FALSE) for success.
            let done = |query: &ID3D11Query, data: *mut std::ffi::c_void, size: usize| unsafe {
                (context.vtable().GetData)(
                    context.as_raw(),
                    query.as_raw(),
                    data,
                    size as u32,
                    D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32,
                ) == S_OK
            };
            let mut disjoint = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut start, mut end) = (0u64, 0u64);
            let done = done(
                &self.disjoint,
                &mut disjoint as *mut _ as _,
                std::mem::size_of_val(&disjoint),
            ) && done(&self.start, &mut start as *mut _ as _, 8)
                && done(&self.end, &mut end as *mut _ as _, 8);
            done.then(|| {
                (!disjoint.Disjoint.as_bool() && disjoint.Frequency > 0 && end >= start)
                    .then(|| (end - start) as f64 * 1000. / disjoint.Frequency as f64)
            })
        }
    }
}
