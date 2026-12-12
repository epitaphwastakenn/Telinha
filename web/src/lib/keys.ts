// The window's keys that no field or dialog took (`SealScreenApp::key` / `shortcut`):
// the user's shortcuts and the last Escape fallbacks. Dialogs handle their own keys in
// capture listeners first and stop the event when they used it.

import { app, channelsOf, isDm } from './state.svelte';
import { action, keyOf } from './shortcuts';
import { stage } from './stage.svelte';
import { profile } from './profile.svelte';
import { groupAdmin } from './groupAdmin.svelte';
import { openRoom } from './alerts.svelte';
import { composerInput, extras } from './chatExtras.svelte';
import { chatSearch } from './chatSearch.svelte';
import { inbox } from './inbox.svelte';
import { quickSwitcher } from './quickSwitcher.svelte';
import { roomMenus } from './roomMenu.svelte';
import { toast } from './toasts.svelte';

let settingsToggle: (() => void) | null = null;

/** The settings dialog's toggle (`toggle_settings`), set by its module. */
export function setSettingsToggle(toggle: () => void) {
  settingsToggle = toggle;
}

function stepRoom(by: number) {
  const group = app.rooms.selected;
  if (group && !isDm(group)) {
    const list = [...channelsOf(group, false), ...channelsOf(group, true)];
    if (list.length === 0) return;
    const current = app.rooms.stageView ? app.rooms.stageChannelId() : app.rooms.currentTextChannel()?.id;
    const at = list.findIndex((c) => c.id === current);
    app.rooms.openChannel(list[(at + by + list.length) % list.length].id);
    return;
  }
  const rooms = app.friends.orderedDms().map(({ friend }) => friend.dm_id!);
  if (rooms.length === 0) return;
  const at = group ? rooms.indexOf(group.id) : -1;
  app.rooms.selectGroup(rooms[at < 0 ? (by > 0 ? 0 : rooms.length - 1) : (at + by + rooms.length) % rooms.length]);
}

function stepUnread(by: number) {
  const rooms = [
    ...app.friends.orderedDms().map(({ friend }) => friend.dm_id!),
    ...app.account.groups.flatMap((g) => {
      const known = app.rooms.groupCache[g.id];
      return known ? channelsOf(known, false).map((c) => `${g.id}/${c.id}`) : [];
    })
  ];
  const unread = rooms.filter((room) => app.chat.unread[room] && (!app.account.isMuted(room) || app.chat.mentions[room]));
  if (unread.length === 0) {
    toast('info', 'Nenhuma conversa não lida.');
    return;
  }
  const at = rooms.indexOf(app.rooms.openChatKey() ?? '');
  const next = by > 0 ? unread.find((room) => rooms.indexOf(room) > at) ?? unread[0] : [...unread].reverse().find((room) => rooms.indexOf(room) < at) ?? unread[unread.length - 1];
  openRoom(next);
}

function covered(): boolean {
  return (
    app.dialogs.settingsOpen || app.dialogs.profileOpen || app.dialogs.shareOpen || app.dialogs.createGroupOpen || app.dialogs.groupSettingsOpen ||
    app.dialogs.inviteMenuOpen || !!app.dialogs.friendMenu || !!app.dialogs.memberMenu || !!app.chat.picker || !!extras.viewer || !!extras.menu ||
    !!profile.full || !!profile.card || !!groupAdmin.channel_editor || quickSwitcher.open || !!roomMenus.menu || inbox.open
  );
}

function typeAnywhere(e: KeyboardEvent) {
  const paste = e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'v';
  if (!paste && (e.ctrlKey || e.altKey || e.metaKey || e.key.length !== 1)) return;
  const target = e.target as HTMLElement | null;
  if (target?.closest?.('input, textarea, [contenteditable="true"]')) return;
  if (app.layout.mobile || app.rooms.stageView || stage.draw.mode != null || !app.chat.activeRoom() || !app.rooms.chatWritable() || covered()) return;
  composerInput()?.focus();
}

function stageKey(e: KeyboardEvent): boolean {
  const target = e.target as HTMLElement | null;
  if (target?.closest?.('input, textarea, [contenteditable="true"]')) return false;
  if (covered()) return false;

  // Ctrl+Z while drawing undoes the user's most recent stroke on that stream
  if (e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && e.key.toLowerCase() === 'z' && stage.draw.mode) {
    return stage.draw.undoOwn(stage.draw.mode);
  }

  if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
  const group = app.rooms.selected;
  const onOpenStage =
    app.window.fullscreen ||
    stage.draw.mode != null ||
    stage.dm.chatHidden() ||
    !!(group && !isDm(group) && app.rooms.stageView);
  if (!onOpenStage) return false;
  const id =
    stage.draw.mode ??
    stage.tiles.focused ??
    app.rooms.selectedStreams.find((s) => app.rooms.watching.has(s.user_id) && s.user_id !== app.account.me())?.user_id ??
    app.rooms.selectedStreams.find((s) => app.rooms.watching.has(s.user_id))?.user_id;
  switch (e.key.toLowerCase()) {
    case 'd':
      if (!id || !app.rooms.watching.has(id)) return false;
      stage.draw.toggleMode(id);
      return true;
    case 'l':
      if (!id || !app.rooms.watching.has(id)) return false;
      stage.laser.toggleMode(id);
      return true;
    case 'c':
      if (app.rooms.sharing && app.account.me()) {
        stage.draw.clearAll(app.account.me()!, true);
        return true;
      }
      if (!id) return false;
      stage.draw.clearOwn(id);
      return true;
    case 'f':
      stage.tiles.fullscreenShortcut();
      return true;
    case 'm':
      if (!id) return false;
      stage.volume.toggleMute(id);
      return true;
    case 'p':
      if (!id) return false;
      void stage.pip.toggle(id);
      return true;
    case 's':
      if (!id) return false;
      void stage.video.printStream(id);
      return true;
    case 'i':
      stage.video.toggleStats();
      return true;
    case 't':
      if (!app.window.fullscreen && !app.layout.mobile) {
        stage.controls.toggleCinemaMode();
        return true;
      }
      return false;
    case 'h':
      if (!id) return false;
      stage.filters.toggleMenu(id, innerWidth / 2, 88);
      return true;
    case 'r':
      if (!id) return false;
      stage.reactions.toggleBar(id);
      return true;
    case 'g':
      if (!id) return false;
      stage.gifs.openPicker(id);
      return true;
    default:
      return false;
  }
}

