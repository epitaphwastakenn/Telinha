export interface Held<T> {
  value: Promise<T | null>;
  release(): void;
}

interface Entry<T> {
  value: Promise<T | null>;
  holders: number;
  timer: ReturnType<typeof setTimeout> | null;
}

export class Keeper<T> {
  private entries = new Map<string, Entry<T>>();
  private limit: () => number;
  private idleMs: number;
  private drop: (value: T) => void;

  constructor(limit: () => number, idleMs: number, drop: (value: T) => void) {
    this.limit = limit;
    this.idleMs = idleMs;
    this.drop = drop;
  }

  get size(): number {
    return this.entries.size;
  }

  hold(key: string, make: () => Promise<T | null>): Held<T> {
    const entry = this.entries.get(key) ?? this.start(key, make);
    this.entries.delete(key);
    this.entries.set(key, entry);
    entry.holders++;
    if (entry.timer != null) clearTimeout(entry.timer);
    entry.timer = null;
    this.trim();
    let held = true;
    const release = () => {
      if (!held) return;
      held = false;
      entry.holders--;
      if (entry.holders > 0 || this.entries.get(key) !== entry) return;
      entry.timer = setTimeout(() => this.forget(key, entry), this.idleMs);
      this.trim();
    };
    return { value: entry.value, release };
  }

  private start(key: string, make: () => Promise<T | null>): Entry<T> {
    const entry: Entry<T> = { value: make().catch(() => null), holders: 0, timer: null };
    void entry.value.then((value) => {
      if (value == null) this.forget(key, entry);
    });
    return entry;
  }

  private forget(key: string, entry: Entry<T>) {
    if (this.entries.get(key) !== entry) return;
    this.entries.delete(key);
    if (entry.timer != null) clearTimeout(entry.timer);
    void entry.value.then((value) => value != null && this.drop(value));
  }

  private trim() {
    for (const [key, entry] of this.entries) {
      if (this.entries.size <= this.limit()) return;
      if (entry.holders === 0) this.forget(key, entry);
    }
  }
}
