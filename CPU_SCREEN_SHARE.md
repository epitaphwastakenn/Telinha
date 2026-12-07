# Sender CPU while sharing

## Problem

While sharing, SealScreen CPU often sits around 3% and spikes to 10–20%. The cost tracks FPS almost linearly: 15 FPS is light, 30 FPS is noticeable, 60 FPS is heavy. Encoding, WebRTC, Cloudflare, and the viewer are not the first place to look. The sender copies every frame to the CPU at native monitor size, then scales and converts it in software before the encoder ever sees it.

That work happens once per accepted frame, so doubling FPS roughly doubles CPU.

## Current pipeline

`start_share` in `crates/app/src/main.rs` runs this path for every frame:

1. Windows Graphics Capture delivers a GPU texture (`ID3D11Texture2D`) at native monitor size, at the display refresh rate.
2. `FrameSink::on_frame_arrived` in `crates/engine/src/capture.rs` drops extras, then calls `frame.buffer()`.
3. `frame.buffer()` (windows-capture 2.0.1) creates a **new** D3D11 staging texture, `CopyResource`s the GPU frame into it, and maps it for CPU read.
4. `pack()` memcpy’s the mapped BGRA into a new `Vec<u8>`. HDR monitors go through `pack_hdr()` instead: per-pixel f16, tone map, sRGB LUT.
5. A scaler thread bilinear-resizes native BGRA to the chosen output (720/1080/1440) with `fast_image_resize`, then `to_vec()` copies the result again.
6. `H264Encoder::encode_bgra` converts BGRA → NV12 on the CPU (`bgra_to_nv12_fast`, a scalar integer loop over every pixel).
7. The Media Foundation encoder allocates a new `IMFMediaBuffer` + `IMFSample` every frame, memcpy’s NV12 into it, and encodes.
8. `Publisher::send_h264` `block_on`s the webrtc-rs write on the same thread.

There is no GPU scale, no GPU color convert, and no DXGI texture handoff into the encoder. `frame.as_raw_texture()` exists in windows-capture and is unused.

## Why CPU scales with FPS

Almost all of the cost is per-frame memory and pixel math, not a fixed overhead:

| Stage | What it does | Typical bytes / 1440p native → 1080p60 |
| --- | --- | --- |
| Staging + `pack` | GPU→CPU download of native BGRA | ~14.7 MB read/write per frame |
| CPU bilinear scale | Convolution resize + extra copy | ~14.7 MB in, 8.3 MB out |
| `bgra_to_nv12_fast` | Scalar BGRA→NV12 | 8.3 MB in, 4.1 MB out, ~124M pixels/s at 60 FPS |
| MF sample copy | NV12 into a new Media Foundation buffer | 4.1 MB |

At 60 FPS that is multiple GB/s of CPU traffic. At 15 FPS it is one quarter of that, which matches “barely noticeable.”

A 1080p monitor streaming 1080p still pays the pack + NV12 cost. A 4K monitor streaming 720p pays the worst native download, then throws most of the pixels away on the CPU.

## Why it jumps from 3% to 20%

The floor is memcpy + convert on a quiet desktop. Spikes come from:

- **Native resolution.** 4K download is ~4× a 1080p download.
- **HDR.** `pack_hdr` does f16 + Reinhard + gamma at native size. SDR `pack` is a memcpy.
- **Busy content.** Hardware encode is cheap on a still desktop and heavier on games/video. Software encode (OpenH264 or Microsoft H.264 MFT) is much worse on busy frames.
- **Keyframes every 1 second** (`intra_frame_period` / `AVEncMPVGOPSize` = fps).
- **Rayon.** `media_pool()` uses up to 5 threads for HDR pack, NV12, and resize. Task Manager % CPU counts all cores, so a burst of parallel work looks like a 15–20% spike.
- **Capture still waking at display Hz.** `MinimumUpdateIntervalSettings::Default` leaves WGC uncapped. Extra frames are dropped before `pack`, but the callback still runs at 120/144/165 Hz.
- **Watching the same stream locally.** Viewer decode is OpenH264 + RGBA swap + GPUI `RenderImage` upload, also per frame.

Audio loopback is not FPS-scaled and is not the main cost.

