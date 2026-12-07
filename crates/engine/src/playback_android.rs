//! Watched streams' sound on Android: the same job as `playback.rs` (WASAPI) with the
//! same Opus handling, but the device is an AAudio stream (through `cpal`/oboe) that
//! pulls samples from a queue this thread fills.

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, RecvTimeoutError};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::realtime::AudioPacket;

/// Samples per channel in a 20 ms Opus frame at 48 kHz.
const FRAME: usize = 960;
/// Audio queued before the device starts (100 ms), and the most it may hold (300 ms):
/// beyond that, decoding runs ahead of a stalled device and the oldest sound is dropped.
const PREFILL_FRAMES: usize = 5 * FRAME;
const MAX_QUEUED_FRAMES: usize = 15 * FRAME;
/// How long a missing packet is waited for before the gap is concealed.
const REORDER_WAIT: Duration = Duration::from_millis(60);
/// Packets held while waiting before the player skips ahead to catch up.
const MAX_PACKETS: usize = 12;
/// Stereo frames crossfaded over a skip or restart so it never clicks (3 ms).
const DECLICK_FRAMES: usize = 144;
/// Decoded peaks above this are corruption, not audio (see `playback.rs`).
const CORRUPT_PEAK: f32 = 4.0;

/// Gentle limiter: transparent below 0.9, then rounds peaks off.
fn soft_clip(x: f32) -> f32 {
    const KNEE: f32 = 0.9;
    let magnitude = x.abs();
    if magnitude <= KNEE { x } else { x.signum() * (KNEE + (1. - KNEE) * ((magnitude - KNEE) / (1. - KNEE)).tanh()) }
}

/// What the device callback and the decoding thread share.
struct Queue {
    /// Interleaved stereo samples waiting for the device.
    samples: Mutex<VecDeque<f32>>,
    /// The device plays only once enough is queued, and goes quiet again when starved.
    playing: AtomicBool,
}

/// Plays the Opus packets until the sender goes away, at `volume` (0 to 2, read live).
pub fn play_opus(packets: Receiver<AudioPacket>, volume: Arc<AtomicU32>) -> Result<()> {
    let queue = Arc::new(Queue { samples: Mutex::new(VecDeque::new()), playing: AtomicBool::new(false) });
    let device = cpal::default_host().default_output_device().context("sem saída de áudio")?;
    let config = cpal::StreamConfig {
        channels: 2,
        sample_rate: cpal::SampleRate(48_000),
        buffer_size: cpal::BufferSize::Default,
    };
    let stream = {
        let (queue, volume) = (queue.clone(), volume.clone());
        device
            .build_output_stream(
                &config,
                move |out: &mut [f32], _| {
                    let vol = f32::from_bits(volume.load(Ordering::Relaxed));
                    let mut samples = queue.samples.lock().unwrap_or_else(PoisonError::into_inner);
                    if !queue.playing.load(Ordering::Relaxed) {
                        out.fill(0.);
                        return;
                    }
                    for sample in out.iter_mut() {
                        *sample = match samples.pop_front() {
                            Some(_) if vol <= 0.001 => 0.,
                            Some(value) => soft_clip(value * vol),
                            None => {
                                // Starved: stay quiet until the queue refills.
                                queue.playing.store(false, Ordering::Relaxed);
                                0.
                            }
                        };
                    }
                },
                |error| eprintln!("[Áudio] {error}"),
                None,
            )
            .map_err(|e| anyhow!("não foi possível abrir o áudio: {e}"))?
    };
    stream.play().map_err(|e| anyhow!("não foi possível iniciar o áudio: {e}"))?;

    let mut decoder = opus::Decoder::new(48_000, opus::Channels::Stereo)?;
    let mut pcm = vec![0f32; FRAME * 2];
    let mut waiting: BTreeMap<u16, AudioPacket> = BTreeMap::new();
    let mut expected: Option<u16> = None;
    let mut gap_since: Option<Instant> = None;
    let mut last = [0f32; 2];
    let mut declick = true;
    let mut disconnected = false;

    loop {
        match packets.recv_timeout(Duration::from_millis(10)) {
            Ok(packet) => {
                waiting.insert(packet.sequence_number, packet);
                while let Ok(packet) = packets.try_recv() {
                    waiting.insert(packet.sequence_number, packet);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => disconnected = true,
        }
        if disconnected && waiting.is_empty() {
            break;
        }
        // Start from the oldest queued packet (they can arrive out of order).
        let Some(seq) = expected.or_else(|| {
            let first = *waiting.keys().next()?;
            waiting.keys().copied().min_by_key(|s| s.wrapping_sub(first).wrapping_add(0x4000))
        }) else {
            continue;
        };
        expected = Some(seq);
        // Late duplicates of what already played.
        waiting.retain(|s, _| s.wrapping_sub(seq) < 0x8000);

        loop {
            let queued = queue.samples.lock().unwrap_or_else(PoisonError::into_inner).len();
            if queued >= MAX_QUEUED_FRAMES * 2 {
                // The device stalled: let the oldest sound go and fade back in.
                let mut samples = queue.samples.lock().unwrap_or_else(PoisonError::into_inner);
                let excess = samples.len().saturating_sub(PREFILL_FRAMES * 2);
                samples.drain(..excess);
                declick = true;
            }
            let seq = expected.unwrap();
            let payload = match waiting.remove(&seq) {
                Some(packet) => {
                    gap_since = None;
                    packet.payload
                }
                None if waiting.is_empty() => break,
                None => {
                    // A later packet is here but this one is not: wait a little for it, then
                    // conceal the gap (or skip ahead if far behind).
                    let since = *gap_since.get_or_insert_with(Instant::now);
                    if since.elapsed() < REORDER_WAIT && waiting.len() <= MAX_PACKETS {
                        break;
                    }
                    gap_since = None;
                    Vec::new()
                }
            };
            let frames = decoder
                .decode_float(&payload, &mut pcm, false)
                .or_else(|_| decoder.decode_float(&[], &mut pcm, false))?;
            // Mute a corrupt frame, fading out and back in, and restart the decoder so its
            // filters stop ringing with the garbage.
            let corrupt = pcm[..frames * 2].iter().any(|s| !s.is_finite() || s.abs() > CORRUPT_PEAK);
            if corrupt {
                decoder.reset_state()?;
                pcm[..frames * 2].fill(0.);
                declick = true;
            }
            // Restarting after the device went quiet: fade in from zero.
            if !queue.playing.load(Ordering::Relaxed)
                && queue.samples.lock().unwrap_or_else(PoisonError::into_inner).is_empty()
            {
                last = [0.; 2];
                declick = true;
            }
            let start = last;
            for (i, sample) in pcm[..frames * 2].iter_mut().enumerate() {
                let frame = i / 2;
                if declick && frame < DECLICK_FRAMES {
                    let w = frame as f32 / DECLICK_FRAMES as f32;
                    *sample = start[i % 2] * (1. - w) + *sample * w;
                }
                last[i % 2] = *sample;
            }
            declick = corrupt;
            {
                let mut samples = queue.samples.lock().unwrap_or_else(PoisonError::into_inner);
                samples.extend(pcm[..frames * 2].iter().copied());
                if samples.len() >= PREFILL_FRAMES * 2 {
                    queue.playing.store(true, Ordering::Relaxed);
                }
            }
            expected = Some(seq.wrapping_add(1));
        }
    }
    let _ = stream.pause();
    Ok(())
}
