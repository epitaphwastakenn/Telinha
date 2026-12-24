use crate::capture::VideoFrame;
use anyhow::Result;
use openh264::{
    OpenH264API,
    decoder::{Decoder, DecoderConfig, Flush},
    encoder::{
        BitRate, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, RateControlMode, UsageType,
    },
    formats::{BgraSliceU8, YUVBuffer, YUVSource},
};
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

/// Seconds between scheduled keyframes. Viewers joining or losing packets ask for one
/// right away (PLI), so the periodic ones only need to be rare: every full picture of
/// a screen costs as much as dozens of normal frames.
pub const KEYFRAME_SECONDS: u32 = 10;
/// Long-run average the hardware encoder aims for, as a share of the stream's bitrate,
/// which stays the peak. Screens that barely change spend far less than either.
const MEAN_SHARE: f32 = 0.75;
/// Lowest quantizer the hardware encoder may use: past this, a still screen would
/// keep spending bits on detail nobody can see.
const MIN_QP: u32 = 22;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceChild, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::{VARIANT, VT_BOOL, VT_UI4};
use windows::core::*;

fn bgra_to_nv12(bgra: &[u8], width: usize, height: usize, nv12: &mut [u8]) {
    let (y_plane, uv_plane) = nv12.split_at_mut(width * height);
    for y in (0..height).step_by(2) {
        for x in 0..width {
            let i0 = (y * width + x) * 4;
            let (b0, g0, r0) = (bgra[i0] as u32, bgra[i0 + 1] as u32, bgra[i0 + 2] as u32);
            y_plane[y * width + x] =
                ((66 * r0 + 129 * g0 + 25 * b0 + 128) >> 8).min(219) as u8 + 16;
            let i1 = i0 + width * 4;
            let (b1, g1, r1) = (bgra[i1] as u32, bgra[i1 + 1] as u32, bgra[i1 + 2] as u32);
            y_plane[(y + 1) * width + x] =
                ((66 * r1 + 129 * g1 + 25 * b1 + 128) >> 8).min(219) as u8 + 16;
            if x % 2 == 0 {
                let uv = (y / 2) * width + x;
                uv_plane[uv] = ((-38 * r0 as i32 - 74 * g0 as i32 + 112 * b0 as i32 + 128) >> 8)
                    .saturating_add(128)
                    .clamp(16, 240) as u8;
                uv_plane[uv + 1] = ((112 * r0 as i32 - 94 * g0 as i32 - 18 * b0 as i32 + 128) >> 8)
                    .saturating_add(128)
                    .clamp(16, 240) as u8;
            }
        }
    }
}

fn nv12_to_i420(nv12: &[u8], width: usize, height: usize) -> YUVBuffer {
    let mut yuv = vec![0u8; width * height * 3 / 2];
    let y_size = width * height;
    yuv[..y_size].copy_from_slice(&nv12[..y_size]);
    let (u, v) = yuv[y_size..].split_at_mut(y_size / 4);
    for (i, uv) in nv12[y_size..].chunks_exact(2).enumerate() {
        u[i] = uv[0];
        v[i] = uv[1];
    }
    YUVBuffer::from_vec(yuv, width, height)
}

fn mft_name(act: &IMFActivate) -> String {
    let mut buf = [0u16; 256];
    let mut len = 0u32;
    let _ = unsafe { act.GetString(&MFT_FRIENDLY_NAME_Attribute, &mut buf, Some(&mut len)) };
    String::from_utf16_lossy(&buf[..len as usize])
}

struct HardwareActivation(IMFActivate);

impl Drop for HardwareActivation {
    fn drop(&mut self) {
        let _ = unsafe { self.0.ShutdownObject() };
    }
}

fn activate_hardware_mft() -> Option<(IMFTransform, String, HardwareActivation)> {
    unsafe {
        let input = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_NV12,
        };
        let output = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_H264,
        };
        let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        let _ = MFTEnumEx(
            MFT_CATEGORY_VIDEO_ENCODER,
            MFT_ENUM_FLAG(MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SORTANDFILTER.0),
            Some(&input),
            Some(&output),
            &mut activates,
            &mut count,
        );
        if activates.is_null() {
            return None;
        }
        let acts: Vec<IMFActivate> = std::slice::from_raw_parts_mut(activates, count as usize).iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(activates as *mut _));
        acts.into_iter().find_map(|act| {
            let name = mft_name(&act);
            if name.to_ascii_lowercase().contains("microsoft") {
                return None;
            }
            let transform = act.ActivateObject::<IMFTransform>().ok()?;
            Some((transform, name, HardwareActivation(act)))
        })
    }
}

