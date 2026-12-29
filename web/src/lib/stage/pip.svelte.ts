import type { UnlistenFn } from '@tauri-apps/api/event';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { availableMonitors, primaryMonitor } from '@tauri-apps/api/window';
import { invoke } from '../api';
import { app, isDm } from '../state.svelte';
import { toast } from '../toasts.svelte';
import { pipBoundsKey } from './constants';
import type { Stage } from './stage.svelte';
import type { Pip, PipBounds, PipState, StageLaser } from './types';

export class PipStore {
  current = $state.raw<Pip | null>(null);
  private opening = false;
  private count = 0;
  private returnTo: string | null = null;
  private openedAt = 0;
  private bounds: PipBounds | null = null;
  private boundsSave: ReturnType<typeof setTimeout> | null = null;
  private unlisten: Promise<UnlistenFn>[] = [];
  private shownLasers: StageLaser[] = [];
  private lasers = $derived.by(() => {
    const pip = this.current;
    const next = pip ? Object.entries(this.stage.laser.lasers).filter(([k]) => k.startsWith(`${pip.userId}:`)).map(([, v]) => v) : [];
    if (next.length === this.shownLasers.length && next.every((laser, i) => laser === this.shownLasers[i])) return this.shownLasers;
    this.shownLasers = next;
    return next;
  });
  private strokes = $derived.by(() => (this.current ? this.stage.draw.strokes[this.current.userId] : undefined));

  constructor(private stage: Stage) {}

  user(): string | null {
    return this.current?.userId ?? null;
  }

  /** Opens the stream of `userId` in picture-in-picture, or closes it if it is there. */
  async toggle(userId: string) {
    if (this.opening) return;
    this.returnTo = null;
    const old = this.current;
    if (old) {
      this.close();
      this.stage.watch.updateVisibility();
      if (old.userId === userId) return;
    }
    this.opening = true;
    try {
      await this.open(userId);
    } finally {
      this.opening = false;
    }
  }

  /** Closes the picture-in-picture window (if any) and lets go of its frames. */
  close() {
    const old = this.current;
    if (!old) return;
    this.current = null;
    this.unlisten.forEach((u) => void u.then((fn) => fn()).catch(() => {}));
    this.unlisten = [];
    void old.window.close().catch(() => {});
    void invoke('pip_release', { user: old.userId }).catch(() => {});
  }

  forgetReturn(userId: string) {
    if (this.returnTo === userId) this.returnTo = null;
  }

  private async savedBounds(): Promise<PipBounds | null> {
    try {
      const saved = JSON.parse(localStorage.getItem(pipBoundsKey) ?? 'null') as PipBounds | null;
      if (!saved || ![saved.x, saved.y, saved.width, saved.height].every(Number.isFinite)) return null;
      if (saved.width < 160 || saved.height < 90) return null;
      const monitors = await availableMonitors();
      const visible = monitors.some((m) => {
        const w = Math.min(saved.x + saved.width, m.position.x + m.size.width) - Math.max(saved.x, m.position.x);
        const h = Math.min(saved.y + saved.height, m.position.y + m.size.height) - Math.max(saved.y, m.position.y);
        return w >= 120 && h >= 60;
      });
      return visible ? saved : null;
    } catch {
      return null;
    }
  }

  private noteBounds(window: WebviewWindow, change: Partial<PipBounds>) {
    if (this.current?.window !== window || !this.bounds) return;
    if ((change.x ?? 0) <= -30000 || (change.width ?? 160) < 100) return;
    this.bounds = { ...this.bounds, ...change };
    if (performance.now() - this.openedAt < 600) return;
    if (this.boundsSave) clearTimeout(this.boundsSave);
    this.boundsSave = setTimeout(() => {
      this.boundsSave = null;
      try {
        localStorage.setItem(pipBoundsKey, JSON.stringify(this.bounds));
      } catch {}
    }, 300);
  }

  private streamOnStage(userId: string): boolean {
    const group = app.rooms.selected;
    if (!group || app.rooms.watchRooms[userId] !== group.id) return false;
    return (isDm(group) || app.rooms.stageView) && app.rooms.selectedStreams.some((s) => s.user_id === userId);
  }

  windowFocused() {
    const pip = this.current;
    if (!pip || this.opening || performance.now() - this.openedAt < 1200) return;
    if (!this.streamOnStage(pip.userId)) return;
    this.close();
    this.returnTo = pip.userId;
    this.stage.watch.updateVisibility();
  }

