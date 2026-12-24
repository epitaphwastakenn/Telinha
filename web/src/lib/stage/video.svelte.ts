import type { Channel } from '@tauri-apps/api/core';
import { extras } from '../chatExtras.svelte';
import { app } from '../state.svelte';
import { toast } from '../toasts.svelte';
import { getVideoElement } from '../ui/stage/FrameView.svelte';
import { h264Decoder, videoChannel, type Decoder, type Picture } from '../videoDecode';
import { buildCssFilter } from '../videoFilters';
import type { Stage } from './stage.svelte';
import type { Frame } from './types';

export class VideoStore {
  /** Decoded video of the streams being watched (and your own preview). */
  frames = $state.raw<Record<string, Frame>>({});
  dims = $state<Record<string, { w: number; h: number }>>({});
  stats = $state.raw<Record<string, { fps: number; mbps: number }>>({});
  shutter = $state<{ id: string; at: number } | null>(null);
  private counters: Record<string, { frames: number; bytes: number }> = {};
  private statsTimer: ReturnType<typeof setInterval> | null = null;
  private decoders: Record<string, Decoder> = {};

  constructor(private stage: Stage) {}

  private countFrame(user: string, bytes: number, frames: number) {
    const counter = (this.counters[user] ??= { frames: 0, bytes: 0 });
    counter.frames += frames;
    counter.bytes += bytes;
  }

  startStats() {
    if (this.statsTimer) return;
    this.statsTimer = setInterval(() => {
      if (app.rooms.watching.size === 0) {
        this.stopStats();
        return;
      }
      if (!app.settings.stream_stats) return;
      const rtcViewers = this.stage.watch.viewers;
      const next: Record<string, { fps: number; mbps: number }> = {};
      for (const [user, counter] of Object.entries(this.counters)) {
        if (this.frames[user] && !rtcViewers[user]) next[user] = { fps: counter.frames, mbps: (counter.bytes * 8) / 1_000_000 };
        counter.frames = 0;
        counter.bytes = 0;
      }
      const viewers = Object.entries(rtcViewers);
      if (viewers.length === 0) {
        this.stats = next;
        return;
      }
      void Promise.all(viewers.map(async ([user, viewer]) => [user, viewer, await viewer.getStats()] as const)).then((results) => {
        for (const [user, viewer, stats] of results) {
          if (!stats || rtcViewers[user] !== viewer || !this.frames[user]) continue;
          next[user] = { fps: stats.fps, mbps: stats.mbps };
          if (stats.width > 0 && stats.height > 0) this.setFrameDims(user, stats.width, stats.height);
        }
        if (this.statsTimer) this.stats = next;
      });
    }, 1000);
  }

  stopStats() {
    if (this.statsTimer) clearInterval(this.statsTimer);
    this.statsTimer = null;
    this.stats = {};
  }

  setFrameDims(user: string, w: number, h: number) {
    const old = this.dims[user];
    if (old && old.w === w && old.h === h) return;
    this.dims[user] = { w, h };
  }

  toggleStats() {
    app.settings.stream_stats = !app.settings.stream_stats;
    app.saveSettings();
  }

  async printStream(id: string) {
    const frame = this.frames[id];
    const videoEl = frame instanceof MediaStream ? getVideoElement(id) : undefined;
    const image = frame instanceof ImageBitmap ? frame : videoEl && videoEl.readyState >= 2 && videoEl.videoWidth > 0 ? videoEl : null;
    if (!image) {
      toast('info', 'Ainda não há imagem para capturar.');
      return;
    }
    const [width, height] = image instanceof ImageBitmap ? [image.width, image.height] : [image.videoWidth, image.videoHeight];
    const canvas = new OffscreenCanvas(width, height);
    const cctx = canvas.getContext('2d');
    if (cctx) {
      const cssFilter = buildCssFilter(this.stage.filters.of(id));
      if (cssFilter) cctx.filter = cssFilter;
      cctx.drawImage(image, 0, 0);
    }
    this.shutter = { id, at: performance.now() };
    const blob = await canvas.convertToBlob({ type: 'image/png' });
    const copied = await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]).then(() => true, () => false);
    if (app.chat.activeRoom() && app.rooms.chatWritable()) {
      extras.attachBytes(new Uint8Array(await blob.arrayBuffer()), 'print da transmissão');
      toast('success', 'Print pronto para enviar no chat.');
    } else toast(copied ? 'success' : 'error', copied ? 'Print copiado. Cole com Ctrl+V.' : 'Não foi possível copiar o print.');
  }

  /** Shows `frame` on the tile of `user`, freeing the one it replaces. */
  setFrame(user: string, frame: Frame) {
    const old = this.frames[user];
    this.frames = { ...this.frames, [user]: frame };
    if (old instanceof ImageBitmap && old !== frame) old.close();
    app.rooms.framesLive = true;
  }

  removeFrame(user: string) {
    const old = this.frames[user];
    if (old === undefined) return;
    const { [user]: _gone, ...rest } = this.frames;
    this.frames = rest;
    if (old instanceof ImageBitmap) old.close();
    app.rooms.framesLive = Object.keys(rest).length > 0;
  }

  clear() {
    for (const frame of Object.values(this.frames)) if (frame instanceof ImageBitmap) frame.close();
    this.frames = {};
    app.rooms.framesLive = false;
  }

  /** The channel Rust sends your own preview through: H.264 access units, decoded here
   *  with WebCodecs. */
  frameChannel(user: string): Channel<ArrayBuffer> {
    this.decoders[user]?.close();
    const show = (picture: Picture) => {
      if (app.rooms.watching.has(user)) this.setFrame(user, picture);
      else if (picture instanceof ImageBitmap) picture.close();
    };
    const decoder = h264Decoder(user, show, () => this.countFrame(user, 0, 1));
    this.decoders[user] = decoder;
    this.startStats();
    return videoChannel((data) => {
      if (!app.rooms.watching.has(user)) return;
      this.countFrame(user, data.byteLength, 0);
      decoder.push(data);
    });
  }

  dropDecoder(user: string) {
    this.decoders[user]?.close();
    delete this.decoders[user];
  }
}