pub struct MediaFoundationH264Encoder {
    transform: IMFTransform,
    codec_api: Option<ICodecAPI>,
    force_key: bool,
    width: u32,
    height: u32,
    fps: u32,
    frame_idx: i64,
    frames_since_key: u32,
    key_sent: bool,
    idr_streak: u32,
    events: Option<IMFMediaEventGenerator>,
    pace: Duration,
    misses: u32,
    in_flight: usize,
    refused: bool,
    rate_mode: &'static str,
    nv12_buffer: Vec<u8>,
    out_buf_size: u32,
    provides_output_samples: bool,
    name: String,
    hardware: bool,
    dxgi: bool,
    device: Option<ID3D11Device>,
    context: Option<ID3D11DeviceContext>,
    _manager: Option<IMFDXGIDeviceManager>,
    input_buffer: IMFMediaBuffer,
    input_sample: IMFSample,
    nv12_staging: Option<ID3D11Texture2D>,
    output_sample: Option<IMFSample>,
    output_buffer: Option<IMFMediaBuffer>,
    _activation: Option<HardwareActivation>,
}

impl Drop for MediaFoundationH264Encoder {
    fn drop(&mut self) {
        for message in [MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_COMMAND_FLUSH, MFT_MESSAGE_NOTIFY_END_STREAMING] {
            let _ = unsafe { self.transform.ProcessMessage(message, 0) };
        }
    }
}

