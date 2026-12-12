import { bearer, body, bytes, Env, error, hex, json, newUserProfile, noContent, roomEvent, sameText, sha256, text, token, User, userColumns } from "./lib";
import { Call, UserCall } from "./router";

const iterations = 100_000;
const usernamePattern = /^[a-z0-9_]{3,24}$/;
const groupCap = 25;

async function passwordHash(password: string, saltHex: string): Promise<string> {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, ["deriveBits"]);
  const salt = Uint8Array.from(saltHex.match(/../g)!, value => parseInt(value, 16));
  return hex(await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt, iterations }, key, 256));
}

function validate(username: string, displayName: string, password: string): Response | null {
  if (!usernamePattern.test(username)) return error("username inválido");
  if (displayName.trim().length < 2 || displayName.trim().length > 32) return error("nome de exibição inválido");
  if (password.length < 8) return error("a senha deve ter pelo menos 8 caracteres");
  return null;
}

async function createUser(env: Env, username: string, displayName: string, password: string) {
  const id = crypto.randomUUID();
  const salt = hex(bytes(16));
  const recovery = token(24);
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare("INSERT INTO users (id, username, display_name, password_hash, password_salt, created_at) VALUES (?, ?, ?, ?, ?, ?)")
      .bind(id, username, displayName.trim(), await passwordHash(password, salt), salt, now),
    env.DB.prepare("INSERT INTO recovery_codes VALUES (?, ?, NULL)")
      .bind(await sha256(recovery), id),
  ]);
  return { id, recovery };
}

async function createSession(env: Env, user: User) {
  const value = token();
  await env.DB.prepare("INSERT INTO sessions VALUES (?, ?, ?, ?)")
    .bind(await sha256(value), user.id, 0, Date.now()).run();
  return { token: value, user };
}

interface SignUp { username?: unknown; display_name?: unknown; password?: unknown }

function signUp(input: SignUp) {
  return { username: text(input.username).toLowerCase(), displayName: text(input.display_name), password: text(input.password) };
}

export async function bootstrap({ request, env }: Call) {
  const input = await body<SignUp & { bootstrap_token?: unknown }>(request);
  const { username, displayName, password } = signUp(input);
  const invalid = validate(username, displayName, password);
  if (invalid) return invalid;
  if (!env.BOOTSTRAP_TOKEN || !sameText(text(input.bootstrap_token), env.BOOTSTRAP_TOKEN)) return error("token de bootstrap inválido", 403);
  if ((await env.DB.prepare("SELECT COUNT(*) count FROM users").first<{ count: number }>())!.count) return error("bootstrap já utilizado", 409);
  const created = await createUser(env, username, displayName, password);
  const session = await createSession(env, newUserProfile(created.id, username, displayName.trim()));
  return json({ ...session, recovery_code: created.recovery });
}

export async function register({ request, env }: Call) {
  const input = await body<SignUp & { invite_code?: unknown }>(request);
  const { username, displayName, password } = signUp(input);
  const invalid = validate(username, displayName, password);
  if (invalid) return invalid;
  const invite = await env.DB.prepare(`SELECT id, group_id FROM invitations
    WHERE code_hash = ? AND used_at IS NULL AND use_count < max_uses AND expires_at > ?`)
    .bind(await sha256(text(input.invite_code)), Date.now()).first<{ id: string; group_id: string }>();
  if (!invite) return error("convite inválido ou expirado", 403);
  const count = await env.DB.prepare("SELECT COUNT(*) count FROM memberships WHERE group_id = ?")
    .bind(invite.group_id).first<{ count: number }>();
  if (count!.count >= groupCap) return error("o grupo já possui 25 integrantes", 409);
  const created = await createUser(env, username, displayName, password);
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare("INSERT INTO memberships VALUES (?, ?, 'member', ?)").bind(invite.group_id, created.id, now),
    env.DB.prepare(`UPDATE invitations SET used_by = ?, use_count = use_count + 1,
      used_at = CASE WHEN use_count + 1 >= max_uses THEN ? ELSE NULL END WHERE id = ?`)
      .bind(created.id, now, invite.id),
  ]);
  await roomEvent(env, invite.group_id, { type: "member.joined", user_id: created.id });
  const session = await createSession(env, newUserProfile(created.id, username, displayName.trim()));
  return json({ ...session, recovery_code: created.recovery });
}

