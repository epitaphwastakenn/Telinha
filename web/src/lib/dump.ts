// Development aid: with TELINHA_DUMP set, the text on screen (each element whose own
// text is not empty) is written to port.log with its box and font, a few seconds after
// the given delay, to compare positions with the GPUI app's pixels.
import { invoke } from './api';

export async function maybeDump() {
  const flag = await invoke<string | null>('debug_dump').catch(() => null);
  if (!flag) return;
  const delay = Number(flag) || 8000;
  setTimeout(() => {
    const rows: string[] = [];
    for (const el of document.querySelectorAll<HTMLElement>('body *')) {
      const own = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent ?? '').join('').trim();
      if (!own) continue;
      const r = el.getBoundingClientRect();
      if (r.width === 0 || r.bottom < 0 || r.top > innerHeight) continue;
      const range = document.createRange();
      range.selectNodeContents(el);
      const t = range.getBoundingClientRect();
      const s = getComputedStyle(el);
      rows.push(`${own.slice(0, 30)}|box ${r.x.toFixed(2)},${r.y.toFixed(2)},${r.width.toFixed(2)}x${r.height.toFixed(2)}|text ${t.y.toFixed(2)}-${t.bottom.toFixed(2)}|${s.fontFamily.split(',')[0]} ${s.fontSize} ${s.fontWeight} lh ${s.lineHeight}`);
    }
    void invoke('log', { line: 'DUMP\n' + rows.join('\n') });
  }, delay);
}
