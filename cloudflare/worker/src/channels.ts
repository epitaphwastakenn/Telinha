import { isColor } from "./appearance-schema";
import { deleteImages } from "./images";
import { body, Env, error, json, marks, member, noContent, Role, roomEvent, rowsOf } from "./lib";
import { UserCall } from "./router";

export type ChannelKind = "text" | "stream";

export interface Channel {
  id: string;
  group_id: string;
  kind: ChannelKind;
  name: string;
  position: number;
  restricted: number;
}

const channelNameMax = 32;
const roleNameMax = 24;
const maxChannels: Record<ChannelKind, number> = { text: 20, stream: 10 };
const maxRoles = 20;
const kindLabel: Record<ChannelKind, string> = { text: "de texto", stream: "de transmissão" };

/// Collapses whitespace and trims; null when empty or longer than `max` characters.
function cleanName(value: unknown, max: number): string | null {
  if (typeof value !== "string") return null;
  const name = value.replace(/\s+/g, " ").trim();
  return name && [...name].length <= max ? name : null;
}

const channelColumns = "id, group_id, kind, name, position, restricted";

type ChannelRow = Channel;
type AllowedRow = { channel_id: string; role_id: string };
type RoleRow = { id: string; name: string; color: number | null; position: number };
type MemberRoleRow = { user_id: string; role_id: string };

export function channelQueries(env: Env, groupId: string) {
  return [
    env.DB.prepare(`SELECT ${channelColumns} FROM channels WHERE group_id = ?
      ORDER BY kind, position, created_at`).bind(groupId),
    env.DB.prepare(`SELECT cr.channel_id, cr.role_id FROM channel_roles cr
      JOIN channels c ON c.id = cr.channel_id WHERE c.group_id = ?`).bind(groupId),
  ];
}

export function roleQueries(env: Env, groupId: string) {
  return [
    env.DB.prepare("SELECT id, name, color, position FROM roles WHERE group_id = ? ORDER BY position, created_at").bind(groupId),
    env.DB.prepare("SELECT user_id, role_id FROM member_roles WHERE group_id = ?").bind(groupId),
  ];
}

/// The group's channels in sidebar order, each with the roles allowed to talk in it.
export function channelList(channels: unknown[], allowed: unknown[]) {
  return (channels as ChannelRow[]).map(({ group_id: _, restricted, ...channel }) => ({
    ...channel, restricted: restricted === 1,
    roles: (allowed as AllowedRow[]).filter(row => row.channel_id === channel.id).map(row => row.role_id),
  }));
}

/// Custom roles of each member (the built-in Admin is `memberships.role`).
export function memberRoleMap(rows: unknown[]) {
  const roles: Record<string, string[]> = {};
  for (const row of rows as MemberRoleRow[]) (roles[row.user_id] ??= []).push(row.role_id);
  return roles;
}

export const roleList = (rows: unknown[]) => rows as RoleRow[];

async function listChannels(env: Env, groupId: string) {
  const [channels, allowed] = await rowsOf(env, channelQueries(env, groupId));
  return channelList(channels, allowed);
}

/// Who is asking and which channel a request talks about: the one named (it must be of
/// `kind` and in the group), or the group's first one of that kind for callers that
/// name none (older apps). Private conversations have no channels: null. Nothing when
/// the user is not in the group or the channel is not found.
export async function channelAccess(env: Env, groupId: string, userId: string, channelId: string | null | undefined, kind: ChannelKind) {
  const [access, channels] = await rowsOf(env, [
    env.DB.prepare(`SELECT m.role, g.kind FROM memberships m JOIN groups g ON g.id = m.group_id
      WHERE m.group_id = ? AND m.user_id = ?`).bind(groupId, userId),
    channelId
      ? env.DB.prepare(`SELECT ${channelColumns} FROM channels WHERE id = ? AND group_id = ? AND kind = ?`).bind(channelId, groupId, kind)
      : env.DB.prepare(`SELECT ${channelColumns} FROM channels WHERE group_id = ? AND kind = ?
        ORDER BY position, created_at LIMIT 1`).bind(groupId, kind),
  ]) as [{ role: Role; kind: string }[], Channel[]];
  if (!access.length) return null;
  const { role, kind: groupKind } = access[0];
  if (groupKind !== "group") return channelId ? null : { role, channel: null };
  return channels.length ? { role, channel: channels[0] } : null;
}

