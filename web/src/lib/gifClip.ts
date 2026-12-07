import { invoke } from './api';

export interface GifClip {
  width: number;
  height: number;
  frames: ImageBitmap[];
  ends: number[];
  ms: number;
}

export const clipMaxMs = 5000;
const clipPixelBudget = 12_000_000;
const clipsKept = 4;
const clips = new Map<string, Promise<GifClip | null>>();

async function decodeClip(url: string): Promise<GifClip | null> {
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
    const ends: number[] = [];
    let step = 1;
    let total = 0;
    for (let i = 0; i < track.frameCount && total < clipMaxMs; i++) {
      const decoded = await decoder.decode({ frameIndex: i }).catch(() => null);
      if (!decoded) break;
      const { image } = decoded;
      const raw = (image.duration ?? 0) / 1000;
      const delay = track.frameCount === 1 ? 3000 : raw <= 10 ? 100 : raw;
      if (i === 0) {
        const expected = Math.min(track.frameCount, Math.ceil(clipMaxMs / delay));
        step = Math.max(1, Math.ceil((expected * image.displayWidth * image.displayHeight) / clipPixelBudget));
      }
      total += delay;
      if (i % step === 0) {
        frames.push(await createImageBitmap(image));
        ends.push(total);
      } else ends[ends.length - 1] = total;
      image.close();
    }
    const first = frames[0];
    if (!first) return null;
    return { width: first.width, height: first.height, frames, ends, ms: Math.min(total, clipMaxMs) };
  } finally {
    decoder.close();
  }
}

export function gifClip(url: string): Promise<GifClip | null> {
  let clip = clips.get(url);
  if (!clip) {
    clip = decodeClip(url).catch(() => null);
    clips.set(url, clip);
    void clip.then((loaded) => {
      if (!loaded && clips.get(url) === clip) clips.delete(url);
    });
    if (clips.size > clipsKept) clips.delete(clips.keys().next().value as string);
  }
  return clip;
}

export function clipFrameAt(clip: GifClip, ms: number): number {
  let index = 0;
  while (index < clip.ends.length - 1 && clip.ends[index] <= ms) index++;
  return index;
}
