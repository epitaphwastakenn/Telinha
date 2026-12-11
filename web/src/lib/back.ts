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
    app.settings_open, app.profile_open, app.group_settings_open, app.invite_menu_open, app.member_menu,
    app.create_group_open, app.share_open, app.friend_menu, !!profile.card, profile.fullOpen(),
    !!app.chat.picker, !!app.chat.replying, app.chat.menu_anim > 0.01, !!groupAdmin.channel_editor,
    !!roomMenus.menu, inbox.open, quickSwitcher.open, chatSearch.open, !!extras.viewer, app.fullscreen,
    !!stage.moreMenu, stage.stream_menu, stage.filter_menu_stream, !!stage.gifPlacing, stage.reaction_bar_stream,
    stage.draw_mode, stage.laser_mode,
  ]);
}

function back() {
  const dialog = app.settings_open || app.profile_open || app.group_settings_open;
  if (dialog && mobileShell.page) {
    mobileShell.page = false;
    return;
  }
  // The dialogs, menus and pickers close on Escape: the same key, from where the focus is.
  const before = opened();
  const escape = new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true });
  const untouched = (document.activeElement ?? document.body).dispatchEvent(escape);
  if (!untouched || opened() !== before) return;
  if (app.settings_open) settingsUi.dismiss();
  else if (app.profile_open) profile.closeProfile();
  else if (app.group_settings_open) groupAdmin.closeGroupSettings();
  else if (app.mobile_panel === 'right') app.mobile_panel = 'none';
  else if (app.mobile_panel === 'none' && app.user) app.mobile_panel = 'left';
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
