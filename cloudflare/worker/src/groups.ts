import { channelList, channelQueries, defaultChannels, memberRoleMap, roleList, roleQueries } from "./channels";
import { purgeImages } from "./images";
import { getFile, pictureType, putFile } from "./files";
import { body, Env, error, json, member, noContent, picture, Role, roomCall, roomEvent, roomOf, rowsOf, sha256, text, token, userColumns } from "./lib";
import { revokeRealtime } from "./realtime";
import { UserCall } from "./router";

const groupNameMax = 50;
const groupCap = 25;
const maxIcon = 1_000_000;
const day = 86400_000;

function groupName(value: unknown): string | null {
  if (typeof value !== "string") return null;
  // Keep inner spaces, collapse runs, trim the ends.
  const name = value.replace(/\s+/g, " ").trim();
  return name && name.length <= groupNameMax ? name : null;
}

async function memberCount(env: Env, groupId: string) {
  const row = await env.DB.prepare("SELECT COUNT(*) count FROM memberships WHERE group_id = ?")
    .bind(groupId).first<{ count: number }>();
  return row!.count;
}

export async function listGroups({ env, user }: UserCall) {
  const [groups, invites] = await rowsOf(env, [
    env.DB.prepare(`SELECT g.id, g.name, g.icon_version, m.role
      FROM groups g JOIN memberships m ON m.group_id = g.id
      WHERE m.user_id = ? AND g.kind = 'group' ORDER BY g.name`).bind(user.id),
    env.DB.prepare(`SELECT i.id, i.group_id, g.name, i.expires_at
      FROM invitations i JOIN groups g ON g.id = i.group_id
      WHERE i.invited_username = ? COLLATE NOCASE AND i.used_at IS NULL AND i.expires_at > ?`)
      .bind(user.username, Date.now()),
  ]);
  return json({ groups, invites });
}

export async function createGroup({ request, env, user }: UserCall) {
  const name = groupName((await body<{ name?: unknown }>(request)).name);
  if (!name) return error("nome do grupo inválido");
  const id = crypto.randomUUID();
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare("INSERT INTO groups (id, name, owner_id, created_at) VALUES (?, ?, ?, ?)").bind(id, name, user.id, now),
    env.DB.prepare("INSERT INTO memberships VALUES (?, ?, 'owner', ?)").bind(id, user.id, now),
    ...defaultChannels(env, id, now),
  ]);
  return json({ id, name, role: "owner", icon_version: 0 }, 201);
}

export async function getGroup({ env, user }: UserCall, groupId: string) {
  const [access, groups, members, channels, allowed, roles, assigned] = await rowsOf(env, [
    env.DB.prepare("SELECT role FROM memberships WHERE group_id = ? AND user_id = ?").bind(groupId, user.id),
    env.DB.prepare("SELECT id, name, owner_id, icon_version, kind FROM groups WHERE id = ?").bind(groupId),
    env.DB.prepare(`SELECT ${userColumns}, m.role
      FROM memberships m JOIN users u ON u.id = m.user_id WHERE m.group_id = ?
      ORDER BY CASE m.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END, u.display_name`).bind(groupId),
    ...channelQueries(env, groupId),
    ...roleQueries(env, groupId),
  ]);
  if (!access.length) return error("grupo não encontrado", 404);
  const memberRoles = memberRoleMap(assigned);
  return json({ ...groups[0] as object, theme: null, channels: channelList(channels, allowed), roles: roleList(roles),
    members: (members as { id: string }[]).map(m => ({ ...m, roles: memberRoles[m.id] ?? [] })) });
}

export async function deleteGroup({ env, user }: UserCall, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (access?.role !== "owner") return error("somente o dono pode excluir o grupo", 403);
  // Tell connected members first; revoke-all closes live media and sockets while the
  // realtime rows still exist, then the group (and those rows) go away.
  await roomEvent(env, groupId, { type: "group.deleted" });
  await roomCall(env, groupId, "revoke-all", groupId);
  await env.DB.prepare("DELETE FROM groups WHERE id = ?").bind(groupId).run();
  await purgeImages(env, groupId);
  return noContent();
}

export async function createInvite({ request, env, user }: UserCall, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("sem permissão para convidar", 403);
  const count = await memberCount(env, groupId);
  if (count >= groupCap) return error("o grupo já possui 25 integrantes", 409);
  const input = await body<{ username?: unknown; max_uses?: number }>(request);
  const id = crypto.randomUUID();
  const now = Date.now();
  if (input.username) {
    const username = String(input.username).toLowerCase();
    if (!await env.DB.prepare("SELECT id FROM users WHERE username = ? COLLATE NOCASE").bind(username).first())
      return error("usuário não encontrado", 404);
    await env.DB.prepare(`INSERT INTO invitations
      (id, group_id, invited_username, code_hash, created_by, expires_at, used_by, used_at)
      VALUES (?, ?, ?, NULL, ?, ?, NULL, NULL)`)
      .bind(id, groupId, username, user.id, now + 7 * day).run();
    return json({ id, username, expires_at: now + 7 * day }, 201);
  }
  const maxUses = input.max_uses ?? 1;
  if (!Number.isInteger(maxUses) || maxUses < 1 || maxUses > groupCap - count)
    return error(`o convite deve permitir entre 1 e ${groupCap - count} pessoas`);
  const code = token(16);
  await env.DB.prepare(`INSERT INTO invitations
    (id, group_id, invited_username, code_hash, created_by, expires_at, used_by, used_at, max_uses, use_count)
    VALUES (?, ?, NULL, ?, ?, ?, NULL, NULL, ?, 0)`)
    .bind(id, groupId, await sha256(code), user.id, now + day, maxUses).run();
  return json({ id, code, expires_at: now + day }, 201);
}

