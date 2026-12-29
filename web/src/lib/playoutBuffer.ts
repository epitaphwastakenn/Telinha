export interface PlayoutSample {
  at: number;
  received: number;
  lost: number;
  nacks: number;
  freezes: number;
  rtt: number;
}

const baseMs = 50;
const marginMs = 40;
const mostMs = 300;
const calmMs = 60_000;

export class PlayoutBuffer {
  target = baseMs;
  private prev: PlayoutSample | null = null;
  private troubledAt = -Infinity;

  reset() {
    this.prev = null;
  }

  next(sample: PlayoutSample): number {
    const prev = this.prev;
    this.prev = sample;
    if (!prev) return this.target;
    const [nacks, lost, freezes] = [sample.nacks - prev.nacks, sample.lost - prev.lost, sample.freezes - prev.freezes];
    if (nacks > 0 || lost > 0) {
      const needed = Math.round((sample.rtt * 1000 + marginMs) / 10) * 10;
      const wanted = Math.min(mostMs, Math.max(baseMs + 30, needed, freezes > 0 ? this.target + 40 : 0));
      if (wanted > this.target) this.target = wanted;
      this.troubledAt = sample.at;
    } else if (this.target > baseMs && sample.at - this.troubledAt >= calmMs) {
      this.target = Math.max(baseMs, this.target - 30);
      this.troubledAt = sample.at - calmMs / 2;
    }
    return this.target;
  }
}
