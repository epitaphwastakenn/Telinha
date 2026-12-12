// The phone has no native file dialog for Rust to open: the web view's own picker (the
// system's photo and file chooser), through a file input. Resolves with nothing when the
// person backs out of it.

import { app } from './state.svelte';

export function pickFiles(accept: string, multiple = false): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = accept;
    input.multiple = multiple;
    input.style.display = 'none';
    const done = (files: File[]) => {
      input.remove();
      resolve(files);
    };
    input.addEventListener('change', () => done([...(input.files ?? [])]), { once: true });
    input.addEventListener('cancel', () => done([]), { once: true });
    document.body.append(input);
    input.click();
  });
}

export type BinaryBody = Uint8Array | { b64: string };

const b64Chunk = 32768;

export function encodeBinaryBody(bytes: Uint8Array, mobile: boolean): BinaryBody {
  if (!mobile) return bytes;
  const parts: string[] = [];
  for (let i = 0; i < bytes.length; i += b64Chunk) parts.push(String.fromCharCode(...bytes.subarray(i, i + b64Chunk)));
  return { b64: btoa(parts.join('')) };
}

const shrinkFrom = 350_000;
const shrinkHeavy = 1_200_000;
const shrinkSide = 1920;

async function isAnimatedWebp(file: File): Promise<boolean> {
  const head = new Uint8Array(await file.slice(0, 64 * 1024).arrayBuffer());
  for (let i = 12; i + 4 <= head.length; i++) {
    if (head[i] === 0x41 && head[i + 1] === 0x4e && head[i + 2] === 0x49 && head[i + 3] === 0x4d) return true;
  }
  return false;
}

function canvasOf(width: number, height: number): OffscreenCanvas | HTMLCanvasElement {
  return typeof OffscreenCanvas !== 'undefined' ? new OffscreenCanvas(width, height) : Object.assign(document.createElement('canvas'), { width, height });
}

function hasAlpha(bitmap: ImageBitmap): boolean {
  const scale = Math.min(1, 256 / Math.max(bitmap.width, bitmap.height));
  const width = Math.max(1, Math.round(bitmap.width * scale));
  const height = Math.max(1, Math.round(bitmap.height * scale));
  const context = canvasOf(width, height).getContext('2d') as OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D | null;
  if (!context) return true;
  context.drawImage(bitmap, 0, 0, width, height);
  const data = context.getImageData(0, 0, width, height).data;
  for (let i = 3; i < data.length; i += 4) if (data[i] < 255) return true;
  return false;
}

async function toBlob(canvas: OffscreenCanvas | HTMLCanvasElement, type: string, quality?: number): Promise<Blob | null> {
  if ('convertToBlob' in canvas) return canvas.convertToBlob({ type, quality }).catch(() => null);
  return new Promise((resolve) => canvas.toBlob(resolve, type, quality));
}

async function shrunk(file: File): Promise<Uint8Array | null> {
  if (file.size <= shrinkFrom || !file.type.startsWith('image/') || file.type === 'image/gif') return null;
  if (file.type === 'image/svg+xml') return null;
  if (file.type === 'image/webp' && (await isAnimatedWebp(file))) return null;
  const bitmap = await createImageBitmap(file).catch(() => null);
  if (!bitmap) return null;
  try {
    const side = Math.max(bitmap.width, bitmap.height);
    if (side <= shrinkSide && file.size <= shrinkHeavy) return null;
    const scale = Math.min(1, shrinkSide / side);
    const width = Math.max(1, Math.round(bitmap.width * scale));
    const height = Math.max(1, Math.round(bitmap.height * scale));
    const canvas = canvasOf(width, height);
    const context = canvas.getContext('2d') as OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D | null;
    if (!context) return null;
    context.drawImage(bitmap, 0, 0, width, height);
    const transparent = (file.type === 'image/png' || file.type === 'image/webp') && hasAlpha(bitmap);
    let best = transparent ? null : await toBlob(canvas, 'image/jpeg', 0.88);
    if (transparent || file.type === 'image/png') {
      const lossless = await toBlob(canvas, 'image/png');
      if (lossless && (!best || lossless.size < best.size)) best = lossless;
    }
    if (!best || best.size >= file.size) return null;
    return new Uint8Array(await best.arrayBuffer());
  } finally {
    bitmap.close();
  }
}

/** The bytes of a picked file, as the byte-taking commands want them. */
export async function bytesOf(file: File): Promise<BinaryBody> {
  if (!app.layout.mobile) return new Uint8Array(await file.arrayBuffer());
  const small = await shrunk(file).catch(() => null);
  return encodeBinaryBody(small ?? new Uint8Array(await file.arrayBuffer()), true);
}
