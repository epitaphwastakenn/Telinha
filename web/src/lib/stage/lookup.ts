import { shown as shortcutShown } from '../shortcuts';
import { app, streamChannelOf } from '../state.svelte';
import { stageUserColor } from './annotationMath';
import type { StageUser } from './types';

export function resolveStageUser(groupId: string, userId: string): StageUser {
  const group = app.rooms.selected?.id === groupId ? app.rooms.selected : app.rooms.groupCache[groupId];
  const member = group?.members.find((m) => m.id === userId);
  if (member) {
    const color = member.name_color && member.name_color > 0 ? member.name_color : stageUserColor(member.display_name);
    return { display_name: member.display_name, avatar_version: member.avatar_version, avatar_animated: !!member.avatar_animated, color };
  }
  if (app.account.user?.id === userId) {
    const u = app.account.user;
    const color = u.name_color && u.name_color > 0 ? u.name_color : stageUserColor(u.display_name);
    return { display_name: u.display_name, avatar_version: u.avatar_version, avatar_animated: !!u.avatar_animated, color };
  }
  const friend = app.friends.friend(userId)?.user;
  if (friend) {
    const color = friend.name_color && friend.name_color > 0 ? friend.name_color : stageUserColor(friend.display_name);
    return { display_name: friend.display_name, avatar_version: friend.avatar_version, avatar_animated: !!friend.avatar_animated, color };
  }
  return { display_name: 'Alguém', avatar_version: 0, avatar_animated: false, color: app.palette.accent };
}

/** The name of the channel a person's stream is live in, in a room (`stream_place`). */
export function streamPlace(room: string, userId: string): string | null {
  const group = app.rooms.selected?.id === room ? app.rooms.selected : app.rooms.groupCache[room];
  const stream = app.rooms.streams[room]?.find((s) => s.user_id === userId);
  if (!group || !stream) return null;
  const channel = streamChannelOf(group, stream);
  return group.channels.find((c) => c.id === channel)?.name ?? null;
}

/** The avatar picture version of a person in the open room (or you, or a friend). */
export function avatarVersion(userId: string): number {
  return (
    app.rooms.selected?.members.find((m) => m.id === userId)?.avatar_version ??
    (app.account.me() === userId ? app.account.user?.avatar_version : app.friends.friend(userId)?.user.avatar_version) ??
    0
  );
}

/** The decoration a stream's person wears (members of the open group only). */
export function decorationOf(userId: string): string | null {
  return app.rooms.selected?.members.find((m) => m.id === userId)?.decoration ?? null;
}

export function fontOf(userId: string): string | null {
  return (
    app.rooms.selected?.members.find((m) => m.id === userId)?.name_font ??
    (app.account.me() === userId ? app.account.user?.name_font : app.friends.friend(userId)?.user.name_font) ??
    null
  );
}

export function themeOf(userId: string): string | null {
  return (
    app.rooms.selected?.members.find((m) => m.id === userId)?.profile_theme ??
    (app.account.me() === userId ? app.account.user?.profile_theme : app.friends.friend(userId)?.user.profile_theme) ??
    null
  );
}

/** The shortcut of an action, as written on the keyboard. */
export const keysShown = (id: string) => shortcutShown(app.settings, id);
