import { body, bytes, Env, error, hex, json, newUserProfile, roomEvent, sha256, token, User } from "./lib";

const ITERATIONS = 100_000;
const USERNAME = /^[a-z0-9_]{3,24}$/;

async function passwordHash(password: string, saltHex: string): Promise<string> {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, ["deriveBits"]);
  const salt = Uint8Array.from(saltHex.match(/../g)!, value => parseInt(value, 16));
  return hex(await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt, iterations: ITERATIONS }, key, 256));
}

function validate(username: string, displayName: string, password: string): Response | null {
  if (!USERNAME.test(username)) return error("username inválido");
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
  const now = Date.now();
  await env.DB.prepare("INSERT INTO sessions VALUES (?, ?, ?, ?)")
    .bind(await sha256(value), user.id, 0, now).run();
  return json({ token: value, user });
}

export async function bootstrap(request: Request, env: Env) {
  const input = await body<{ bootstrap_token: string; username: string; display_name: string; password: string }>(request);
  const username = input.username.toLowerCase();
  const invalid = validate(username, input.display_name, input.password);
  if (invalid) return invalid;
  if (!env.BOOTSTRAP_TOKEN || input.bootstrap_token !== env.BOOTSTRAP_TOKEN) return error("token de bootstrap inválido", 403);
  if ((await env.DB.prepare("SELECT COUNT(*) count FROM users").first<{ count: number }>())!.count) return error("bootstrap já utilizado", 409);
  const created = await createUser(env, username, input.display_name, input.password);
  const user = newUserProfile(created.id, username, input.display_name.trim());
  const response = await createSession(env, user);
  const data = await response.json<Record<string, unknown>>();
  return json({ ...data, recovery_code: created.recovery });
}

export async function register(request: Request, env: Env) {
  const input = await body<{ invite_code: string; username: string; display_name: string; password: string }>(request);
  const username = input.username.toLowerCase();
  const invalid = validate(username, input.display_name, input.password);
  if (invalid) return invalid;
  const invite = await env.DB.prepare(`SELECT id, group_id FROM invitations
    WHERE code_hash = ? AND used_at IS NULL AND use_count < max_uses AND expires_at > ?`)
    .bind(await sha256(input.invite_code), Date.now()).first<{ id: string; group_id: string }>();
  if (!invite) return error("convite inválido ou expirado", 403);
  const count = await env.DB.prepare("SELECT COUNT(*) count FROM memberships WHERE group_id = ?")
    .bind(invite.group_id).first<{ count: number }>();
  if (count!.count >= 25) return error("o grupo já possui 25 integrantes", 409);
  const created = await createUser(env, username, input.display_name, input.password);
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare("INSERT INTO memberships VALUES (?, ?, 'member', ?)").bind(invite.group_id, created.id, now),
    env.DB.prepare(`UPDATE invitations SET used_by = ?, use_count = use_count + 1,
      used_at = CASE WHEN use_count + 1 >= max_uses THEN ? ELSE NULL END WHERE id = ?`)
      .bind(created.id, now, invite.id),
  ]);
  await roomEvent(env, invite.group_id, { type: "member.joined", user_id: created.id });
  const user = newUserProfile(created.id, username, input.display_name.trim());
  const response = await createSession(env, user);
  const data = await response.json<Record<string, unknown>>();
  return json({ ...data, recovery_code: created.recovery });
}

export async function login(request: Request, env: Env) {
  const input = await body<{ username: string; password: string }>(request);
  const username = input.username.trim().replace(/^@/, "");
  const row = await env.DB.prepare("SELECT * FROM users WHERE username = ? COLLATE NOCASE")
    .bind(username).first<User & { password_hash: string; password_salt: string }>();
  if (!row || await passwordHash(input.password, row.password_salt) !== row.password_hash) return error("credenciais inválidas", 401);
  return createSession(env, { id: row.id, username: row.username, display_name: row.display_name,
    avatar_version: row.avatar_version, name_color: row.name_color, bio: row.bio ?? "",
    decoration: row.decoration ?? null, nameplate: row.nameplate ?? null, profile_theme: row.profile_theme ?? null, name_font: row.name_font ?? null, avatar_animated: row.avatar_animated ?? 0,
    banner_version: row.banner_version ?? 0, banner_color: row.banner_color ?? null, banner_animated: row.banner_animated ?? 0 });
}

export async function recover(request: Request, env: Env) {
  const input = await body<{ username: string; recovery_code: string; password: string }>(request);
  if (input.password.length < 8) return error("a senha deve ter pelo menos 8 caracteres");
  const row = await env.DB.prepare(`SELECT u.id FROM users u JOIN recovery_codes r ON r.user_id = u.id
    WHERE u.username = ? COLLATE NOCASE AND r.code_hash = ? AND r.used_at IS NULL`)
    .bind(input.username.trim().replace(/^@/, ""), await sha256(input.recovery_code.trim())).first<{ id: string }>();
  if (!row) return error("código de recuperação inválido", 403);
  const salt = hex(bytes(16));
  const nextRecovery = token(24);
  const nextHash = await sha256(nextRecovery);
  const results = await env.DB.batch([
    env.DB.prepare(`INSERT INTO recovery_codes SELECT ?, user_id, NULL FROM recovery_codes
      WHERE user_id = ? AND code_hash = ? AND used_at IS NULL`)
      .bind(nextHash, row.id, await sha256(input.recovery_code.trim())),
    env.DB.prepare(`UPDATE users SET password_hash = ?, password_salt = ? WHERE id = ?
      AND EXISTS (SELECT 1 FROM recovery_codes WHERE code_hash = ?)`)
      .bind(await passwordHash(input.password, salt), salt, row.id, nextHash),
    env.DB.prepare(`UPDATE recovery_codes SET used_at = ? WHERE user_id = ? AND used_at IS NULL AND code_hash != ?
      AND EXISTS (SELECT 1 FROM recovery_codes WHERE code_hash = ?)`)
      .bind(Date.now(), row.id, nextHash, nextHash),
    env.DB.prepare(`DELETE FROM sessions WHERE user_id = ?
      AND EXISTS (SELECT 1 FROM recovery_codes WHERE code_hash = ?)`).bind(row.id, nextHash),
  ]);
  if (!results[0].meta.changes) return error("código de recuperação inválido", 403);
  return json({ recovery_code: nextRecovery });
}

export async function renewRecoveryCode(request: Request, env: Env, user: User) {
  const input = await body<{ password: string }>(request);
  const row = (await env.DB.prepare("SELECT password_hash, password_salt FROM users WHERE id = ?")
    .bind(user.id).first<{ password_hash: string; password_salt: string }>())!;
  if (await passwordHash(input.password, row.password_salt) !== row.password_hash) return error("senha atual incorreta", 403);
  const recovery = token(24);
  await env.DB.batch([
    env.DB.prepare("UPDATE recovery_codes SET used_at = ? WHERE user_id = ? AND used_at IS NULL").bind(Date.now(), user.id),
    env.DB.prepare("INSERT INTO recovery_codes VALUES (?, ?, NULL)").bind(await sha256(recovery), user.id),
  ]);
  return json({ recovery_code: recovery });
}
