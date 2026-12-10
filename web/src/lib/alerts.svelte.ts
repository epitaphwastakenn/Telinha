// Port of crates/app/src/ui/alerts.rs (the in-app logic of message alerts: what pings you,
// the unread counts, the sound, the toast, and when to bother Windows) and the app's side
// of crates/app/src/notify.rs. What only Rust can do (the Windows toast, the taskbar flash
// and badge) goes through the commands listed in the report: `notify_show`, `notify_flash`,
// `notify_clear` and `taskbar_badge`; until they exist their calls are ignored.

import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { invoke } from './api';
import { findLinks, mentionsUser, renderMentions } from './chatText';
import { memory, pingsMe } from './chatMemory.svelte';
import { plainPreview } from './markup';
import { app, FRIENDS_ALERT, playSound } from './state.svelte';
import { toast } from './toasts.svelte';
import { groupAdmin } from './groupAdmin.svelte';
import { settingsUi } from './settings.svelte';
import type { ChatMessage, StreamInfo } from './types';

/** Characters of a message shown in its toast. */
const PREVIEW = 180;

/** `Settings::group_alerts`: every group message alerts. */
export const GROUP_ALERTS_ALL = 0;

/** A private conversation's chat (group chats are keyed `group/channel`). */
const isPrivate = (room: string) => !room.includes('/');

/** What the taskbar badge and the window title count. */
export interface Badge {
  count: number;
  dot: boolean;
}

/**
 * Closers of the menus and viewers that would cover the chat a toast opens (the image viewer,
 * message menus, the profile card...). Dialogs holding unsaved work stay. Areas that own such
 * overlays add theirs: `overlayClosers.add(() => ...)`.
 */
export const overlayClosers = new Set<() => void>();

export { pingsMe };

/** The name a mention of `user` shows: theirs in the open group, among friends or in any group seen this session. */
export function mentionName(user: string): string | null {
  if (app.me() === user) return app.user?.display_name ?? null;
  const groups = [...(app.selected ? [app.selected] : []), ...Object.values(app.group_cache)];
  for (const g of groups) {
    const member = g.members.find((m) => m.id === user);
    if (member) return member.display_name;
  }
  const f = app.friends;
  return (
    f.friends.find((x) => x.user.id === user)?.user.display_name ??
    [...f.incoming, ...f.outgoing].find((r) => r.user.id === user)?.user.display_name ??
    null
  );
}

/** A message from someone else arrived in `room`: counts it as unread unless it is on screen, and alerts as the settings ask (always for private conversations and pings). */
export function messageAlert(room: string, message: ChatMessage) {
  if (app.window_active && app.chatRoom() === room && app.chat.kept_unread !== room) {
    memory.note(room, message.created_at);
    return;
  }
  const pinged = pingsMe(message);
  app.chat.unread[room] = (app.chat.unread[room] ?? 0) + 1;
  if (pinged) app.chat.mentions[room] = (app.chat.mentions[room] ?? 0) + 1;
  const priv = isPrivate(room);
  if (!(priv || pinged || app.settings.group_alerts === GROUP_ALERTS_ALL)) return;
  if (app.dndOn() || (app.isMuted(room) && !pinged)) return;
  playSound('RecebeuMensagem.mp3', app.settings);
  const hidden = app.sharing && app.settings.share_hide_previews;
  const [title, body] = hidden ? ['Telinha', 'Nova mensagem'] : alertText(room, message);
  if (app.window_active) {
    if (priv || pinged) toast('info', hidden ? body : `${title}: ${body}`);
    return;
  }
  if (app.settings.taskbar_flash) void invoke('notify_flash').catch(() => {});
  if (app.settings.desktop_alerts) {
    const author = message.author;
    const avatar = !hidden && author && author.avatar_version > 0 ? [author.id, author.avatar_version] : null;
    void invoke('notify_show', { room, title, body, avatar }).catch(() => {});
  }
}

export function streamAlert(room: string, stream: StreamInfo) {
  if (!app.settings.live_alerts || app.dndOn() || app.isMuted(room)) return;
  if (app.selected?.id === room && app.window_active) return;
  const text = app.dm_rooms.has(room) ? `${stream.display_name} está transmitindo a tela só para você.` : `${stream.display_name} começou a transmitir em ${app.groupName(room)}.`;
  if (app.window_active) toast('info', text);
  else void invoke('notify_show', { room, title: 'Ao vivo agora', body: text, avatar: null }).catch(() => {});
}

export function roomTitle(room: string): string {
  const friend = app.friendByDm(room);
  if (friend) return friend.user.display_name;
  const [group, channel] = room.split('/');
  const name = app.groupName(group);
  const found = channel ? app.group_cache[group]?.channels.find((c) => c.id === channel) : null;
  return found ? `#${found.name} · ${name}` : name;
}

export function messagePreview(message: ChatMessage): string {
  const rendered = renderMentions(message.content, mentionName)[0].trim();
  const text = plainPreview(rendered, findLinks(rendered)).replace(/\s+/g, ' ').trim();
  return text || (message.image ? 'Imagem' : message.gif ? 'GIF' : 'Mensagem');
}

