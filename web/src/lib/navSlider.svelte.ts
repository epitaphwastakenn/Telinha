// A `Slider` (the springy highlight of the dialogs' navigation columns) wired to the DOM:
// `use:nav.origin` on the list, `use:nav.select={on}` on each item (the selected one is the
// target). It measures the selected item against the list when the selection or sizes change and springs the
// highlight there at 1100/420 stiffness (`settings_nav.step(dt, m, 1100., 420.)`).

import { animating, onFrame } from './anim.svelte';
import { motionSpeed } from './theme';
import { app } from './state.svelte';
import { Slider } from './slider.svelte';

export class NavSlider {
  slider = new Slider();
  private list: HTMLElement | null = null;
  private target: HTMLElement | null = null;
  private watch: ResizeObserver | null = null;
  private rect: [number, number, number, number] | null = null;

  constructor(private leading = 1100, private trailing = 420) {
    onFrame((dt) => this.step(dt));
  }

  /** `use:nav.origin` — the list the highlight lives in (give it `position: relative`). */
  origin = (node: HTMLElement) => {
    this.list = node;
    this.watch = new ResizeObserver(() => this.remeasure());
    this.watch.observe(node);
    if (this.target) this.watch.observe(this.target);
    this.remeasure();
    return {
      destroy: () => {
        if (this.list === node) this.list = null;
        this.watch?.disconnect();
        this.watch = null;
        this.remeasure();
      },
    };
  };

  /** `use:nav.select={on}` — marks the selected item. */
  select = (node: HTMLElement, on: boolean) => {
    const apply = (selected: boolean) => {
      if (selected) {
        this.target = node;
        this.watch?.observe(node);
      } else if (this.target === node) {
        this.target = null;
      }
      this.remeasure();
    };
    apply(on);
    return {
      update: apply,
      destroy: () => {
        if (this.target === node) this.target = null;
        this.remeasure();
      },
    };
  };

  private remeasure() {
    this.rect = this.measure();
    animating();
  }

  /** Where the selected item is, relative to the list: [left, right, top, bottom]. */
  private measure(): [number, number, number, number] | null {
    const list = this.list;
    const item = this.target;
    if (!list || !item || item.offsetParent !== list) return null;
    const left = item.offsetLeft;
    const top = item.offsetTop;
    return [left, left + item.offsetWidth, top, top + item.offsetHeight];
  }

  private step(dt: number) {
    if (!this.list && !this.slider.place) return;
    this.slider.step(dt, motionSpeed(app.settings), this.leading, this.trailing, this.rect);
  }
}