impl MediaFoundationH264Encoder {
    fn from_transform(
        transform: IMFTransform,
        name: String,
        activation: Option<HardwareActivation>,
        width: u32,
        height: u32,
        fps: u32,
        bitrate_kbps: u32,
        device: Option<&ID3D11Device>,
    ) -> Result<Self> {
        let hardware = activation.is_some();
        unsafe {
            if let Ok(attrs) = transform.GetAttributes() {
                let _ = attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1);
                let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            let mut dxgi = false;
            let mut manager = None;
            let mut context = None;
            let mut stored_device = None;
            if hardware {
                if let Some(device) = device {
                    let mut token = 0u32;
                    let mut mgr = None;
                    if MFCreateDXGIDeviceManager(&mut token, &mut mgr).is_ok() {
                        if let Some(mgr) = mgr {
                            if mgr.ResetDevice(device, token).is_ok()
                                && transform
                                    .ProcessMessage(
                                        MFT_MESSAGE_SET_D3D_MANAGER,
                                        Interface::as_raw(&mgr) as usize,
                                    )
                                    .is_ok()
                            {
                                dxgi = true;
                                context = device.GetImmediateContext().ok();
                                stored_device = Some(device.clone());
                                manager = Some(mgr);
                            }
                        }
                    }
                }
            }
            if !dxgi && let Some(device) = device {
                context = device.GetImmediateContext().ok();
                stored_device = Some(device.clone());
            }
            let events = transform.cast::<IMFMediaEventGenerator>().ok().filter(|_| hardware);
            let mut rate_mode = "padrão";
            let codec_api = transform.cast::<ICodecAPI>().ok();
            if let Some(codec_api) = &codec_api {
                let mut var: VARIANT = std::mem::zeroed();
                (*var.Anonymous.Anonymous).vt = VT_BOOL;
                (*var.Anonymous.Anonymous).Anonymous.boolVal =
                    windows::Win32::Foundation::VARIANT_BOOL(-1);
                let _ = codec_api.SetValue(&CODECAPI_AVLowLatencyMode, &var);
                let _ = codec_api.SetValue(&CODECAPI_AVEncCommonRealTime, &var);
                let uint = |value: u32| {
                    let mut var: VARIANT = std::mem::zeroed();
                    (*var.Anonymous.Anonymous).vt = VT_UI4;
                    (*var.Anonymous.Anonymous).Anonymous.ulVal = value;
                    var
                };
                let _ = codec_api.SetValue(&CODECAPI_AVEncMPVGOPSize, &uint(fps * KEYFRAME_SECONDS));
                // Variable bitrate with the old constant rate as its ceiling: static or
                // slow screens (desktop, text, browsing) drop well below it. Encoders
                // that do not support a setting keep their default.
                let mode = |value: eAVEncCommonRateControlMode| codec_api.SetValue(&CODECAPI_AVEncCommonRateControlMode, &uint(value.0 as u32)).is_ok();
                if mode(eAVEncCommonRateControlMode_PeakConstrainedVBR) {
                    rate_mode = "VBR";
                } else if mode(eAVEncCommonRateControlMode_CBR) {
                    rate_mode = "CBR";
                }
                let _ = codec_api.SetValue(
                    &CODECAPI_AVEncCommonMeanBitRate,
                    &uint((bitrate_kbps as f32 * 1000. * MEAN_SHARE) as u32),
                );
                let _ = codec_api.SetValue(&CODECAPI_AVEncCommonMaxBitRate, &uint(bitrate_kbps * 1000));
                let _ = codec_api.SetValue(&CODECAPI_AVEncVideoMinQP, &uint(MIN_QP));
                let mut var_b: VARIANT = std::mem::zeroed();
                (*var_b.Anonymous.Anonymous).vt = VT_UI4;
                (*var_b.Anonymous.Anonymous).Anonymous.ulVal = 0;
                let _ = codec_api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &var_b);
            }
            let output_type: IMFMediaType = MFCreateMediaType()?;
            output_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            output_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            output_type.SetUINT32(&MF_MT_AVG_BITRATE, (bitrate_kbps as f32 * 1000. * MEAN_SHARE) as u32)?;
            output_type.SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)?;
            output_type.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)?;
            output_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            output_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            let profiles = [
                eAVEncH264VProfile_Main.0 as u32,
                eAVEncH264VProfile_Base.0 as u32,
                eAVEncH264VProfile_High.0 as u32,
            ];
            if !profiles.iter().any(|p| {
                let _ = output_type.SetUINT32(&MF_MT_MPEG2_PROFILE, *p);
                transform.SetOutputType(0, &output_type, 0).is_ok()
            }) {
                transform.SetOutputType(0, &output_type, 0)?;
            }
            let input_type: IMFMediaType = MFCreateMediaType()?;
            input_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            input_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            input_type.SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)?;
            input_type.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)?;
            input_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            input_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            input_type.SetUINT32(&MF_MT_DEFAULT_STRIDE, width)?;
            input_type.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            transform.SetInputType(0, &input_type, 0)?;
            let _ = transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            let _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
            let stream_info = transform.GetOutputStreamInfo(0)?;
            let nv12_size = (width * height * 3 / 2) as usize;
            let input_buffer = MFCreateMemoryBuffer(nv12_size as u32)?;
            let input_sample = MFCreateSample()?;
            input_sample.AddBuffer(&input_buffer)?;
            let out_buf_size = stream_info.cbSize.max(1024 * 1024);
            let provides_output_samples = stream_info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
            let (output_sample, output_buffer) = if provides_output_samples {
                (None, None)
            } else {
                let buffer = MFCreateMemoryBuffer(out_buf_size)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                (Some(sample), Some(buffer))
            };
            let kind = if hardware && dxgi {
                "GPU DXGI"
            } else if hardware {
                "GPU (CPU NV12)"
            } else {
                "software MF"
            };
            eprintln!("[H264] {kind}: {name}");
            Ok(Self {
                transform,
                codec_api,
                force_key: false,
                width,
                height,
                fps,
                frame_idx: 0,
                frames_since_key: 0,
                key_sent: false,
                idr_streak: 0,
                events,
                pace: Duration::ZERO,
                misses: 0,
                in_flight: 0,
                refused: false,
                rate_mode,
                nv12_buffer: vec![0u8; nv12_size],
                out_buf_size,
                provides_output_samples,
                name,
                hardware,
                dxgi,
                device: stored_device,
                context,
                _manager: manager,
                input_buffer,
                input_sample,
                nv12_staging: None,
                output_sample,
                output_buffer,
                _activation: activation,
            })
        }
    }

    fn output_announced(&self) -> bool {
        let Some(events) = &self.events else { return false };
        let mut announced = false;
        while let Ok(event) = unsafe { events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
            announced |= unsafe { event.GetType() }.is_ok_and(|kind| kind == METransformHaveOutput.0 as u32);
        }
        announced
    }

    fn patience(&self) -> Duration {
        Duration::from_secs_f64(1. / (self.fps.max(1) * 3) as f64).min(Duration::from_millis(8))
    }

    fn offer(&mut self, sample: &IMFSample, output: &mut Vec<Vec<u8>>) -> bool {
        let start = Instant::now();
        let mut again = false;
        while unsafe { self.transform.ProcessInput(0, sample, 0) }.is_err() {
            self.drain_output_buffers(output);
            if again {
                if start.elapsed() >= self.patience() {
                    return false;
                }
                std::thread::sleep(Duration::from_micros(500));
            }
            again = true;
        }
        true
    }

    fn await_output(&mut self, output: &mut Vec<Vec<u8>>) {
        if self.events.is_none() {
            return;
        }
        if self.misses >= 10 {
            self.misses = if self.misses < 10 + self.fps * 5 { self.misses + 1 } else { 0 };
            return;
        }
        let ready = output.len();
        let patience = self.patience();
        let start = Instant::now();
        std::thread::sleep(self.pace.mul_f32(0.8));
        loop {
            if self.output_announced() {
                self.drain_output_buffers(output);
            }
            let waited = start.elapsed();
            if output.len() > ready {
                self.pace = (self.pace * 7 + waited.min(patience)) / 8;
                self.misses = 0;
                return;
            }
            if waited >= patience {
                self.misses += 1;
                return;
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }

    fn drain_output_buffers(&mut self, output: &mut Vec<Vec<u8>>) {
        loop {
            let mut unit = Vec::new();
            unsafe {
                let sample = if self.provides_output_samples {
                    None
                } else {
                    if self.output_sample.is_none() || self.output_buffer.is_none() {
                        let Ok(buffer) = MFCreateMemoryBuffer(self.out_buf_size) else { break };
                        let Ok(sample) = MFCreateSample() else { break };
                        if sample.AddBuffer(&buffer).is_err() {
                            break;
                        }
                        self.output_sample = Some(sample);
                        self.output_buffer = Some(buffer);
                    }
                    let (Some(sample), Some(buffer)) = (&self.output_sample, &self.output_buffer) else { break };
                    if buffer.SetCurrentLength(0).is_err() {
                        break;
                    }
                    Some(sample.clone())
                };
                let mut out_data = MFT_OUTPUT_DATA_BUFFER {
                    dwStreamID: 0,
                    pSample: ManuallyDrop::new(sample),
                    dwStatus: 0,
                    pEvents: ManuallyDrop::new(None),
                };
                let mut status = 0u32;
                let hr = self.transform.ProcessOutput(
                    0,
                    std::slice::from_mut(&mut out_data),
                    &mut status,
                );
                if hr.is_err() {
                    let _ = ManuallyDrop::into_inner(out_data.pSample);
                    let _ = ManuallyDrop::into_inner(out_data.pEvents);
                    break;
                }
                if let Some(res_sample) = out_data.pSample.as_ref() {
                    if !self.provides_output_samples && !res_sample.GetBufferCount().is_ok_and(|count| count == 1) {
                        self.output_sample = None;
                        self.output_buffer = None;
                    }
                    if let Ok(count) = res_sample.GetBufferCount() {
                        for b in 0..count {
                            if let Ok(buf) = res_sample.GetBufferByIndex(b) {
                                let mut p: *mut u8 = std::ptr::null_mut();
                                let mut len = 0u32;
                                if buf.Lock(&mut p, None, Some(&mut len)).is_ok() {
                                    if len > 0 && !p.is_null() {
                                        unit.extend_from_slice(std::slice::from_raw_parts(
                                            p,
                                            len as usize,
                                        ));
                                    }
                                    let _ = buf.Unlock();
                                }
                            }
                        }
                    }
                }
                let _ = ManuallyDrop::into_inner(out_data.pSample);
                let _ = ManuallyDrop::into_inner(out_data.pEvents);
            }
            if !unit.is_empty() {
                output.push(unit);
            }
        }
    }

    pub fn force_keyframe(&mut self) {
        self.force_key = true;
    }

    fn settled(&self) -> bool {
        self.in_flight == 0 && !self.refused && !self.force_key && !self.key_sent
    }

    fn maybe_key(&mut self) {
        let due = self.frames_since_key >= self.fps.max(1) * KEYFRAME_SECONDS;
        if !(std::mem::take(&mut self.force_key) || due) {
            return;
        }
        self.frames_since_key = 0;
        self.key_sent = true;
        self.set_force_key(1);
    }

    fn set_force_key(&self, value: u32) {
        if let Some(codec_api) = &self.codec_api {
            unsafe {
                let mut var: VARIANT = std::mem::zeroed();
                (*var.Anonymous.Anonymous).vt = VT_UI4;
                (*var.Anonymous.Anonymous).Anonymous.ulVal = value;
                let _ = codec_api.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &var);
            }
        }
    }

    fn submit_sample(&mut self, sample: &IMFSample) -> Result<Vec<Vec<u8>>> {
        self.maybe_key();
        let frame_duration_hns = 10_000_000 / self.fps.max(1) as i64;
        unsafe {
            sample.SetSampleTime(self.frame_idx * frame_duration_hns)?;
            sample.SetSampleDuration(frame_duration_hns)?;
        }
        self.frame_idx += 1;
        let mut encoded = Vec::new();
        self.output_announced();
        self.drain_output_buffers(&mut encoded);
        self.refused = !self.offer(sample, &mut encoded);
        let before = encoded.len();
        self.drain_output_buffers(&mut encoded);
        if encoded.len() == before && !self.refused {
            self.await_output(&mut encoded);
        }
        self.in_flight = (self.in_flight + !self.refused as usize).saturating_sub(encoded.len());
        let idr = encoded.iter().any(|unit| contains_nalu_type(unit, 5));
        self.frames_since_key = if idr { 0 } else { self.frames_since_key + 1 };
        self.idr_streak = match (idr, encoded.is_empty()) {
            (true, _) => self.idr_streak + 1,
            (false, true) => self.idr_streak,
            (false, false) => 0,
        };
        if idr && (std::mem::take(&mut self.key_sent) || self.idr_streak >= 3) {
            self.set_force_key(0);
        }
        Ok(encoded)
    }

    fn encode_nv12_bytes(&mut self) -> Result<Vec<Vec<u8>>> {
        let nv12_size = self.nv12_buffer.len();
        unsafe {
            let mut ptr = std::ptr::null_mut();
            self.input_buffer.Lock(&mut ptr, None, None)?;
            std::ptr::copy_nonoverlapping(self.nv12_buffer.as_ptr(), ptr, nv12_size);
            self.input_buffer.Unlock()?;
            self.input_buffer.SetCurrentLength(nv12_size as u32)?;
        }
        let sample = self.input_sample.clone();
        self.submit_sample(&sample)
    }

    pub fn encode_bgra(&mut self, bgra: &[u8]) -> Result<Vec<Vec<u8>>> {
        bgra_to_nv12(
            bgra,
            self.width as usize,
            self.height as usize,
            &mut self.nv12_buffer,
        );
        self.encode_nv12_bytes()
    }

    pub fn encode_nv12(&mut self, nv12: &[u8]) -> Result<Vec<Vec<u8>>> {
        self.nv12_buffer.copy_from_slice(nv12);
        self.encode_nv12_bytes()
    }

    pub fn encode_texture(&mut self, tex: &ID3D11Texture2D) -> Result<Vec<Vec<u8>>> {
        if self.dxgi {
            let sample = unsafe {
                let buf = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, tex, 0, false)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buf)?;
                sample
            };
            return self.submit_sample(&sample);
        }
        if let (Some(device), Some(ctx)) = (self.device.as_ref(), self.context.as_ref()) {
            crate::gpu::copy_nv12(
                device,
                ctx,
                tex,
                self.width,
                self.height,
                &mut self.nv12_staging,
                &mut self.nv12_buffer,
            )?;
            return self.encode_nv12_bytes();
        }
        anyhow::bail!("sem dispositivo D3D para ler NV12")
    }
}