/// Whether someone may talk in a channel: everyone unless it is restricted; then the
/// owner, admins and whoever has one of its roles.
export async function canTalk(env: Env, channel: Channel | null, userId: string, role: string) {
  if (!channel || !channel.restricted || role !== "member") return true;
  return !!await env.DB.prepare(`SELECT 1 FROM channel_roles cr JOIN member_roles mr ON mr.role_id = cr.role_id
    WHERE cr.channel_id = ? AND mr.group_id = ? AND mr.user_id = ? LIMIT 1`)
    .bind(channel.id, channel.group_id, userId).first();
}

/// Default channels of a new group.
export function defaultChannels(env: Env, groupId: string, now: number) {
  return [
    env.DB.prepare("INSERT INTO channels VALUES (?, ?, 'text', 'chat', 0, 0, ?)").bind(crypto.randomUUID(), groupId, now),
    env.DB.prepare("INSERT INTO channels VALUES (?, ?, 'stream', 'palco', 0, 0, ?)").bind(crypto.randomUUID(), groupId, now),
  ];
}

/// Only the owner and admins of a real group (not a private conversation) manage it.
async function manager(env: Env, groupId: string, userId: string) {
  const access = await env.DB.prepare(`SELECT m.role, g.kind FROM memberships m JOIN groups g ON g.id = m.group_id
    WHERE m.group_id = ? AND m.user_id = ?`).bind(groupId, userId).first<{ role: Role; kind: string }>();
  if (!access) return error("grupo não encontrado", 404);
  if (access.kind !== "group") return error("conversas privadas não têm canais nem cargos", 403);
  if (access.role === "member") return error("só o dono e os admins podem fazer isso", 403);
  return null;
}

async function channelsChanged(env: Env, groupId: string) {
  const channels = await listChannels(env, groupId);
  await roomEvent(env, groupId, { type: "channels.updated", channels });
  return channels;
}

/// Roles also shape channels (who may talk), so both go out together.
async function rolesChanged(env: Env, groupId: string) {
  const [roleRows, assigned, channelRows, allowed] = await rowsOf(env, [...roleQueries(env, groupId), ...channelQueries(env, groupId)]);
  const [roles, member_roles, channels] = [roleList(roleRows), memberRoleMap(assigned), channelList(channelRows, allowed)];
  await roomEvent(env, groupId, { type: "roles.updated", roles, member_roles, channels });
  return { roles, member_roles, channels };
}

async function validRoles(env: Env, groupId: string, value: unknown): Promise<string[] | null> {
  if (!Array.isArray(value) || value.length > maxRoles || !value.every(id => typeof id === "string")) return null;
  const ids = [...new Set(value as string[])];
  if (!ids.length) return [];
  const found = await env.DB.prepare(`SELECT id FROM roles WHERE group_id = ? AND id IN (${marks(ids.length)})`)
    .bind(groupId, ...ids).all<{ id: string }>();
  return found.results.length === ids.length ? ids : null;
}

/// `POST /v1/groups/:id/channels {kind, name, restricted?, roles?}`
export async function createChannel({ request, env, user }: UserCall, groupId: string) {
  const denied = await manager(env, groupId, user.id);
  if (denied) return denied;
  const input = await body<{ kind?: string; name?: unknown; restricted?: unknown; roles?: unknown }>(request);
  if (input.kind !== "text" && input.kind !== "stream") return error("tipo de canal inválido");
  const kind = input.kind;
  const name = cleanName(input.name, channelNameMax);
  if (!name) return error(`use de 1 a ${channelNameMax} caracteres no nome do canal`);
  if (input.restricted !== undefined && typeof input.restricted !== "boolean") return error("permissão inválida");
  const roles = input.roles === undefined ? [] : await validRoles(env, groupId, input.roles);
  if (!roles) return error("cargo inválido");
  const count = await env.DB.prepare("SELECT COUNT(*) count, COALESCE(MAX(position), -1) last FROM channels WHERE group_id = ? AND kind = ?")
    .bind(groupId, kind).first<{ count: number; last: number }>();
  if (count!.count >= maxChannels[kind]) return error(`o grupo já tem ${maxChannels[kind]} canais ${kindLabel[kind]}`, 409);
  const id = crypto.randomUUID();
  await env.DB.batch([
    env.DB.prepare("INSERT INTO channels VALUES (?, ?, ?, ?, ?, ?, ?)")
      .bind(id, groupId, kind, name, count!.last + 1, input.restricted ? 1 : 0, Date.now()),
    ...roles.map(role => env.DB.prepare("INSERT INTO channel_roles VALUES (?, ?)").bind(id, role)),
  ]);
  const channels = await channelsChanged(env, groupId);
  return json({ channel: channels.find(c => c.id === id), channels }, 201);
}

