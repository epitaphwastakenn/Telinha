//! Round-trips synthetic "music" through libopus as the app does and looks for
//! loud artifacts: output peaks far above the input, and SNR per 20 ms frame.
fn signal(seconds: usize) -> Vec<f32> {
    let n = 48_000 * seconds;
    let mut out = vec![0f32; n * 2];
    let mut seed = 1u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 * 2. - 1.
    };
    for i in 0..n {
        let t = i as f32 / 48_000.;
        let beat = t % 0.5;
        let pitch = 110. * 2f32.powf(((t * 2.) as u32 % 12) as f32 / 12.);
        let mut s = 0.;
        for h in 1..8 {
            s += (t * pitch * h as f32 * std::f32::consts::TAU).sin() / h as f32 * 0.12;
        }
        s += noise() * 0.5 * (-beat * 30.).exp(); // drum hit every 500 ms
        let gate = if (t as u32) % 7 == 6 { 0. } else { 1. }; // a silent second now and then
        let s = s * gate;
        out[i * 2] = s;
        out[i * 2 + 1] = s * 0.8 + noise() * 0.01 * gate;
    }
    out
}

fn run(label: &str, loss_every: usize, fec: bool) {
    let input = signal(20);
    let mut enc = opus::Encoder::new(48_000, opus::Channels::Stereo, opus::Application::Audio).unwrap();
    enc.set_bitrate(opus::Bitrate::Bits(128_000)).unwrap();
    if fec {
        enc.set_inband_fec(true).unwrap();
        enc.set_packet_loss_perc(10).unwrap();
    }
    let mut dec = opus::Decoder::new(48_000, opus::Channels::Stereo).unwrap();
    let mut output = Vec::new();
    let mut pcm = vec![0f32; 1920];
    for (index, frame) in input.chunks_exact(1920).enumerate() {
        let packet = enc.encode_vec_float(frame, 1500).unwrap();
        let lost = loss_every > 0 && index % loss_every == loss_every - 1;
        let n = if lost {
            dec.decode_float(&[], &mut pcm, false).unwrap()
        } else {
            dec.decode_float(&packet, &mut pcm, false).or_else(|_| dec.decode_float(&[], &mut pcm, false)).unwrap()
        };
        output.extend_from_slice(&pcm[..n * 2]);
    }
    let in_peak = input.iter().fold(0f32, |m, s| m.max(s.abs()));
    let out_peak = output.iter().fold(0f32, |m, s| m.max(s.abs()));
    let spikes = output.iter().filter(|s| s.abs() > in_peak * 1.3).count();
    // Align by the codec delay (search 0..1200 samples) and count frames with poor SNR.
    let mono = |v: &[f32], i: usize| v.get(i * 2).copied().unwrap_or(0.);
    let frames = output.len() / 2;
    let best = (0..1200)
        .min_by_key(|d| {
            (0..48_000).step_by(7).map(|i| ((mono(&output, i + d) - mono(&input, i)).powi(2) * 1e6) as u64).sum::<u64>()
        })
        .unwrap();
    let mut bad = 0;
    for f in 0..(frames - best) / 960 {
        let (mut sig, mut err) = (0f32, 0f32);
        for i in f * 960..(f + 1) * 960 {
            let a = mono(&input, i);
            let b = mono(&output, i + best);
            sig += a * a;
            err += (a - b).powi(2);
        }
        if sig > 1e-3 && 10. * (sig / err.max(1e-12)).log10() < 3. {
            bad += 1;
        }
        if sig <= 1e-3 && err > 0.5 {
            bad += 1; // loud output during silence
        }
    }
    println!("{label}: pico entrada {in_peak:.2} saída {out_peak:.2}, picos anormais {spikes}, quadros ruins {bad}/{} (atraso {best})", (frames - best) / 960);
}

fn main() {
    run("sem perda", 0, false);
    run("perda 1/33 (3%)", 33, false);
    run("perda 1/10 (10%)", 10, false);
}
