import { Channel } from '@tauri-apps/api/core';
import { animating } from '../anim.svelte';
import { invoke } from '../api';
import { app, isDm, playSound } from '../state.svelte';
import { toast } from '../toasts.svelte';
import type { StreamInfo } from '../types';
import { audioModeAllApps, audioModeDesktop, audioModeNone, audioModeSelected, frameRates, shareSizes } from './constants';
import type { Stage } from './stage.svelte';
import type { AudioApp, MonitorInfo, Preview, ShareSourceEvent } from './types';

export class ShareStore {
  monitor = $state(0);
  monitors = $state<MonitorInfo[]>([]);
  audioMode = $state(audioModeDesktop);
  audioApps = $state<AudioApp[]>([]);
  audioSelected = $state<string[]>([]);
  previews = $state<Record<number, Preview>>({});
  sourcesLoading = $state(false);
  error = $state<string | null>(null);
  resolution = $state(2);
  fps = $state(1);
  audioMuted = $state(false);
  /** `stream_stop.is_some()`: our stream's thread is running (starting, live or ending). */
  running = $state(false);
  reconnecting = $state(false);
  /** The monitor being shared, for the local preview. */
  sharingMonitor = 0;
  private initialized = false;
  private request = 0;

  constructor(private stage: Stage) {}

  /** The share button and shortcut. */
  toggle() {
    if (app.account.loading) return;
    if (app.rooms.sharing) {
      if (this.running) {
        void invoke('share_stop').catch(() => {});
        app.account.loading = true;
        toast('info', 'Encerrando transmissão…');
      }
      return;
    }
    const channel = app.rooms.currentStreamChannel();
    if (channel && !app.rooms.canTalk(channel)) {
      toast('error', `Só alguns cargos podem transmitir em ${channel.name}.`);
      return;
    }
    if (app.layout.mobile) {
      this.init();
      this.start();
      return;
    }
    app.dialogs.shareOpen = !app.dialogs.shareOpen;
    if (app.dialogs.shareOpen) {
      app.dialogs.settingsOpen = false;
      app.dialogs.inviteMenuOpen = false;
      app.dialogs.memberMenu = null;
      this.stage.volume.menu = null;
      this.refreshSources();
    }
    animating();
  }

  close() {
    app.dialogs.shareOpen = false;
    animating();
  }

  toggleAudioApp(name: string) {
    this.audioMode = audioModeSelected;
    this.audioSelected = this.audioSelected.includes(name)
      ? this.audioSelected.filter((n) => n !== name)
      : [...this.audioSelected, name];
  }

  /** Apps whose sound the stream takes, `None` for the whole desktop mix. */
  private audioProcesses(): number[] | null {
    const apps = this.audioApps;
    switch (this.audioMode) {
      case audioModeNone:
        return [];
      case audioModeDesktop:
        return null;
      case audioModeAllApps:
        return apps.filter((a) => a.playing).flatMap((a) => a.process_ids);
      default:
        return apps.filter((a) => this.audioSelected.includes(a.name)).flatMap((a) => a.process_ids);
    }
  }

  /** How many apps' sound the chosen mode takes. */
  audioCount(): number {
    switch (this.audioMode) {
      case audioModeSelected:
        return this.audioApps.filter((a) => this.audioSelected.includes(a.name)).length;
      case audioModeAllApps:
        return this.audioApps.filter((a) => a.playing).length;
      default:
        return 0;
    }
  }

  /** The screen chosen, with its place in the list. */
  selectedMonitor(): [number, MonitorInfo] | null {
    const index = this.monitors.findIndex((m) => m.handle === this.monitor);
    return index < 0 ? null : [index, this.monitors[index]];
  }

  /** The start button works. */
  ready(): boolean {
    return (
      this.selectedMonitor() != null &&
      !app.account.loading &&
      !this.sourcesLoading &&
      this.error == null &&
      (this.audioMode === audioModeNone || this.audioMode === audioModeDesktop || this.audioCount() > 0)
    );
  }

  /** What the dialog's choices start out as: the ones last used. */
  private init() {
    if (this.initialized) return;
    this.initialized = true;
    const s = app.settings;
    this.resolution = Math.min(s.share_resolution, 4);
    this.fps = Math.min(s.share_fps, 2);
    this.audioMode = [0, 1, 2, 3].includes(s.share_audio) ? s.share_audio : audioModeDesktop;
  }

  refreshSources() {
    this.init();
    // The screens found last time show at once while they are looked up again.
    this.sourcesLoading = this.monitors.length === 0;
    this.error = null;
    // A fresh request prevents an older one from replacing newer choices.
    const request = ++this.request;
    const events = new Channel<ShareSourceEvent>();
    events.onmessage = (event) => {
      if (request === this.request) this.sourceEvent(event);
    };
    void invoke('share_sources', { onEvent: events }).catch((e) => {
      if (request !== this.request) return;
      this.sourcesLoading = false;
      this.error = String(e);
    });
  }

  /** The dialog closed for good: the lookup stops (`poll_share_sources`'s first lines). */
  cancelSources() {
    if (this.request === 0) return;
    this.request = 0;
    void invoke('share_sources_cancel').catch(() => {});
  }

