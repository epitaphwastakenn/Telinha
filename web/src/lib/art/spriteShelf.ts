interface Slot<T> {
  key: string;
  wide: number;
  tall: number;
  across: number;
  down: number;
  hue: number;
  used: number;
  value: T;
}

const settled = 1000;

export class SpriteShelf<T> {
  pixels = 0;
  count = 0;
  private families = new Map<string, Slot<T>[]>();
  private pixelLimit: number;
  private countLimit: number;
  private discard: (value: T) => void;

  constructor(pixelLimit: number, countLimit: number, discard: (value: T) => void) {
    this.pixelLimit = pixelLimit;
    this.countLimit = countLimit;
    this.discard = discard;
  }

  find(key: string, wide: number, tall: number, across: number, down: number, hue: number, now: number): T | undefined {
    const family = this.families.get(key);
    if (!family) return undefined;
    for (let i = 0; i < family.length; i++) {
      const slot = family[i];
      if (slot.wide !== wide || slot.tall !== tall || slot.across !== across || slot.down !== down || slot.hue !== hue) continue;
      slot.used = now;
      return slot.value;
    }
    return undefined;
  }

  keep(key: string, wide: number, tall: number, across: number, down: number, hue: number, now: number, value: T) {
    const family = this.families.get(key);
    const slot = { key, wide, tall, across, down, hue, used: now, value };
    if (family) family.push(slot);
    else this.families.set(key, [slot]);
    this.pixels += across * down;
    this.count++;
    if (this.pixels <= this.pixelLimit && this.count <= this.countLimit) return;
    this.shrink(this.pixelLimit, this.countLimit, now - settled);
    this.shrink(this.pixelLimit * 2, this.countLimit * 2, now);
  }

  trim(pixels: number, before: number) {
    for (const value of this.shrink(pixels, 0, before)) this.discard(value);
  }

  private shrink(pixels: number, count: number, before: number): T[] {
    const gone: T[] = [];
    if (this.pixels <= pixels && this.count <= count) return gone;
    const idle: Slot<T>[] = [];
    for (const family of this.families.values()) for (const slot of family) if (slot.used < before) idle.push(slot);
    idle.sort((a, b) => a.used - b.used);
    for (const slot of idle) {
      if (this.pixels <= pixels && (count === 0 || this.count <= count)) break;
      this.drop(slot);
      gone.push(slot.value);
    }
    return gone;
  }

  private drop(slot: Slot<T>) {
    const family = this.families.get(slot.key)!;
    if (family.length === 1) this.families.delete(slot.key);
    else family.splice(family.indexOf(slot), 1);
    this.pixels -= slot.across * slot.down;
    this.count--;
  }
}