## Encoder is not fully on the GPU today

`H264Encoder::new` tries Media Foundation first. That is the right API, but the current setup still feeds it CPU BGRA:

- Color convert and scale happen on the CPU even when NVENC/QSV/VCE encodes.
- Enumeration takes the first MFT that activates and logs it as “GPU Hardware MFT”. The fallback is `CLSID_MSH264EncoderMFT`, which is Microsoft’s **software** encoder. A silent software fallback would explain a machine that is “using hardware” and still burning CPU.
- There is no `IMFDXGIDeviceManager`, so the encoder never receives a GPU texture.
- OpenH264 (`SoftwareH264Encoder`) does a second BGRA→YUV conversion and a full software encode. That path cannot hold 1080p60 at a few percent CPU.

The UI note “Fallback: até 720p30” is not enforced. Defaults are 720p30; 1080p/1440p/60 FPS still start the same CPU preprocess.

## Required change

Keep the captured texture on the GPU until after scale and NV12. Only the compressed H.264 bitstream should hit the CPU.

Target path:

```
WGC texture (native BGRA/FP16)
  → D3D11 Video Processor (scale + color convert + SDR tone map)
  → NV12 texture at output size
  → Hardware H.264 MFT via IMFDXGIDeviceManager
  → Annex-B bytes → existing Publisher::send_h264
```

Windows 10 2004 / build 19041 remains the baseline (same as cursor capture). Video Processor + hardware MFTs are available there on Intel/NVIDIA/AMD.

If the hardware MFT is missing, still do GPU scale+NV12, then map **only** the small NV12 buffer into OpenH264. Mapping 1280×720 NV12 (~1.4 MB) is ~20× cheaper than mapping 4K BGRA (~33 MB).

Do not add a second capture backend (DXGI duplication). WGC already gives an `ID3D11Texture2D`.

## Phase 1 — Measure the current split

Add a short-lived sender timing log (stderr, interval ~2 s) in the share loop:

- native width/height, HDR yes/no
- encoder name (real MFT friendly name, and whether it is hardware)
- ms/frame for pack, scale, nv12, encode, send
- accepted FPS vs capture callbacks

Use this to confirm the ranking above on the machine that shows 10–20%. Remove or gate the log behind `SEALSCREEN_DEBUG_CAPTURE` before shipping.

Also log which MFT was actually activated. If the name is “H264 Encoder MFT” / Microsoft software, treat that as software even though today’s code prints “GPU Encoder”.

## Phase 2 — Cheap CPU wins (same architecture)

Do these only if they stay small. They help 15/30 FPS immediately and make 60 FPS less bad while Phase 3 lands.

1. **Prefer a real hardware MFT.** Enumerate with `MFT_ENUM_FLAG_HARDWARE` only first. Reject `CLSID_MSH264EncoderMFT` as hardware. Log software fallback explicitly.
2. **Reuse one staging texture** instead of `StagingTexture::new` every frame. windows-capture’s `Frame::buffer()` allocates every time; use `as_raw_texture()` and copy into a cached staging texture.
3. **Reuse MF input buffers/samples** in `encode_bgra` instead of `MFCreateMemoryBuffer` / `MFCreateSample` per frame.
4. **Stop `to_vec()` after scale.** Keep a reusable output buffer in `Scaler`.
5. **Cap WGC when available.** If `MinUpdateInterval` exists (Windows 11 24H2+), set it to `1/fps`. Keep the current drop logic as the Win10 fallback.
6. **Skip rayon for NV12/resize at 720p.** Sequential SIMD (or even the current scalar loop on one thread) is cheaper than forking 5 workers 60 times a second.

Do not change cursor settings, audio, Worker, or Cloudflare.

## Phase 3 — GPU preprocess (the real fix)

New small module, e.g. `crates/engine/src/gpu.rs`, used by capture + encoder.

- Hold the WGC D3D11 device/context (or create a device and `CopyResource` the capture texture onto it).
- Create `ID3D11VideoProcessor` for native → output size, BGRA/FP16 → NV12.
- HDR: let the video processor tone-map to SDR NV12; delete the CPU `pack_hdr` path from the hot loop.
- Output a persistent NV12 `ID3D11Texture2D` at the stream resolution.

