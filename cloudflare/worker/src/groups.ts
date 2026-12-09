import { defaultChannels, listChannels, listRoles, memberRoles } from "./channels";
import { purgeImages } from "./images";
import { deleteFile, getFile, putFile } from "./files";
import { body, Env, error, json, member, roomEvent, sha256, token, User, USER_COLUMNS } from "./lib";

const GROUP_NAME_MAX = 50;

function groupName(value: unknown): string | null {
  if (typeof value !== "string") return null;
  // Keep inner spaces, collapse runs, trim the ends.
  const name = value.replace(/\s+/g, " ").trim();
  return name && name.length <= GROUP_NAME_MAX ? name : null;
}

export async function listGroups(env: Env, user: User) {
  const groups = await env.DB.prepare(`SELECT g.id, g.name, g.icon_version, m.role
    FROM groups g JOIN memberships m ON m.group_id = g.id
    WHERE m.user_id = ? AND g.kind = 'group' ORDER BY g.name`).bind(user.id).all();
  const invites = await env.DB.prepare(`SELECT i.id, i.group_id, g.name, i.expires_at
    FROM invitations i JOIN groups g ON g.id = i.group_id
    WHERE i.invited_username = ? COLLATE NOCASE AND i.used_at IS NULL AND i.expires_at > ?`)
    .bind(user.username, Date.now()).all();
  return json({ groups: groups.results, invites: invites.results });
}

export async function createGroup(request: Request, env: Env, user: User) {
  const name = groupName((await body<{ name: string }>(request)).name);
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

export async function getGroup(env: Env, user: User, groupId: string) {
  if (!await member(env, groupId, user.id)) return error("grupo não encontrado", 404);
  const group = await env.DB.prepare("SELECT id, name, owner_id, icon_version, kind FROM groups WHERE id = ?").bind(groupId).first<{ id: string; name: string; owner_id: string; icon_version: number; kind: string }>();
  const members = await env.DB.prepare(`SELECT ${USER_COLUMNS}, m.role
    FROM memberships m JOIN users u ON u.id = m.user_id WHERE m.group_id = ?
    ORDER BY CASE m.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END, u.display_name`)
    .bind(groupId).all<{ id: string }>();
  const [channels, roles, assigned] = await Promise.all([listChannels(env, groupId), listRoles(env, groupId), memberRoles(env, groupId)]);
  return json({ ...group, theme: null, channels, roles,
    members: members.results.map(m => ({ ...m, roles: assigned[m.id] ?? [] })) });
}

export async function deleteGroup(env: Env, user: User, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (access?.role !== "owner") return error("somente o dono pode excluir o grupo", 403);
  // Tell connected members first; revoke-all closes live media and sockets while the
  // realtime rows still exist, then the group (and those rows) go away.
  await roomEvent(env, groupId, { type: "group.deleted" });
  await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/revoke-all", { method: "POST", body: groupId });
  await env.DB.prepare("DELETE FROM groups WHERE id = ?").bind(groupId).run();
  await purgeImages(env, groupId);
  return new Response(null, { status: 204 });
}

export async function createInvite(request: Request, env: Env, user: User, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("sem permissão para convidar", 403);
  const count = await env.DB.prepare("SELECT COUNT(*) count FROM memberships WHERE group_id = ?")
    .bind(groupId).first<{ count: number }>();
  if (count!.count >= 25) return error("o grupo já possui 25 integrantes", 409);
  const input = await body<{ username?: string; max_uses?: number }>(request);
  const id = crypto.randomUUID();
  const now = Date.now();
  if (input.username) {
    const username = input.username.toLowerCase();
    if (!await env.DB.prepare("SELECT id FROM users WHERE username = ? COLLATE NOCASE").bind(username).first())
      return error("usuário não encontrado", 404);
    await env.DB.prepare(`INSERT INTO invitations
      (id, group_id, invited_username, code_hash, created_by, expires_at, used_by, used_at)
      VALUES (?, ?, ?, NULL, ?, ?, NULL, NULL)`)
      .bind(id, groupId, username, user.id, now + 7 * 86400_000).run();
    return json({ id, username, expires_at: now + 7 * 86400_000 }, 201);
  }
  const maxUses = input.max_uses ?? 1;
  if (!Number.isInteger(maxUses) || maxUses < 1 || maxUses > 25 - count!.count)
    return error(`o convite deve permitir entre 1 e ${25 - count!.count} pessoas`);
  const code = token(16);
  await env.DB.prepare(`INSERT INTO invitations
    (id, group_id, invited_username, code_hash, created_by, expires_at, used_by, used_at, max_uses, use_count)
    VALUES (?, ?, NULL, ?, ?, ?, NULL, NULL, ?, 0)`)
    .bind(id, groupId, await sha256(code), user.id, now + 86400_000, maxUses).run();
  return json({ id, code, expires_at: now + 86400_000 }, 201);
}

export async function acceptInvite(env: Env, user: User, value: string) {
  const invite = await env.DB.prepare(`SELECT id, group_id, max_uses, use_count FROM invitations
    WHERE used_at IS NULL AND use_count < max_uses AND expires_at > ?
    AND (code_hash = ? OR invited_username = ? COLLATE NOCASE)`)
    .bind(Date.now(), await sha256(value), user.username)
    .first<{ id: string; group_id: string; max_uses: number; use_count: number }>();
  if (!invite) return error("convite inválido ou expirado", 404);
  const count = await env.DB.prepare("SELECT COUNT(*) count FROM memberships WHERE group_id = ?")
    .bind(invite.group_id).first<{ count: number }>();
  if (count!.count >= 25) return error("o grupo já possui 25 integrantes", 409);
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

export async function updateMember(request: Request, env: Env, user: User, groupId: string, targetId: string) {
  const access = await member(env, groupId, user.id);
  if (access?.role !== "owner") return error("somente o dono pode alterar papéis", 403);
  const { role } = await body<{ role: "admin" | "member" }>(request);
  if (!['admin', 'member'].includes(role)) return error("papel inválido");
  await env.DB.prepare("UPDATE memberships SET role = ? WHERE group_id = ? AND user_id = ? AND role != 'owner'")
    .bind(role, groupId, targetId).run();
  await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/event", {
    method: "POST", body: JSON.stringify({ type: "member.updated", user_id: targetId, role })
  });
  return json({ role });
}