/// `PATCH /v1/groups/:id/channels/:channel {name?, restricted?, roles?}`
export async function updateChannel({ request, env, user }: UserCall, groupId: string, channelId: string) {
  const denied = await manager(env, groupId, user.id);
  if (denied) return denied;
  const channel = await env.DB.prepare(`SELECT ${channelColumns} FROM channels WHERE id = ? AND group_id = ?`)
    .bind(channelId, groupId).first<Channel>();
  if (!channel) return error("canal não encontrado", 404);
  const input = await body<{ name?: unknown; restricted?: unknown; roles?: unknown }>(request);
  const writes: D1PreparedStatement[] = [];
  if (input.name !== undefined) {
    const name = cleanName(input.name, channelNameMax);
    if (!name) return error(`use de 1 a ${channelNameMax} caracteres no nome do canal`);
    writes.push(env.DB.prepare("UPDATE channels SET name = ? WHERE id = ?").bind(name, channelId));
  }
  if (input.restricted !== undefined) {
    if (typeof input.restricted !== "boolean") return error("permissão inválida");
    writes.push(env.DB.prepare("UPDATE channels SET restricted = ? WHERE id = ?").bind(input.restricted ? 1 : 0, channelId));
  }
  if (input.roles !== undefined) {
    const roles = await validRoles(env, groupId, input.roles);
    if (!roles) return error("cargo inválido");
    writes.push(env.DB.prepare("DELETE FROM channel_roles WHERE channel_id = ?").bind(channelId));
    for (const role of roles) writes.push(env.DB.prepare("INSERT INTO channel_roles VALUES (?, ?)").bind(channelId, role));
  }
  if (writes.length) await env.DB.batch(writes);
  const channels = await channelsChanged(env, groupId);
  return json({ channel: channels.find(c => c.id === channelId), channels });
}

/// `DELETE /v1/groups/:id/channels/:channel`: its messages go with it.
export async function deleteChannel({ env, user }: UserCall, groupId: string, channelId: string) {
  const denied = await manager(env, groupId, user.id);
  if (denied) return denied;
  const channel = await env.DB.prepare(`SELECT ${channelColumns} FROM channels WHERE id = ? AND group_id = ?`)
    .bind(channelId, groupId).first<Channel>();
  if (!channel) return error("canal não encontrado", 404);
  const count = await env.DB.prepare("SELECT COUNT(*) count FROM channels WHERE group_id = ? AND kind = ?")
    .bind(groupId, channel.kind).first<{ count: number }>();
  if (count!.count <= 1) return error(`o grupo precisa de pelo menos um canal ${kindLabel[channel.kind]}`, 409);
  if (channel.kind === "stream" && await env.DB.prepare("SELECT 1 FROM published_streams WHERE channel_id = ?").bind(channelId).first())
    return error("alguém está transmitindo neste canal; espere a transmissão acabar", 409);
  // A text channel's pictures go with its messages.
  const pictures = await env.DB.prepare("SELECT image FROM messages WHERE channel_id = ? AND image IS NOT NULL")
    .bind(channelId).all<{ image: string }>();
  await env.DB.prepare("DELETE FROM channels WHERE id = ?").bind(channelId).run();
  await deleteImages(env, groupId, pictures.results.map(row => row.image));
  await channelsChanged(env, groupId);
  return noContent();
}

function roleColor(value: unknown): number | null | undefined {
  if (value === null) return null;
  return isColor(value) ? value : undefined;
}

