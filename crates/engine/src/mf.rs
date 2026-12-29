use crate::codec::{Encoded, EncoderSpec, contains_nalu_type, keyframeSeconds};
use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::{VARIANT, VT_BOOL, VT_UI4};
use windows::core::*;

const nvidia: u32 = 0x10de;
const lowestQp: u32 = 22;
const referenceFrames: u32 = 4;
const mostPending: usize = 6;

fn uint(value: u32) -> VARIANT {
    unsafe {
        let mut var: VARIANT = std::mem::zeroed();
        (*var.Anonymous.Anonymous).vt = VT_UI4;
        (*var.Anonymous.Anonymous).Anonymous.ulVal = value;
        var
    }
}

fn yes() -> VARIANT {
    unsafe {
        let mut var: VARIANT = std::mem::zeroed();
        (*var.Anonymous.Anonymous).vt = VT_BOOL;
        (*var.Anonymous.Anonymous).Anonymous.boolVal = VARIANT_BOOL(-1);
        var
    }
}

struct Candidate {
    activate: IMFActivate,
    name: String,
    vendor: Option<u32>,
}

fn text(activate: &IMFActivate, key: &GUID) -> Option<String> {
    let mut buffer = [0u16; 256];
    let mut len = 0u32;
    unsafe { activate.GetString(key, &mut buffer, Some(&mut len)) }.ok()?;
    Some(String::from_utf16_lossy(&buffer[..len as usize]))
}

fn vendor_id(text: &str) -> Option<u32> {
    let at = text.to_ascii_uppercase().find("VEN_")? + 4;
    u32::from_str_radix(text.get(at..at + 4)?, 16).ok()
}

fn candidates() -> Vec<Candidate> {
    unsafe {
        let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 };
        let output = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
        let mut found: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        let _ = MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG(MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SORTANDFILTER.0), Some(&input), Some(&output), &mut found, &mut count);
        if found.is_null() {
            return Vec::new();
        }
        let list: Vec<IMFActivate> = std::slice::from_raw_parts_mut(found, count as usize).iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(found as *mut _));
        list.into_iter()
            .map(|activate| Candidate { name: text(&activate, &MFT_FRIENDLY_NAME_Attribute).unwrap_or_default(), vendor: text(&activate, &MFT_ENUM_HARDWARE_VENDOR_ID_Attribute).and_then(|id| vendor_id(&id)), activate })
            .filter(|candidate| !candidate.name.to_ascii_lowercase().contains("microsoft"))
            .collect()
    }
}

fn device_vendor(device: &ID3D11Device) -> Option<u32> {
    unsafe { Some(device.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.GetDesc().ok()?.VendorId) }
}

struct Activation(IMFActivate);

impl Drop for Activation {
    fn drop(&mut self) {
        let _ = unsafe { self.0.ShutdownObject() };
    }
}

struct Pending {
    time: i64,
    at: Instant,
    _texture: Option<Arc<ID3D11Texture2D>>,
}

pub struct MfEncoder {
    transform: IMFTransform,
    codec_api: Option<ICodecAPI>,
    events: Option<IMFMediaEventGenerator>,
    spec: EncoderSpec,
    name: String,
    rate_mode: &'static str,
    hardware: bool,
    direct: bool,
    epoch: Instant,
    last_time: i64,
    pending: VecDeque<Pending>,
    hungry: usize,
    accepted: u64,
    refused: bool,
    pace: Duration,
    force_key: bool,
    key_sent: bool,
    idr_streak: u32,
    since_key: Instant,
    boost: f32,
    counted: (Instant, u32),
    nv12: Vec<u8>,
    input_buffer: IMFMediaBuffer,
    input_sample: IMFSample,
    staging: Option<ID3D11Texture2D>,
    device: Option<(ID3D11Device, ID3D11DeviceContext)>,
    provides_samples: bool,
    output_size: u32,
    output: Option<(IMFSample, IMFMediaBuffer)>,
    _manager: Option<IMFDXGIDeviceManager>,
    _activation: Option<Activation>,
}

impl Drop for MfEncoder {
    fn drop(&mut self) {
        for message in [MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_COMMAND_FLUSH, MFT_MESSAGE_NOTIFY_END_STREAMING] {
            let _ = unsafe { self.transform.ProcessMessage(message, 0) };
        }
    }
}

