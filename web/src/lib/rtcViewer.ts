import { invoke } from './api';
import { PlayoutBuffer } from './playoutBuffer';

export interface RtcStats {
  fps: number;
  mbps: number;
  width: number;
  height: number;
}

export interface RtcViewerOptions {
  room: string;
  user: string;
  volume: number;
  owner?: 'main' | 'pip';
  skipAudio?: boolean;
  onStream: (stream: MediaStream | null) => void;
  onFirstFrame?: () => void;
  onEnded?: (error: string | null) => void;
  quality?: () => number;
  hasLow?: () => boolean;
  onQuality?: (low: boolean) => void;
}

export interface RtcViewer {
  setVisible(onScreen: boolean, immediate?: boolean): void;
  setVolume(volume: number): void;
  notifyFirstFrame(): void;
  getStats(): Promise<RtcStats | null>;
  syncQuality(): void;
  stop(paused?: boolean): void;
}

interface RtcSubscribeResult {
  sdp: string;
  subscription_id: string;
  mids: string[];
  low?: boolean;
}

interface Link {
  pc: RTCPeerConnection;
  sessionId: string;
  subscriptionId: string;
  mids: string[];
  low: boolean;
}

export const iceConfig: RTCConfiguration = { iceServers: [{ urls: 'stun:stun.cloudflare.com:3478' }] };
const firstFrameMs = 6000;
const connectWindowMs = 60_000;
const patientTries = 20;
const resumeEveryMs = 3000;
const disconnectGraceMs = 5000;
const qualityEveryMs = 2000;
const qualityHoldMs = 20_000;
const qualityHoldMaxMs = 300_000;
const switchWaitMs = 8000;

export function waitIceGathering(pc: RTCPeerConnection, timeoutMs = 1200): Promise<void> {
  if (pc.iceGatheringState === 'complete') return Promise.resolve();
  return new Promise((resolve) => {
    const done = () => {
      clearTimeout(timer);
      pc.removeEventListener('icegatheringstatechange', check);
      resolve();
    };
    const check = () => {
      if (pc.iceGatheringState === 'complete') done();
    };
    const timer = setTimeout(done, timeoutMs);
    pc.addEventListener('icegatheringstatechange', check);
  });
}

let audioCtx: AudioContext | null = null;

export function getAudioCtx(): AudioContext | null {
  if (audioCtx && audioCtx.state !== 'closed') return audioCtx;
  try {
    audioCtx = new AudioContext({ latencyHint: 'interactive' });
  } catch {
    audioCtx = null;
  }
  return audioCtx;
}

const clampVolume = (v: number) => Math.min(Math.max(Number.isFinite(v) ? v : 0, 0), 2);
const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

function inboundVideo(report: RTCStatsReport): RTCInboundRtpStreamStats | null {
  let found: RTCInboundRtpStreamStats | null = null;
  report.forEach((s: RTCStats) => {
    const stat = s as RTCInboundRtpStreamStats & { mediaType?: string };
    if (stat.type === 'inbound-rtp' && (stat.kind ?? stat.mediaType) === 'video') found = stat;
  });
  return found;
}

function roundTrip(report: RTCStatsReport): number {
  let rtt = 0;
  report.forEach((s: RTCStats) => {
    const pair = s as RTCIceCandidatePairStats;
    if (pair.type === 'candidate-pair' && pair.nominated && pair.currentRoundTripTime) rtt = Math.max(rtt, pair.currentRoundTripTime);
  });
  return rtt;
}

function holdFor(pc: RTCPeerConnection, ms: number) {
  for (const receiver of pc.getReceivers()) if (receiver.track.kind === 'video' && 'jitterBufferTarget' in receiver && receiver.jitterBufferTarget !== ms) receiver.jitterBufferTarget = ms;
}

async function answerOffer(pc: RTCPeerConnection, sdp: string, room: string, sessionId: string) {
  await pc.setRemoteDescription({ type: 'offer', sdp });
  await pc.setLocalDescription(await pc.createAnswer());
  await waitIceGathering(pc, 1200);
  const local = pc.localDescription?.sdp;
  if (!local) throw new Error('resposta WebRTC ausente');
  await invoke<void>('rtc_renegotiate', { room, sessionId, sdp: local });
}

