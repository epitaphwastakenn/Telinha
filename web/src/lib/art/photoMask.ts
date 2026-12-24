export interface PhotoMask {
  id: number;
  image: OffscreenCanvas | null;
}

const side = 32;
const maskSide = 128;
const mostFrames = 240;
const solidMask: PhotoMask = { id: 0, image: null };
const known = new Map<string, Promise<PhotoMask | null>>();
const knownLimit = 1000;
let nextId = 1;

export function solidDisc(data: Uint8ClampedArray, width: number): boolean {
  const center = (width - 1) / 2;
  const reach = (width / 2 - 1) ** 2;
  for (let y = 0; y < width; y++) {
    for (let x = 0; x < width; x++) {
      if ((x - center) ** 2 + (y - center) ** 2 < reach && data[(y * width + x) * 4 + 3] < 250) return false;
    }
  }
  return true;
}

function covered(picture: ImageBitmap | VideoFrame, size: number): OffscreenCanvasRenderingContext2D {
  const ctx = new OffscreenCanvas(size, size).getContext('2d', { willReadFrequently: size === side })!;
  const [width, height] = 'width' in picture ? [picture.width, picture.height] : [picture.displayWidth, picture.displayHeight];
  const scale = size / Math.min(width, height);
  const [w, h] = [width * scale, height * scale];
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(picture, (size - w) / 2, (size - h) / 2, w, h);
  return ctx;
}

function solid(picture: ImageBitmap | VideoFrame): boolean {
  return solidDisc(covered(picture, side).getImageData(0, 0, side, side).data, side);
}

async function alwaysSolid(blob: Blob): Promise<boolean> {
  if (typeof ImageDecoder === 'undefined') return false;
  const decoder = new ImageDecoder({ data: blob.stream(), type: blob.type });
  try {
    await decoder.completed;
    const frames = decoder.tracks.selectedTrack?.frameCount ?? 0;
    if (!frames || frames > mostFrames) return false;
    for (let frameIndex = 0; frameIndex < frames; frameIndex++) {
      const { image } = await decoder.decode({ frameIndex });
      const opaque = solid(image);
      image.close();
      if (!opaque) return false;
    }
    return true;
  } catch {
    return false;
  } finally {
    decoder.close();
  }
}

async function make(url: string, animated: (url: string) => Promise<boolean>): Promise<PhotoMask | null> {
  try {
    const response = await fetch(url);
    if (!response.ok) return null;
    const blob = await response.blob();
    const bitmap = await createImageBitmap(blob);
    try {
      if (await animated(url)) return solid(bitmap) && (await alwaysSolid(blob)) ? solidMask : null;
      if (solid(bitmap)) return solidMask;
      const ctx = covered(bitmap, maskSide);
      ctx.globalCompositeOperation = 'destination-in';
      ctx.beginPath();
      ctx.arc(maskSide / 2, maskSide / 2, maskSide / 2, 0, Math.PI * 2);
      ctx.fill();
      return { id: nextId++, image: ctx.canvas };
    } finally {
      bitmap.close();
    }
  } catch {
    return null;
  }
}

export function photoMask(url: string, animated: (url: string) => Promise<boolean>): Promise<PhotoMask | null> {
  let answer = known.get(url);
  if (!answer) {
    if (known.size >= knownLimit) known.clear();
    answer = make(url, animated);
    known.set(url, answer);
  }
  return answer;
}
