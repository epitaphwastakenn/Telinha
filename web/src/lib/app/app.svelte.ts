import { setCalm, setMotion } from '../anim.svelte';
import { invoke } from '../api';
import { draft } from '../draft.svelte';
import { applyMetrics, motionSpeed, readSettings, settingsPalette, type Palette, type Settings } from '../theme';
import { AccountStore } from './account.svelte';
import { BootStore } from './boot.svelte';
import { ChatStore } from './chat.svelte';
import { DialogStore } from './dialogs.svelte';
import { FriendStore } from './friends.svelte';
import { InfoStore } from './info.svelte';
import { LayoutStore } from './layout.svelte';
import { MotionStore } from './motion.svelte';
import { RoomStore } from './rooms.svelte';
import { UpdateStore } from './updates.svelte';
import { WindowStore } from './window.svelte';

export class App {
  settings = $state<Settings>(readSettings(null));
  palette: Palette = $derived(draft.palette ?? settingsPalette(this.settings));
  readonly info = new InfoStore();
  readonly window = new WindowStore();
  readonly layout = new LayoutStore(this);
  readonly dialogs = new DialogStore();
  readonly motion = new MotionStore(this);
  readonly boot = new BootStore(this);
  readonly updates = new UpdateStore(this);
  readonly account = new AccountStore(this);
  readonly friends = new FriendStore(this);
  readonly rooms = new RoomStore(this);
  readonly chat = new ChatStore(this);

  /** Publishes what the settings change everywhere (`render`'s first lines). */
  applySettings() {
    applyMetrics(this.settings);
    void invoke('shell_prefs', { closeToTray: this.settings.close_to_tray }).catch(() => {});
    setCalm(this.settings.calm_motion);
    setMotion(motionSpeed(this.settings));
  }

  saveSettings() {
    this.applySettings();
    void invoke('settings_save', { settings: $state.snapshot(this.settings) });
  }
}

export const app = new App();
