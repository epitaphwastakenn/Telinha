use crate::assets::asset;
use std::{
    io::Cursor,
    sync::atomic::{AtomicU8, Ordering},
    thread,
};

/// Sound events that can be toggled in Settings → Sons, in mask bit order.
pub const EVENTS: [(&str, &str, &str); 5] = [
    (
        "ScreenShareStarted.mp3",
        "Transmissão iniciada",
        "Quando alguém começa a compartilhar a tela.",
    ),
    (
        "SomeoneStartedWatchingYourStream.mp3",
        "Entrou para assistir",
        "Quando alguém começa a ver você, ou você começa a ver alguém.",
    ),
    (
        "SomeoneStoppedWatchingYourStream.mp3",
        "Saiu da transmissão",
        "Quando alguém para de assistir.",
    ),
    (
        "FixedAStream.mp3",
        "Transmissão fixada",
        "Ao fixar uma tela no palco.",
    ),
    (
        "RecebeuMensagem.mp3",
        "Mensagem recebida",
        "Quando chega mensagem numa conversa fechada ou com o app em segundo plano.",
    ),
];

/// The message sound has its own volume (Settings → Sons).
pub const MESSAGE: &str = "RecebeuMensagem.mp3";

static VOLUME: AtomicU8 = AtomicU8::new(35);
static MESSAGE_VOLUME: AtomicU8 = AtomicU8::new(35);
static MASK: AtomicU8 = AtomicU8::new(0xFF);

pub fn configure(enabled: bool, volume: u8, message_volume: u8, mask: u8) {
    VOLUME.store(if enabled { volume.min(100) } else { 0 }, Ordering::Relaxed);
    MESSAGE_VOLUME.store(if enabled { message_volume.min(100) } else { 0 }, Ordering::Relaxed);
    MASK.store(mask, Ordering::Relaxed);
}

pub fn play(name: &'static str) {
    let bit = EVENTS.iter().position(|(n, _, _)| *n == name);
    if bit.is_some_and(|bit| MASK.load(Ordering::Relaxed) & (1 << bit) == 0) {
        return;
    }
    let volume = if name == MESSAGE { &MESSAGE_VOLUME } else { &VOLUME }.load(Ordering::Relaxed);
    if volume > 0 {
        play_vol(name, f32::from(volume) / 100.);
    }
}

/// Plays a soft crystalline sonar chime when a viewer pings a spot on a stream.
pub fn play_ping() {
    let volume = VOLUME.load(Ordering::Relaxed);
    if volume == 0 {
        return;
    }
    let vol = (f32::from(volume) / 100.) * 0.45;
    thread::spawn(move || {
        let Ok((_stream, handle)) = rodio::OutputStream::try_default() else {
            return;
        };
        let Ok(sink) = rodio::Sink::try_new(&handle) else {
            return;
        };
        sink.set_volume(vol);
        const SR: u32 = 48_000;
        let len = (SR as usize * 28) / 100; // 280ms
        let mut samples = Vec::with_capacity(len);
        for i in 0..len {
            let t = i as f32 / SR as f32;
            let attack = (t / 0.008).min(1.0);
            let decay = (-t * 13.5).exp();
            let env = attack * decay;
            // Two-tone glassy sonar ping (A5 -> E6 harmonic shimmer)
            let f1 = (2.0 * std::f32::consts::PI * 880.0 * t).sin();
            let f2 = (2.0 * std::f32::consts::PI * 1318.5 * t).sin() * (t * 18.0).min(1.0);
            samples.push((f1 * 0.65 + f2 * 0.35) * env);
        }
        sink.append(rodio::buffer::SamplesBuffer::new(1, SR, samples));
        sink.sleep_until_end();
    });
}

/// Plays regardless of the event mask; used by the settings preview.
pub fn preview(name: &'static str, volume: u8) {
    play_vol(name, f32::from(volume.max(5)) / 100.);
}

pub fn play_vol(name: &'static str, volume: f32) {
    thread::spawn(move || {
        let Ok((_stream, handle)) = rodio::OutputStream::try_default() else {
            return;
        };
        let Ok(sink) = rodio::Sink::try_new(&handle) else {
            return;
        };
        sink.set_volume(volume);
        if let Ok(source) = rodio::Decoder::new_mp3(Cursor::new(asset(name))) {
            sink.append(source);
            sink.sleep_until_end();
        }
    });
}
