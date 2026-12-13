import { alertClicked } from './alerts.svelte';
import { invoke } from './api';
import { app } from './state.svelte';
import { stage } from './stage.svelte';

interface Status {
  supported: boolean;
  unrestricted: boolean;
  notifications: boolean;
}

class Background {
  supported = $state(false);
  unrestricted = $state(true);
  notifications = $state(true);
  opened = $state<string | null>(null);

  get available() {
    return this.supported && !!app.info.features.passive;
  }

  get ready() {
    return this.unrestricted && this.notifications;
  }

  async refresh() {
    const status = await invoke<Status>('background_status').catch(() => null);
    if (!status) return;
    this.supported = status.supported;
    this.unrestricted = status.unrestricted;
    this.notifications = status.notifications;
  }

  async allow() {
    await invoke('background_allow').catch(() => {});
    await this.refresh();
  }

  toggle() {
    app.settings.background_keep = !app.settings.background_keep;
    app.saveSettings();
    if (app.settings.background_keep && !this.ready) void this.allow();
  }
}

export const background = new Background();

export function startBackground(): () => void {
  const visible = () => {
    if (!app.layout.mobile || document.visibilityState !== 'visible') return;
    void background.refresh();
    void invoke<string | null>('background_opened').then((room) => {
      if (!room) return;
      background.opened = room;
      setTimeout(() => background.opened === room && (background.opened = null), 20_000);
    }).catch(() => {});
  };
  const stopEffects = $effect.root(() => {
    $effect(() => {
      if (app.layout.mobile) visible();
    });
    $effect(() => {
      if (!app.layout.mobile) return;
      const duty = { keep: !!app.account.user && app.settings.background_keep && !!app.info.features.passive, camera: stage.camera.on, watching: app.rooms.watching.size > 0, sharing: false };
      void invoke('background_set', { duty }).catch(() => {});
    });
    $effect(() => {
      const room = background.opened;
      if (!room || !app.account.user) return;
      const group = room.split('/')[0];
      if (!app.account.groups.some((g) => g.id === group) && !app.friends.dmRooms.has(group)) return;
      background.opened = null;
      alertClicked(room);
    });
  });
  document.addEventListener('visibilitychange', visible);
  return () => {
    stopEffects();
    document.removeEventListener('visibilitychange', visible);
  };
}
