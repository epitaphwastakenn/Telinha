// GPUI's tooltips: shown 500 ms after the mouse rests on an element, just below and
// right of where it was then (flipped at the window's edges), gone when it leaves. As in
// GPUI, what counts is the mouse being within the element's bounds: something opening
// over it (a dialog it opened) does not take the tooltip away.

const SHOW_DELAY = 500;

class TooltipState {
  text = $state('');
  keys = $state<string | null>(null);
  x = $state(0);
  y = $state(0);
  shown = $state(false);
  owner: HTMLElement | null = null;
}

export const tooltip = new TooltipState();

let mouse = { x: 0, y: 0 };
const within = (node: HTMLElement) => {
  const r = node.getBoundingClientRect();
  return mouse.x >= r.left && mouse.x < r.right && mouse.y >= r.top && mouse.y < r.bottom;
};
addEventListener(
  'pointermove',
  (e) => {
    mouse = { x: e.clientX, y: e.clientY };
    if (tooltip.owner && !within(tooltip.owner)) {
      tooltip.shown = false;
      tooltip.owner = null;
    }
  },
  { capture: true, passive: true },
);
// A press hides it, as GPUI's redraw on click does; with the mouse still on the element,
// it comes back after the same delay (over a dialog the click opened, too).
addEventListener('pointerdown', () => (tooltip.shown = false), { capture: true });

export interface TipOptions {
  text: string;
  keys?: string | null;
}

/** `use:tip={'Texto'}` or `use:tip={{ text, keys }}`. */
export function tip(node: HTMLElement, options: string | TipOptions | null) {
  let opts = normalize(options);
  let timer = 0;
  // Only for a mouse: a finger has nothing to rest on things with.
  const enter = (e: PointerEvent) => {
    clearTimeout(timer);
    if (!opts || e.pointerType !== 'mouse') return;
    tooltip.owner = node;
    timer = window.setTimeout(() => {
      if (!opts || tooltip.owner !== node) return;
      tooltip.owner = node;
      tooltip.text = opts.text;
      tooltip.keys = opts.keys || null;
      tooltip.x = mouse.x;
      tooltip.y = mouse.y;
      tooltip.shown = true;
    }, SHOW_DELAY);
  };
  // Covered rather than left: the mouse is still on it.
  const leave = (e?: PointerEvent) => {
    if (e) mouse = { x: e.clientX, y: e.clientY };
    if (e && within(node)) return;
    clearTimeout(timer);
    if (tooltip.owner === node) tooltip.shown = false;
  };
  node.addEventListener('pointerenter', enter);
  node.addEventListener('pointerleave', leave);
  node.addEventListener('pointerdown', enter);
  return {
    update(next: string | TipOptions | null) {
      opts = normalize(next);
      if (tooltip.owner === node && tooltip.shown && opts) {
        tooltip.text = opts.text;
        tooltip.keys = opts.keys || null;
      }
    },
    destroy() {
      leave();
      node.removeEventListener('pointerenter', enter);
      node.removeEventListener('pointerleave', leave);
      node.removeEventListener('pointerdown', enter);
    },
  };
}

function normalize(options: string | TipOptions | null): TipOptions | null {
  if (!options) return null;
  return typeof options === 'string' ? { text: options } : options;
}
