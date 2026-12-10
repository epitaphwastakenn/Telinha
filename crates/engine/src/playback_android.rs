//! Watched streams' sound on Android: the same job as `playback.rs` (WASAPI) with the
//! same Opus handling, but the device is an AAudio stream (through `cpal`/oboe) that
//! pulls samples from a queue this thread fills.

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, RecvTimeoutError};
use std::cell::UnsafeCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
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

const RING_CAPACITY: usize = 32_768;

struct RingBuf {
    buf: Box<[UnsafeCell<f32>]>,
    mask: usize,
    read: AtomicUsize,
    write: AtomicUsize,
}

unsafe impl Sync for RingBuf {}

impl RingBuf {
    fn new(capacity: usize) -> Self {
        let capacity = capacity.next_power_of_two();
        Self { buf: (0..capacity).map(|_| UnsafeCell::new(0.)).collect(), mask: capacity - 1, read: AtomicUsize::new(0), write: AtomicUsize::new(0) }
    }

    fn len(&self) -> usize {
        self.write.load(Ordering::Acquire).wrapping_sub(self.read.load(Ordering::Acquire))
    }

    fn push(&self, samples: &[f32]) -> bool {
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        if self.buf.len() - write.wrapping_sub(read) < samples.len() {
            return false;
        }
        for (i, &sample) in samples.iter().enumerate() {
            unsafe { *self.buf[write.wrapping_add(i) & self.mask].get() = sample };
        }
        self.write.store(write.wrapping_add(samples.len()), Ordering::Release);
        true
    }

    fn pop_into(&self, out: &mut [f32], map: impl Fn(f32) -> f32) -> usize {
        let read = self.read.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Acquire);
        let count = write.wrapping_sub(read).min(out.len());
        for (i, slot) in out[..count].iter_mut().enumerate() {
            *slot = map(unsafe { *self.buf[read.wrapping_add(i) & self.mask].get() });
        }
        self.read.store(read.wrapping_add(count), Ordering::Release);
        count
    }

    fn skip_to(&self, keep: usize) {
        let read = self.read.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Acquire);
        let excess = write.wrapping_sub(read).saturating_sub(keep);
        if excess > 0 {
            self.read.store(read.wrapping_add(excess), Ordering::Release);
        }
    }
}

/// What the device callback and the decoding thread share.
struct Queue {
    /// Interleaved stereo samples waiting for the device.
    samples: RingBuf,
    /// The device plays only once enough is queued, and goes quiet again when starved.
    playing: AtomicBool,
    trim: AtomicBool,
}

/// Plays the Opus packets until the sender goes away, at `volume` (0 to 2, read live).
pub fn play_opus(packets: Receiver<AudioPacket>, volume: Arc<AtomicU32>) -> Result<()> {
    let queue = Arc::new(Queue { samples: RingBuf::new(RING_CAPACITY), playing: AtomicBool::new(false), trim: AtomicBool::new(false) });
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
                    if queue.trim.swap(false, Ordering::Acquire) {
                        queue.samples.skip_to(PREFILL_FRAMES * 2);
                    }
                    if !queue.playing.load(Ordering::Acquire) {
                        out.fill(0.);
                        return;
                    }
                    let filled = queue.samples.pop_into(out, |value| if vol <= 0.001 { 0. } else { soft_clip(value * vol) });
                    if filled < out.len() {
                        // Starved: stay quiet until the queue refills.
                        out[filled..].fill(0.);
                        queue.playing.store(false, Ordering::Release);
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
        let wait = if waiting.is_empty() { Duration::from_millis(250) } else { Duration::from_millis(10) };
        match packets.recv_timeout(wait) {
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
            if queue.samples.len() >= MAX_QUEUED_FRAMES * 2 {
                // The device stalled: let the oldest sound go and fade back in.
                queue.trim.store(true, Ordering::Release);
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
            if !queue.playing.load(Ordering::Acquire) && queue.samples.len() == 0 {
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
            queue.samples.push(&pcm[..frames * 2]);
            if queue.samples.len() >= PREFILL_FRAMES * 2 {
                queue.playing.store(true, Ordering::Release);
            }
            expected = Some(seq.wrapping_add(1));
        }
    }
    let _ = stream.pause();
    Ok(())
}
