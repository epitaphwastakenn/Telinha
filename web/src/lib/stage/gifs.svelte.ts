import { animating } from '../anim.svelte';
import { invoke } from '../api';
import { chatGifOf, extras } from '../chatExtras.svelte';
import { clipSpan, gifClip, gifSeconds, gifSpeed, type GifStyle } from '../gifClip';
import { app } from '../state.svelte';
import { toast } from '../toasts.svelte';
import type { ChatGif, GifResult, RoomEvent } from '../types';
import { screenGifCooldownMs } from './constants';
import { resolveStageUser } from './lookup';
import type { Stage } from './stage.svelte';
import type { StageGif } from './types';

export class GifStore {
  items = $state<Record<string, StageGif[]>>({});
  placing = $state.raw<{ target: string; gif: GifResult } | null>(null);
  private nextId = 1;
  private lastSent = -Infinity;
  private sweep: ReturnType<typeof setTimeout> | null = null;

  constructor(private stage: Stage) {}

  cover(): number {
    const cover = Number(app.settings.gif_cover ?? 0.4);
    return Number.isFinite(cover) ? Math.min(1, Math.max(0.1, cover)) : 0.4;
  }

  setCover(cover: number, save: boolean) {
    app.settings.gif_cover = Math.min(1, Math.max(0.1, Math.round(cover * 20) / 20));
    if (save) app.saveSettings();
  }

  style(): GifStyle {
    const within = (value: unknown, range: { min: number; max: number; fallback: number }) => {
      const n = Number(value ?? range.fallback);
      return Number.isFinite(n) ? Math.min(range.max, Math.max(range.min, n)) : range.fallback;
    };
    return { cover: this.cover(), cutout: app.settings.gif_cutout === true, seconds: within(app.settings.gif_seconds, gifSeconds), speed: within(app.settings.gif_speed, gifSpeed) };
  }

  setSeconds(seconds: number, save: boolean) {
    app.settings.gif_seconds = Math.min(gifSeconds.max, Math.max(gifSeconds.min, Math.round(seconds * 10) / 10));
    if (save) app.saveSettings();
  }

  setSpeed(speed: number, save: boolean) {
    app.settings.gif_speed = Math.min(gifSpeed.max, Math.max(gifSpeed.min, Math.round(speed * 4) / 4));
    if (save) app.saveSettings();
  }

  toggleCutout() {
    app.settings.gif_cutout = app.settings.gif_cutout !== true;
    app.saveSettings();
  }

  openPicker(target: string) {
    if (this.stage.draw.isLocked(target)) {
      toast('info', 'Quem está transmitindo não liberou GIFs para você nesta tela.');
      return;
    }
    if (!this.stage.video.frames[target]) {
      toast('info', 'Assista à transmissão para mandar um GIF nela.');
      return;
    }
    this.stage.controls.moreMenu = null;
    this.stage.filters.menuStream = null;
    this.stage.reactions.barStream = null;
    this.placing = null;
    extras.openProfileGifPicker({ target: 'screen', pick: (_url, gif) => this.pick(target, gif) });
  }

  private coolingDown(): boolean {
    if (performance.now() - this.lastSent >= screenGifCooldownMs) return false;
    toast('info', 'Espere alguns segundos para mandar outro GIF.');
    return true;
  }

  private pick(target: string, gif: GifResult) {
    if (this.coolingDown()) return;
    if (this.cover() >= 0.995) {
      this.send(target, gif, 0.5, 0.5);
      return;
    }
    const laser = this.stage.laser;
    const draw = this.stage.draw;
    if (laser.mode) {
      laser.update(laser.mode, null);
      laser.mode = null;
    }
    if (draw.mode) draw.toggleMode(draw.mode);
    this.placing = { target, gif };
    animating();
  }

  cancelPlacing() {
    this.placing = null;
    animating();
  }

