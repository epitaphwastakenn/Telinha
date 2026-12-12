// Android's back button (gesture or key), as the phone layout expects it: it steps back
// out of whatever is open, innermost first, the way Escape does on the PC, then slides
// the channels in, and only then leaves the app.

import { exit, onBackButtonPress } from '@tauri-apps/api/app';
import { app } from './state.svelte';
import { mobileShell } from './mobileShell.svelte';
import { settingsUi } from './settings.svelte';
import { profile } from './profile.svelte';
import { groupAdmin } from './groupAdmin.svelte';
import { stage } from './stage.svelte';
import { extras } from './chatExtras.svelte';
import { chatSearch } from './chatSearch.svelte';
import { inbox } from './inbox.svelte';
import { quickSwitcher } from './quickSwitcher.svelte';
import { roomMenus } from './roomMenu.svelte';

/** What is open, to tell whether an Escape closed something. */
function opened(): string {
  return JSON.stringify([
    app.dialogs.settingsOpen, app.dialogs.profileOpen, app.dialogs.groupSettingsOpen, app.dialogs.inviteMenuOpen, app.dialogs.memberMenu,
    app.dialogs.createGroupOpen, app.dialogs.shareOpen, app.dialogs.friendMenu, !!profile.card, profile.fullOpen(),
    !!app.chat.picker, !!app.chat.replying, app.chat.menuAnim > 0.01, !!groupAdmin.channel_editor,
    !!roomMenus.menu, inbox.open, quickSwitcher.open, chatSearch.open, !!extras.viewer, app.window.fullscreen,
    !!stage.controls.moreMenu, stage.volume.menu, stage.filters.menuStream, !!stage.gifs.placing, stage.reactions.barStream,
    stage.draw.mode, stage.laser.mode,
  ]);
}

function back() {
  const dialog = app.dialogs.settingsOpen || app.dialogs.profileOpen || app.dialogs.groupSettingsOpen;
  if (dialog && mobileShell.page) {
    mobileShell.page = false;
    return;
  }
  // The dialogs, menus and pickers close on Escape: the same key, from where the focus is.
  const before = opened();
  const escape = new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true });
  const untouched = (document.activeElement ?? document.body).dispatchEvent(escape);
  if (!untouched || opened() !== before) return;
  if (app.dialogs.settingsOpen) settingsUi.dismiss();
  else if (app.dialogs.profileOpen) profile.closeProfile();
  else if (app.dialogs.groupSettingsOpen) groupAdmin.closeGroupSettings();
  else if (app.layout.mobilePanel === 'right') app.layout.mobilePanel = 'none';
  else if (app.layout.mobilePanel === 'none' && app.account.user) app.layout.mobilePanel = 'left';
  else void exit(0);
}

/** On Android, from the start; nothing elsewhere. Returns the uninstall. */
export function installBack(): () => void {
  let stop: (() => void) | null = null;
  let stopped = false;
  void onBackButtonPress(back)
    .then((listener) => {
      if (stopped) void listener.unregister();
      else stop = () => void listener.unregister();
    })
    .catch(() => {});
  return () => {
    stopped = true;
    stop?.();
  };
}
