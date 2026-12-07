// Taffy (GPUI's layout) rounds each node's location relative to its parent, so a box
// centred at a fractional offset, and everything inside it, sits on whole pixels from
// there. Chrome keeps the fraction. `use:snap` measures how far an element is from the
// whole pixel GPUI would put it on and hands the component a `translate` that moves it
// (with its contents) there; the component puts it in its own style, which Svelte
// rewrites. Pass whatever moves the element (an animation value) as `moves`.

export interface SnapParams {
  moves?: unknown;
  set: (translate: string) => void;
}

export function snap(node: HTMLElement, params: SnapParams) {
  let current = params;
  let shift = [0, 0];
  const apply = () => {
    // Never quantize to whole pixels mid-transition: let the GPU interpolate subpixels smoothly,
    // then snap once settled so resting text stays razor-sharp.
    if (typeof current.moves === 'number' && current.moves > 0.001 && current.moves < 0.999) {
      if (shift[0] !== 0 || shift[1] !== 0) {
        shift = [0, 0];
        current.set('0px 0px');
      }
      return;
    }
    const r = node.getBoundingClientRect();
    const left = r.left - shift[0];
    const top = r.top - shift[1];
    const next = [Math.round(left) - left, Math.round(top) - top];
    if (Math.abs(next[0] - shift[0]) < 0.001 && Math.abs(next[1] - shift[1]) < 0.001) return;
    shift = next;
    current.set(`${next[0]}px ${next[1]}px`);
  };
  const observer = new ResizeObserver(apply);
  observer.observe(node);
  if (node.parentElement) observer.observe(node.parentElement);
  apply();
  return {
    update(next: SnapParams) {
      current = next;
      apply();
    },
    destroy: () => observer.disconnect(),
  };
}
