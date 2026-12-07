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
  const group = app.selected;
  if (group && !isDm(group)) {
    const list = [...channelsOf(group, false), ...channelsOf(group, true)];
    if (list.length === 0) return;
    const current = app.chat.stage_view ? app.stageChannelId() : app.currentTextChannel()?.id;
    const at = list.findIndex((c) => c.id === current);
    app.openChannel(list[(at + by + list.length) % list.length].id);
    return;
  }
  const rooms = app.orderedDms().map(({ friend }) => friend.dm_id!);
  if (rooms.length === 0) return;
  const at = group ? rooms.indexOf(group.id) : -1;
  app.selectGroup(rooms[at < 0 ? (by > 0 ? 0 : rooms.length - 1) : (at + by + rooms.length) % rooms.length]);
}

function stepUnread(by: number) {
  const rooms = [
    ...app.orderedDms().map(({ friend }) => friend.dm_id!),
    ...app.groups.flatMap((g) => {
      const known = app.group_cache[g.id];
      return known ? channelsOf(known, false).map((c) => `${g.id}/${c.id}`) : [];
    })
  ];
  const unread = rooms.filter((room) => app.chat.unread[room] && (!app.isMuted(room) || app.chat.mentions[room]));
  if (unread.length === 0) {
    toast('info', 'Nenhuma conversa não lida.');
    return;
  }
  const at = rooms.indexOf(app.openChatKey() ?? '');
  const next = by > 0 ? unread.find((room) => rooms.indexOf(room) > at) ?? unread[0] : [...unread].reverse().find((room) => rooms.indexOf(room) < at) ?? unread[unread.length - 1];
  openRoom(next);
}

function covered(): boolean {
  return (
    app.settings_open || app.profile_open || app.share_open || app.create_group_open || app.group_settings_open ||
    app.invite_menu_open || !!app.friend_menu || !!app.member_menu || !!app.chat.picker || !!extras.viewer || !!extras.menu ||
    !!profile.full || !!profile.card || !!groupAdmin.channel_editor || quickSwitcher.open || !!roomMenus.menu || inbox.open
  );
}

function typeAnywhere(e: KeyboardEvent) {
  const paste = e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'v';
  if (!paste && (e.ctrlKey || e.altKey || e.metaKey || e.key.length !== 1)) return;
  const target = e.target as HTMLElement | null;
  if (target?.closest?.('input, textarea, [contenteditable="true"]')) return;
  if (app.mobile || app.chat.stage_view || stage.draw_mode != null || !app.chatRoom() || !app.chatWritable() || covered()) return;
  composerInput()?.focus();
}