pub struct SoftwareH264Encoder {
    inner: Encoder,
    #[cfg(windows)]
    staging: Option<ID3D11Texture2D>,
    #[cfg(windows)]
    staging_device: Option<ID3D11Device>,
    nv12_buf: Vec<u8>,
    key_wanted: bool,
    skipped: bool,
}

impl SoftwareH264Encoder {
    pub fn new(fps: u32, bitrate_kbps: u32) -> Result<Self> {
        let config = EncoderConfig::new()
            .bitrate(BitRate::from_bps(bitrate_kbps * 1000))
            .max_frame_rate(FrameRate::from_hz(fps as f32))
            .rate_control_mode(RateControlMode::Bitrate)
            .usage_type(UsageType::ScreenContentRealTime)
            .intra_frame_period(IntraFramePeriod::from_num_frames(fps * KEYFRAME_SECONDS))
            .skip_frames(true);
        Ok(Self {
            inner: Encoder::with_api_config(OpenH264API::from_source(), config)?,
            #[cfg(windows)]
            staging: None,
            #[cfg(windows)]
            staging_device: None,
            nv12_buf: Vec::new(),
            key_wanted: false,
            skipped: false,
        })
    }

    pub fn force_keyframe(&mut self) {
        self.key_wanted = true;
    }

