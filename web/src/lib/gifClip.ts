import { invoke } from './api';
import { cutBackdrop, solidBackdrop } from './gifCutout';
import { app } from './state.svelte';

export interface GifClip {
  width: number;
  height: number;
  frames: ImageBitmap[];
  ends: number[];
  ms: number;
  cut: boolean;
}

export interface GifStyle {
  cover: number;
  cutout: boolean;
  seconds: number;
  speed: number;
}

export const gifSeconds = { min: 0.5, max: 5, fallback: 5 };
export const gifSpeed = { min: 0.25, max: 3, fallback: 1 };

const clipPixelBudget = () => (app.layout.mobile ? 3_500_000 : 12_000_000);
const clipsKept = () => (app.layout.mobile ? 2 : 4);
const clips = new Map<string, Promise<GifClip | null>>();

export function clipLimit(style: GifStyle): number {
  return Math.min(15, Math.max(1, Math.ceil(style.seconds * style.speed))) * 1000;
}

export function clipSpan(clip: GifClip | null, style: GifStyle): number {
  const most = style.seconds * 1000;
  if (!clip) return most;
  if (clip.frames.length <= 1) return Math.min(most, 3000);
  return Math.min(most, Math.max(100, clip.ms / style.speed));
}

async function decodeClip(url: string, cutout: boolean, limit: number): Promise<GifClip | null> {
  if (typeof ImageDecoder === 'undefined') return null;
  const data = await invoke<ArrayBuffer>('gif_bytes', { url });
  const head = new Uint8Array(data.slice(0, 4));
  const type = head[0] === 0x47 && head[1] === 0x49 && head[2] === 0x46 ? 'image/gif' : 'image/webp';
  const decoder = new ImageDecoder({ data, type, preferAnimation: true });
  try {
    await decoder.tracks.ready;
    await decoder.completed;
    const track = decoder.tracks.selectedTrack;
    if (!track || track.frameCount <= 0) return null;
    const frames: ImageBitmap[] = [];
    const raws: ImageData[] = [];
    const ends: number[] = [];
    const canvas = cutout ? new OffscreenCanvas(1, 1) : null;
    const ctx = canvas?.getContext('2d', { willReadFrequently: true }) ?? null;
    let step = 1;
    let total = 0;
    for (let i = 0; i < track.frameCount && total < limit; i++) {
      const decoded = await decoder.decode({ frameIndex: i }).catch(() => null);
      if (!decoded) break;
      const { image } = decoded;
      const raw = (image.duration ?? 0) / 1000;
      const delay = track.frameCount === 1 ? 3000 : raw <= 10 ? 100 : raw;
      if (i === 0) {
        const expected = Math.min(track.frameCount, Math.ceil(limit / delay));
        step = Math.max(1, Math.ceil((expected * image.displayWidth * image.displayHeight) / clipPixelBudget()));
        if (canvas) [canvas.width, canvas.height] = [image.displayWidth, image.displayHeight];
      }
      total += delay;
      if (i % step !== 0) ends[ends.length - 1] = total;
      else {
        if (canvas && ctx) {
          ctx.clearRect(0, 0, canvas.width, canvas.height);
          ctx.drawImage(image, 0, 0);
          raws.push(ctx.getImageData(0, 0, canvas.width, canvas.height));
        } else frames.push(await createImageBitmap(image));
        ends.push(total);
      }
      image.close();
    }
    const color = raws.length > 0 ? solidBackdrop(raws) : null;
    for (const raw of raws) {
      if (color) {
        cutBackdrop(raw, color);
        await new Promise((next) => setTimeout(next));
      }
      frames.push(await createImageBitmap(raw));
    }
    const first = frames[0];
    if (!first) return null;
    return { width: first.width, height: first.height, frames, ends, ms: Math.min(total, limit), cut: color != null };
  } finally {
    decoder.close();
  }
}

function evict(key: string) {
  const old = clips.get(key);
  clips.delete(key);
  void old?.then((loaded) => {
    if (loaded) setTimeout(() => { for (const f of loaded.frames) f.close(); }, gifSeconds.max * 1000 + 1500);
  });
}

export function gifClip(url: string, style: GifStyle): Promise<GifClip | null> {
  const limit = clipLimit(style);
  const key = `${style.cutout ? 1 : 0}|${limit}|${url}`;
  let clip = clips.get(key);
  if (!clip) {
    clip = decodeClip(url, style.cutout, limit).catch(() => null);
    clips.set(key, clip);
    void clip.then((loaded) => {
      if (!loaded && clips.get(key) === clip) clips.delete(key);
    });
    while (clips.size > clipsKept()) evict(clips.keys().next().value as string);
  }
  return clip;
}

export function clipFrameAt(clip: GifClip, ms: number): number {
  let index = 0;
  while (index < clip.ends.length - 1 && clip.ends[index] <= ms) index++;
  return index;
}