export function watchCamera(room: string, user: string, onStream: (stream: MediaStream | null) => void): () => void {
  let stopped = false;
  let link: Link | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  const close = () => {
    const old = link;
    link = null;
    if (!old) return;
    try {
      old.pc.close();
    } catch {}
    void invoke<void>('rtc_close_subscriber', { room, sessionId: old.sessionId, mids: old.mids, subscriptionId: old.subscriptionId, publisherId: user, paused: true }).catch(() => {});
  };
  const retry = (attempt: number) => {
    close();
    if (stopped) return;
    onStream(null);
    if (attempt > 4) return;
    timer = setTimeout(() => void connect(attempt), 1200 * attempt);
  };
  const connect = async (attempt: number) => {
    timer = null;
    try {
      const sessionId = await invoke<string>('rtc_session', { room });
      const offer = await invoke<RtcSubscribeResult | null>('rtc_subscribe_camera', { room, sessionId, publisherId: user });
      if (!offer) throw new Error('câmera indisponível');
      const pc = new RTCPeerConnection(iceConfig);
      const mine: Link = { pc, sessionId, subscriptionId: offer.subscription_id, mids: offer.mids, low: false };
      link = mine;
      if (stopped) {
        close();
        return;
      }
      pc.ontrack = (e) => {
        if (!stopped && link === mine && e.track.kind === 'video') onStream(e.streams[0] ?? new MediaStream([e.track]));
      };
      pc.onconnectionstatechange = () => {
        if (!stopped && link === mine && pc.connectionState === 'failed') retry(attempt + 1);
      };
      await answerOffer(pc, offer.sdp, room, sessionId);
      if (stopped) close();
    } catch {
      if (!stopped) retry(attempt + 1);
    }
  };
  void connect(1);
  return () => {
    stopped = true;
    if (timer) clearTimeout(timer);
    close();
  };
}