  /** `poll_share_sources`: takes what was looked up for the share dialog. */
  private sourceEvent(event: ShareSourceEvent) {
    switch (event.kind) {
      case 'monitors': {
        this.sourcesLoading = false;
        const monitors = event.monitors;
        // Previews of screens that are gone.
        const previews = { ...this.previews };
        for (const key of Object.keys(previews)) {
          if (!monitors.some((m) => m.handle === Number(key))) delete previews[Number(key)];
        }
        this.previews = previews;
        if (!monitors.some((m) => m.handle === this.monitor)) {
          const last = monitors.find((m) => m.name === app.settings.last_share_monitor);
          this.monitor = (last ?? monitors.find((m) => m.primary) ?? monitors[0])?.handle ?? 0;
        }
        this.monitors = monitors;
        break;
      }
      case 'monitors_error':
        this.sourcesLoading = false;
        this.error = event.error;
        break;
      case 'apps':
        this.audioSelected = this.audioSelected.filter((name) => event.apps.some((a) => a.name === name));
        this.audioApps = event.apps;
        break;
      case 'preview': {
        // A failed new picture keeps the one from before.
        const failed = !event.image;
        if (failed && 'ok' in (this.previews[event.handle] ?? {})) break;
        this.previews = {
          ...this.previews,
          [event.handle]: event.image ? { ok: event.image } : { err: event.error ?? 'erro desconhecido' },
        };
        break;
      }
    }
    animating();
  }

  start() {
    if (app.account.loading || app.rooms.sharing) return;
    const group = app.rooms.selected;
    const user = app.account.user;
    if (!group || !user) return;
    const [width, height] = shareSizes[this.resolution];
    const fps = frameRates[this.fps];
    const audioProcesses = this.audioProcesses();
    const monitor = app.layout.mobile
      ? 1
      : this.monitors.some((m) => m.handle === this.monitor)
      ? this.monitor
      : ((this.monitors.find((m) => m.primary) ?? this.monitors[0])?.handle ?? 0);
    if (monitor === 0) {
      toast('error', 'Nenhum monitor disponível.');
      return;
    }
    const channelId = app.rooms.currentStreamChannel()?.id ?? null;
    this.stage.camera.screenStarting(group.id);
    this.running = true;
    this.audioMuted = false;
    app.rooms.sharingGroup = group.id;
    app.rooms.sharingChannel = channelId;
    this.sharingMonitor = monitor;
    app.account.loading = true;
    app.dialogs.shareOpen = false;
    app.settings.last_share_monitor = this.monitors.find((m) => m.handle === monitor)?.name ?? null;
    app.settings.share_resolution = this.resolution;
    app.settings.share_fps = this.fps;
    app.settings.share_audio = this.audioMode;
    app.saveSettings();
    if (channelId) {
      this.stage.volume.menu = null;
      app.chat.picker = null;
      app.rooms.openChannel(channelId);
      this.stage.watch.updateVisibility();
    } else if (!isDm(group)) {
      app.rooms.showStage(true);
    }
    void invoke('share_start', {
      group: group.id,
      monitor,
      width,
      height,
      fps,
      audioProcesses,
      channelId,
      userId: user.id,
      displayName: user.display_name,
      layers: !!app.info.features.layers,
    }).catch((e) => this.failed(String(e)));
    animating();
  }

  private sendLiveAudioConfig() {
    const modeName =
      this.audioMode === audioModeNone
        ? 'none'
        : this.audioMode === audioModeDesktop
          ? 'desktop'
          : this.audioMode === audioModeAllApps
            ? 'all_apps'
            : 'selected';
    const pids = this.audioProcesses() ?? [];
    void invoke('share_reconfigure_audio', { mode: modeName, pids }).catch(() => {});
  }

  setLiveResolution(resIdx: number) {
    const idx = Math.min(Math.max(resIdx, 0), shareSizes.length - 1);
    this.resolution = idx;
    app.settings.share_resolution = idx;
    app.saveSettings();
    if (app.rooms.sharing) {
      const [width, height] = shareSizes[this.resolution];
      const fps = frameRates[this.fps] ?? 30;
      void invoke('share_reconfigure_video', { monitor: this.sharingMonitor, width, height, fps }).catch(() => {});
    }
  }

  setLiveFps(fpsIdx: number) {
    const idx = Math.min(Math.max(fpsIdx, 0), frameRates.length - 1);
    this.fps = idx;
    app.settings.share_fps = idx;
    app.saveSettings();
    if (app.rooms.sharing) {
      const [width, height] = shareSizes[this.resolution] ?? shareSizes[2];
      const fps = frameRates[this.fps];
      void invoke('share_reconfigure_video', { monitor: this.sharingMonitor, width, height, fps }).catch(() => {});
      this.stage.watch.restartSelfPreviewIfWatching();
    }
  }

  setLiveAudioMode(mode: number) {
    this.audioMode = mode;
    app.settings.share_audio = mode;
    app.saveSettings();
    if (app.rooms.sharing) {
      if (mode !== audioModeNone) this.audioMuted = false;
      void invoke('share_set_muted', { muted: this.audioMuted }).catch(() => {});
      this.sendLiveAudioConfig();
    }
  }