  place(x: number, y: number) {
    const placing = this.placing;
    if (!placing) return;
    this.placing = null;
    this.send(placing.target, placing.gif, x, y);
  }

  private send(target: string, picked: GifResult, x: number, y: number) {
    const me = app.account.me();
    const room = app.rooms.watchRooms[target] ?? app.rooms.selected?.id;
    if (!me || !room || this.coolingDown()) return;
    this.lastSent = performance.now();
    const gif = chatGifOf(picked);
    const style = this.style();
    const at = { x: Math.round(Math.min(1, Math.max(0, x)) * 10000) / 10000, y: Math.round(Math.min(1, Math.max(0, y)) * 10000) / 10000 };
    this.spawn(target, me, gif, style, at, room);
    void invoke('room_signal', { room, payload: JSON.stringify({ type: 'stage.gif', target, gif, ...style, x: at.x, y: at.y }) }).catch(() => {});
  }

  private onScreen(target: string): boolean {
    return this.stage.video.frames[target] != null || this.stage.pip.user() === target;
  }

  private spawn(target: string, userId: string, gif: ChatGif, style: GifStyle, at: { x: number; y: number }, roomId: string) {
    const info = resolveStageUser(roomId, userId);
    if (app.rooms.sharing && target === app.account.me() && app.rooms.sharingGroup === roomId && app.settings.show_screen_annotations) {
      void invoke('screen_gif_show', {
        monitor: this.stage.share.sharingMonitor,
        user: userId,
        name: info.display_name,
        avatarVersion: info.avatar_version,
        url: gif.url,
        ...style,
        x: at.x,
        y: at.y,
        color: info.color,
        showLabel: app.settings.show_annotation_labels,
      }).catch(() => {});
    }
    if (!app.settings.show_stage_annotations || !this.onScreen(target)) return;
    const held = gifClip(gif.url, style);
    void held.value.then((clip) => {
      held.release();
      const [width, height] = clip ? [clip.width, clip.height] : [gif.width, gif.height];
      const ms = clipSpan(clip, style);
      if (width <= 0 || height <= 0) return;
      const now = Date.now();
      const kept = (this.items[target] ?? []).filter((g) => g.user_id !== userId && now - g.at < g.ms).slice(-3);
      const id = this.nextId++;
      this.items[target] = [...kept, { id, user_id: userId, display_name: info.display_name, url: gif.url, width, height, ...style, x: at.x, y: at.y, at: now, ms, plain: !clip }];
      this.scheduleSweep();
      animating();
    });
  }

  private scheduleSweep() {
    if (this.sweep) return;
    this.sweep = setTimeout(() => {
      this.sweep = null;
      const now = Date.now();
      for (const [target, list] of Object.entries(this.items)) {
        const alive = list.filter((g) => now - g.at < g.ms);
        if (alive.length === 0) delete this.items[target];
        else if (alive.length !== list.length) this.items[target] = alive;
      }
      if (Object.keys(this.items).length > 0) this.scheduleSweep();
    }, 200);
  }

  onGif(roomId: string, event: RoomEvent, me: string | null) {
    const sender = event.user_id;
    const target = event.target;
    const gif = event.gif;
    if (!sender || !target || !gif?.url || sender === me) return;
    if (!this.stage.draw.accepts(target, sender)) return;
    const within = (value: number | null | undefined, low: number, high: number, fallback: number) => (typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : fallback);
    const style = { cover: within(event.cover, 0.1, 1, 0.4), cutout: event.cutout === true, seconds: within(event.seconds, gifSeconds.min, gifSeconds.max, gifSeconds.fallback), speed: within(event.speed, gifSpeed.min, gifSpeed.max, gifSpeed.fallback) };
    this.spawn(target, sender, gif, style, { x: within(event.x, 0, 1, 0.5), y: within(event.y, 0, 1, 0.5) }, roomId);
  }

  streamStopped(uid: string) {
    delete this.items[uid];
    if (this.placing?.target === uid) this.placing = null;
  }
}
