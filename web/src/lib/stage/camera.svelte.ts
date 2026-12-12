import { invoke } from '../api';
import { iceConfig, waitIceGathering } from '../rtcViewer';
import { app, isDm } from '../state.svelte';
import { toast } from '../toasts.svelte';
import type { StreamInfo } from '../types';
import type { Stage } from './stage.svelte';

const cameraBitrate = 1_200_000;
const cameraKbps = 1200;
const hiddenLimitMs = 60_000;
const deviceKey = 'telinha.camera_device';
const bubbleKey = 'telinha.camera_bubble';
const cancelled = Symbol('cancelled');

function preferH264(transceiver: RTCRtpTransceiver) {
  const codecs = RTCRtpSender.getCapabilities?.('video')?.codecs ?? [];
  const isH264 = (codec: RTCRtpCodec) => codec.mimeType.toLowerCase() === 'video/h264';
  const rank = (codec: RTCRtpCodec) => {
    const line = codec.sdpFmtpLine ?? '';
    return (/packetization-mode=1/.test(line) ? 0 : 1) + (/profile-level-id=42e0/i.test(line) ? 0 : 2);
  };
  const h264 = codecs.filter(isH264).sort((a, b) => rank(a) - rank(b));
  if (!h264.length || typeof transceiver.setCodecPreferences !== 'function') return;
  try {
    transceiver.setCodecPreferences([...h264, ...codecs.filter((codec) => !isH264(codec))]);
  } catch {}
}

function friendly(error: unknown): string {
  const name = error instanceof DOMException ? error.name : '';
  if (name === 'NotAllowedError' || name === 'SecurityError') return 'O Telinha não tem permissão para usar a câmera.';
  if (name === 'NotFoundError' || name === 'OverconstrainedError') return 'Nenhuma câmera encontrada.';
  if (name === 'NotReadableError' || name === 'AbortError') return 'A câmera está em uso por outro app.';
  return `Não foi possível ligar a câmera: ${error instanceof Error ? error.message : String(error)}`;
}

export class CameraStore {
  on = $state(false);
  starting = $state(false);
  local = $state.raw<MediaStream | null>(null);
  room = $state<string | null>(null);
  facing = $state<'user' | 'environment'>('user');
  devices = $state.raw<MediaDeviceInfo[]>([]);
  deviceId = $state<string | null>(null);
  bubble = $state({ size: 0.28, x: 1, y: 1, collapsed: false });
  private channel: string | null = null;
  private pc: RTCPeerConnection | null = null;
  private sender: RTCRtpSender | null = null;
  private sessionId: string | null = null;
  private mid: string | null = null;
  private track = '';
  private width = 1280;
  private height = 720;
  private generation = 0;
  private preview = false;
  private hiddenTimer: ReturnType<typeof setTimeout> | null = null;
  private hiddenAt = 0;
  private suspended = false;
  private notice: string | null = null;

  constructor(private stage: Stage) {
    try {
      this.deviceId = localStorage.getItem(deviceKey);
      const saved = JSON.parse(localStorage.getItem(bubbleKey) ?? 'null') as Partial<typeof this.bubble> | null;
      const unit = (value: unknown, fallback: number) => (typeof value === 'number' && value >= 0 && value <= 1 ? value : fallback);
      if (saved) this.bubble = { size: unit(saved.size, 0.28), x: unit(saved.x, 1), y: unit(saved.y, 1), collapsed: saved.collapsed === true };
    } catch {}
  }

  saveBubble() {
    try {
      localStorage.setItem(bubbleKey, JSON.stringify(this.bubble));
    } catch {}
  }

  get canSwitch(): boolean {
    return app.layout.mobile || this.devices.length > 1;
  }

  async switchCamera() {
    if (app.layout.mobile) {
      await this.flip();
      return;
    }
    const list = this.devices;
    if (list.length < 2) return;
    const current = this.local?.getVideoTracks()[0]?.getSettings().deviceId ?? this.deviceId;
    const next = list[(list.findIndex((d) => d.deviceId === current) + 1) % list.length];
    await this.useDevice(next.deviceId);
  }

  get mirrored(): boolean {
    return !app.layout.mobile || this.facing === 'user';
  }

  private constraints(): MediaStreamConstraints {
    const video: MediaTrackConstraints = { width: { ideal: 1280 }, height: { ideal: 720 }, frameRate: { ideal: 30, max: 30 } };
    if (app.layout.mobile) video.facingMode = this.facing;
    else if (this.deviceId) video.deviceId = { ideal: this.deviceId };
    return { video, audio: false };
  }

  toggle() {
    if (this.on || this.starting) this.stop();
    else void this.start();
  }