function stageKey(e: KeyboardEvent): boolean {
  const target = e.target as HTMLElement | null;
  if (target?.closest?.('input, textarea, [contenteditable="true"]')) return false;
  if (covered()) return false;

  // Ctrl+Z while drawing undoes the user's most recent stroke on that stream
  if (e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && e.key.toLowerCase() === 'z' && stage.draw_mode) {
    return stage.undoOwnDrawing(stage.draw_mode);
  }

  if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
  const group = app.selected;
  const onOpenStage =
    app.fullscreen ||
    stage.draw_mode != null ||
    stage.dmChatHidden() ||
    !!(group && !isDm(group) && app.chat.stage_view);
  if (!onOpenStage) return false;
  const id =
    stage.draw_mode ??
    stage.focused ??
    app.streams.find((s) => app.watching.has(s.user_id) && s.user_id !== app.me())?.user_id ??
    app.streams.find((s) => app.watching.has(s.user_id))?.user_id;
  switch (e.key.toLowerCase()) {
    case 'd':
      if (!id || !app.watching.has(id)) return false;
      stage.toggleDrawMode(id);
      return true;
    case 'l':
      if (!id || !app.watching.has(id)) return false;
      stage.toggleLaserMode(id);
      return true;
    case 'c':
      if (app.sharing && app.me()) {
        stage.clearAllDrawings(app.me()!, true);
        return true;
      }
      if (!id) return false;
      stage.clearOwnDrawings(id);
      return true;
    case 'f':
      stage.fullscreenShortcut();
      return true;
    case 'm':
      if (!id) return false;
      stage.toggleStreamMute(id);
      return true;
    case 'p':
      if (!id) return false;
      void stage.togglePip(id);
      return true;
    case 's':
      if (!id) return false;
      void stage.printStream(id);
      return true;
    case 'i':
      stage.toggleStats();
      return true;
    case 't':
      if (!app.fullscreen && !app.mobile) {
        stage.toggleCinemaMode();
        return true;
      }
      return false;
    case 'h':
      if (!id) return false;
      stage.toggleFilterMenu(id, innerWidth / 2, 88);
      return true;
    case 'r':
      if (!id) return false;
      stage.toggleReactionBar(id);
      return true;
    case 'g':
      if (!id) return false;
      stage.openGifPicker(id);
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
  const modal = app.profile_open || app.share_open || app.create_group_open || groupAdmin.channel_editor != null;
  const free = !modal && !app.settings_open && !quickSwitcher.open;
  switch (action(app.settings, key, e.ctrlKey, e.shiftKey, e.altKey)) {
    case 'configuracoes':
      if (modal) break;
      if (settingsToggle) settingsToggle();
      else app.settings_open = !app.settings_open;
      return true;
    case 'pessoas':
      if (modal || app.settings_open) break;
      app.toggleMembers();
      return true;
    case 'perfil':
      if (modal || app.settings_open) break;
      profile.openProfile();
      return true;
    case 'buscar':
      if (modal || app.settings_open) break;
      quickSwitcher.toggle();
      return true;
    case 'caixa':
      if (!free) break;
      inbox.toggle();
      return true;
    case 'buscar-chat': {
      const room = app.chatRoom();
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
      if (app.settings_open || app.profile_open) break;
      if (app.selected) stage.toggleShare();
      return true;
    case 'tela-cheia':
      stage.fullscreenShortcut();
      return true;
    case 'limpar-tela':
      stage.clearDrawingsOnSharedScreen();
      return true;
    case 'anotacoes-tela':
      stage.toggleScreenAnnotations();
      return true;
  }
  if (e.ctrlKey && !e.altKey && !e.shiftKey && ['=', '+', '-', '0'].includes(e.key)) {
    textZoom(e.key);
    return true;
  }
  if (e.ctrlKey && !modal && !app.settings_open && /^[1-9]$/.test(key)) {
    const group = app.groups[Number(key) - 1];
    if (group) app.selectGroup(group.id);
    return true;
  }
  return false;
}

export function installKeys(): () => void {
  const down = (e: KeyboardEvent) => {
    if (app.booting) return;
    if (app.user && shortcut(e)) {
      e.preventDefault();
      return;
    }
    if (app.user && stageKey(e)) {
      e.preventDefault();
      return;
    }
    if (app.user) typeAnywhere(e);
    if (e.key === 'Escape') {
      // `key`'s order: the friend menu, then the create-group dialog, then draw/laser modes, then the fallbacks.
      if (roomMenus.menu) roomMenus.close();
      else if (inbox.open) inbox.open = false;
      else if (quickSwitcher.open) quickSwitcher.close();
      else if (app.friend_menu) app.friend_menu = null;
      else if (app.create_group_open) app.create_group_open = false;
      else if (stage.moreMenu) stage.closeMoreMenu();
      else if (stage.stream_menu) stage.closeStreamMenu();
      else if (stage.filter_menu_stream) stage.closeFilterMenu();
      else if (stage.gifPlacing) stage.cancelGifPlacing();
      else if (stage.reaction_bar_stream) stage.reaction_bar_stream = null;
      else if (stage.draw_mode) stage.toggleDrawMode(stage.draw_mode);
      else if (stage.laser_mode) stage.toggleLaserMode(stage.laser_mode);
      else if (stage.cinemaActive()) stage.toggleCinemaMode();
      else if (app.fullscreen) void stage.toggleFullscreen();
      else stage.closeStreamMenu();
    }
  };
  // Bubbling: the dialogs' capture listeners see the key first.
  addEventListener('keydown', down);
  return () => removeEventListener('keydown', down);
}