Change `VideoFrame` (or add a parallel GPU frame type) so the share loop is not forced through `Vec<u8>` BGRA.

Keep `start_pipeline`’s channel shape: bounded(1), drop-on-full, same FPS pacing in `on_frame_arrived`.

CPU scaler (`resize.rs`) remains as fallback when Video Processor init fails.

## Phase 4 — GPU encode

Wire the NV12 texture into `MediaFoundationH264Encoder`:

- `MFCreateDXGIDeviceManager` + `MFT_MESSAGE_SET_D3D_MANAGER`
- `IMFSample` from the DXGI surface (`MFCreateDXGISurfaceBuffer`)
- Keep current output drain → Annex-B `Vec<u8>` → `send_h264`

Force keyframes on PLI/FIR as today.

If D3D11-aware MFT setup fails, map the **already scaled NV12** texture and feed the existing CPU encoder. Do not go back to native BGRA.

After this is stable on real hardware, 1080p60 / 1440p60 are valid profiles. Until then, keep them available but expect CPU preprocess cost if Phase 3/4 did not bind.

## Files to touch

- `crates/engine/src/capture.rs` — keep GPU texture, stop native CPU pack on the hot path
- `crates/engine/src/codec.rs` — DXGI device manager, reuse samples, honest hardware vs software
- `crates/engine/src/gpu.rs` — new, Video Processor scale + NV12
- `crates/engine/src/resize.rs` — fallback only; reusable buffer if Phase 2 ships first
- `crates/app/src/main.rs` — share loop consumes GPU or NV12 frames; optional debug timings
- `crates/engine/Cargo.toml` — extra `windows` features for Video Processor / DXGI device manager

Do not change Worker, R2, or playback except if watching-own-stream CPU shows up in Phase 1 as a large share (then hardware decode is a later task).

## Expected result

- 720p30 and 1080p30 sharing stay in the low single-digit CPU % on a typical desktop GPU, static or busy.
- 60 FPS no longer costs ~4× 15 FPS in CPU. GPU scale/convert is nearly flat with FPS; remaining CPU is bitstream mux + RTP.
- Windows may still show the capture border (unchanged).
- Viewer, audio, groups, and Cloudflare path stay the same.

## Verification

1. Rebuild:

   ```powershell
   cargo fmt --all
   cargo check -p sealscreen-app
   cargo build --release -p sealscreen-app
   ```

2. Confirm encoder log: a real GPU MFT name (NVENC / Quick Sync / AMF), not Microsoft software H.264.

3. Sender-only tests (do not click Assistir on the same PC):
   - 720p15, 720p30, 720p60
   - 1080p30, 1080p60
   - idle desktop vs a full-screen video/game
   - HDR monitor if available

4. Task Manager: SealScreen process CPU. Compare against the same preset on the current release binary.

5. Second client still gets video + audio. Start/stop share twice. Reconnect / change group without a stale stream.

6. Windows 10 22H2 (build 19045) and Windows 11 both need a pass. `MinUpdateInterval` is optional; GPU preprocess must work without it.

## Acceptance

- 1080p60 share on an idle SDR 1080p/1440p desktop stays well under the current 10–20% spikes (target: low single digits when hardware encode is present).
- 60 FPS is no longer several times more CPU than 15 FPS.
- Software-only machines still share, using GPU scale+NV12 if possible, and do not regress 720p30.
- No change to Cloudflare or to the Annex-B / WebRTC send contract.

## References

- Capture texture already on GPU: `windows_capture::frame::Frame::as_raw_texture`
- Current CPU download: `Frame::buffer` → new staging texture every frame
- CPU NV12: `bgra_to_nv12_fast` in `crates/engine/src/codec.rs`
- MF encoder still takes CPU BGRA: `MediaFoundationH264Encoder::encode_bgra`
- [D3D11 Video Processor](https://learn.microsoft.com/en-us/windows/win32/medfound/supporting-direct3d-11-video-decoding-in-media-foundation)
- [IMFDXGIDeviceManager](https://learn.microsoft.com/en-us/windows/win32/api/mfobjects/nn-mfobjects-imfdxgidevicemanager)
- [GraphicsCaptureSession.MinUpdateInterval](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.minupdateinterval)
