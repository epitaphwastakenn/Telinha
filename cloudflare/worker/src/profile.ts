import { isAppearance, isColor } from "./appearance-schema";
import { deleteFile, getFile, pictureType, putFile } from "./files";
import { body, Env, error, json, picture, roomEvent, rowsOf, User, userColumns } from "./lib";
import { UserCall } from "./router";

const maxAppearance = 32768;
const maxStill = 1_000_000;
const maxAnimated = 4_000_000;

async function broadcastProfile(env: Env, user: User) {
  const groups = await env.DB.prepare("SELECT group_id FROM memberships WHERE user_id = ?")
    .bind(user.id).all<{ group_id: string }>();
  await Promise.all(groups.results.map(({ group_id }) => roomEvent(env, group_id, {
    type: "profile.updated", user_id: user.id,
    display_name: user.display_name, avatar_version: user.avatar_version, name_color: user.name_color,
    bio: user.bio, decoration: user.decoration, nameplate: user.nameplate, profile_theme: user.profile_theme, name_font: user.name_font, avatar_animated: user.avatar_animated,
    banner_version: user.banner_version, banner_color: user.banner_color, banner_animated: user.banner_animated,
  })));
}

async function changed(env: Env, userId: string, update: D1PreparedStatement) {
  const [, users] = await rowsOf(env, [update, env.DB.prepare(`SELECT ${userColumns} FROM users u WHERE u.id = ?`).bind(userId)]);
  const updated = users[0] as User;
  await broadcastProfile(env, updated);
  return json({ user: updated });
}

export const me = ({ user }: UserCall) => json({ user });

export async function appearance({ env, user }: UserCall) {
  const row = await env.DB.prepare("SELECT appearance FROM users WHERE id = ?").bind(user.id).first<{ appearance: string | null }>();
  return json({ appearance: row!.appearance ? JSON.parse(row!.appearance) : null });
}

export async function saveAppearance({ request, env, user }: UserCall) {
  const text = await request.text();
  if (text.length > maxAppearance) return error("aparência muito grande");
  let value: unknown;
  try { value = JSON.parse(text); } catch { return error("JSON inválido"); }
  if (!isAppearance(value)) return error("aparência inválida");
  await env.DB.prepare("UPDATE users SET appearance = ? WHERE id = ?").bind(JSON.stringify(value), user.id).run();
  return json({ ok: true });
}

export async function updateProfile({ request, env, user }: UserCall) {
  const input = await body<{ display_name?: unknown; name_color?: number | null;
    bio?: unknown; decoration?: string | null; nameplate?: string | null; profile_theme?: string | null; name_font?: string | null; banner_color?: number | null }>(request);
  const name = typeof input.display_name === "string" ? input.display_name.trim() : "";
  const nameColor = input.name_color === undefined ? user.name_color : input.name_color;
  const bannerColor = input.banner_color === undefined ? user.banner_color : input.banner_color;
  if (bannerColor !== null && !isColor(bannerColor)) return error("cor do banner inválida");
  const bio = input.bio === undefined ? user.bio : String(input.bio).replace(/\s+/g, " ").trim();
  const decoration = input.decoration === undefined ? user.decoration : input.decoration;
  const nameplate = input.nameplate === undefined ? user.nameplate : input.nameplate;
  const profileTheme = input.profile_theme === undefined ? user.profile_theme : input.profile_theme;
  const nameFont = input.name_font === undefined ? user.name_font : input.name_font;
  // Decoration and font ids are drawn by the app; unknown ids are simply ignored there.
  const style = (value: unknown) => value === null || (typeof value === "string" && /^[a-z0-9-]{1,24}$/.test(value));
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

export async function setAvatar({ request, env, user }: UserCall) {
  const data = await request.arrayBuffer();
  const type = pictureType(data);
  const gif = type === "image/gif";
  if ((type !== "image/png" && !gif) || data.byteLength > (gif ? maxAnimated : maxStill))
    return error(gif ? "GIF muito grande (máximo 4 MB)" : "imagem PNG ou GIF inválida");
  const refused = await putFile(env, `avatars/${user.id}.png`, data, type);
  if (refused) return refused;
  return changed(env, user.id, env.DB.prepare("UPDATE users SET avatar_version = avatar_version + 1, avatar_animated = ? WHERE id = ?")
    .bind(gif ? 1 : 0, user.id));
}

export async function setBanner({ request, env, user }: UserCall) {
  const data = await request.arrayBuffer();
  const type = pictureType(data);
  const gif = type === "image/gif";
  if ((type !== "image/png" && !gif) || data.byteLength > maxAnimated) return error("banner inválido (PNG ou GIF de até 4 MB)");
  const refused = await putFile(env, `banners/${user.id}`, data, type);
  if (refused) return refused;
  return changed(env, user.id, env.DB.prepare("UPDATE users SET banner_version = banner_version + 1, banner_animated = ? WHERE id = ?")
    .bind(gif ? 1 : 0, user.id));
}

export async function removeBanner({ env, user }: UserCall) {
  await deleteFile(env, `banners/${user.id}`);
  return changed(env, user.id, env.DB.prepare("UPDATE users SET banner_version = 0, banner_animated = 0 WHERE id = ?").bind(user.id));
}

export async function banner({ env }: UserCall, userId: string) {
  const file = await getFile(env, `banners/${userId}`);
  return file ? picture(file, "image/png", "public") : error("banner não encontrado", 404);
}

export async function avatar({ env }: UserCall, userId: string) {
  const file = await getFile(env, `avatars/${userId}.png`);
  return file ? picture(file, "image/png", "public") : error("avatar não encontrado", 404);
}