export function createRtcViewer(opts: RtcViewerOptions): RtcViewer {
  const { room, user } = opts;
  const owner = opts.owner ?? 'main';
  let stopped = false;
  let video: Link | null = null;
  let lastVideo: Link | null = null;
  let connecting = false;
  let generation = 0;
  let videoPaused = false;
  let failures = 0;
  let hadFrames = false;
  let firstFrameReceived = false;
  let visibleWanted = true;
  let pauseTimer: ReturnType<typeof setTimeout> | null = null;
  let pauseAt = 0;
  let resumeTimer: ReturnType<typeof setTimeout> | null = null;
  let lastResume = 0;
  let watchdog: ReturnType<typeof setInterval> | null = null;
  let disconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let retryTimer: ReturnType<typeof setTimeout> | null = null;
  let prevStats: { pc: RTCPeerConnection; bytes: number; frames: number; at: number } | null = null;

  let volume = clampVolume(opts.volume);
  let audio: Link | null = null;
  let audioEl: HTMLAudioElement | null = null;
  let audioSource: MediaStreamAudioSourceNode | null = null;
  let audioGain: GainNode | null = null;
  let audioLimiter: DynamicsCompressorNode | null = null;
  let audioStateUnsub: (() => void) | null = null;
  let owedUnwatched = false;

  let low = false;
  let lowMissing = false;
  let switching = false;
  let switchedAt = 0;
  let qualityTimer: ReturnType<typeof setInterval> | null = null;
  let lossPrev: { pc: RTCPeerConnection; received: number; lost: number; nacks: number } | null = null;
  let shown: MediaStream | null = null;
  let badWindows = 0;
  let steadyAt = 0;
  const playout = new PlayoutBuffer();
  let playoutTimer: ReturnType<typeof setInterval> | null = null;
  let holdMs = qualityHoldMs;
  let raisedAt = 0;

  const show = (stream: MediaStream | null) => {
    shown = stream;
    opts.onStream(stream);
  };
  const canLow = () => !lowMissing && !!opts.hasLow?.();
  const mode = () => opts.quality?.() ?? 1;

  const closeLink = (link: Link, paused: boolean) => {
    try {
      link.pc.close();
    } catch {}
    void invoke<void>('rtc_close_subscriber', { room, sessionId: link.sessionId, mids: link.mids, subscriptionId: link.subscriptionId, publisherId: user, paused }).catch(() => {});
  };

  const closeLate = (link: Link) => {
    closeLink(link, !owedUnwatched);
    owedUnwatched = false;
  };

  const clearVideoTimers = () => {
    if (watchdog) clearInterval(watchdog);
    watchdog = null;
    if (disconnectTimer) clearTimeout(disconnectTimer);
    disconnectTimer = null;
  };

  const end = (error: string | null) => {
    if (stopped) return;
    const paused = owner === 'pip';
    stopAll(paused);
    opts.onEnded?.(error);
  };

  const fail = (gen: number, reason: string) => {
    if (stopped || gen !== generation) return;
    generation++;
    clearVideoTimers();
    const link = video;
    video = null;
    prevStats = null;
    if (link) closeLink(link, true);
    failures++;
    if (failures >= (hadFrames && !reason.includes('HTTP 404') ? patientTries : 3)) {
      end(hadFrames ? null : reason);
      return;
    }
    if (retryTimer) clearTimeout(retryTimer);
    retryTimer = setTimeout(() => {
      retryTimer = null;
      if (!videoPaused) void connectVideo();
    }, Math.min(1000 * failures, 5000));
  };

  const decodedFrames = async (pc: RTCPeerConnection): Promise<number> => {
    try {
      return inboundVideo(await pc.getStats())?.framesDecoded ?? 0;
    } catch {
      return 0;
    }
  };

  const armWatchdog = (gen: number, pc: RTCPeerConnection) => {
    clearVideoTimers();
    const startedAt = performance.now();
    watchdog = setInterval(() => {
      if (stopped || gen !== generation || firstFrameReceived) {
        if (watchdog) clearInterval(watchdog);
        watchdog = null;
        return;
      }
      void decodedFrames(pc).then((frames) => {
        if (stopped || gen !== generation || firstFrameReceived) return;
        if (frames > 0) viewer.notifyFirstFrame();
        else if (performance.now() - startedAt >= firstFrameMs) fail(gen, 'A transmissão não enviou imagem.');
      });
    }, 500);
    pc.onconnectionstatechange = () => {
      if (stopped || gen !== generation) return;
      const state = pc.connectionState;
      if (state === 'failed') fail(gen, 'A conexão com a transmissão falhou.');
      else if (state === 'disconnected') {
        disconnectTimer ??= setTimeout(() => {
          disconnectTimer = null;
          if (pc.connectionState === 'disconnected') fail(gen, 'A conexão com a transmissão caiu.');
        }, disconnectGraceMs);
      } else if (state === 'connected' && disconnectTimer) {
        clearTimeout(disconnectTimer);
        disconnectTimer = null;
      }
    };
  };

  const openVideo = async (gen: number, wantLow: boolean, sink: (stream: MediaStream) => void = show): Promise<Link> => {
    const sessionId = await invoke<string>('rtc_session', { room });
    const offer = await invoke<RtcSubscribeResult>('rtc_subscribe', { room, sessionId, publisherId: user, owner, low: wantLow });
    const pc = new RTCPeerConnection(iceConfig);
    const link: Link = { pc, sessionId, subscriptionId: offer.subscription_id, mids: offer.mids, low: !!offer.low };
    pc.ontrack = (e) => {
      if (stopped || gen !== generation || e.track.kind !== 'video') return;
      holdFor(pc, playout.target);
      sink(e.streams[0] ?? new MediaStream([e.track]));
    };
    try {
      await answerOffer(pc, offer.sdp, room, sessionId);
    } catch (e) {
      if (stopped) closeLate(link);
      else closeLink(link, true);
      throw e;
    }
    return link;
  };

  const settle = (link: Link, wanted: boolean) => {
    if (wanted && !link.low) lowMissing = true;
    lossPrev = null;
    playout.reset();
    badWindows = 0;
    steadyAt = performance.now();
    if (low !== link.low) {
      low = link.low;
      opts.onQuality?.(low);
    }
  };

  const firstPicture = (stream: MediaStream, until: number) =>
    new Promise<HTMLVideoElement | null>((resolve) => {
      const el = document.createElement('video');
      el.muted = true;
      el.playsInline = true;
      el.srcObject = stream;
      let done = false;
      const finish = (ok: boolean) => {
        if (done) return;
        done = true;
        clearTimeout(timer);
        if (!ok) el.srcObject = null;
        resolve(ok ? el : null);
      };
      const timer = setTimeout(() => finish(false), Math.max(0, until - performance.now()));
      if ('requestVideoFrameCallback' in el) el.requestVideoFrameCallback(() => finish(true));
      else (el as HTMLVideoElement).addEventListener('loadeddata', () => finish(true), { once: true });
      void el.play().catch(() => {});
    });

  const switchQuality = async (wantLow: boolean) => {
    const from = video;
    if (stopped || switching || connecting || videoPaused || !from || !firstFrameReceived || from.low === wantLow) return;
    switching = true;
    switchedAt = performance.now();
    const gen = generation;
    const until = performance.now() + switchWaitMs;
    let next: Link | null = null;
    let warm: HTMLVideoElement | null = null;
    try {
      let arrived: (stream: MediaStream) => void = () => {};
      const arriving = new Promise<MediaStream>((resolve) => (arrived = resolve));
      next = await openVideo(gen, wantLow, arrived);
      const current = () => !stopped && gen === generation && video === from && !videoPaused;
      if (!current() || next.low !== wantLow) {
        if (wantLow && !next.low) lowMissing = true;
        return;
      }
      const stream = await Promise.race([arriving, sleep(switchWaitMs).then(() => null)]);
      warm = stream ? await firstPicture(stream, until) : null;
      if (!stream || !warm || !current()) return;
      const link = next;
      next = null;
      generation++;
      clearVideoTimers();
      video = link;
      lastVideo = link;
      prevStats = null;
      const track = stream.getVideoTracks()[0];
      if (shown && track) {
        const old = shown.getVideoTracks();
        shown.addTrack(track);
        for (const gone of old) shown.removeTrack(gone);
      } else {
        show(stream);
      }
      settle(link, wantLow);
      armWatchdog(generation, link.pc);
      closeLink(from, true);
    } catch (e) {
      console.warn('rtc quality', e);
    } finally {
      if (warm) setTimeout(() => (warm!.srcObject = null), 1000);
      if (next) {
        if (stopped) closeLate(next);
        else closeLink(next, true);
      }
      switching = false;
    }
  };

  const watchPlayout = async () => {
    const link = video;
    if (stopped || !link || videoPaused || !firstFrameReceived) return;
    const report = await link.pc.getStats().catch(() => null);
    const stat = report && inboundVideo(report);
    if (!report || !stat || video !== link) return;
    const target = playout.next({ at: performance.now(), received: stat.packetsReceived ?? 0, lost: stat.packetsLost ?? 0, nacks: stat.nackCount ?? 0, freezes: stat.freezeCount ?? 0, rtt: roundTrip(report) });
    holdFor(link.pc, target);
  };

  const watchQuality = async () => {
    const link = video;
    if (stopped || switching || connecting || videoPaused || !link || !firstFrameReceived) return;
    const chosen = mode();
    if (chosen !== 0) {
      const wantLow = chosen === 2 && canLow();
      if (link.low !== wantLow && performance.now() - switchedAt >= 3000) void switchQuality(wantLow);
      return;
    }
    if (!link.low && !canLow()) return;
    let stat: RTCInboundRtpStreamStats | null = null;
    try {
      stat = inboundVideo(await link.pc.getStats());
    } catch {}
    if (!stat || video !== link) return;
    const now = performance.now();
    const received = stat.packetsReceived ?? 0;
    const lost = stat.packetsLost ?? 0;
    const nacks = stat.nackCount ?? 0;
    const prev = lossPrev;
    lossPrev = { pc: link.pc, received, lost, nacks };
    if (!prev || prev.pc !== link.pc) return;
    const gone = Math.max(0, lost - prev.lost);
    const got = Math.max(0, received - prev.received);
    const asked = Math.max(0, nacks - prev.nacks);
    if ((gone > 0 && gone * 20 >= gone + got) || (asked >= 5 && asked * 10 >= got)) {
      badWindows++;
      steadyAt = now;
    } else {
      badWindows = 0;
    }
    if (link.low) {
      if (now - steadyAt < holdMs) return;
      raisedAt = now;
      steadyAt = now;
      void switchQuality(false);
      return;
    }
    if (badWindows >= 2) {
      badWindows = 0;
      if (raisedAt && now - raisedAt < 30_000) holdMs = Math.min(holdMs * 2, qualityHoldMaxMs);
      raisedAt = 0;
      void switchQuality(true);
    } else if (raisedAt && now - raisedAt >= 90_000) {
      raisedAt = 0;
      holdMs = qualityHoldMs;
    }
  };

  const connectVideo = async () => {
    if (stopped || connecting || video) return;
    connecting = true;
    const gen = ++generation;
    firstFrameReceived = false;
    const until = performance.now() + connectWindowMs;
    let attempt = 0;
    try {
      for (;;) {
        const attemptAt = performance.now();
        try {
          const wantLow = canLow() && (mode() === 2 || (mode() === 0 && low));
          const link = await openVideo(gen, wantLow);
          if (stopped || gen !== generation) {
            if (stopped) closeLate(link);
            else closeLink(link, true);
            return;
          }
          video = link;
          lastVideo = link;
          settle(link, wantLow);
          armWatchdog(gen, link.pc);
          return;
        } catch (e) {
          if (stopped || gen !== generation) return;
          const error = String(e);
          if (hadFrames) {
            connecting = false;
            fail(gen, error);
            return;
          }
          const now = performance.now();
          if (now - attemptAt > 5000 || now >= until) {
            end(error);
            return;
          }
          await sleep(1500 + 1000 * Math.min(attempt, 4));
          attempt++;
          if (stopped || gen !== generation) return;
        }
      }
    } finally {
      connecting = false;
    }
  };

  const detachAudioNodes = () => {
    audioStateUnsub?.();
    audioStateUnsub = null;
    try {
      audioSource?.disconnect();
      audioGain?.disconnect();
      audioLimiter?.disconnect();
    } catch {}
    audioSource = null;
    audioGain = null;
    audioLimiter = null;
  };

  const detachAudio = () => {
    detachAudioNodes();
    if (audioEl) {
      audioEl.pause();
      audioEl.srcObject = null;
      audioEl = null;
    }
  };

  const syncAudioOutput = () => {
    if (!audioEl) return;
    const ctx = audioCtx;
    const webAudioLive = !!audioGain && !!ctx && ctx.state === 'running';
    if (webAudioLive) {
      audioEl.muted = true;
      audioGain!.gain.setTargetAtTime(volume, ctx!.currentTime, 0.015);
    } else {
      audioEl.muted = false;
      audioEl.volume = Math.min(1, volume);
    }
  };

  const attachAudio = (stream: MediaStream) => {
    detachAudio();
    const el = new Audio();
    el.autoplay = true;
    el.muted = true;
    el.setAttribute('playsinline', '');
    el.srcObject = stream;
    el.play().catch(() => {});
    audioEl = el;
    const ctx = getAudioCtx();
    if (ctx) {
      try {
        const source = ctx.createMediaStreamSource(stream);
        const gain = ctx.createGain();
        gain.gain.value = volume;
        const limiter = ctx.createDynamicsCompressor();
        limiter.threshold.value = -2;
        limiter.knee.value = 6;
        limiter.ratio.value = 12;
        limiter.attack.value = 0.003;
        limiter.release.value = 0.05;
        source.connect(gain).connect(limiter).connect(ctx.destination);
        audioSource = source;
        audioGain = gain;
        audioLimiter = limiter;
        const onState = () => syncAudioOutput();
        ctx.addEventListener('statechange', onState);
        audioStateUnsub = () => ctx.removeEventListener('statechange', onState);
        syncAudioOutput();
        if (ctx.state !== 'running') {
          void ctx.resume().then(syncAudioOutput, syncAudioOutput);
        }
        return;
      } catch {
        detachAudioNodes();
      }
    }
    syncAudioOutput();
  };

  const connectAudio = async () => {
    for (let attempt = 0; attempt < 3 && !stopped; attempt++) {
      let link: Link | null = null;
      try {
        const sessionId = await invoke<string>('rtc_session', { room });
        if (stopped) return;
        const offer = await invoke<RtcSubscribeResult | null>('rtc_subscribe_audio', { room, sessionId, publisherId: user });
        if (!offer) return;
        const pc = new RTCPeerConnection(iceConfig);
        link = { pc, sessionId, subscriptionId: offer.subscription_id, mids: offer.mids, low: false };
        if (stopped) {
          closeLate(link);
          return;
        }
        audio = link;
        pc.ontrack = (e) => {
          if (stopped || audio !== link || e.track.kind !== 'audio') return;
          attachAudio(e.streams[0] ?? new MediaStream([e.track]));
        };
        await answerOffer(pc, offer.sdp, room, sessionId);
        return;
      } catch (e) {
        if (link && audio === link) {
          audio = null;
          detachAudio();
          closeLink(link, true);
        }
        if (stopped) return;
        console.warn('rtc audio', e);
        await sleep(2000);
      }
    }
  };

  const pauseVideo = () => {
    pauseTimer = null;
    if (stopped || visibleWanted || videoPaused) return;
    if (!video || !firstFrameReceived) {
      if (video || connecting) {
        pauseAt = performance.now() + 1000;
        pauseTimer = setTimeout(pauseVideo, 1000);
      }
      return;
    }
    generation++;
    clearVideoTimers();
    const link = video;
    video = null;
    prevStats = null;
    videoPaused = true;
    closeLink(link, true);
    show(null);
  };

  const resumeVideo = () => {
    if (resumeTimer) return;
    const wait = Math.max(0, lastResume + resumeEveryMs - performance.now());
    resumeTimer = setTimeout(() => {
      resumeTimer = null;
      if (stopped || !visibleWanted || !videoPaused) return;
      lastResume = performance.now();
      videoPaused = false;
      void connectVideo();
    }, wait);
  };

  const stopAll = (paused: boolean) => {
    stopped = true;
    generation++;
    clearVideoTimers();
    for (const t of [pauseTimer, resumeTimer, retryTimer]) if (t) clearTimeout(t);
    pauseTimer = resumeTimer = retryTimer = null;
    if (qualityTimer) clearInterval(qualityTimer);
    qualityTimer = null;
    if (playoutTimer) clearInterval(playoutTimer);
    playoutTimer = null;
    detachAudio();
    const v = video;
    const a = audio;
    video = null;
    audio = null;
    owedUnwatched = !paused;
    if (v) {
      closeLink(v, paused);
      owedUnwatched = false;
    }
    if (a) {
      closeLink(a, v ? true : paused);
      owedUnwatched = false;
    }
    if (owedUnwatched && lastVideo && !connecting) {
      closeLink(lastVideo, false);
      owedUnwatched = false;
    }
  };

  const viewer: RtcViewer = {
    setVisible(onScreen, immediate = false) {
      if (stopped) return;
      visibleWanted = onScreen;
      if (onScreen) {
        if (pauseTimer) clearTimeout(pauseTimer);
        pauseTimer = null;
        if (videoPaused) resumeVideo();
        return;
      }
      if (resumeTimer) clearTimeout(resumeTimer);
      resumeTimer = null;
      if (videoPaused || !(video || connecting)) return;
      const delay = immediate ? 1500 : 4000;
      const at = performance.now() + delay;
      if (pauseTimer && pauseAt <= at) return;
      if (pauseTimer) clearTimeout(pauseTimer);
      pauseAt = at;
      pauseTimer = setTimeout(pauseVideo, delay);
    },
    setVolume(next) {
      volume = clampVolume(next);
      const ctx = audioCtx;
      if (audioGain && ctx && ctx.state !== 'running') {
        void ctx.resume().then(syncAudioOutput, syncAudioOutput);
      }
      syncAudioOutput();
    },
    notifyFirstFrame() {
      if (stopped || firstFrameReceived || !(video || connecting)) return;
      firstFrameReceived = true;
      hadFrames = true;
      failures = 0;
      if (watchdog) clearInterval(watchdog);
      watchdog = null;
      opts.onFirstFrame?.();
    },
    async getStats() {
      const pc = video?.pc;
      if (!pc) return null;
      let stat: RTCInboundRtpStreamStats | null;
      try {
        stat = inboundVideo(await pc.getStats());
      } catch {
        return null;
      }
      if (!stat) return null;
      const at = stat.timestamp;
      const bytes = stat.bytesReceived ?? 0;
      const frames = stat.framesDecoded ?? 0;
      const prev = prevStats;
      prevStats = { pc, bytes, frames, at };
      let fps = stat.framesPerSecond ?? 0;
      let mbps = 0;
      if (prev && prev.pc === pc && at > prev.at) {
        const dt = (at - prev.at) / 1000;
        mbps = Math.max(0, ((bytes - prev.bytes) * 8) / dt / 1_000_000);
        if (stat.framesPerSecond == null) fps = Math.max(0, (frames - prev.frames) / dt);
      }
      return { fps: Math.round(fps), mbps, width: stat.frameWidth ?? 0, height: stat.frameHeight ?? 0 };
    },
    syncQuality() {
      void watchQuality();
    },
    stop(paused = false) {
      if (stopped) return;
      stopAll(paused);
    },
  };

  if (opts.quality) qualityTimer = setInterval(() => void watchQuality(), qualityEveryMs);

  playoutTimer = setInterval(() => void watchPlayout(), qualityEveryMs);

  void connectVideo();
  if (!opts.skipAudio) void connectAudio();
  return viewer;
}