/// `POST /v1/groups/:id/roles {name, color}`
export async function createRole({ request, env, user }: UserCall, groupId: string) {
  const denied = await manager(env, groupId, user.id);
  if (denied) return denied;
  const input = await body<{ name?: unknown; color?: unknown }>(request);
  const name = cleanName(input.name, roleNameMax);
  if (!name) return error(`use de 1 a ${roleNameMax} caracteres no nome do cargo`);
  if (/^(admin|dono)$/i.test(name)) return error(`"${name}" já é um cargo do grupo`);
  const color = roleColor(input.color ?? null);
  if (color === undefined) return error("cor inválida");
  const count = await env.DB.prepare("SELECT COUNT(*) count, COALESCE(MAX(position), -1) last FROM roles WHERE group_id = ?")
    .bind(groupId).first<{ count: number; last: number }>();
  if (count!.count >= maxRoles) return error(`o grupo já tem ${maxRoles} cargos`, 409);
  const id = crypto.randomUUID();
  await env.DB.prepare("INSERT INTO roles VALUES (?, ?, ?, ?, ?, ?)").bind(id, groupId, name, color, count!.last + 1, Date.now()).run();
  const changed = await rolesChanged(env, groupId);
  return json({ role: changed.roles.find(r => r.id === id), ...changed }, 201);
}

/// `PATCH /v1/groups/:id/roles/:role {name?, color?}`
export async function updateRole({ request, env, user }: UserCall, groupId: string, roleId: string) {
  const denied = await manager(env, groupId, user.id);
  if (denied) return denied;
  if (!await env.DB.prepare("SELECT 1 FROM roles WHERE id = ? AND group_id = ?").bind(roleId, groupId).first())
    return error("cargo não encontrado", 404);
  const input = await body<{ name?: unknown; color?: unknown }>(request);
  const writes: D1PreparedStatement[] = [];
  if (input.name !== undefined) {
    const name = cleanName(input.name, roleNameMax);
    if (!name) return error(`use de 1 a ${roleNameMax} caracteres no nome do cargo`);
    if (/^(admin|dono)$/i.test(name)) return error(`"${name}" já é um cargo do grupo`);
    writes.push(env.DB.prepare("UPDATE roles SET name = ? WHERE id = ?").bind(name, roleId));
  }
  if (input.color !== undefined) {
    const color = roleColor(input.color);
    if (color === undefined) return error("cor inválida");
    writes.push(env.DB.prepare("UPDATE roles SET color = ? WHERE id = ?").bind(color, roleId));
  }
  if (writes.length) await env.DB.batch(writes);
  const changed = await rolesChanged(env, groupId);
  return json({ role: changed.roles.find(r => r.id === roleId), ...changed });
}

/// `DELETE /v1/groups/:id/roles/:role`: members lose it and channels stop listing it.
export async function deleteRole({ env, user }: UserCall, groupId: string, roleId: string) {
  const denied = await manager(env, groupId, user.id);
  if (denied) return denied;
  const deleted = await env.DB.prepare("DELETE FROM roles WHERE id = ? AND group_id = ?").bind(roleId, groupId).run();
  if (!deleted.meta.changes) return error("cargo não encontrado", 404);
  await rolesChanged(env, groupId);
  return noContent();
}

/// `PUT /v1/groups/:id/members/:user/roles {roles}`: the member's custom roles.
export async function setMemberRoles({ request, env, user }: UserCall, groupId: string, targetId: string) {
  const denied = await manager(env, groupId, user.id);
  if (denied) return denied;
  if (!await member(env, groupId, targetId)) return error("integrante não encontrado", 404);
  const roles = await validRoles(env, groupId, (await body<{ roles?: unknown }>(request)).roles);
  if (!roles) return error("cargo inválido");
  await env.DB.batch([
    env.DB.prepare("DELETE FROM member_roles WHERE group_id = ? AND user_id = ?").bind(groupId, targetId),
    ...roles.map(role => env.DB.prepare("INSERT INTO member_roles VALUES (?, ?, ?)").bind(groupId, targetId, role)),
  ]);
  const changed = await rolesChanged(env, groupId);
  return json({ roles: changed.member_roles[targetId] ?? [] });
}
