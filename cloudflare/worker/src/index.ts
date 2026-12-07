import { bootstrap, login, recover, register, renewRecoveryCode } from "./auth";
import { acceptInvite, cleanupRealtime, createGroup, createInvite, deleteGroup, getGroup, groupIcon, listGroups, removeMember, renameGroup, setGroupIcon, updateMember } from "./groups";
import { deleteMessage, editMessage, listMessages, react, sendMessage, typing } from "./chat";
import { createChannel, createRole, deleteChannel, deleteRole, setMemberRoles, updateChannel, updateRole } from "./channels";
import { acceptRequest, listFriends, removeFriend, sendRequest } from "./friends";
import { searchGifs } from "./gifs";
import { getImage, imageStorage } from "./images";
import { deleteFile, getFile, putFile } from "./files";
import { currentUser, Env, error, json, User, USER_COLUMNS } from "./lib";
import { invitePage, meta } from "./meta";
import { isAppearance, isColor } from "./appearance-schema";
import { activate, closeTracks, newSession, publish, ready, renegotiate, subscribe, subscribeAudio, usage } from "./realtime";
export { Room } from "./room";
export { Usage } from "./usage";

async function broadcastProfile(env: Env, user: User) {
  const groups = await env.DB.prepare("SELECT group_id FROM memberships WHERE user_id = ?")
    .bind(user.id).all<{ group_id: string }>();
  await Promise.all(groups.results.map(({ group_id }) =>
    env.ROOMS.get(env.ROOMS.idFromName(group_id)).fetch("https://room/event", {
      method: "POST",
      body: JSON.stringify({ type: "profile.updated", user_id: user.id,
        display_name: user.display_name, avatar_version: user.avatar_version, name_color: user.name_color,
        bio: user.bio, decoration: user.decoration, nameplate: user.nameplate, profile_theme: user.profile_theme, name_font: user.name_font, avatar_animated: user.avatar_animated,
        banner_version: user.banner_version, banner_color: user.banner_color, banner_animated: user.banner_animated }),
    })));
}