  async start() {
    if (this.on || this.starting) return;
    const { rooms, account } = app;
    const group = rooms.selected;
    if (!group || !account.user) return;
    const withScreen = rooms.sharing && !!rooms.sharingGroup;
    const room = withScreen ? rooms.sharingGroup! : group.id;
    const target = withScreen ? null : rooms.currentStreamChannel();
    const channel = withScreen ? rooms.sharingChannel : (target?.id ?? null);
    if (target && !rooms.canTalk(target)) {
      toast('error', `Só alguns cargos podem transmitir em ${target.name}.`);
      return;
    }
    if (!app.info.features.camera) {
      toast('error', 'Esta comunidade ainda não oferece câmera: o servidor dela precisa ser atualizado.');
      return;
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      toast('error', 'Este aparelho não oferece câmera ao Telinha.');
      return;
    }
    const gen = ++this.generation;
    this.starting = true;
    let media: MediaStream | null = null;
    let pc: RTCPeerConnection | null = null;
    let published: { sessionId: string; mid: string } | null = null;
    try {
      media = await navigator.mediaDevices.getUserMedia(this.constraints());
      if (gen !== this.generation) throw cancelled;
      const track = media.getVideoTracks()[0];
      if (!track) throw new DOMException('sem vídeo', 'NotFoundError');
      pc = new RTCPeerConnection(iceConfig);
      const transceiver = pc.addTransceiver(track, { direction: 'sendonly', sendEncodings: [{ maxBitrate: cameraBitrate, maxFramerate: 30 }] });
      preferH264(transceiver);
      await pc.setLocalDescription(await pc.createOffer());
      await waitIceGathering(pc, 1200);
      const sdp = pc.localDescription?.sdp;
      const mid = transceiver.mid;
      if (!sdp || mid == null) throw new Error('oferta WebRTC ausente');
      const sessionId = await invoke<string>('rtc_session', { room });
      const settings = track.getSettings();
      const width = Math.round(settings.width ?? 1280);
      const height = Math.round(settings.height ?? 720);
      const trackName = `camera-${crypto.randomUUID()}`;
      const answer = await invoke<string>('rtc_camera_start', { room, sessionId, sdp, mid, trackName, width, height, channelId: channel });
      published = { sessionId, mid };
      if (gen !== this.generation) throw cancelled;
      await pc.setRemoteDescription({ type: 'answer', sdp: answer });
      if (gen !== this.generation) throw cancelled;
      const live = pc;
      this.pc = pc;
      this.sender = transceiver.sender;
      this.sessionId = sessionId;
      this.mid = mid;
      this.track = trackName;
      this.width = width;
      this.height = height;
      this.room = room;
      this.channel = channel;
      this.local = media;
      this.on = true;
      this.starting = false;
      this.watchTrack(track);
      pc.onconnectionstatechange = () => {
        if (this.pc === live && live.connectionState === 'failed') this.lost('A conexão da câmera caiu.');
      };
      this.applyOwn();
      if (!withScreen) this.showStage(room, channel);
      this.showPreview();
      void this.refreshDevices();
    } catch (e) {
      media?.getTracks().forEach((t) => t.stop());
      try {
        pc?.close();
      } catch {}
      if (published) void invoke('rtc_camera_stop', { room, sessionId: published.sessionId, mid: published.mid }).catch(() => {});
      if (gen === this.generation) this.starting = false;
      if (e !== cancelled) toast('error', typeof e === 'string' ? e : friendly(e));
    }
  }

  stop() {
    this.teardown();
  }

  private showStage(room: string, channel: string | null) {
    const group = app.rooms.selected;
    if (!group || group.id !== room) return;
    if (channel) {
      this.stage.volume.menu = null;
      app.chat.picker = null;
      app.rooms.openChannel(channel);
    } else if (!isDm(group)) {
      app.rooms.showStage(true);
    }
  }

  private watchTrack(track: MediaStreamTrack) {
    track.onended = () => {
      if (app.layout.mobile && this.hiddenAt) this.suspended = true;
      else this.lost('A câmera foi desconectada.');
    };
  }

  private lost(message: string) {
    if (!this.on) return;
    this.teardown();
    toast('error', message);
  }

  private teardown() {
    this.generation++;
    const { pc, sessionId, mid, room, local } = this;
    if (this.hiddenTimer) clearTimeout(this.hiddenTimer);
    this.hiddenTimer = null;
    this.hiddenAt = 0;
    this.suspended = false;
    this.pc = null;
    this.sender = null;
    this.sessionId = null;
    this.mid = null;
    for (const track of local?.getTracks() ?? []) {
      track.onended = null;
      track.stop();
    }
    try {
      pc?.close();
    } catch {}
    this.hidePreview();
    this.local = null;
    this.on = false;
    this.starting = false;
    this.room = null;
    if (room) this.removeOwn(room);
    if (sessionId && mid && room) void invoke('rtc_camera_stop', { room, sessionId, mid }).catch(() => {});
    this.stage.watch.updateVisibility();
  }