  toggleLiveAudioMute() {
    if (!app.rooms.sharing) return;
    if (this.audioMode === audioModeNone) {
      this.setLiveAudioMode(audioModeDesktop);
      return;
    }
    this.audioMuted = !this.audioMuted;
    void invoke('share_set_muted', { muted: this.audioMuted }).catch(() => {});
  }

  openLiveModal() {
    if (!app.rooms.sharing) return;
    this.monitor = this.sharingMonitor;
    app.dialogs.shareOpen = true;
    app.dialogs.settingsOpen = false;
    app.dialogs.inviteMenuOpen = false;
    app.dialogs.memberMenu = null;
    this.stage.volume.menu = null;
    this.refreshSources();
    animating();
  }

  applyLiveModal() {
    if (!app.rooms.sharing) {
      this.start();
      return;
    }
    const monitor = this.monitors.some((m) => m.handle === this.monitor) ? this.monitor : this.sharingMonitor;
    const monitorChanged = monitor !== 0 && monitor !== this.sharingMonitor;
    if (monitor !== 0) {
      this.sharingMonitor = monitor;
      app.settings.last_share_monitor = this.monitors.find((m) => m.handle === monitor)?.name ?? null;
    }
    if (monitorChanged) {
      this.stage.screen.clearAnnotations();
      const me = app.account.me();
      if (me) this.stage.draw.clearAll(me, false);
    }
    app.settings.share_resolution = this.resolution;
    app.settings.share_fps = this.fps;
    app.settings.share_audio = this.audioMode;
    app.saveSettings();
    if (this.audioMode !== audioModeNone) this.audioMuted = false;
    const [width, height] = shareSizes[this.resolution] ?? shareSizes[2];
    const fps = frameRates[this.fps] ?? 30;
    void invoke('share_reconfigure_video', { monitor: this.sharingMonitor, width, height, fps }).catch(() => {});
    void invoke('share_set_muted', { muted: this.audioMuted }).catch(() => {});
    this.sendLiveAudioConfig();
    this.stage.watch.restartSelfPreviewIfWatching();
    app.dialogs.shareOpen = false;
    toast('success', 'Transmissão atualizada ao vivo.');
    animating();
  }

  /** `Message::Stream(Ok(stream))`: our stream went live (or updated live). */
  dropped() {
    this.reconnecting = true;
    toast('info', 'A conexão caiu. Reconectando sua transmissão…');
    animating();
  }

  started(stream: StreamInfo) {
    if (this.reconnecting) toast('success', 'Transmissão reconectada.');
    this.reconnecting = false;
    const wasSharing = app.rooms.sharing;
    app.account.loading = false;
    // The room we started in, even if another one is open by now.
    const room = app.rooms.sharingGroup;
    if (room) {
      app.rooms.streams[room] = [...(app.rooms.streams[room] ?? []).filter((v) => v.user_id !== stream.user_id), stream];
      app.rooms.refreshStreams();
    }
    app.rooms.sharing = true;
    this.stage.camera.screenStarted();
    this.stage.draw.sendAccess();
    if (!wasSharing) {
      toast('success', 'Você está ao vivo! Sua tela está sendo compartilhada.');
      playSound('ScreenShareStarted.mp3', app.settings);
    }
    animating();
  }

  /** `Message::Stream(Err(e))`: it could not start. */
  failed(error: string) {
    app.account.loading = false;
    app.rooms.sharing = false;
    this.running = false;
    this.audioMuted = false;
    app.rooms.sharingGroup = null;
    app.rooms.sharingChannel = null;
    const me = app.account.me();
    if (me) this.stage.draw.dropSharerStrokes(me);
    this.stage.screen.clearAnnotations();
    this.stage.watch.updateVisibility();
    app.account.error = error;
    animating();
  }

  /** `Message::StreamStopped`: our stream ended (`error` when it broke). */
  stopped(error: string | null) {
    this.reconnecting = false;
    app.account.loading = false;
    const me = app.account.me();
    if (me && app.rooms.watching.has(me)) {
      void invoke('watch_stop', { user: me }).catch(() => {});
      this.stage.watch.setWatching(me, false);
      this.stage.video.dropDecoder(me);
    }
    app.rooms.sharing = false;
    this.running = false;
    this.audioMuted = false;
    app.rooms.sharingGroup = null;
    app.rooms.sharingChannel = null;
    if (me) {
      for (const room of Object.keys(app.rooms.streams)) {
        app.rooms.streams[room] = app.rooms.streams[room].filter((s) => s.user_id !== me);
      }
      app.rooms.selectedStreams = app.rooms.selectedStreams.filter((s) => s.user_id !== me);
      this.stage.video.removeFrame(me);
      this.stage.draw.dropSharerStrokes(me);
    }
    this.stage.screen.clearAnnotations();
    this.stage.camera.screenStopped();
    if (error) toast('error', `Transmissão encerrada: ${error}`);
    else toast('info', 'Transmissão encerrada.');
    animating();
  }
}