async function handle(request: Request, env: Env): Promise<Response> {
  const url = new URL(request.url);
  const path = url.pathname;
  const method = request.method;

  if (method === "GET" && path === "/health") return json({ ok: true });
  if (method === "GET" && path === "/v1/meta") return json(await meta(env));
  if (method === "GET" && /^\/i\/[A-Za-z0-9_-]{1,64}$/.test(path)) return invitePage(url);
  if (method === "POST" && path === "/v1/auth/bootstrap") return bootstrap(request, env);
  if (method === "POST" && path === "/v1/auth/register") return register(request, env);
  if (method === "POST" && path === "/v1/auth/login") return login(request, env);
  if (method === "POST" && path === "/v1/auth/recover") return recover(request, env);

  const user = await currentUser(request, env);
  if (!user) return error("sessão inválida", 401);

  if (method === "POST" && path === "/v1/me/recovery-code") return renewRecoveryCode(request, env, user);

  if (method === "POST" && path === "/v1/auth/logout") {
    const raw = request.headers.get("authorization")!.slice(7);
    const { sha256 } = await import("./lib");
    await env.DB.prepare("DELETE FROM sessions WHERE token_hash = ?").bind(await sha256(raw)).run();
    return new Response(null, { status: 204 });
  }
  if (method === "GET" && path === "/v1/me") return json({ user });
  if (path === "/v1/me/appearance" && method === "GET") {
    const row = await env.DB.prepare("SELECT appearance FROM users WHERE id = ?").bind(user.id).first<{ appearance: string | null }>();
    return json({ appearance: row!.appearance ? JSON.parse(row!.appearance) : null });
  }
  if (path === "/v1/me/appearance" && method === "PATCH") {
    const text = await request.text();
    if (text.length > 32768) return error("aparência muito grande");
    let appearance: unknown;
    try { appearance = JSON.parse(text); } catch { return error("JSON inválido"); }
    if (!isAppearance(appearance)) return error("aparência inválida");
    await env.DB.prepare("UPDATE users SET appearance = ? WHERE id = ?").bind(JSON.stringify(appearance), user.id).run();
    return json({ ok: true });
  }
  if (method === "PATCH" && path === "/v1/me") {
    const input = await request.json<{ display_name: string; name_color?: number | null;
      bio?: string; decoration?: string | null; nameplate?: string | null; profile_theme?: string | null; name_font?: string | null; banner_color?: number | null }>();
    const name = input.display_name?.trim();
    const nameColor = input.name_color === undefined ? user.name_color : input.name_color;
    const bannerColor = input.banner_color === undefined ? user.banner_color : input.banner_color;
    if (bannerColor !== null && !isColor(bannerColor)) return error("cor do banner inválida");
    const bio = input.bio === undefined ? user.bio : input.bio.replace(/\s+/g, " ").trim();
    const decoration = input.decoration === undefined ? user.decoration : input.decoration;
    const nameplate = input.nameplate === undefined ? user.nameplate : input.nameplate;
    const profileTheme = input.profile_theme === undefined ? user.profile_theme : input.profile_theme;
    const nameFont = input.name_font === undefined ? user.name_font : input.name_font;
    // Decoration and font ids are drawn by the app; unknown ids are simply ignored there.
    const style = (value: string | null) => value === null || /^[a-z0-9-]{1,24}$/.test(value);
    if (!name || name.length < 2 || name.length > 32) return error("nome de exibição inválido");
    if (nameColor !== null && !isColor(nameColor)) return error("cor do nome inválida");
    if (bio.length > 190) return error("a descrição pode ter até 190 caracteres");
    if (!style(decoration) || !style(nameplate) || !style(profileTheme) || !style(nameFont)) return error("estilo de perfil inválido");
    await env.DB.prepare("UPDATE users SET display_name = ?, name_color = ?, bio = ?, decoration = ?, nameplate = ?, profile_theme = ?, name_font = ?, banner_color = ? WHERE id = ?")
      .bind(name, nameColor, bio, decoration, nameplate, profileTheme, nameFont, bannerColor, user.id).run();
    const updated = { ...user, display_name: name, name_color: nameColor, bio, decoration, nameplate, profile_theme: profileTheme, name_font: nameFont, banner_color: bannerColor };
    await broadcastProfile(env, updated);
    return json({ user: updated });
  }
  if (method === "PUT" && path === "/v1/me/avatar") {
    const avatar = await request.arrayBuffer();
    const head = new Uint8Array(avatar, 0, Math.min(8, avatar.byteLength));
    const png = [137, 80, 78, 71, 13, 10, 26, 10].every((value, i) => head[i] === value);
    const gif = String.fromCharCode(...head.slice(0, 6)) === "GIF89a" || String.fromCharCode(...head.slice(0, 6)) === "GIF87a";
    if ((!png && !gif) || avatar.byteLength > (gif ? 4_000_000 : 1_000_000))
      return error(gif ? "GIF muito grande (máximo 4 MB)" : "imagem PNG ou GIF inválida");
    const refused = await putFile(env, `avatars/${user.id}.png`, avatar, gif ? "image/gif" : "image/png");
    if (refused) return refused;
    await env.DB.prepare("UPDATE users SET avatar_version = avatar_version + 1, avatar_animated = ? WHERE id = ?")
      .bind(gif ? 1 : 0, user.id).run();
    const updated = await env.DB.prepare(`SELECT ${USER_COLUMNS} FROM users u WHERE u.id = ?`)
      .bind(user.id).first<User>();
    await broadcastProfile(env, updated!);
    return json({ user: updated });
  }
  if (method === "PUT" && path === "/v1/me/banner") {
    const banner = await request.arrayBuffer();
    const head = new Uint8Array(banner, 0, Math.min(8, banner.byteLength));
    const png = [137, 80, 78, 71, 13, 10, 26, 10].every((value, i) => head[i] === value);
    const gif = String.fromCharCode(...head.slice(0, 6)) === "GIF89a" || String.fromCharCode(...head.slice(0, 6)) === "GIF87a";
    if ((!png && !gif) || banner.byteLength > 4_000_000) return error("banner inválido (PNG ou GIF de até 4 MB)");
    const refused = await putFile(env, `banners/${user.id}`, banner, gif ? "image/gif" : "image/png");
    if (refused) return refused;
    await env.DB.prepare("UPDATE users SET banner_version = banner_version + 1, banner_animated = ? WHERE id = ?")
      .bind(gif ? 1 : 0, user.id).run();
    const updated = await env.DB.prepare(`SELECT ${USER_COLUMNS} FROM users u WHERE u.id = ?`).bind(user.id).first<User>();
    await broadcastProfile(env, updated!);
    return json({ user: updated });
  }
  if (method === "DELETE" && path === "/v1/me/banner") {
    await deleteFile(env, `banners/${user.id}`);
    await env.DB.prepare("UPDATE users SET banner_version = 0, banner_animated = 0 WHERE id = ?").bind(user.id).run();
    const updated = await env.DB.prepare(`SELECT ${USER_COLUMNS} FROM users u WHERE u.id = ?`).bind(user.id).first<User>();
    await broadcastProfile(env, updated!);
    return json({ user: updated });
  }
  const banner = path.match(/^\/v1\/banners\/([^/]+)\/\d+$/);
  if (method === "GET" && banner) {
    const file = await getFile(env, `banners/${banner[1]}`);
    if (!file) return error("banner não encontrado", 404);
    return new Response(file.body, { headers: { "content-type": file.type ?? "image/png",
      "cache-control": "public, max-age=31536000, immutable", etag: file.etag } });
  }
  const avatar = path.match(/^\/v1\/avatars\/([^/]+)\/\d+$/);
  if (method === "GET" && avatar) {
    const file = await getFile(env, `avatars/${avatar[1]}.png`);
    if (!file) return error("avatar não encontrado", 404);
    return new Response(file.body, { headers: { "content-type": file.type ?? "image/png",
      "cache-control": "public, max-age=31536000, immutable", etag: file.etag } });
  }
  if (method === "GET" && path === "/v1/groups") return listGroups(env, user);
  if (method === "POST" && path === "/v1/groups") return createGroup(request, env, user);
  if (method === "GET" && path === "/v1/usage") {
    // The streams' monthly traffic, and what the chat pictures keep in storage.
    const status = await (await usage(env)).json<Record<string, unknown>>();
    const images = await imageStorage(env);
    return json({ ...status, images_bytes: images.bytes, images_count: images.count, images_cap: images.cap });
  }
  if (method === "GET" && path === "/v1/friends") return listFriends(env, user);
  if (method === "GET" && path === "/v1/gifs") return searchGifs(url, env, user);
  if (method === "POST" && path === "/v1/friends") return sendRequest(request, env, user);

  let found = path.match(/^\/v1\/friends\/([^/]+)\/accept$/);
  if (found && method === "POST") return acceptRequest(env, user, found[1]);
  found = path.match(/^\/v1\/friends\/([^/]+)$/);
  if (found && method === "DELETE") return removeFriend(env, user, found[1]);

  found = path.match(/^\/v1\/groups\/([^/]+)$/);
  if (found && method === "GET") return getGroup(env, user, found[1]);
  if (found && method === "DELETE") return deleteGroup(env, user, found[1]);
  if (found && method === "PATCH") return renameGroup(request, env, user, found[1]);

  // Chat of a text channel (…/channels/:channel/…), or of a private conversation.
  // Without a channel, a group's chat is its first text channel (apps before 0.6.3).
  found = path.match(/^\/v1\/groups\/([^/]+)(?:\/channels\/([^/]+))?\/messages$/);
  if (found && method === "GET") return listMessages(url, env, user, found[1], found[2] ?? null);
  if (found && method === "POST") return sendMessage(request, env, user, found[1], found[2] ?? null);
  found = path.match(/^\/v1\/groups\/([^/]+)(?:\/channels\/([^/]+))?\/messages\/([^/]+)$/);
  if (found && method === "PATCH") return editMessage(request, env, user, found[1], found[3], found[2] ?? null);
  if (found && method === "DELETE") return deleteMessage(env, user, found[1], found[3], found[2] ?? null);
  found = path.match(/^\/v1\/groups\/([^/]+)(?:\/channels\/([^/]+))?\/messages\/([^/]+)\/reactions$/);
  if (found && method === "POST") return react(request, env, user, found[1], found[3], found[2] ?? null);
  found = path.match(/^\/v1\/groups\/([^/]+)(?:\/channels\/[^/]+)?\/images\/([0-9a-f-]{36})$/);
  if (found && method === "GET") return getImage(env, user, found[1], found[2], url.searchParams.has("preview"));
  found = path.match(/^\/v1\/groups\/([^/]+)(?:\/channels\/([^/]+))?\/typing$/);
  if (found && method === "POST") return typing(env, user, found[1], found[2] ?? null);

  found = path.match(/^\/v1\/groups\/([^/]+)\/channels$/);
  if (found && method === "POST") return createChannel(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/channels\/([^/]+)$/);
  if (found && method === "PATCH") return updateChannel(request, env, user, found[1], found[2]);
  if (found && method === "DELETE") return deleteChannel(env, user, found[1], found[2]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/roles$/);
  if (found && method === "POST") return createRole(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/roles\/([^/]+)$/);
  if (found && method === "PATCH") return updateRole(request, env, user, found[1], found[2]);
  if (found && method === "DELETE") return deleteRole(env, user, found[1], found[2]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/members\/([^/]+)\/roles$/);
  if (found && method === "PUT") return setMemberRoles(request, env, user, found[1], found[2]);

  found = path.match(/^\/v1\/groups\/([^/]+)\/icon(?:\/\d+)?$/);
  if (found && method === "PUT") return setGroupIcon(request, env, user, found[1]);
  if (found && method === "GET") return groupIcon(env, user, found[1]);

  found = path.match(/^\/v1\/groups\/([^/]+)\/invites$/);
  if (found && method === "POST") return createInvite(request, env, user, found[1]);
  found = path.match(/^\/v1\/invites\/([^/]+)\/accept$/);
  if (found && method === "POST") return acceptInvite(env, user, found[1]);

  found = path.match(/^\/v1\/groups\/([^/]+)\/members\/([^/]+)$/);
  if (found && method === "PATCH") return updateMember(request, env, user, found[1], found[2]);
  if (found && method === "DELETE") return removeMember(env, user, found[1], found[2]);

  found = path.match(/^\/v1\/groups\/([^/]+)\/live$/);
  if (found && method === "GET" && request.headers.get("upgrade") === "websocket") {
    const { member } = await import("./lib");
    if (!await member(env, found[1], user.id)) return error("sem acesso ao grupo", 403);
    const headers = new Headers(request.headers);
    headers.set("x-user-id", user.id);
    headers.set("x-group-id", found[1]);
    headers.set("x-display-name", user.display_name);
    return env.ROOMS.get(env.ROOMS.idFromName(found[1])).fetch(new Request("https://room/live", { headers }));
  }

  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/session$/);
  if (found && method === "POST") return newSession(env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/cleanup$/);
  if (found && method === "POST") return cleanupRealtime(env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/publish$/);
  if (found && method === "POST") return publish(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/ready$/);
  if (found && method === "POST") return ready(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/activate$/);
  if (found && method === "POST") return activate(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/subscribe$/);
  if (found && method === "POST") return subscribe(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/subscribe\/audio$/);
  if (found && method === "POST") return subscribeAudio(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/renegotiate$/);
  if (found && method === "PUT") return renegotiate(request, env, user, found[1]);
  found = path.match(/^\/v1\/groups\/([^/]+)\/realtime\/sessions\/([^/]+)\/tracks$/);
  if (found && method === "DELETE") return closeTracks(request, env, user, found[1], found[2]);

  return error("rota não encontrada", 404);
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    try {
      return await handle(request, env);
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : String(cause);
      console.error(message);
      return error("erro interno", 500);
    }
  },
};