  private applyOwn() {
    const me = app.account.user;
    const room = this.room;
    if (!me || !room || !this.sessionId) return;
    const mine = (app.rooms.streams[room] ?? []).find((s) => s.user_id === me.id);
    const screen = mine && !mine.camera_only ? mine : null;
    const next: StreamInfo = screen
      ? { ...screen, camera_session_id: this.sessionId, camera_track: this.track, camera_width: this.width, camera_height: this.height }
      : { user_id: me.id, display_name: me.display_name, session_id: this.sessionId, video_track: this.track, audio_track: null, width: this.width, height: this.height, fps: 30, bitrate_kbps: cameraKbps, channel_id: this.channel, camera_only: true };
    app.rooms.putStream(room, next);
  }

  private removeOwn(room: string) {
    const me = app.account.me();
    const mine = me ? (app.rooms.streams[room] ?? []).find((s) => s.user_id === me) : null;
    if (!me || !mine) return;
    if (mine.camera_only) {
      app.rooms.dropStream(room, me);
      return;
    }
    const { camera_session_id: _session, camera_track: _track, camera_width: _width, camera_height: _height, ...rest } = mine;
    app.rooms.putStream(room, rest);
  }

  private showPreview() {
    const me = app.account.me();
    const room = this.room;
    if (!me || !room || !this.local || app.rooms.sharing) return;
    this.preview = true;
    app.rooms.watchRooms[me] = room;
    this.stage.watch.setWatching(me, true);
    this.stage.video.setFrame(me, this.local);
    this.stage.watch.updateVisibility();
  }

  private hidePreview() {
    const me = app.account.me();
    if (!this.preview || !me) return;
    this.preview = false;
    this.stage.watch.setWatching(me, false);
    delete app.rooms.watchRooms[me];
    this.stage.video.removeFrame(me);
    delete this.stage.video.dims[me];
    delete this.stage.zoom.zooms[me];
  }

  showsPreview(user: string): boolean {
    return this.preview && app.account.me() === user;
  }

  watchSelf(user: string): boolean {
    if (!this.on || app.rooms.sharing || app.account.me() !== user) return false;
    this.showPreview();
    return true;
  }

  unwatchSelf(user: string): boolean {
    if (!this.showsPreview(user)) return false;
    this.hidePreview();
    return true;
  }

  screenStarting(room: string) {
    if ((this.on || this.starting) && this.room !== room) this.teardown();
  }

  screenStarted() {
    if (!this.on) return;
    this.hidePreview();
    this.applyOwn();
  }

  screenStopped() {
    if (!this.on) return;
    this.applyOwn();
    this.showPreview();
  }

  streamGone(room: string, user: string) {
    if (this.on && this.room === room && app.account.me() === user && !app.rooms.sharing) this.lost('Sua câmera foi encerrada.');
  }

  snapshot(room: string, streams: StreamInfo[]) {
    if (!this.on || this.room !== room) return;
    const me = app.account.me();
    const session = this.sessionId;
    const alive = streams.some((s) => s.user_id === me && (s.session_id === session || s.camera_session_id === session));
    if (!alive) this.lost('Sua câmera foi encerrada.');
  }

  groupForgotten(room: string) {
    if (this.room === room) this.teardown();
  }

  loggedOut() {
    if (this.on || this.starting) this.teardown();
  }

  windowHidden(hidden: boolean) {
    if (this.hiddenTimer) clearTimeout(this.hiddenTimer);
    this.hiddenTimer = null;
    if (!hidden && this.notice) {
      toast('error', this.notice);
      this.notice = null;
    }
    if (!this.on || !app.layout.mobile) return;
    const away = 'A câmera foi desligada porque o Telinha ficou em segundo plano.';
    if (hidden) {
      this.hiddenAt = Date.now();
      this.hiddenTimer = setTimeout(() => {
        this.teardown();
        this.notice = away;
      }, hiddenLimitMs);
      return;
    }
    const gone = this.hiddenAt ? Date.now() - this.hiddenAt : 0;
    this.hiddenAt = 0;
    if (gone >= hiddenLimitMs) this.lost(away);
    else if (this.suspended) void this.swap();
  }

  async refreshDevices() {
    try {
      this.devices = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'videoinput' && d.deviceId);
    } catch {
      this.devices = [];
    }
  }

  async flip() {
    this.facing = this.facing === 'user' ? 'environment' : 'user';
    await this.swap();
  }

  async useDevice(id: string) {
    this.deviceId = id;
    try {
      localStorage.setItem(deviceKey, id);
    } catch {}
    await this.swap();
  }

  private async swap() {
    const sender = this.sender;
    const old = this.local;
    if (!this.on || !sender || !old) return;
    const gen = this.generation;
    this.suspended = false;
    for (const track of old.getTracks()) {
      track.onended = null;
      track.stop();
    }
    try {
      const media = await navigator.mediaDevices.getUserMedia(this.constraints());
      const track = media.getVideoTracks()[0];
      if (gen !== this.generation || !track) {
        media.getTracks().forEach((t) => t.stop());
        return;
      }
      await sender.replaceTrack(track);
      this.watchTrack(track);
      this.local = media;
      const me = app.account.me();
      if (this.preview && me) this.stage.video.setFrame(me, media);
    } catch (e) {
      if (gen === this.generation) this.lost(friendly(e));
    }
  }
}