/** Toast title and text: "Ana", or "Ana (#geral, Filmes)" in a group, and the message with its mentions spelled out. */
function alertText(room: string, message: ChatMessage): [string, string] {
  const author = mentionName(message.author_id) ?? message.author?.display_name ?? 'Alguém';
  let title = author;
  const cut = room.indexOf('/');
  if (cut >= 0) {
    const group = room.slice(0, cut);
    const channelId = room.slice(cut + 1);
    const g = app.group_cache[group] ?? (app.selected?.id === group ? app.selected : undefined);
    const channel = g?.channels.find((c) => c.id === channelId);
    title = `${author} (${channel ? `#${channel.name}, ` : ''}${app.groupName(group)})`;
  }
  const rendered = renderMentions(message.content, mentionName)[0].trim();
  const text = plainPreview(rendered, findLinks(rendered)).replace(/\s+/g, ' ');
  const chars = [...text];
  let body = chars.slice(0, PREVIEW).join('');
  if (chars.length > PREVIEW) body += '…';
  if (!body) {
    body = message.image ? 'Enviou uma imagem' : message.gif ? 'Enviou um GIF' : 'Enviou uma mensagem';
  }
  const me = app.me() ?? '';
  if (message.reply_to && pingsMe(message) && !mentionsUser(message.content, me)) {
    body = `Respondeu você: ${body}`;
  }
  return [title, body];
}

/** The open chat was seen: its unread count goes, and its toasts leave the notification center. */
export function markRead(room: string) {
  if (app.chat.kept_unread === room) return;
  delete app.chat.mentions[room];
  const unread = app.chat.unread[room];
  if (unread) {
    if (app.chatRoom() === room) {
      const messages = app.chat.rooms[room]?.messages ?? [];
      const after = memory.seenAt(room) ?? messages[messages.length - unread - 1]?.created_at ?? 0;
      app.chat.divider = { room, after };
    }
    delete app.chat.unread[room];
    void invoke('notify_clear', { room }).catch(() => {});
  }
  memory.noteLatest(room);
}

/**
 * What the taskbar badge and the window title count: the unread messages that alert (private
 * ones, pings, and group ones when all of them alert). Other unread messages only light a dot.
 */
export function alertBadge(): Badge {
  const all = app.settings.group_alerts === GROUP_ALERTS_ALL;
  const badge: Badge = { count: 0, dot: false };
  for (const [room, unread] of Object.entries(app.chat.unread)) {
    const counted = !app.isMuted(room) && (isPrivate(room) || all) ? unread : Math.min(app.chat.mentions[room] ?? 0, unread);
    badge.count += counted;
    badge.dot ||= counted < unread;
  }
  return badge;
}

let shownBadge = '';
let trayKey = '';
let windowTitle = 'Telinha';

/** Puts the unread count over the taskbar button and in the window title, like Discord's "(3) Discord". */
export function syncTaskbar() {
  const badge = alertBadge();
  const shown: Badge = app.settings.taskbar_badge ? badge : { count: 0, dot: false };
  const key = `${shown.count}/${shown.dot}`;
  const dnd = app.dndOn();
  const tray = `${badge.count}:${badge.dot}:${dnd}`;
  if (!app.mobile && tray !== trayKey) {
    trayKey = tray;
    void invoke('tray_state', { count: badge.count, dot: badge.dot, dnd }).catch(() => {});
  }
  if (!app.mobile && key !== shownBadge) {
    shownBadge = key;
    void invoke('taskbar_badge', { count: shown.count, dot: shown.dot }).catch(() => {});
  }
  const title = badge.count > 0 ? `(${badge.count}) Telinha` : 'Telinha';
  if (title !== windowTitle) {
    windowTitle = title;
    document.title = title;
    void getCurrentWindow().setTitle(title).catch(() => {});
  }
}

/** The window came to the front or went to the back. */
export function windowActivated(active: boolean) {
  app.window_active = active;
  const room = app.chatRoom();
  if (active && room) markRead(room);
}

/** A Windows toast was clicked: brings the window up on its chat. */
export function alertClicked(room: string) {
  if (room === FRIENDS_ALERT) {
    if (app.user) {
      closeOverlays();
      app.showFriendRequests();
    }
  } else openRoom(room);
  if (app.mobile) return;
  const win = getCurrentWindow();
  void win.show().then(() => win.unminimize()).then(() => win.setFocus()).catch(() => {});
}

export function openRoom(room: string) {
  const cut = room.indexOf('/');
  const group = cut >= 0 ? room.slice(0, cut) : room;
  const channel = cut >= 0 ? room.slice(cut + 1) : null;
  const known = app.groups.some((g) => g.id === group) || app.dm_rooms.has(group);
  if (app.user && known) {
    closeOverlays();
    if (channel) app.chat.text_channel[group] = channel;
    if (app.selected?.id !== group) app.selectGroup(group);
    if (!channel && !app.dm_rooms.has(group) && (app.room_streams[group]?.length ?? 0) > 0) {
      app.showStage(true);
    } else if (channel && app.selected?.channels.some((c) => c.id === channel)) {
      app.openChannel(channel);
    } else if (channel) {
      // The channel list is still on its way: the remembered channel opens.
      app.chat.stage_view = false;
      app.chatRoomChanged();
    } else if (app.chat.dm_hidden) {
      // `toggle_dm_chat`.
      app.chat.dm_hidden = false;
      app.chat.picker = null;
      app.chat.stick = true;
      app.chatRoomChanged();
    }
    if (app.mobile) app.mobile_panel = 'none';
  }
}

/** Menus and viewers that would cover the chat a toast opens. */
function closeOverlays() {
  for (const close of overlayClosers) close();
  app.chat.picker = null;
  if (app.group_settings_open) groupAdmin.closeGroupSettings();
  // The theme editor stays: the toast must not throw its edits away.
  if (app.settings_open && !settingsUi.editor.editing) settingsUi.dismiss();
}

/** Starts keeping the taskbar and the window title in step, and listens for clicks on Windows toasts. Returns the stop. */
export function startAlerts(): () => void {
  const stopEffects = $effect.root(() => {
    $effect(() => {
      syncTaskbar();
    });
  });
  let stopClicks = () => {};
  void listen<string>('alert-clicked', ({ payload }) => alertClicked(payload)).then((un) => (stopClicks = un));
  return () => {
    stopEffects();
    stopClicks();
  };
}
