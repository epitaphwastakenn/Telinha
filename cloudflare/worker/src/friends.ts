import { purgeImages } from "./images";
import { body, Env, error, json, noContent, notifyUser, roomCall, roomEvent, rowsOf, User, userColumns } from "./lib";
import { UserCall } from "./router";

const friendsChanged = (env: Env, userId: string) => notifyUser(env, userId, { type: "friends.updated" });

const usernamePattern = /^[a-z0-9_]{3,24}$/;
/// Friends plus pending requests one account can hold.
const friendsMax = 300;

interface Mutual { id: string; name: string; icon_version: number }

interface Friendship {
  user_id: string;
  friend_id: string;
  status: "pending" | "accepted";
  dm_id: string | null;
}

async function pair(env: Env, a: string, b: string) {
  return env.DB.prepare(`SELECT user_id, friend_id, status, dm_id FROM friendships
    WHERE (user_id = ?1 AND friend_id = ?2) OR (user_id = ?2 AND friend_id = ?1)`)
    .bind(a, b).first<Friendship>();
}

/// Friends, incoming and outgoing requests, each with the other person's public profile.
export async function listFriends({ env, user }: UserCall) {
  type Row = User & { status: string; dm_id: string | null; created_at: number; accepted_at: number | null; outgoing: number };
  const [rows, shared] = await rowsOf(env, [env.DB.prepare(`SELECT ${userColumns}, f.status, f.dm_id, f.created_at, f.accepted_at,
      f.user_id = ?1 outgoing
    FROM friendships f
    JOIN users u ON u.id = CASE WHEN f.user_id = ?1 THEN f.friend_id ELSE f.user_id END
    WHERE f.user_id = ?1 OR f.friend_id = ?1
    ORDER BY u.display_name COLLATE NOCASE`).bind(user.id),
  env.DB.prepare(`SELECT b.user_id, g.id, g.name, g.icon_version FROM memberships a
    JOIN memberships b ON b.group_id = a.group_id AND b.user_id != a.user_id
    JOIN groups g ON g.id = a.group_id AND g.kind = 'group'
    WHERE a.user_id = ? ORDER BY g.name`).bind(user.id)]) as [Row[], ({ user_id: string } & Mutual)[]];
  const mutual = new Map<string, Mutual[]>();
  for (const { user_id, ...group } of shared) mutual.set(user_id, [...(mutual.get(user_id) ?? []), group]);
  type Request = { user: User; created_at: number; mutual_groups: Mutual[] };
  const friends: Array<{ user: User; dm_id: string | null; since: number; mutual_groups: Mutual[] }> = [];
  const incoming: Request[] = [], outgoing: Request[] = [];
  for (const { status, dm_id, created_at, accepted_at, outgoing: out, ...profile } of rows) {
    if (status === "accepted") {
      friends.push({ user: profile, dm_id, since: accepted_at ?? created_at, mutual_groups: mutual.get(profile.id) ?? [] });
    } else {
      (out ? outgoing : incoming).push({ user: profile, created_at, mutual_groups: mutual.get(profile.id) ?? [] });
    }
  }
  return json({ friends, incoming, outgoing });
}

async function openDm(env: Env, requester: string, accepter: string) {
  const id = crypto.randomUUID();
  const now = Date.now();
  // Both are plain members, so none of the group management routes apply to a DM.
  await env.DB.batch([
    env.DB.prepare("INSERT INTO groups (id, name, owner_id, created_at, kind) VALUES (?, '', ?, ?, 'dm')").bind(id, accepter, now),
    env.DB.prepare("INSERT INTO memberships VALUES (?, ?, 'member', ?)").bind(id, requester, now),
    env.DB.prepare("INSERT INTO memberships VALUES (?, ?, 'member', ?)").bind(id, accepter, now),
    env.DB.prepare(`UPDATE friendships SET status = 'accepted', dm_id = ?, accepted_at = ?
      WHERE user_id = ? AND friend_id = ?`).bind(id, now, requester, accepter),
  ]);
  return id;
}

export async function sendRequest({ request, env, user }: UserCall) {
  const username = String((await body<{ username?: string }>(request)).username ?? "")
    .trim().replace(/^@/, "").toLowerCase();
  if (!usernamePattern.test(username)) return error("nome de usuário inválido: use de 3 a 24 letras, números ou _");
  const target = await env.DB.prepare(`SELECT ${userColumns} FROM users u WHERE u.username = ? COLLATE NOCASE`)
    .bind(username).first<User>();
  if (!target) return error("não encontramos ninguém com esse nome de usuário", 404);
  if (target.id === user.id) return error("você não pode adicionar a si mesmo");
  const existing = await pair(env, user.id, target.id);
  if (existing?.status === "accepted") return error(`você e @${target.username} já são amigos`, 409);
  if (existing?.user_id === user.id) return error(`você já enviou um pedido para @${target.username}`, 409);
  if (existing) {
    // They already asked us: sending one back accepts it.
    const dm_id = await openDm(env, target.id, user.id);
    await friendsChanged(env, target.id);
    return json({ status: "accepted", user: target, dm_id });
  }
  const count = await env.DB.prepare("SELECT COUNT(*) count FROM friendships WHERE user_id = ?1 OR friend_id = ?1")
    .bind(user.id).first<{ count: number }>();
  if (count!.count >= friendsMax) return error(`limite de ${friendsMax} amigos e pedidos atingido`, 409);
  await env.DB.prepare("INSERT INTO friendships (user_id, friend_id, status, dm_id, created_at) VALUES (?, ?, 'pending', NULL, ?)")
    .bind(user.id, target.id, Date.now()).run();
  await friendsChanged(env, target.id);
  return json({ status: "pending", user: target }, 201);
}

export async function acceptRequest({ env, user }: UserCall, requesterId: string) {
  const row = await env.DB.prepare("SELECT status FROM friendships WHERE user_id = ? AND friend_id = ?")
    .bind(requesterId, user.id).first<{ status: string }>();
  if (row?.status !== "pending") return error("pedido de amizade não encontrado", 404);
  const dm_id = await openDm(env, requesterId, user.id);
  await friendsChanged(env, requesterId);
  return json({ status: "accepted", dm_id });
}

/// Declines, cancels or ends a friendship. Ending one also closes the private conversation.
export async function removeFriend({ env, user }: UserCall, otherId: string) {
  const row = await pair(env, user.id, otherId);
  if (!row) return error("amizade não encontrada", 404);
  if (row.dm_id) {
    await roomEvent(env, row.dm_id, { type: "group.deleted" });
    await roomCall(env, row.dm_id, "revoke-all", row.dm_id);
    await env.DB.prepare("DELETE FROM groups WHERE id = ?").bind(row.dm_id).run();
    await purgeImages(env, row.dm_id);
  }
  await env.DB.prepare("DELETE FROM friendships WHERE user_id = ? AND friend_id = ?").bind(row.user_id, row.friend_id).run();
  await friendsChanged(env, otherId);
  return noContent();
}
