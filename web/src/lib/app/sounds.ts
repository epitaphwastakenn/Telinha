import type { Settings } from '../theme';

const soundEvents: Record<string, number> = {
  'ScreenShareStarted.mp3': 0,
  'SomeoneStartedWatchingYourStream.mp3': 1,
  'SomeoneStoppedWatchingYourStream.mp3': 2,
  'FixedAStream.mp3': 3,
  'RecebeuMensagem.mp3': 4,
};

const sounds = new Map<string, HTMLAudioElement>();

export function playSound(name: string, settings: Settings) {
  if (!settings.sounds) return;
  const bit = soundEvents[name];
  if (bit != null && !(settings.sound_events & (1 << bit))) return;
  const volume = name === 'RecebeuMensagem.mp3' ? settings.message_volume ?? settings.sound_volume : settings.sound_volume;
  let audio = sounds.get(name);
  if (!audio) sounds.set(name, (audio = new Audio(`/sfx/${name}`)));
  audio.volume = Math.min(1, Math.max(0, volume / 100));
  audio.currentTime = 0;
  void audio.play().catch(() => {});
}


let pingAudioCtx: AudioContext | null = null;

/** Plays a soft two-tone harmonic sonar chime when a viewer pings a stream. */
export function playPingSound(settings: Settings) {
  if (!settings.sounds) return;
  const vol = Math.min(1, Math.max(0, (settings.sound_volume ?? 80) / 100)) * 0.22;
  if (vol <= 0.001) return;
  try {
    const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!Ctx) return;
    if (!pingAudioCtx) pingAudioCtx = new Ctx();
    if (pingAudioCtx.state === 'suspended') void pingAudioCtx.resume();
    const now = pingAudioCtx.currentTime;
    const osc1 = pingAudioCtx.createOscillator();
    const osc2 = pingAudioCtx.createOscillator();
    const gain = pingAudioCtx.createGain();
    osc1.type = 'sine';
    osc2.type = 'sine';
    osc1.frequency.setValueAtTime(880, now);
    osc2.frequency.setValueAtTime(1318.5, now + 0.045);
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(vol, now + 0.012);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.24);
    osc1.connect(gain);
    osc2.connect(gain);
    gain.connect(pingAudioCtx.destination);
    osc1.start(now);
    osc2.start(now + 0.045);
    osc1.stop(now + 0.25);
    osc2.stop(now + 0.25);
  } catch {
    // Ignore audio context errors on restricted autoplay
  }
}
