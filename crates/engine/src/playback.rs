use anyhow::Result;
use crossbeam_channel::{Receiver, TryRecvError};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

use crate::realtime::AudioPacket;

const FRAME: usize = 960;
const RENDER_BUFFER_HNS: i64 = 1_600_000;
const PREFILL_FRAMES: usize = 5;
const CONCEAL_BELOW_FRAMES: usize = 2;
/// Packets held before the player starts skipping to catch up (240 ms of network jitter).
const MAX_QUEUED: usize = 12;
/// Stereo frames crossfaded over a skip or restart so it never clicks (3 ms).
const DECLICK_FRAMES: usize = 144;
/// Decoded peaks above this are corruption, not audio: senders soft-clip to ±1 and Opus
/// overshoots that by 2x at most. Telinha 0.4.0 and older encoded bursts far louder.
const CORRUPT_PEAK: f32 = 4.0;

pub fn play_opus(packets: Receiver<AudioPacket>, volume: Arc<AtomicU32>) -> Result<()> {
    crate::audio::boost_thread_priority();
    let _ = wasapi::initialize_mta();
    let device = DeviceEnumerator::new()?.get_default_device(&Direction::Render)?;
    let mut client = device.get_iaudioclient()?;
    let format = WaveFormat::new(32, 32, &SampleType::Float, 48_000, 2, None);
    client.initialize_client(
        &format,
        &Direction::Render,
        &StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: RENDER_BUFFER_HNS,
        },
    )?;
    let event = client.set_get_eventhandle()?;
    let render = client.get_audiorenderclient()?;
    let mut decoder = opus::Decoder::new(48_000, opus::Channels::Stereo)?;
    let mut pcm = vec![0f32; FRAME * 2];

    let mut queued: Vec<AudioPacket> = Vec::new();
    let mut expected: Option<u16> = None;
    let mut started = false;
    let mut disconnected = false;
    let mut last = [0f32; 2];
    let mut declick = true;

    loop {
        loop {
            match packets.try_recv() {
                Ok(packet) => queued.push(packet),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        // Start from the oldest queued packet (they can arrive out of order).
        let oldest = queued.iter().map(|p| p.sequence_number).min_by_key(|s| {
            s.wrapping_sub(queued[0].sequence_number).wrapping_add(0x4000)
        });
        let Some(seq) = expected.or(oldest) else {
            if disconnected {
                break;
            }
            let _ = event.wait_for_event(20);
            continue;
        };
        expected = Some(seq);
        queued.retain(|p| p.sequence_number.wrapping_sub(seq) < 0x8000);
        if disconnected && queued.is_empty() {
            break;
        }

        let padding = client.get_current_padding()? as usize;
        // After starvation, refill from arriving packets instead of advancing
        // the sequence clock forever ahead of a delayed sender.
        if started && padding == 0 && queued.is_empty() {
            client.stop_stream()?;
            client.reset_stream()?;
            started = false;
            expected = None;
            // The device played silence while starved; fade in from zero.
            last = [0.; 2];
            declick = true;
            continue;
        }
        let available = client.get_available_space_in_frames()? as usize;
        if available < FRAME {
            if queued.len() > MAX_QUEUED {
                let payload = queued
                    .iter()
                    .position(|p| p.sequence_number == seq)
                    .map(|i| queued.remove(i).payload)
                    .unwrap_or_default();
                // Discard the PCM, but keep Opus state current while catching up.
                decoder
                    .decode_float(&payload, &mut pcm, false)
                    .or_else(|_| decoder.decode_float(&[], &mut pcm, false))?;
                expected = Some(seq.wrapping_add(1));
                declick = true;
                continue;
            }
            let _ = event.wait_for_event(20);
            continue;
        }

        let found = queued
            .iter()
            .position(|p| p.sequence_number == seq)
            .map(|i| queued.remove(i).payload);
        let payload = match found {
            Some(payload) => payload,
            None if queued.len() > MAX_QUEUED
                || (started && !queued.is_empty() && padding < FRAME * CONCEAL_BELOW_FRAMES) =>
            {
                Vec::new()
            }
            None => {
                if !started && padding >= FRAME * PREFILL_FRAMES {
                    client.start_stream()?;
                    started = true;
                }
                let _ = event.wait_for_event(20);
                continue;
            }
        };
        write_frame(
            &payload,
            &mut decoder,
            &mut pcm,
            &volume,
            &render,
            &mut last,
            &mut declick,
        )?;
        expected = Some(seq.wrapping_add(1));
        if !started && padding + FRAME >= FRAME * PREFILL_FRAMES {
            client.start_stream()?;
            started = true;
        }
    }

    let _ = client.stop_stream();
    Ok(())
}

fn write_frame(
    packet: &[u8],
    decoder: &mut opus::Decoder,
    pcm: &mut [f32],
    volume: &AtomicU32,
    render: &wasapi::AudioRenderClient,
    last: &mut [f32; 2],
    declick: &mut bool,
) -> Result<()> {
    let frames = decoder
        .decode_float(packet, pcm, false)
        .or_else(|_| decoder.decode_float(&[], pcm, false))?;
    // Mute a corrupt frame, fading out and back in, and restart the decoder so its
    // filters stop ringing with the garbage.
    let corrupt = pcm[..frames * 2]
        .iter()
        .any(|s| !s.is_finite() || s.abs() > CORRUPT_PEAK);
    if corrupt {
        decoder.reset_state()?;
        pcm[..frames * 2].fill(0.);
        *declick = true;
    }
    let vol = f32::from_bits(volume.load(Ordering::Relaxed));
    let start = *last;
    for (i, sample) in pcm[..frames * 2].iter_mut().enumerate() {
        let mut value = if vol <= 0.001 {
            0.0
        } else {
            crate::audio::soft_clip(*sample * vol)
        };
        let frame = i / 2;
        if *declick && frame < DECLICK_FRAMES {
            let w = frame as f32 / DECLICK_FRAMES as f32;
            value = start[i % 2] * (1. - w) + value * w;
        }
        *sample = value;
        last[i % 2] = value;
    }
    *declick = corrupt;
    let samples = &pcm[..frames * 2];
    let bytes = unsafe {
        std::slice::from_raw_parts(
            samples.as_ptr() as *const u8,
            std::mem::size_of_val(samples),
        )
    };
    render.write_to_device(frames, bytes, None)?;
    Ok(())
}