function textZoom(key: string) {
  const current = app.settings.text_scale;
  const next = key === '0' ? 100 : Math.min(Math.max(current + (key === '-' ? -5 : 5), 85), 130);
  app.settings.text_scale = next;
  app.saveSettings();
  toast('info', `Texto em ${next}%`);
}

function shortcut(e: KeyboardEvent): boolean {
  const key = keyOf(e);
  const modal = app.dialogs.profileOpen || app.dialogs.shareOpen || app.dialogs.createGroupOpen || groupAdmin.channel_editor != null;
  const free = !modal && !app.dialogs.settingsOpen && !quickSwitcher.open;
  switch (action(app.settings, key, e.ctrlKey, e.shiftKey, e.altKey)) {
    case 'configuracoes':
      if (modal) break;
      if (settingsToggle) settingsToggle();
      else app.dialogs.settingsOpen = !app.dialogs.settingsOpen;
      return true;
    case 'pessoas':
      if (modal || app.dialogs.settingsOpen) break;
      app.layout.toggleMembers();
      return true;
    case 'perfil':
      if (modal || app.dialogs.settingsOpen) break;
      profile.openProfile();
      return true;
    case 'buscar':
      if (modal || app.dialogs.settingsOpen) break;
      quickSwitcher.toggle();
      return true;
    case 'caixa':
      if (!free) break;
      inbox.toggle();
      return true;
    case 'buscar-chat': {
      const room = app.chat.activeRoom();
      if (!free || !room) break;
      chatSearch.show(room);
      return true;
    }
    case 'sala-anterior':
      if (!free) break;
      stepRoom(-1);
      return true;
    case 'sala-seguinte':
      if (!free) break;
      stepRoom(1);
      return true;
    case 'nao-lida-anterior':
      if (!free) break;
      stepUnread(-1);
      return true;
    case 'nao-lida-seguinte':
      if (!free) break;
      stepUnread(1);
      return true;
    case 'compartilhar':
      if (app.dialogs.settingsOpen || app.dialogs.profileOpen) break;
      if (app.rooms.selected) stage.share.toggle();
      return true;
    case 'tela-cheia':
      stage.tiles.fullscreenShortcut();
      return true;
    case 'limpar-tela':
      stage.draw.clearOnSharedScreen();
      return true;
    case 'anotacoes-tela':
      stage.screen.toggleAnnotations();
      return true;
  }
  if (e.ctrlKey && !e.altKey && !e.shiftKey && ['=', '+', '-', '0'].includes(e.key)) {
    textZoom(e.key);
    return true;
  }
  if (e.ctrlKey && !modal && !app.dialogs.settingsOpen && /^[1-9]$/.test(key)) {
    const group = app.account.groups[Number(key) - 1];
    if (group) app.rooms.selectGroup(group.id);
    return true;
  }
  return false;
}

export function installKeys(): () => void {
  const down = (e: KeyboardEvent) => {
    if (app.boot.booting) return;
    if (app.account.user && shortcut(e)) {
      e.preventDefault();
      return;
    }
    if (app.account.user && stageKey(e)) {
      e.preventDefault();
      return;
    }
    if (app.account.user) typeAnywhere(e);
    if (e.key === 'Escape') {
      // `key`'s order: the friend menu, then the create-group dialog, then draw/laser modes, then the fallbacks.
      if (roomMenus.menu) roomMenus.close();
      else if (inbox.open) inbox.open = false;
      else if (quickSwitcher.open) quickSwitcher.close();
      else if (app.dialogs.friendMenu) app.dialogs.friendMenu = null;
      else if (app.dialogs.createGroupOpen) app.dialogs.createGroupOpen = false;
      else if (stage.controls.moreMenu) stage.controls.closeMoreMenu();
      else if (stage.volume.menu) stage.volume.closeMenu();
      else if (stage.filters.menuStream) stage.filters.closeMenu();
      else if (stage.gifs.placing) stage.gifs.cancelPlacing();
      else if (stage.reactions.barStream) stage.reactions.barStream = null;
      else if (stage.draw.mode) stage.draw.toggleMode(stage.draw.mode);
      else if (stage.laser.mode) stage.laser.toggleMode(stage.laser.mode);
      else if (stage.controls.cinemaActive()) stage.controls.toggleCinemaMode();
      else if (app.window.fullscreen) void stage.tiles.toggleFullscreen();
      else stage.volume.closeMenu();
    }
  };
  // Bubbling: the dialogs' capture listeners see the key first.
  addEventListener('keydown', down);
  return () => removeEventListener('keydown', down);
}
