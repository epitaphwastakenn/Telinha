// Animated pictures (chat GIFs, animated avatars and banners, the animated background, the
// image viewer) hold still while the window is in the background and play on when it
// comes back (`paused` / `play_time` in ui/anim.rs). Where the web view has the CSS
// `image-animation`, it pauses them on the frame they show. Elsewhere an `<img>` cannot be
// paused, so each animated one that is on screen is hidden behind a canvas holding its
// first frame (the one `drawImage` of an `<img>` draws); coming back, the canvas
// goes and the picture plays again. Nothing else changes: the pictures stay ordinary
// `<img>` tags, and still ones are never touched.

import { app } from './state.svelte';

/** Where `<img>` tags that are held still are hidden. */
const STYLE = 'img[data-still]{display:none!important}:root[data-away] img{image-animation:paused}';

let away = false;
/** The animated pictures held still, each with the canvas standing in for it. */
const held = new Map<HTMLImageElement, HTMLCanvasElement>();
let watcher: MutationObserver | null = null;
let rescan = 0;
/** What is known of an address: whether the picture it holds is animated. */
const known = new Map<string, Promise<boolean>>();

/** The longest side a held frame is drawn at, in pixels. */
const FRAME_MAX = 2048;

function styled() {
  if (document.getElementById('still-when-away')) return;
  const style = document.createElement('style');
  style.id = 'still-when-away';
  style.textContent = STYLE;
  document.head.append(style);
}

/** The window went to the background (`true`) or came back. */
export function setAway(on: boolean) {
  if (on && app.layout.mobile) return;
  if (on === away) return;
  away = on;
  if (on) styled();
  if (CSS.supports('image-animation', 'paused')) {
    document.documentElement.toggleAttribute('data-away', on);
    return;
  }
  if (on) {
    scan(document.body);
    watcher = new MutationObserver(changed);
    watcher.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['src'] });
    // A mouse wheel scrolls a window that is not in front, bringing other pictures in view.
    document.addEventListener('scroll', scrolled, { capture: true, passive: true });
    document.addEventListener('contentvisibilityautostatechange', scrolled, { capture: true });
  } else {
    watcher?.disconnect();
    watcher = null;
    document.removeEventListener('scroll', scrolled, { capture: true });
    document.removeEventListener('contentvisibilityautostatechange', scrolled, { capture: true });
    cancelAnimationFrame(rescan);
    for (const img of [...held.keys()]) release(img);
  }
}

function scrolled() {
  cancelAnimationFrame(rescan);
  rescan = requestAnimationFrame(() => away && scan(document.body));
}

function scan(root: ParentNode) {
  for (const img of root.querySelectorAll('img')) void consider(img);
}

function changed(records: MutationRecord[]) {
  for (const record of records) {
    if (record.type === 'attributes') {
      const img = record.target;
      if (!(img instanceof HTMLImageElement)) continue;
      // A held picture that was given another address plays that one.
      if (held.has(img)) release(img);
      void consider(img);
      continue;
    }
    for (const node of record.addedNodes) {
      if (node instanceof HTMLImageElement) void consider(node);
      else if (node instanceof HTMLElement) scan(node);
    }
  }
  // Pictures taken out of the page leave their canvas behind.
  for (const img of [...held.keys()]) if (!img.isConnected) release(img);
}

/** In (or near) the window: pictures far out of view are held when they scroll in. */
function near(img: HTMLImageElement): boolean {
  if (!img.checkVisibility({ contentVisibilityAuto: true })) return false;
  const r = img.getBoundingClientRect();
  if (r.width === 0 || r.height === 0) return false;
  const margin = window.innerHeight;
  return r.bottom > -margin && r.top < window.innerHeight + margin && r.right > 0 && r.left < window.innerWidth;
}

/** Whether the picture at `url` is animated, read from its first bytes. */
export function isAnimated(url: string): Promise<boolean> {
  let answer = known.get(url);
  if (!answer) {
    if (known.size > 2000) known.clear();
    answer = sniff(url);
    known.set(url, answer);
  }
  return answer;
}