  waiting(): boolean {
    return this.returnTo != null && !this.current;
  }

  windowHidden() {
    const user = this.returnTo;
    if (!user || this.current || this.opening) return;
    if (!app.rooms.watching.has(user)) {
      this.returnTo = null;
      return;
    }
    this.opening = true;
    void this.open(user).finally(() => (this.opening = false));
  }

  private async open(userId: string) {
    const name =
      Object.values(app.rooms.streams).flat().find((s) => s.user_id === userId)?.display_name ?? 'Transmissão';
    // Bottom-right corner of the main screen, above the taskbar.
    let [width, height] = [420, 236];
    let x = 1280 - width - 24;
    let y = 800 - height - 72;
    const monitor = await primaryMonitor().catch(() => null);
    const scale = monitor?.scaleFactor || 1;
    if (monitor) {
      x = (monitor.position.x + monitor.size.width) / scale - width - 24;
      y = (monitor.position.y + monitor.size.height) / scale - height - 72;
    }
    const saved = await this.savedBounds();
    if (saved) [x, y, width, height] = [saved.x / scale, saved.y / scale, saved.width / scale, saved.height / scale];
    // Stopped being watched while the screen was looked up.
    if (!app.rooms.watching.has(userId)) return;
    // Its own label every time, so one still closing never blocks the next (the
    // capabilities cover `pip-*`).
    const room = app.rooms.watchRooms[userId] ?? '';
    const window = new WebviewWindow(`pip-${++this.count}`, {
      url: `index.html?pip=${encodeURIComponent(userId)}&room=${encodeURIComponent(room)}${userId === app.account.me() ? '&self=1' : ''}`,
      title: `${name} · Telinha`,
      width,
      height,
      minWidth: 240,
      minHeight: 135,
      x,
      y,
      decorations: false,
      alwaysOnTop: true,
      resizable: true,
      minimizable: false,
      maximizable: false,
      focus: false,
      ...(app.info.browserArgs ? { additionalBrowserArgs: app.info.browserArgs } : {}),
    });
    this.current = { userId, window };
    this.openedAt = performance.now();
    this.bounds = { x: Math.round(x * scale), y: Math.round(y * scale), width: Math.round(width * scale), height: Math.round(height * scale) };
    this.unlisten = [
      window.listen<{ x: number; y: number }>('tauri://move', ({ payload }) => this.noteBounds(window, { x: payload.x, y: payload.y })),
      window.listen<{ width: number; height: number }>('tauri://resize', ({ payload }) => this.noteBounds(window, { width: payload.width, height: payload.height })),
    ];
    void window.once('tauri://error', (e) => {
      if (this.current?.window === window) this.close();
      this.stage.watch.updateVisibility();
      toast('error', `Não foi possível destacar a tela: ${String((e as { payload?: unknown }).payload ?? '')}`);
    });
    // Closed from its own buttons or by Windows (Alt+F4): forget it.
    void window.once('tauri://destroyed', () => {
      if (this.current?.window === window) {
        this.close();
        this.stage.watch.updateVisibility();
      }
    });
    this.stage.watch.updateVisibility();
  }

  /** "Voltar para o app": opens the stream's room on its stage. */
  bringBack(userId: string) {
    this.close();
    this.returnTo = userId;
    const room = app.rooms.watchRooms[userId];
    if (room) {
      if (app.rooms.selected?.id !== room) app.rooms.selectGroup(room);
      this.stage.tiles.showStreamChannel(userId);
    }
    this.stage.watch.updateVisibility();
  }

  /** What the picture-in-picture window shows. */
  state(): PipState | null {
    const pip = this.current;
    if (!pip) return null;
    const { pings, reactions, gifs, volume } = this.stage;
    const stream = Object.values(app.rooms.streams).flat().find((s) => s.user_id === pip.userId);
    return {
      settings: $state.snapshot(app.settings),
      name: stream?.display_name ?? '',
      muted: volume.isMuted(pip.userId),
      watching: app.rooms.watching.has(pip.userId),
      session: stream?.session_id,
      pings: (pings.items[pip.userId] ?? []).map((p) => $state.snapshot(p)),
      lasers: this.lasers.map((v) => $state.snapshot(v)),
      drawings: (this.strokes ?? []).map((d) => $state.snapshot(d)),
      reactions: (reactions.items[pip.userId] ?? []).map((r) => $state.snapshot(r)),
      gifs: (gifs.items[pip.userId] ?? []).map((g) => $state.snapshot(g)),
    };
  }
}