    fn encode(&mut self, yuv: &YUVBuffer) -> Result<Vec<Vec<u8>>> {
        if self.key_wanted {
            self.inner.force_intra_frame();
        }
        let unit = self.inner.encode(yuv)?.to_vec();
        self.skipped = unit.is_empty();
        self.key_wanted &= !contains_nalu_type(&unit, 5);
        Ok(if self.skipped { Vec::new() } else { vec![unit] })
    }

    pub fn encode_bgra(&mut self, data: &[u8], width: u32, height: u32) -> Result<Vec<Vec<u8>>> {
        let source = BgraSliceU8::new(data, (width as usize, height as usize));
        let yuv = YUVBuffer::from_bgra8_source(source);
        self.encode(&yuv)
    }

    pub fn encode_nv12(&mut self, nv12: &[u8], width: u32, height: u32) -> Result<Vec<Vec<u8>>> {
        let yuv = nv12_to_i420(nv12, width as usize, height as usize);
        self.encode(&yuv)
    }
}

pub enum H264Encoder {
    Hardware(MediaFoundationH264Encoder),
    Software(SoftwareH264Encoder),
}

impl H264Encoder {
    pub fn new_with_device(
        width: u32,
        height: u32,
        fps: u32,
        bitrate_kbps: u32,
        device: Option<&ID3D11Device>,
    ) -> Result<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        }
        let choice = std::env::var("SEALSCREEN_ENCODER").unwrap_or_default();
        if choice == "openh264" {
            return Self::software(fps, bitrate_kbps);
        }
        if choice != "msmft"
            && let Some((transform, name, activation)) = activate_hardware_mft()
        {
            return Ok(Self::Hardware(MediaFoundationH264Encoder::from_transform(
                transform,
                name,
                Some(activation),
                width,
                height,
                fps,
                bitrate_kbps,
                device,
            )?));
        }
        match unsafe { CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER) } {
            Ok(transform) => Ok(Self::Hardware(MediaFoundationH264Encoder::from_transform(
                transform,
                "Microsoft H.264 Encoder MFT".into(),
                None,
                width,
                height,
                fps,
                bitrate_kbps,
                device,
            )?)),
            Err(e) => {
                eprintln!("[H264] MF indisponível ({e:?}), usando OpenH264");
                Ok(Self::Software(SoftwareH264Encoder::new(fps, bitrate_kbps)?))
            }
        }
    }

    pub fn hardware(width: u32, height: u32, fps: u32, bitrate_kbps: u32, device: &ID3D11Device) -> Result<Self> {
        anyhow::ensure!(std::env::var("SEALSCREEN_ENCODER").is_err(), "encoder escolhido à mão");
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        }
        let (transform, name, activation) = activate_hardware_mft().ok_or_else(|| anyhow::anyhow!("sem encoder H.264 na placa de vídeo"))?;
        let encoder = MediaFoundationH264Encoder::from_transform(transform, name, Some(activation), width, height, fps, bitrate_kbps, Some(device))?;
        anyhow::ensure!(encoder.dxgi, "o encoder não lê texturas da placa de vídeo");
        Ok(Self::Hardware(encoder))
    }

    pub fn is_hardware(&self) -> bool {
        matches!(self, Self::Hardware(hw) if hw.hardware)
    }

    pub fn software(fps: u32, bitrate_kbps: u32) -> Result<Self> {
        Ok(Self::Software(SoftwareH264Encoder::new(fps, bitrate_kbps)?))
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Hardware(hw) => format!(
                "{} ({}, {})",
                hw.name,
                hw.rate_mode,
                if hw.hardware {
                    if hw.dxgi { "GPU DXGI" } else { "GPU" }
                } else {
                    "software MF"
                }
            ),
            Self::Software(_) => "OpenH264".into(),
        }
    }

    pub fn force_keyframe(&mut self) {
        match self {
            Self::Hardware(hw) => hw.force_keyframe(),
            Self::Software(sw) => sw.force_keyframe(),
        }
    }

    pub fn settled(&self) -> bool {
        match self {
            Self::Hardware(hw) => hw.settled(),
            Self::Software(sw) => !sw.key_wanted && !sw.skipped,
        }
    }

    pub fn encode_frame(&mut self, frame: &VideoFrame) -> Result<Vec<Vec<u8>>> {
        match self {
            Self::Hardware(hw) => {
                if let Some(tex) = &frame.texture {
                    hw.encode_texture(tex)
                } else if frame.nv12 {
                    hw.encode_nv12(&frame.data)
                } else {
                    hw.encode_bgra(&frame.data)
                }
            }
            Self::Software(sw) => {
                if let Some(tex) = &frame.texture {
                    let child: ID3D11DeviceChild = tex.cast()?;
                    let device = unsafe { child.GetDevice()? };
                    let ctx = unsafe { device.GetImmediateContext()? };
                    if sw.staging_device.as_ref() != Some(&device) {
                        sw.staging = None;
                        sw.staging_device = Some(device.clone());
                    }
                    let mut nv12 = std::mem::take(&mut sw.nv12_buf);
                    let copied = crate::gpu::copy_nv12(&device, &ctx, tex, frame.width, frame.height, &mut sw.staging, &mut nv12);
                    let encoded = copied.and_then(|()| sw.encode_nv12(&nv12, frame.width, frame.height));
                    sw.nv12_buf = nv12;
                    encoded
                } else if frame.nv12 {
                    sw.encode_nv12(&frame.data, frame.width, frame.height)
                } else {
                    sw.encode_bgra(&frame.data, frame.width, frame.height)
                }
            }
        }
    }
}

