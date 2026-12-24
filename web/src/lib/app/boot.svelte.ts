import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { animating, onFrame, setWindowActive } from '../anim.svelte';
import { invoke } from '../api';
import { appFont } from '../fonts';
import { declareGpuiFonts } from '../gpuiFonts';
import { takePickRequest } from '../server';
import { readSettings, SIDEBAR_MAX, SIDEBAR_MIN } from '../theme';
import type { RoomEvent } from '../types';
import type { App } from './app.svelte';
import { friendsFreshFor, friendsPoll, quietUpdateCheck } from './constants';
import { hooks } from './hooks';

export class BootStore {
  booting = $state(true);
  done = false;
  splashAnim = $state(1);
  started = performance.now();
  fontsReady: Promise<void> = Promise.resolve();

  constructor(private app: App) {}

  async start() {
    const app = this.app;
    const { account, chat, dialogs, friends, info, layout, motion, rooms, updates, window: shell } = app;
    // Which layout, before anything is drawn (the phone has no title bar).
    const [loaded, raw] = await Promise.all([
      invoke<{ version: string; configured: boolean; mobile: boolean; server: string | null; servers: string[]; browser_args?: string | null }>('app_info'),
      invoke<unknown>('settings_load'),
    ]);
    layout.mobile = loaded.mobile;
    updates.check();
    info.version = loaded.version;
    info.configured = loaded.configured;
    info.server = loaded.server;
    info.servers = loaded.servers;
    info.browserArgs = loaded.browser_args ?? null;
    info.picking = loaded.configured && takePickRequest();
    app.settings = readSettings(raw);
    this.fontsReady = declareGpuiFonts(appFont(app.settings.app_font)).catch((e) => console.error('fonts', e));
    const s = app.settings;
    layout.sidebarWidth = Math.min(Math.max(s.sidebar_width, SIDEBAR_MIN), SIDEBAR_MAX);
    layout.membersOpen = s.members_width >= 100;
    layout.membersWidth = layout.membersOpen ? s.members_width : 280;
    layout.membersAnim = layout.membersOpen ? 1 : 0;
    app.applySettings();
    onFrame((dt) => motion.updateAnimations(dt));
    $effect.root(() => {
      $effect(() => {
        void [dialogs.shareOpen, dialogs.settingsOpen, dialogs.profileOpen, layout.membersOpen, dialogs.inviteMenuOpen];
        void [dialogs.memberMenu, dialogs.groupSettingsOpen, dialogs.createGroupOpen, dialogs.friendMenu, this.booting];
        animating();
      });
    });
    listen<{ room: string; event?: RoomEvent; error?: string }>('room', ({ payload }) => {
      if (payload.event) rooms.roomEvent(payload.room, payload.event);
      else if (payload.error) account.error = payload.error;
      animating();
    });
    const activated = (active: boolean) => {
      shell.active = active;
      setWindowActive(active);
      hooks.windowActivated?.(active);
      if (active) {
        chat.syncRoom();
        if (account.user && performance.now() - friends.polled >= friendsFreshFor) void friends.load();
      }
    };
    if (layout.mobile) {
      // A phone has no window to maximize or focus: the app is active while it is on screen.
      shell.active = document.visibilityState === 'visible';
      setWindowActive(shell.active);
      document.addEventListener('visibilitychange', () => activated(document.visibilityState === 'visible'));
    } else {
      const win = getCurrentWindow();
      const sync = async () => {
        shell.maximized = await win.isMaximized();
        const full = await win.isFullscreen();
        if (!shell.fullscreenPending) shell.fullscreen = full;
      };
      win.onResized(() => void sync());
      void sync();
      void win.isFocused().then((focused) => {
        shell.active = focused;
        setWindowActive(focused);
      });
      win.onFocusChanged(({ payload }) => activated(payload));
      // The photo drifts against the mouse anywhere in the window, dialogs too
      // (`track_parallax`; a phone has no mouse).
      window.addEventListener('pointermove', (e) => motion.trackParallax(e.clientX, e.clientY), { passive: true });
    }
    setInterval(() => {
      if (account.user && shell.active && !friends.loading && performance.now() - friends.polled >= friendsPoll) {
        void friends.load();
      }
    }, 1000);
    setInterval(() => (account.minute += 1), 60_000);
    if (!layout.mobile) {
      setInterval(() => void updates.quietCheck(), quietUpdateCheck);
      listen('tray-dnd', () => account.setDnd(account.dndOn() ? false : 60));
      listen('hidden-to-tray', () => {
        if (app.settings.tray_hint_shown) return;
        app.settings.tray_hint_shown = true;
        app.saveSettings();
        const body = 'O Telinha continua aqui na bandeja para avisar das suas mensagens. Para sair de vez, clique com o botão direito no ícone.';
        void invoke('notify_show', { room: '', title: 'Telinha', body, avatar: null }).catch(() => {});
      });
    }
    if (info.configured && !info.picking && (await invoke<boolean>('session_load'))) {
      void account.load();
    } else {
      await this.fontsReady;
      this.done = true;
    }
  }
}
