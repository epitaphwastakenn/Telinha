export interface Env {
  DB: D1Database;
  DOWNLOADS?: R2Bucket;
  ROOMS: DurableObjectNamespace;
  USAGE: DurableObjectNamespace;
  BOOTSTRAP_TOKEN?: string;
  CF_ANALYTICS_TOKEN?: string;
  CF_ACCOUNT_ID?: string;
  REALTIME_APP_ID?: string;
  REALTIME_APP_SECRET?: string;
  REALTIME_API?: string;
  /// Klipy GIF API key (secret); without it the GIF picker reports it is not set up.
  KLIPY_API_KEY?: string;
  /// Bytes the chat pictures may take before the oldest are deleted (3 GB when unset;
  /// tests set a tiny one).
  IMAGE_STORAGE_CAP?: string;
}

export interface User {
  id: string;
  username: string;
  display_name: string;
  avatar_version: number;
  name_color: number | null;
  bio: string;
  decoration: string | null;
  nameplate: string | null;
  profile_theme: string | null;
  name_font: string | null;
  avatar_animated: number;
  banner_version: number;
  banner_color: number | null;
  banner_animated: number;
}

export type Role = "owner" | "admin" | "member";

/// Public profile columns, shared by every query that returns a user.
export const userColumns = "u.id, u.username, u.display_name, u.avatar_version, u.name_color, u.bio, u.decoration, u.nameplate, u.profile_theme, u.name_font, u.avatar_animated, u.banner_version, u.banner_color, u.banner_animated";

export function newUserProfile(id: string, username: string, displayName: string): User {
  return { id, username, display_name: displayName, avatar_version: 0, name_color: null, bio: "", decoration: null, nameplate: null, profile_theme: null, name_font: null, avatar_animated: 0,
    banner_version: 0, banner_color: null, banner_animated: 0 };
}

export const json = (body: unknown, status = 200) =>
  Response.json(body, { status, headers: { "cache-control": "no-store" } });

export function error(message: string, status = 400): Response {
  return json({ error: message }, status);
}

export const noContent = () => new Response(null, { status: 204 });

export class Refusal extends Error {
  constructor(message: string, readonly status = 400) {
    super(message);
  }
}

export async function body<T>(request: Request): Promise<T> {
  let value: unknown;
  try {
    value = await request.json();
  } catch {
    throw new Refusal("JSON inválido");
  }
  if (value === null || typeof value !== "object" || Array.isArray(value)) throw new Refusal("JSON inválido");
  return value as T;
}

export const text = (value: unknown) => typeof value === "string" ? value : "";

export function bytes(size: number): Uint8Array {
  return crypto.getRandomValues(new Uint8Array(size));
}

export function hex(value: ArrayBuffer | Uint8Array): string {
  return [...new Uint8Array(value)].map(v => v.toString(16).padStart(2, "0")).join("");
}

export async function sha256(value: string): Promise<string> {
  return hex(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(value)));
}

export function token(size = 32): string {
  return btoa(String.fromCharCode(...bytes(size))).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

export function sameText(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let different = 0;
  for (let i = 0; i < a.length; i++) different |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return different === 0;
}

export const marks = (count: number) => Array(count).fill("?").join(",");

export const bearer = (request: Request) => request.headers.get("authorization")?.replace(/^Bearer /, "");

export async function currentUser(request: Request, env: Env): Promise<User | null> {
  const raw = bearer(request);
  if (!raw) return null;
  return env.DB.prepare(`
    SELECT ${userColumns}
    FROM sessions s JOIN users u ON u.id = s.user_id
    WHERE s.token_hash = ?
  `).bind(await sha256(raw)).first<User>();
}

export async function member(env: Env, groupId: string, userId: string) {
  return env.DB.prepare("SELECT role FROM memberships WHERE group_id = ? AND user_id = ?")
    .bind(groupId, userId).first<{ role: Role }>();
}

export async function rowsOf(env: Env, statements: D1PreparedStatement[]): Promise<unknown[][]> {
  return (await env.DB.batch(statements)).map(result => result.results);
}

export const roomOf = (env: Env, groupId: string) => env.ROOMS.get(env.ROOMS.idFromName(groupId));

export function roomCall(env: Env, groupId: string, path: string, payload?: string) {
  return roomOf(env, groupId).fetch(`https://room/${path}`, { method: "POST", body: payload });
}

/// Broadcasts `event` to everyone connected to the group's room.
export async function roomEvent(env: Env, groupId: string, event: Record<string, unknown>) {
  await roomCall(env, groupId, "event", JSON.stringify(event));
}

/// Delivers `event` to `userId` alone, through the first of their rooms they are connected to.
export async function notifyUser(env: Env, userId: string, event: Record<string, unknown>) {
  const rooms = await env.DB.prepare("SELECT group_id FROM memberships WHERE user_id = ? ORDER BY joined_at DESC LIMIT 60")
    .bind(userId).all<{ group_id: string }>();
  const payload = JSON.stringify({ user_id: userId, event });
  for (const { group_id } of rooms.results) {
    const sent = await roomCall(env, group_id, "notify", payload);
    if (sent.ok) return;
  }
}

export function usageCall(env: Env, path: string, value?: unknown) {
  const init: RequestInit | undefined = value === undefined ? undefined : { method: "POST", body: JSON.stringify(value) };
  return env.USAGE.get(env.USAGE.idFromName("account")).fetch(`https://usage/${path}`, init);
}

export function picture(file: { body: ReadableStream | ArrayBuffer; type?: string | null; etag: string }, fallback: string, cache: "public" | "private") {
  return new Response(file.body, { headers: { "content-type": file.type ?? fallback,
    "cache-control": `${cache}, max-age=31536000, immutable`, etag: file.etag } });
}