impl MfEncoder {
    pub fn hardware(spec: EncoderSpec, device: Option<&ID3D11Device>, direct: bool) -> Result<Self> {
        let vendor = device.and_then(device_vendor);
        let mut list = candidates();
        anyhow::ensure!(!list.is_empty(), "nenhum encoder H.264 na placa de vídeo");
        list.sort_by_key(|candidate| candidate.vendor != vendor);
        let mut errors = Vec::new();
        for candidate in list {
            if direct && candidate.vendor.is_some() && vendor.is_some() && candidate.vendor != vendor {
                errors.push(format!("{}: é de outra placa", candidate.name));
                continue;
            }
            let opened = unsafe { candidate.activate.ActivateObject::<IMFTransform>() }.context("não ativou").and_then(|transform| Self::new(transform, candidate.name.clone(), Some(Activation(candidate.activate)), candidate.vendor, spec, device, direct));
            match opened {
                Ok(encoder) => return Ok(encoder),
                Err(error) => errors.push(format!("{}: {error:#}", candidate.name)),
            }
        }
        anyhow::bail!("{}", errors.join("; "))
    }

    pub fn system(spec: EncoderSpec, device: Option<&ID3D11Device>) -> Result<Self> {
        let transform = unsafe { CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER) }?;
        Self::new(transform, "Microsoft H.264 Encoder MFT".into(), None, None, spec, device, false)
    }

    fn new(transform: IMFTransform, name: String, activation: Option<Activation>, vendor: Option<u32>, spec: EncoderSpec, device: Option<&ID3D11Device>, direct: bool) -> Result<Self> {
        let hardware = activation.is_some();
        unsafe {
            if let Ok(attributes) = transform.GetAttributes() {
                let _ = attributes.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1);
                let _ = attributes.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            let manager = match device.filter(|_| direct) {
                Some(device) => {
                    let (mut token, mut manager) = (0u32, None);
                    MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
                    let manager = manager.context("sem gerenciador DXGI")?;
                    manager.ResetDevice(device, token).context("a placa de vídeo recusou o dispositivo")?;
                    transform.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, Interface::as_raw(&manager) as usize).context("o encoder não lê texturas")?;
                    Some(manager)
                }
                None => None,
            };
            let codec_api = transform.cast::<ICodecAPI>().ok();
            let mut rate_mode = "padrão";
            if let Some(api) = &codec_api {
                let set = |key: &GUID, value: VARIANT| api.SetValue(key, &value).is_ok();
                set(&CODECAPI_AVLowLatencyMode, yes());
                set(&CODECAPI_AVEncCommonRealTime, yes());
                set(&CODECAPI_AVEncMPVGOPSize, uint(spec.fps * keyframeSeconds));
                let modes = [(eAVEncCommonRateControlMode_CBR, "CBR"), (eAVEncCommonRateControlMode_PeakConstrainedVBR, "VBR")];
                let first = if vendor == Some(nvidia) { 0 } else { 1 };
                for (mode, label) in [modes[first], modes[1 - first]] {
                    if set(&CODECAPI_AVEncCommonRateControlMode, uint(mode.0 as u32)) {
                        rate_mode = label;
                        break;
                    }
                }
                set(&CODECAPI_AVEncCommonMeanBitRate, uint(spec.kbps * 1000));
                set(&CODECAPI_AVEncCommonMaxBitRate, uint(spec.kbps * 1000));
                set(&CODECAPI_AVEncVideoMinQP, uint(lowestQp));
                set(&CODECAPI_AVEncVideoMaxNumRefFrame, uint(referenceFrames));
                set(&CODECAPI_AVEncMPVDefaultBPictureCount, uint(0));
            }
            let output_type: IMFMediaType = MFCreateMediaType()?;
            output_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            output_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            output_type.SetUINT32(&MF_MT_AVG_BITRATE, spec.kbps * 1000)?;
            let input_type: IMFMediaType = MFCreateMediaType()?;
            input_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            input_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            input_type.SetUINT32(&MF_MT_DEFAULT_STRIDE, spec.width)?;
            input_type.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            for kind in [&output_type, &input_type] {
                kind.SetUINT64(&MF_MT_FRAME_SIZE, ((spec.width as u64) << 32) | spec.height as u64)?;
                kind.SetUINT64(&MF_MT_FRAME_RATE, ((spec.fps as u64) << 32) | 1)?;
                kind.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
                kind.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            }
            let profiles = [eAVEncH264VProfile_High, eAVEncH264VProfile_Main, eAVEncH264VProfile_Base];
            let accepted = profiles.iter().any(|profile| {
                let _ = output_type.SetUINT32(&MF_MT_MPEG2_PROFILE, profile.0 as u32);
                transform.SetOutputType(0, &output_type, 0).is_ok()
            });
            if !accepted {
                output_type.DeleteItem(&MF_MT_MPEG2_PROFILE)?;
                transform.SetOutputType(0, &output_type, 0).context("formato de saída recusado")?;
            }
            transform.SetInputType(0, &input_type, 0).context("formato de entrada recusado")?;
            let _ = transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).context("não começou")?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).context("não começou")?;
            let info = transform.GetOutputStreamInfo(0)?;
            let nv12_size = (spec.width * spec.height * 3 / 2) as usize;
            let input_buffer = MFCreateMemoryBuffer(nv12_size as u32)?;
            let input_sample = MFCreateSample()?;
            input_sample.AddBuffer(&input_buffer)?;
            let device = match device {
                Some(device) => Some((device.clone(), device.GetImmediateContext()?)),
                None => None,
            };
            Ok(Self {
                events: if hardware { transform.cast::<IMFMediaEventGenerator>().ok() } else { None },
                transform,
                codec_api,
                spec,
                name,
                rate_mode,
                hardware,
                direct: manager.is_some(),
                epoch: Instant::now(),
                last_time: -1,
                pending: VecDeque::new(),
                hungry: 0,
                accepted: 0,
                refused: false,
                pace: Duration::ZERO,
                force_key: false,
                key_sent: false,
                idr_streak: 0,
                since_key: Instant::now(),
                boost: 1.,
                counted: (Instant::now(), 0),
                nv12: vec![0u8; if manager.is_some() { 0 } else { nv12_size }],
                input_buffer,
                input_sample,
                staging: None,
                device,
                provides_samples: info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0,
                output_size: info.cbSize.max(1024 * 1024),
                output: None,
                _manager: manager,
                _activation: activation,
            })
        }
    }

    pub fn is_hardware(&self) -> bool {
        self.hardware
    }

    pub fn describe(&self) -> String {
        let place = if self.direct { "GPU DXGI" } else if self.hardware { "GPU com cópia" } else { "processador" };
        format!("{} ({}, {place})", self.name, self.rate_mode)
    }

    pub fn force_keyframe(&mut self) {
        self.force_key = true;
    }

    pub fn settled(&self) -> bool {
        self.pending.is_empty() && !self.refused && !self.force_key && !self.key_sent
    }

    pub fn pending(&self) -> bool {
        self.pending.front().is_some_and(|oldest| oldest.at.elapsed() < Duration::from_millis(400))
    }

    pub fn set_bitrate(&mut self, kbps: u32) {
        if kbps != self.spec.kbps {
            self.spec.kbps = kbps;
            self.apply_bitrate();
        }
    }

    fn apply_bitrate(&self) {
        let Some(api) = &self.codec_api else { return };
        let rate = uint((self.spec.kbps as f32 * 1000. * self.boost) as u32);
        for key in [&CODECAPI_AVEncCommonMaxBitRate, &CODECAPI_AVEncCommonMeanBitRate, &CODECAPI_AVEncCommonMaxBitRate] {
            let _ = unsafe { api.SetValue(key, &rate) };
        }
    }

    fn follow_rate(&mut self) {
        self.counted.1 += 1;
        let elapsed = self.counted.0.elapsed().as_secs_f32();
        if elapsed < 1. {
            return;
        }
        let share = self.counted.1 as f32 / elapsed / self.spec.fps as f32;
        self.counted = (Instant::now(), 0);
        let boost = if (0.4..0.92).contains(&share) { 1. / share } else { 1. };
        if (boost / self.boost - 1.).abs() > 0.08 {
            self.boost = boost;
            self.apply_bitrate();
        }
    }

    fn patience(&self) -> Duration {
        if self.accepted == 0 {
            return Duration::from_millis(300);
        }
        Duration::from_secs_f64(0.5 / self.spec.fps.max(1) as f64).min(Duration::from_millis(10))
    }

    fn pump(&mut self, out: &mut Vec<Encoded>) -> Result<()> {
        let Some(events) = self.events.clone() else {
            while self.take_output(out)? {}
            return Ok(());
        };
        while let Ok(event) = unsafe { events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
            let kind = unsafe { event.GetType() }?;
            if kind == METransformNeedInput.0 as u32 {
                self.hungry += 1;
            } else if kind == METransformHaveOutput.0 as u32 {
                self.take_output(out)?;
            } else if kind == MEError.0 as u32 {
                unsafe { event.GetStatus() }?.ok().context("o encoder parou")?;
            }
        }
        Ok(())
    }

    fn output_holder(&mut self) -> Result<Option<IMFSample>> {
        if self.provides_samples {
            return Ok(None);
        }
        if self.output.is_none() {
            unsafe {
                let buffer = MFCreateMemoryBuffer(self.output_size)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                self.output = Some((sample, buffer));
            }
        }
        let (sample, buffer) = self.output.as_ref().context("sem amostra de saída")?;
        unsafe { buffer.SetCurrentLength(0) }?;
        Ok(Some(sample.clone()))
    }

    fn take_output(&mut self, out: &mut Vec<Encoded>) -> Result<bool> {
        let mut data = MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(self.output_holder()?), dwStatus: 0, pEvents: ManuallyDrop::new(None) };
        let mut status = 0u32;
        let processed = unsafe { self.transform.ProcessOutput(0, std::slice::from_mut(&mut data), &mut status) };
        let sample = ManuallyDrop::into_inner(data.pSample);
        drop(ManuallyDrop::into_inner(data.pEvents));
        match processed {
            Ok(()) => {}
            Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(false),
            Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                let kind = unsafe { self.transform.GetOutputAvailableType(0, 0) }?;
                unsafe { self.transform.SetOutputType(0, &kind, 0) }?;
                return Ok(self.events.is_none());
            }
            Err(error) => return Err(error).context("o encoder não entregou a imagem"),
        }
        let Some(sample) = sample else { return Ok(true) };
        let mut unit = Vec::new();
        unsafe {
            for index in 0..sample.GetBufferCount()? {
                let buffer = sample.GetBufferByIndex(index)?;
                let (mut bytes, mut len) = (std::ptr::null_mut(), 0u32);
                buffer.Lock(&mut bytes, None, Some(&mut len))?;
                if len > 0 && !bytes.is_null() {
                    unit.extend_from_slice(std::slice::from_raw_parts(bytes, len as usize));
                }
                buffer.Unlock()?;
            }
        }
        if unit.is_empty() {
            return Ok(true);
        }
        let time = unsafe { sample.GetSampleTime() }.ok();
        let last = self.pending.iter().position(|frame| Some(frame.time) == time).unwrap_or(0);
        let at = self.pending.drain(..(last + 1).min(self.pending.len())).last().map_or_else(Instant::now, |frame| frame.at);
        let key = contains_nalu_type(&unit, 5);
        self.idr_streak = if key { self.idr_streak + 1 } else { 0 };
        if key {
            self.since_key = Instant::now();
            if std::mem::take(&mut self.key_sent) || self.idr_streak >= 3 {
                self.set_force_key(0);
            }
        }
        out.push(Encoded { data: unit, at, key });
        Ok(true)
    }

    fn set_force_key(&self, value: u32) {
        if let Some(api) = &self.codec_api {
            let _ = unsafe { api.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &uint(value)) };
        }
    }

    fn make_room(&mut self, out: &mut Vec<Encoded>) -> Result<bool> {
        if self.events.is_none() {
            return Ok(true);
        }
        let start = Instant::now();
        while self.hungry == 0 || self.pending.len() >= mostPending {
            if start.elapsed() >= self.patience() {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_micros(500));
            self.pump(out)?;
        }
        Ok(true)
    }

    fn submit(&mut self, sample: &IMFSample, at: Instant, texture: Option<Arc<ID3D11Texture2D>>) -> Result<Vec<Encoded>> {
        let mut out = Vec::new();
        self.pump(&mut out)?;
        self.refused = !self.make_room(&mut out)?;
        if self.refused {
            return Ok(out);
        }
        if self.force_key || self.since_key.elapsed() >= Duration::from_secs(keyframeSeconds as u64) {
            self.force_key = false;
            self.since_key = Instant::now();
            self.key_sent = true;
            self.set_force_key(1);
        }
        let time = ((at.saturating_duration_since(self.epoch).as_nanos() / 100) as i64).max(self.last_time + 1);
        unsafe {
            sample.SetSampleTime(time)?;
            sample.SetSampleDuration(10_000_000 / self.spec.fps.max(1) as i64)?;
        }
        let mut offered = unsafe { self.transform.ProcessInput(0, sample, 0) };
        if self.events.is_none() && offered.as_ref().is_err_and(|error| error.code() == MF_E_NOTACCEPTING) {
            self.pump(&mut out)?;
            offered = unsafe { self.transform.ProcessInput(0, sample, 0) };
        }
        match offered {
            Ok(()) => {}
            Err(error) if error.code() == MF_E_NOTACCEPTING => {
                self.refused = true;
                self.hungry = 0;
                self.force_key |= self.key_sent;
                return Ok(out);
            }
            Err(error) => return Err(error).context("o encoder recusou a imagem"),
        }
        self.last_time = time;
        self.accepted += 1;
        self.hungry = self.hungry.saturating_sub(1);
        self.pending.push_back(Pending { time, at, _texture: texture });
        self.follow_rate();
        self.wait_output(&mut out)?;
        Ok(out)
    }

    fn wait_output(&mut self, out: &mut Vec<Encoded>) -> Result<()> {
        self.pump(out)?;
        if self.events.is_none() {
            return Ok(());
        }
        let (start, patience) = (Instant::now(), self.patience());
        std::thread::sleep(self.pace.mul_f32(0.8));
        loop {
            self.pump(out)?;
            let waited = start.elapsed();
            if self.pending.is_empty() || waited >= patience {
                self.pace = (self.pace * 7 + waited.min(patience)) / 8;
                return Ok(());
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }

    pub fn poll(&mut self) -> Result<Vec<Encoded>> {
        let mut out = Vec::new();
        self.pump(&mut out)?;
        Ok(out)
    }

    pub fn encode_bytes(&mut self, nv12: &[u8], at: Instant) -> Result<Vec<Encoded>> {
        unsafe {
            let mut bytes = std::ptr::null_mut();
            self.input_buffer.Lock(&mut bytes, None, None)?;
            let len = nv12.len().min((self.spec.width * self.spec.height * 3 / 2) as usize);
            std::ptr::copy_nonoverlapping(nv12.as_ptr(), bytes, len);
            self.input_buffer.Unlock()?;
            self.input_buffer.SetCurrentLength(len as u32)?;
        }
        let sample = self.input_sample.clone();
        let out = self.submit(&sample, at, None)?;
        if !self.pending.is_empty() {
            unsafe {
                self.input_buffer = MFCreateMemoryBuffer(self.spec.width * self.spec.height * 3 / 2)?;
                self.input_sample = MFCreateSample()?;
                self.input_sample.AddBuffer(&self.input_buffer)?;
            }
        }
        Ok(out)
    }

    pub fn encode_texture(&mut self, texture: &Arc<ID3D11Texture2D>, at: Instant) -> Result<Vec<Encoded>> {
        if self.direct {
            let sample = unsafe {
                let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, &**texture, 0, false)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                sample
            };
            return self.submit(&sample, at, Some(texture.clone()));
        }
        let (device, context) = self.device.clone().context("sem dispositivo D3D para ler a imagem")?;
        let mut nv12 = std::mem::take(&mut self.nv12);
        let copied = crate::gpu::copy_nv12(&device, &context, texture, self.spec.width, self.spec.height, &mut self.staging, &mut nv12);
        let encoded = copied.and_then(|()| self.encode_bytes(&nv12, at));
        self.nv12 = nv12;
        encoded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_are_read_from_the_encoder_list() {
        assert_eq!(vendor_id("VEN_10DE"), Some(0x10de));
        assert_eq!(vendor_id("pci\\ven_8086&dev_1234"), Some(0x8086));
        assert_eq!(vendor_id("AMD"), None);
        assert_eq!(vendor_id("VEN_10"), None);
    }
}
