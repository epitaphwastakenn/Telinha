import { app } from './state.svelte';

export type RoomMenuState = { kind: 'room'; room: string; label: string; group: boolean; x: number; y: number } | { kind: 'dnd'; x: number; y: number };

const menuW = 248;
const menuH = 280;

export function timeLeft(until: number): string {
  if (until === 0) return 'até você reativar';
  const minutes = Math.max(Math.ceil((until - Date.now()) / 60_000), 1);
  if (minutes < 60) return `por mais ${minutes} min`;
  return `por mais ${Math.ceil(minutes / 60)} h`;
}

class RoomMenus {
  menu = $state<RoomMenuState | null>(null);

  private place(x: number, y: number) {
    return { x: Math.min(Math.max(x, 8), Math.max(app.layout.viewportW - menuW - 8, 8)), y: Math.min(Math.max(y, 8), Math.max(app.layout.viewportH - menuH - 8, 8)) };
  }

  openRoom(room: string, label: string, x: number, y: number, group = false) {
    app.dialogs.friendMenu = null;
    this.menu = { kind: 'room', room, label, group, ...this.place(x, y) };
  }

  openDnd(x: number, y: number) {
    this.menu = { kind: 'dnd', ...this.place(x, y) };
  }

  close() {
    this.menu = null;
  }
}

export const roomMenus = new RoomMenus();
export const roomMenuW = menuW;