export async function removeMember(env: Env, user: User, groupId: string, targetId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("sem permissão", 403);
  const target = await member(env, groupId, targetId);
  if (!target || target.role === "owner" || (access.role === "admin" && target.role === "admin")) return error("não é possível remover este integrante", 403);
  const { revokeRealtime } = await import("./realtime");
  await revokeRealtime(env, groupId, targetId);
  await env.DB.prepare("DELETE FROM memberships WHERE group_id = ? AND user_id = ?").bind(groupId, targetId).run();
  await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/revoke", { method: "POST", body: targetId });
  return new Response(null, { status: 204 });
}

export async function cleanupRealtime(env: Env, user: User, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (access?.role !== "owner") return error("somente o dono pode limpar transmissões", 403);
  return env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/cleanup", {
    method: "POST", body: groupId,
  });
}

export async function renameGroup(request: Request, env: Env, user: User, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("somente o dono e os admins podem renomear o grupo", 403);
  const name = groupName((await body<{ name: string }>(request)).name);
  if (!name) return error(`use de 1 a ${GROUP_NAME_MAX} caracteres no nome do grupo`);
  await env.DB.prepare("UPDATE groups SET name = ? WHERE id = ?").bind(name, groupId).run();
  const group = await env.DB.prepare("SELECT icon_version FROM groups WHERE id = ?").bind(groupId).first<{ icon_version: number }>();
  await roomEvent(env, groupId, { type: "group.updated", name, icon_version: group!.icon_version });
  return json({ id: groupId, name, icon_version: group!.icon_version });
}

const PNG = [137, 80, 78, 71, 13, 10, 26, 10];

export async function setGroupIcon(request: Request, env: Env, user: User, groupId: string) {
  const access = await member(env, groupId, user.id);
  if (!access || access.role === "member") return error("somente o dono e os admins podem mudar o ícone", 403);
  const icon = await request.arrayBuffer();
  const signature = new Uint8Array(icon, 0, Math.min(8, icon.byteLength));
  if (icon.byteLength > 1_000_000 || !PNG.every((value, i) => signature[i] === value)) return error("imagem PNG inválida");
  const refused = await putFile(env, `group-icons/${groupId}.png`, icon, "image/png");
  if (refused) return refused;
  await env.DB.prepare("UPDATE groups SET icon_version = icon_version + 1 WHERE id = ?").bind(groupId).run();
  const group = await env.DB.prepare("SELECT name, icon_version FROM groups WHERE id = ?").bind(groupId).first<{ name: string; icon_version: number }>();
  await roomEvent(env, groupId, { type: "group.updated", name: group!.name, icon_version: group!.icon_version });
  return json({ id: groupId, ...group });
}

export async function groupIcon(env: Env, user: User, groupId: string) {
  if (!await member(env, groupId, user.id)) return error("grupo não encontrado", 404);
  const file = await getFile(env, `group-icons/${groupId}.png`);
  if (!file) return error("ícone não encontrado", 404);
  return new Response(file.body, { headers: { "content-type": "image/png",
    "cache-control": "private, max-age=31536000, immutable", etag: file.etag } });
}