export async function acceptInvite({ env, user }: UserCall, value: string) {
  const invite = await env.DB.prepare(`SELECT id, group_id, max_uses, use_count FROM invitations
    WHERE used_at IS NULL AND use_count < max_uses AND expires_at > ?
    AND (code_hash = ? OR invited_username = ? COLLATE NOCASE)`)
    .bind(Date.now(), await sha256(value), user.username)
    .first<{ id: string; group_id: string; max_uses: number; use_count: number }>();
  if (!invite) return error("convite inválido ou expirado", 404);
  if (await memberCount(env, invite.group_id) >= groupCap) return error("o grupo já possui 25 integrantes", 409);
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare("INSERT OR IGNORE INTO memberships VALUES (?, ?, 'member', ?)").bind(invite.group_id, user.id, now),
    env.DB.prepare(`UPDATE invitations SET used_by = ?, use_count = use_count + 1,
      used_at = CASE WHEN use_count + 1 >= max_uses THEN ? ELSE NULL END WHERE id = ?`)
      .bind(user.id, now, invite.id),
  ]);
  await roomEvent(env, invite.group_id, { type: "member.joined", user_id: user.id });
  return json({ group_id: invite.group_id });
}

export async function updateMember({ request, env, user }: UserCall, groupId: string, targetId: string) {
  const access = await member(env, groupId, user.id);
  if (access?.role !== "owner") return error("somente o dono pode alterar papéis", 403);
  const role = text((await body<{ role?: unknown }>(request)).role) as Role;
  if (!["admin", "member"].includes(role)) return error("papel inválido");
  await env.DB.prepare("UPDATE memberships SET role = ? WHERE group_id = ? AND user_id = ? AND role != 'owner'")
    .bind(role, groupId, targetId).run();
  await roomEvent(env, groupId, { type: "member.updated", user_id: targetId, role });
  return json({ role });
}

export async function removeMember({ env, user }: UserCall, groupId: string, targetId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("sem permissão", 403);
  const target = await member(env, groupId, targetId);
  if (!target || target.role === "owner" || (access.role === "admin" && target.role === "admin")) return error("não é possível remover este integrante", 403);
  await revokeRealtime(env, groupId, targetId);
  await env.DB.prepare("DELETE FROM memberships WHERE group_id = ? AND user_id = ?").bind(groupId, targetId).run();
  await roomCall(env, groupId, "revoke", targetId);
  return noContent();
}

export async function cleanupRealtime({ env, user }: UserCall, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (access?.role !== "owner") return error("somente o dono pode limpar transmissões", 403);
  return roomCall(env, groupId, "cleanup", groupId);
}

export async function renameGroup({ request, env, user }: UserCall, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("somente o dono e os admins podem renomear o grupo", 403);
  const name = groupName((await body<{ name?: unknown }>(request)).name);
  if (!name) return error(`use de 1 a ${groupNameMax} caracteres no nome do grupo`);
  const [, groups] = await rowsOf(env, [
    env.DB.prepare("UPDATE groups SET name = ? WHERE id = ?").bind(name, groupId),
    env.DB.prepare("SELECT icon_version FROM groups WHERE id = ?").bind(groupId),
  ]);
  const { icon_version } = groups[0] as { icon_version: number };
  await roomEvent(env, groupId, { type: "group.updated", name, icon_version });
  return json({ id: groupId, name, icon_version });
}

export async function setGroupIcon({ request, env, user }: UserCall, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("somente o dono e os admins podem mudar o ícone", 403);
  const icon = await request.arrayBuffer();
  if (icon.byteLength > maxIcon || pictureType(icon) !== "image/png") return error("imagem PNG inválida");
  const refused = await putFile(env, `group-icons/${groupId}.png`, icon, "image/png");
  if (refused) return refused;
  const [, groups] = await rowsOf(env, [
    env.DB.prepare("UPDATE groups SET icon_version = icon_version + 1 WHERE id = ?").bind(groupId),
    env.DB.prepare("SELECT name, icon_version FROM groups WHERE id = ?").bind(groupId),
  ]);
  const group = groups[0] as { name: string; icon_version: number };
  await roomEvent(env, groupId, { type: "group.updated", name: group.name, icon_version: group.icon_version });
  return json({ id: groupId, ...group });
}

export async function groupIcon({ env, user }: UserCall, groupId: string) {
  if (!await member(env, groupId, user.id)) return error("grupo não encontrado", 404);
  const file = await getFile(env, `group-icons/${groupId}.png`);
  return file ? picture({ ...file, type: "image/png" }, "image/png", "private") : error("ícone não encontrado", 404);
}

export async function live({ request, env, user }: UserCall, groupId: string) {
  if (request.headers.get("upgrade") !== "websocket") return error("rota não encontrada", 404);
  if (!await member(env, groupId, user.id)) return error("sem acesso ao grupo", 403);
  const headers = new Headers(request.headers);
  headers.set("x-user-id", user.id);
  headers.set("x-group-id", groupId);
  headers.set("x-display-name", user.display_name);
  return roomOf(env, groupId).fetch(new Request("https://room/live", { headers }));
}
