// Port of `Slider` from crates/app/src/ui/motion.rs: a highlight that springs to the
// selected item of a list or a row of tabs. Its front edge is stiffer than its back one,
// so it stretches on the way, overshoots and snaps back together.
//
// Where the item is comes from the DOM (GPUI's `Probe`s): the component measures the
// selected element against the list and hands `[left, right, top, bottom]` to `step`.

import { spring } from './anim.svelte';

/** How bouncy the highlights are: under 1 they overshoot and settle back. */
export const SLIDER_DAMPING = 0.58;

interface Edge {
  at: number;
  speed: number;
}

/** Springs a pair of opposite edges towards `to`, the one in front of the move at `leading`
 *  stiffness and the one behind at `trailing`. */
function springPair(low: Edge, high: Edge, to0: number, to1: number, leading: number, trailing: number, dt: number, motion: number | null) {
  const forward = to0 + to1 > low.at + high.at;
  const [lowK, highK] = forward ? [trailing, leading] : [leading, trailing];
  [low.at, low.speed] = spring(low.at, low.speed, to0, lowK, SLIDER_DAMPING, dt, motion);
  [high.at, high.speed] = spring(high.at, high.speed, to1, highK, SLIDER_DAMPING, dt, motion);
}

export class Slider {
  /** Where the highlight's left, right, top and bottom have got to, relative to the list
   *  (null with nothing selected). */
  place = $state<[number, number, number, number] | null>(null);
  private edges: [Edge, Edge, Edge, Edge] | null = null;

  /** Springs the highlight towards `to` (`[left, right, top, bottom]` of the selected item,
   *  or null when none is), its front edges at `leading` stiffness and its back edges at
   *  `trailing`. */
  step(dt: number, motion: number | null, leading: number, trailing: number, to: [number, number, number, number] | null) {
    if (!to) {
      this.edges = null;
      if (this.place) this.place = null;
      return;
    }
    if (!this.edges) {
      // Nothing to slide from: it appears in place.
      this.edges = to.map((at) => ({ at, speed: 0 })) as [Edge, Edge, Edge, Edge];
    } else {
      const [left, right, top, bottom] = this.edges;
      springPair(left, right, to[0], to[1], leading, trailing, dt, motion);
      springPair(top, bottom, to[2], to[3], leading, trailing, dt, motion);
    }
    const next: [number, number, number, number] = [
      this.edges[0].at, this.edges[1].at, this.edges[2].at, this.edges[3].at,
    ];
    const was = this.place;
    if (!was || was.some((v, i) => v !== next[i])) this.place = next;
  }

  /** CSS of the box where the highlight has got to, placed on the GPU compositor in the list. */
  get css(): string | null {
    const p = this.place;
    if (!p) return null;
    const [left, right, top, bottom] = p;
    return `position:absolute;left:0;top:0;transform:translate3d(${left}px,${top}px,0);width:${Math.max(right - left, 0)}px;height:${Math.max(bottom - top, 0)}px;will-change:transform;`;
  }
}