async function sniff(url: string): Promise<boolean> {
  try {
    const response = await fetch(url, { headers: { Range: 'bytes=0-4095' } });
    const reader = response.body?.getReader();
    if (!reader) return false;
    // Enough to tell: a PNG's animation header comes before its pixels.
    let head = new Uint8Array(0);
    while (head.length < 4096) {
      const { done, value } = await reader.read();
      if (done || !value) break;
      const joined = new Uint8Array(Math.min(head.length + value.length, 4096));
      joined.set(head);
      joined.set(value.subarray(0, joined.length - head.length), head.length);
      head = joined;
    }
    void reader.cancel().catch(() => {});
    return animatedBytes(head);
  } catch {
    // Not readable from here (another site's picture): going by the address.
    return /\.(gif|apng|webp)(?:[?#]|$)/i.test(url);
  }
}

function animatedBytes(b: Uint8Array): boolean {
  const text = (at: number, length: number) => String.fromCharCode(...b.subarray(at, at + length));
  if (text(0, 4) === 'GIF8') return true;
  if (text(8, 4) === 'WEBP') {
    // VP8X's flags say it has an animation.
    return text(12, 4) === 'VP8X' && ((b[20] ?? 0) & 0x02) !== 0;
  }
  if (b[0] === 0x89 && text(1, 3) === 'PNG') {
    const view = new DataView(b.buffer, b.byteOffset, b.byteLength);
    let at = 8;
    while (at + 8 <= b.length) {
      const kind = text(at + 4, 4);
      if (kind === 'acTL') return true;
      if (kind === 'IDAT') return false;
      at += 12 + view.getUint32(at);
    }
  }
  return false;
}

async function consider(img: HTMLImageElement) {
  if (held.has(img) || !img.isConnected || !away) return;
  const url = img.currentSrc || img.src;
  // The app's own pictures and the live video frames never animate.
  if (!url || !/^https?:/i.test(url) || url.startsWith(location.origin + '/')) return;
  // Pictures that say so (the backdrop's, the chat's) are not read to find out.
  const said = img.dataset.animated;
  if (said === 'false' || !near(img)) return;
  if (said !== 'true' && !(await isAnimated(url))) return;
  if (!away || held.has(img) || !img.isConnected || (img.currentSrc || img.src) !== url) return;
  if (!img.complete || img.naturalWidth === 0) {
    // Still loading: held as soon as its first frame is there.
    img.addEventListener('load', () => void consider(img), { once: true });
    return;
  }
  hold(img);
}

const copied = [
  'position', 'inset', 'top', 'right', 'bottom', 'left', 'width', 'height', 'max-width', 'max-height', 'min-width',
  'min-height', 'margin', 'border-radius', 'object-fit', 'object-position', 'opacity', 'transform', 'z-index',
  'display', 'flex-shrink', 'vertical-align',
];

function hold(img: HTMLImageElement) {
  const [w, h] = [img.naturalWidth, img.naturalHeight];
  const rect = img.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  const shown = Math.max(Math.ceil(rect.width * dpr), Math.ceil(rect.height * dpr * (w / Math.max(h, 1))), 1);
  const scale = Math.min(1, FRAME_MAX / Math.max(w, h), shown / w);
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(w * scale));
  canvas.height = Math.max(1, Math.round(h * scale));
  try {
    canvas.getContext('2d')?.drawImage(img, 0, 0, canvas.width, canvas.height);
  } catch {
    return;
  }
  // The canvas takes the picture's place and looks (sizes, fit, corners) as they are now.
  const computed = getComputedStyle(img);
  for (const name of copied) canvas.style.setProperty(name, computed.getPropertyValue(name));
  canvas.style.setProperty('animation', 'none');
  canvas.style.setProperty('transition', 'none');
  canvas.style.setProperty('pointer-events', 'none');
  img.after(canvas);
  img.setAttribute('data-still', '');
  held.set(img, canvas);
}

function release(img: HTMLImageElement) {
  held.get(img)?.remove();
  held.delete(img);
  img.removeAttribute('data-still');
}