pub struct RateGuard {
    peak_bps: f64,
    since: Instant,
    bytes: usize,
    strikes: u32,
}

impl RateGuard {
    pub fn new(bitrate_kbps: u32) -> Self {
        Self { peak_bps: bitrate_kbps as f64 * 1000., since: Instant::now(), bytes: 0, strikes: 0 }
    }

    pub fn observe(&mut self, len: usize) -> Option<f64> {
        self.bytes += len;
        let elapsed = self.since.elapsed().as_secs_f64();
        if elapsed < 2. {
            return None;
        }
        let bps = self.bytes as f64 * 8. / elapsed;
        self.strikes = if bps > self.peak_bps * 2. { self.strikes + 1 } else { 0 };
        self.bytes = 0;
        self.since = Instant::now();
        Some(bps)
    }

    pub fn tripped(&self) -> bool {
        self.strikes >= 2
    }
}

fn contains_nalu_type(data: &[u8], nalu_type: u8) -> bool {
    let mut kinds = data.windows(4).filter(|window| window[..3] == [0, 0, 1]).map(|window| window[3] & 0x1f);
    kinds.find(|kind| *kind == nalu_type || (1..=5).contains(kind)) == Some(nalu_type)
}

pub struct DecodedFrame {
    pub bgra: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
pub struct SoftwareH264Decoder {
    inner: Decoder,
    ready: bool,
    has_sps: bool,
    has_pps: bool,
}

impl SoftwareH264Decoder {
    fn create() -> Result<Decoder> {
        Ok(Decoder::with_api_config(
            OpenH264API::from_source(),
            DecoderConfig::new().flush_after_decode(Flush::NoFlush),
        )?)
    }