export async function login({ request, env }: Call) {
  const input = await body<{ username?: unknown; password?: unknown }>(request);
  const username = text(input.username).trim().replace(/^@/, "");
  const row = await env.DB.prepare(`SELECT ${userColumns}, u.password_hash, u.password_salt FROM users u WHERE u.username = ? COLLATE NOCASE`)
    .bind(username).first<User & { password_hash: string; password_salt: string }>();
  if (!row || !sameText(await passwordHash(text(input.password), row.password_salt), row.password_hash)) return error("credenciais inválidas", 401);
  return json(await createSession(env, { id: row.id, username: row.username, display_name: row.display_name,
    avatar_version: row.avatar_version, name_color: row.name_color, bio: row.bio ?? "",
    decoration: row.decoration ?? null, nameplate: row.nameplate ?? null, profile_theme: row.profile_theme ?? null, name_font: row.name_font ?? null, avatar_animated: row.avatar_animated ?? 0,
    banner_version: row.banner_version ?? 0, banner_color: row.banner_color ?? null, banner_animated: row.banner_animated ?? 0 }));
}

export async function logout({ request, env }: UserCall) {
  await env.DB.prepare("DELETE FROM sessions WHERE token_hash = ?").bind(await sha256(bearer(request)!)).run();
  return noContent();
}

export async function recover({ request, env }: Call) {
  const input = await body<{ username?: unknown; recovery_code?: unknown; password?: unknown }>(request);
  const password = text(input.password);
  const code = text(input.recovery_code).trim();
  if (password.length < 8) return error("a senha deve ter pelo menos 8 caracteres");
  const row = await env.DB.prepare(`SELECT u.id FROM users u JOIN recovery_codes r ON r.user_id = u.id
    WHERE u.username = ? COLLATE NOCASE AND r.code_hash = ? AND r.used_at IS NULL`)
    .bind(text(input.username).trim().replace(/^@/, ""), await sha256(code)).first<{ id: string }>();
  if (!row) return error("código de recuperação inválido", 403);
  const salt = hex(bytes(16));
  const nextRecovery = token(24);
  const nextHash = await sha256(nextRecovery);
  const results = await env.DB.batch([
    env.DB.prepare(`INSERT INTO recovery_codes SELECT ?, user_id, NULL FROM recovery_codes
      WHERE user_id = ? AND code_hash = ? AND used_at IS NULL`)
      .bind(nextHash, row.id, await sha256(code)),
    env.DB.prepare(`UPDATE users SET password_hash = ?, password_salt = ? WHERE id = ?
      AND EXISTS (SELECT 1 FROM recovery_codes WHERE code_hash = ?)`)
      .bind(await passwordHash(password, salt), salt, row.id, nextHash),
    env.DB.prepare(`UPDATE recovery_codes SET used_at = ? WHERE user_id = ? AND used_at IS NULL AND code_hash != ?
      AND EXISTS (SELECT 1 FROM recovery_codes WHERE code_hash = ?)`)
      .bind(Date.now(), row.id, nextHash, nextHash),
    env.DB.prepare(`DELETE FROM sessions WHERE user_id = ?
      AND EXISTS (SELECT 1 FROM recovery_codes WHERE code_hash = ?)`).bind(row.id, nextHash),
  ]);
  if (!results[0].meta.changes) return error("código de recuperação inválido", 403);
  return json({ recovery_code: nextRecovery });
}

export async function renewRecoveryCode({ request, env, user }: UserCall) {
  const input = await body<{ password?: unknown }>(request);
  const row = (await env.DB.prepare("SELECT password_hash, password_salt FROM users WHERE id = ?")
    .bind(user.id).first<{ password_hash: string; password_salt: string }>())!;
  if (!sameText(await passwordHash(text(input.password), row.password_salt), row.password_hash)) return error("senha atual incorreta", 403);
  const recovery = token(24);
  await env.DB.batch([
    env.DB.prepare("UPDATE recovery_codes SET used_at = ? WHERE user_id = ? AND used_at IS NULL").bind(Date.now(), user.id),
    env.DB.prepare("INSERT INTO recovery_codes VALUES (?, ?, NULL)").bind(await sha256(recovery), user.id),
  ]);
  return json({ recovery_code: recovery });
}