    pub fn new() -> Result<Self> {
        Ok(Self {
            inner: Self::create()?,
            ready: false,
            has_sps: false,
            has_pps: false,
        })
    }

    pub fn reset(&mut self) -> Result<()> {
        self.inner = Self::create()?;
        self.ready = false;
        self.has_sps = false;
        self.has_pps = false;
        Ok(())
    }

    pub fn decode(&mut self, access_unit: &[u8]) -> Result<Option<DecodedFrame>> {
        if !self.ready {
            if contains_nalu_type(access_unit, 7) {
                self.has_sps = true;
            }
            if contains_nalu_type(access_unit, 8) {
                self.has_pps = true;
            }
            if self.has_sps && self.has_pps {
                self.ready = true;
            } else {
                return Ok(None);
            }
        }
        let Some(yuv) = self.inner.decode(access_unit)? else {
            return Ok(None);
        };
        let (width, height) = yuv.dimensions();
        let mut bgra = vec![0; width * height * 4];
        yuv.write_rgba8(&mut bgra);
        for pixel in bgra.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        Ok(Some(DecodedFrame {
            bgra,
            width: width as u32,
            height: height as u32,
        }))
    }
}

/// libopus, not a pure-Rust port: rusty-opus 0.9's CELT pitch pre-filter turned
/// ordinary music into bursts dozens of times louder, often on one channel only.
pub struct OpusEncoder {
    inner: opus::Encoder,
    pcm: Vec<f32>,
    head: usize,
    silent: u32,
    silence: Vec<u8>,
}
impl OpusEncoder {
    pub fn new() -> Result<Self> {
        let mut inner =
            opus::Encoder::new(48_000, opus::Channels::Stereo, opus::Application::Audio)?;
        inner.set_bitrate(opus::Bitrate::Bits(128_000))?;
        Ok(Self { inner, pcm: Vec::new(), head: 0, silent: 0, silence: Vec::new() })
    }
    pub fn push_f32le(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>> {
        self.pcm.extend(
            bytes
                .chunks_exact(4)
                .map(|v| f32::from_le_bytes(v.try_into().unwrap())),
        );
        let mut packets = Vec::new();
        while self.pcm.len() - self.head >= 1_920 {
            let frame = &self.pcm[self.head..self.head + 1_920];
            self.silent = if frame.iter().all(|sample| *sample == 0.) { (self.silent + 1).min(26) } else { 0 };
            if self.silent > 25 {
                packets.push(self.silence.clone());
            } else {
                packets.push(self.inner.encode_vec_float(frame, 1_500)?);
            }
            if self.silent == 25 {
                self.silence.clone_from(&packets[packets.len() - 1]);
            }
            self.head += 1_920;
        }
        if self.head == self.pcm.len() {
            self.pcm.clear();
            self.head = 0;
        } else if self.head >= 1_920 * 8 {
            self.pcm.drain(..self.head);
            self.head = 0;
        }
        Ok(packets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saw(phase: f32) -> f32 {
        2. * (phase - phase.floor()) - 1.
    }

    /// 30 s of plucked sawtooth notes with the same pitch on both channels, like most
    /// music. rusty-opus 0.9 turned it into bursts up to 33x louder than the input.
    fn melody() -> Vec<f32> {
        let seconds = 30;
        let mut seed = 2654435762u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        let notes: Vec<f32> = (0..seconds * 8)
            .map(|_| {
                let pitch = 55. * 2f32.powf((rnd() * 36.).floor() / 12.);
                rnd();
                pitch
            })
            .collect();
        let mut phase = 0f32;
        let mut out = Vec::with_capacity(48_000 * seconds * 2);
        for i in 0..48_000 * seconds {
            let t = i as f32 / 48_000.;
            phase += notes[(t * 8.) as usize] / 48_000.;
            let env = (-(t * 8.).fract() * 3.).exp();
            out.push(saw(phase) * 0.3 * env + (rnd() - 0.5) * 0.02);
            out.push(saw(phase) * 0.3 * env * 0.7 + (rnd() - 0.5) * 0.02);
        }
        out
    }

    #[test]
    fn nal_scan_stops_at_the_first_slice() {
        let unit = |kinds: &[u8]| kinds.iter().flat_map(|kind| [0, 0, 0, 1, 0x60 | kind, 9, 9]).collect::<Vec<u8>>();
        assert!(contains_nalu_type(&unit(&[9, 7, 8, 6, 5, 5]), 5));
        assert!(contains_nalu_type(&unit(&[7, 8, 5]), 8));
        assert!(!contains_nalu_type(&unit(&[9, 1, 1]), 5));
        assert!(!contains_nalu_type(&unit(&[5]), 7));
        assert!(contains_nalu_type(&[0, 0, 1, 0x65], 5));
        assert!(!contains_nalu_type(&[0, 0, 1], 5));
    }

    #[test]
    fn uneven_chunks_yield_every_packet() {
        let mut encoder = OpusEncoder::new().unwrap();
        let input = melody();
        let mut packets = 0;
        let mut offset = 0;
        for size in [7usize, 1_000, 1_921, 333, 20_000, 1].iter().cycle() {
            let end = (offset + size).min(input.len());
            let bytes: Vec<u8> = input[offset..end].iter().flat_map(|s| s.to_le_bytes()).collect();
            packets += encoder.push_f32le(&bytes).unwrap().len();
            offset = end;
            if offset == input.len() {
                break;
            }
        }
        assert_eq!(packets, input.len() / 1_920);
        assert_eq!(encoder.pcm.len() - encoder.head, input.len() % 1_920);
    }

    #[test]
    fn sound_returns_from_silence_without_a_click() {
        let tone = |i: usize| (i as f32 * 440. * std::f32::consts::TAU / 48_000.).sin() * 0.4;
        let sound = |from: usize, fade: bool| (0..48_000).flat_map(move |i| [tone(from + i) * if fade { (i as f32 / 144.).min((47_999 - i) as f32 / 144.).min(1.) } else { 1. }; 2]);
        let mut input: Vec<f32> = sound(0, true).collect();
        input.extend(std::iter::repeat_n(0., 48_000 * 2 * 3));
        input.extend(sound(48_000 * 4, true));
        let mut encoder = OpusEncoder::new().unwrap();
        let bytes: Vec<u8> = input.iter().flat_map(|s| s.to_le_bytes()).collect();
        let packets = encoder.push_f32le(&bytes).unwrap();
        assert_eq!(packets.len(), input.len() / 1_920);
        assert!(packets[80..199].windows(2).all(|pair| pair[0] == pair[1]));
        let mut plain = opus::Encoder::new(48_000, opus::Channels::Stereo, opus::Application::Audio).unwrap();
        plain.set_bitrate(opus::Bitrate::Bits(128_000)).unwrap();
        let reference: Vec<Vec<u8>> = input.chunks_exact(1_920).map(|frame| plain.encode_vec_float(frame, 1_500).unwrap()).collect();
        let decode = |packets: &[Vec<u8>]| {
            let mut decoder = opus::Decoder::new(48_000, opus::Channels::Stereo).unwrap();
            let mut pcm = [0f32; 1_920];
            packets.iter().flat_map(|packet| { let frames = decoder.decode_float(packet, &mut pcm, false).unwrap(); pcm[..frames * 2].to_vec() }).collect::<Vec<f32>>()
        };
        let (output, expected) = (decode(&packets), decode(&reference));
        assert!(output[60 * 1_920..199 * 1_920].iter().all(|s| s.abs() < 1e-4));
        let step = |samples: &[f32]| samples.chunks_exact(2).map(|s| s[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f32::max);
        assert!(step(&output) < step(&expected).max(0.03), "{} contra {}", step(&output), step(&expected));
        let furthest = output.iter().zip(&expected).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
        assert!(furthest < 0.01, "diferença de {furthest}");
    }

    #[test]
    fn music_round_trip_has_no_loud_bursts() {
        let input = melody();
        let mut encoder = OpusEncoder::new().unwrap();
        let mut decoder = opus::Decoder::new(48_000, opus::Channels::Stereo).unwrap();
        let mut output = Vec::new();
        let mut pcm = [0f32; 1_920];
        for chunk in input.chunks(1_920) {
            let bytes: Vec<u8> = chunk.iter().flat_map(|s| s.to_le_bytes()).collect();
            for packet in encoder.push_f32le(&bytes).unwrap() {
                let frames = decoder.decode_float(&packet, &mut pcm, false).unwrap();
                output.extend_from_slice(&pcm[..frames * 2]);
            }
        }
        let peak = |buf: &[f32], frame: usize, channel: usize| {
            buf[frame * 1_920..(frame + 1) * 1_920]
                .iter()
                .skip(channel)
                .step_by(2)
                .fold(0f32, |m, s| m.max(s.abs()))
        };
        let frames = input.len() / 1_920;
        for frame in 0..frames {
            for channel in 0..2 {
                // Codec delay is 6.5 ms; any input within 40 ms may explain the output.
                let expected = (frame.saturating_sub(2)..(frame + 3).min(frames))
                    .map(|f| peak(&input, f, channel))
                    .fold(0f32, f32::max);
                let got = peak(&output, frame, channel);
                assert!(
                    got <= expected * 1.5 + 0.05,
                    "burst at {:.2}s channel {channel}: {got:.3} from input {expected:.3}",
                    frame as f32 * 0.02
                );
            }
        }
    }
}
