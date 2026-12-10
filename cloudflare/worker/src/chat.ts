import { canTalk, Channel, resolveChannel } from "./channels";
import { isEmoji } from "./emoji";
import { signedGif, verifiedGif } from "./gifs";
import { ChatImage, deleteImages, enforceStorageCap, recentImages, storeImage } from "./images";
import { body, Env, error, json, member, roomEvent, User, USER_COLUMNS } from "./lib";

const MAX_CONTENT = 2000;
const PAGE = 50;
const MAX_REACTIONS = 20;
/// Messages kept per chat (a text channel or a private conversation); each new one
/// past this deletes the oldest (and its picture), which keeps the database and the
/// picture storage small.
export const MAX_MESSAGES = 1000;
/// Messages one person may send across all rooms in `BURST_MS`.
const BURST = 10;
const BURST_MS = 10_000;

interface Row {
  id: string;
  author_id: string;
  content: string;
  gif: string | null;
  created_at: number;
  edited_at: number | null;
  reply_to: string | null;
  reply_ping: number;
  /// JSON `ChatImage`.
  image: string | null;
}

/// Columns of `Row`.
const ROW = "id, author_id, content, gif, created_at, edited_at, reply_to, reply_ping, image";
/// Characters of the answered message sent along with a reply, for its preview.
const REPLY_PREVIEW = 300;

interface Reaction { emoji: string; users: string[] }

/// Newlines normalized, control characters dropped, blank-line runs capped.
function clean(value: unknown) {
  return String(value ?? "")
    .replace(/\r\n?/g, "\n")
    .replace(/[\u0000-\u0008\u000B-\u001F\u007F]/g, "")
    .replace(/\n{4,}/g, "\n\n\n")
    .trim();
}

const marks = (n: number) => Array(n).fill("?").join(",");

/// Who is asking, and which chat: a group's text channel (the one named, or its first
/// for older apps) or a private conversation (no channel).
async function chatAccess(env: Env, user: User, groupId: string, channelId: string | null) {
  const access = await member(env, groupId, user.id);
  if (!access) return null;
  const channel = await resolveChannel(env, groupId, channelId, "text");
  if (channel === "invalid") return null;
  return { role: access.role, channel };
}

/// Room events name the channel so apps put them in the right chat.
const channelField = (channel: Channel | null) => channel ? { channel_id: channel.id } : {};

async function reactionsFor(env: Env, ids: string[]) {
  const grouped = new Map<string, Reaction[]>();
  if (!ids.length) return grouped;
  const rows = await env.DB.prepare(`SELECT message_id, emoji, user_id FROM message_reactions
    WHERE message_id IN (${marks(ids.length)}) ORDER BY created_at`).bind(...ids)
    .all<{ message_id: string; emoji: string; user_id: string }>();
  for (const row of rows.results) {
    const list = grouped.get(row.message_id) ?? [];
    let entry = list.find(r => r.emoji === row.emoji);
    if (!entry) list.push(entry = { emoji: row.emoji, users: [] });
    entry.users.push(row.user_id);
    grouped.set(row.message_id, list);
  }
  return grouped;
}

/// The messages answered by `rows`, for the preview above each reply (missing when
/// deleted).
async function repliedTo(env: Env, rows: Row[]) {
  const ids = [...new Set(rows.flatMap(r => r.reply_to ? [r.reply_to] : []))];
  if (!ids.length) return new Map<string, { id: string; author_id: string; content: string; gif: number; image: number }>();
  const found = await env.DB.prepare(`SELECT id, author_id, substr(content, 1, ${REPLY_PREVIEW}) content,
    gif IS NOT NULL gif, image IS NOT NULL image FROM messages WHERE id IN (${marks(ids.length)})`).bind(...ids)
    .all<{ id: string; author_id: string; content: string; gif: number; image: number }>();
  return new Map(found.results.map(r => [r.id, r]));
}

/// Adds author profiles (also of people who left the group), reactions, GIF signatures,
/// the previews of the messages replied to, and whether each picture is among the
/// newest of its group (`dm`: a private conversation), which show by themselves.
async function hydrate(env: Env, rows: Row[], groupId: string, dm: boolean) {
  if (!rows.length) return [];
  const people = async () => {
    const replies = await repliedTo(env, rows);
    const authorIds = [...new Set([...rows.map(r => r.author_id), ...[...replies.values()].map(r => r.author_id)])];
    const authors = await env.DB.prepare(`SELECT ${USER_COLUMNS} FROM users u WHERE u.id IN (${marks(authorIds.length)})`)
      .bind(...authorIds).all<User>();
    return { replies, authors };
  };
  const [{ replies, authors }, recent, reactions] = await Promise.all([
    people(),
    rows.some(r => r.image) ? recentImages(env, groupId, dm) : new Set<string>(),
    reactionsFor(env, rows.map(r => r.id))
  ]);
  const byId = new Map(authors.results.map(a => [a.id, a]));
  return Promise.all(rows.map(async r => {
    const replied = r.reply_to ? replies.get(r.reply_to) : undefined;
    return {
      id: r.id, author_id: r.author_id, author: byId.get(r.author_id) ?? null, content: r.content,
      gif: r.gif ? await signedGif(env, JSON.parse(r.gif)) : null, created_at: r.created_at, edited_at: r.edited_at,
      reactions: reactions.get(r.id) ?? [],
      reply_to: r.reply_to, reply_ping: r.reply_ping !== 0,
      reply: replied ? { id: replied.id, author_id: replied.author_id, author: byId.get(replied.author_id) ?? null,
        content: replied.content, gif: replied.gif !== 0, image: replied.image !== 0 } : null,
      image: r.image ? { ...JSON.parse(r.image) as ChatImage, recent: recent.has(r.id) } : null,
    };
  }));
}

async function total(env: Env, groupId: string, channel: Channel | null) {
  return (await env.DB.prepare("SELECT COUNT(*) count FROM messages WHERE group_id = ? AND channel_id IS ?")
    .bind(groupId, channel?.id ?? null).first<{ count: number }>())!.count;
}

/// Deletes the oldest messages beyond `MAX_MESSAGES` (and their pictures), returning
/// their ids.
async function trim(env: Env, groupId: string, channel: Channel | null) {
  const old = await env.DB.prepare(`SELECT id, image FROM messages WHERE group_id = ? AND channel_id IS ?
    ORDER BY created_at DESC, id DESC LIMIT -1 OFFSET ?`).bind(groupId, channel?.id ?? null, MAX_MESSAGES)
    .all<{ id: string; image: string | null }>();
  await deleteImages(env, groupId, old.results.map(row => row.image));
  const ids = old.results.map(row => row.id);
  for (let i = 0; i < ids.length; i += 90) {
    const chunk = ids.slice(i, i + 90);
    await env.DB.prepare(`DELETE FROM messages WHERE id IN (${marks(chunk.length)})`).bind(...chunk).run();
  }
  return ids;
}

async function message(env: Env, groupId: string, channel: Channel | null, id: string) {
  return env.DB.prepare(`SELECT ${ROW} FROM messages
    WHERE id = ? AND group_id = ? AND channel_id IS ?`).bind(id, groupId, channel?.id ?? null).first<Row>();
}

/// `GET …/messages?before=<ms>&before_id=<id>`: the newest page, or the one before a message.
export async function listMessages(url: URL, env: Env, user: User, groupId: string, channelId: string | null = null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("canal não encontrado", 404);
  const before = Number(url.searchParams.get("before"));
  const beforeId = url.searchParams.get("before_id") ?? "";
  const channel = access.channel?.id ?? null;
  const [rows, counted] = await Promise.all([before > 0
    ? env.DB.prepare(`SELECT ${ROW} FROM messages
        WHERE group_id = ? AND channel_id IS ? AND (created_at < ? OR (created_at = ? AND id < ?))
        ORDER BY created_at DESC, id DESC LIMIT ?`).bind(groupId, channel, before, before, beforeId, PAGE + 1).all<Row>()
    : env.DB.prepare(`SELECT ${ROW} FROM messages
        WHERE group_id = ? AND channel_id IS ? ORDER BY created_at DESC, id DESC LIMIT ?`).bind(groupId, channel, PAGE + 1).all<Row>(),
    total(env, groupId, access.channel)]);
  const page = rows.results.slice(0, PAGE).reverse();
  return json({ messages: await hydrate(env, page, groupId, access.channel === null), has_more: rows.results.length > PAGE,
    total: counted, limit: MAX_MESSAGES });
}

export async function sendMessage(request: Request, env: Env, user: User, groupId: string, channelId: string | null = null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  if (!await canTalk(env, access.channel, user.id, access.role))
    return error("você não tem permissão para mandar mensagens neste canal", 403);
  // A message with a picture comes as a form: its fields in `payload` (the same JSON
  // as other messages, plus the picture's size), the picture and its preview.
  type Input = { content?: string; gif?: unknown; nonce?: string; reply_to?: unknown; reply_ping?: unknown; width?: unknown; height?: unknown };
  let input: Input, picture: { image: File; preview: File } | null = null;
  if (request.headers.get("content-type")?.startsWith("multipart/form-data")) {
    const form = await request.formData();
    const [payload, image, preview] = [form.get("payload"), form.get("image"), form.get("preview")];
    if (typeof payload !== "string" || !(image instanceof File) || !(preview instanceof File)) return error("envio de imagem inválido");
    input = JSON.parse(payload) as Input;
    picture = { image, preview };
  } else {
    input = await body<Input>(request);
  }
  const content = clean(input.content);
  if ([...content].length > MAX_CONTENT) return error(`a mensagem pode ter até ${MAX_CONTENT} caracteres`);
  const gif = input.gif && !picture ? await verifiedGif(env, input.gif) : null;
  if (input.gif && !picture && !gif) return error("GIF inválido");
  if (!content && !gif && !picture) return error("a mensagem está vazia");
  const replyTo = typeof input.reply_to === "string" && input.reply_to ? input.reply_to.slice(0, 64) : null;
  if (replyTo && !await message(env, groupId, access.channel, replyTo))
    return error("a mensagem respondida não existe mais", 404);
  const replyPing = replyTo && input.reply_ping === false ? 0 : 1;
  const now = Date.now();
  const recent = await env.DB.prepare("SELECT COUNT(*) count FROM messages WHERE author_id = ? AND created_at > ?")
    .bind(user.id, now - BURST_MS).first<{ count: number }>();
  if (recent!.count >= BURST) return error("calma! espere alguns segundos para mandar mais mensagens", 429);
  const stored = picture ? await storeImage(env, groupId, picture.image, picture.preview, input.width, input.height) : null;
  if (stored instanceof Response) return stored;
  const id = crypto.randomUUID();
  const row: Row = { id, author_id: user.id, content, gif: gif ? JSON.stringify(gif) : null, created_at: now,
    edited_at: null, reply_to: replyTo, reply_ping: replyPing, image: stored ? JSON.stringify(stored) : null };
  try {
    await env.DB.prepare(`INSERT INTO messages (id, group_id, author_id, content, gif, created_at, edited_at, channel_id,
      reply_to, reply_ping, image) VALUES (?, ?, ?, ?, ?, ?, NULL, ?, ?, ?, ?)`)
      .bind(id, groupId, user.id, content, row.gif, now, access.channel?.id ?? null, replyTo, replyPing, row.image).run();
  } catch (failure) {
    await deleteImages(env, groupId, [row.image]);
    throw failure;
  }
  // The nonce lets the sender swap its pending copy for this one; it is not stored.
  const nonce = typeof input.nonce === "string" ? input.nonce.slice(0, 64) : null;
  const [hydrated] = await hydrate(env, [row], groupId, access.channel === null);
  const sent = { ...hydrated, author: user, nonce };
  const trimmed = await trim(env, groupId, access.channel);
  const count = await total(env, groupId, access.channel);
  await roomEvent(env, groupId, { type: "message.created", message: sent, trimmed, total: count, ...channelField(access.channel) });
  if (stored) await announceRemoved(env, await enforceStorageCap(env));
  return json({ message: sent, trimmed, total: count }, 201);
}

/// Tells the rooms of messages whose pictures were deleted for space, so the apps that
/// show them say so instead of trying to download them.
async function announceRemoved(env: Env, removed: { id: string; group_id: string; channel_id: string | null }[]) {
  for (const { id, group_id, channel_id } of removed) {
    const row = await env.DB.prepare(`SELECT ${ROW} FROM messages WHERE id = ?`).bind(id).first<Row>();
    if (!row) continue;
    const [updated] = await hydrate(env, [row], group_id, channel_id === null);
    await roomEvent(env, group_id, { type: "message.updated", message: updated, ...(channel_id ? { channel_id } : {}) });
  }
}

export async function editMessage(request: Request, env: Env, user: User, groupId: string, id: string, channelId: string | null = null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  const row = await message(env, groupId, access.channel, id);
  if (!row) return error("mensagem não encontrada", 404);
  if (row.author_id !== user.id) return error("você só pode editar suas mensagens", 403);
  const content = clean((await body<{ content?: string }>(request)).content);
  if ([...content].length > MAX_CONTENT) return error(`a mensagem pode ter até ${MAX_CONTENT} caracteres`);
  if (!content && !row.gif && !row.image) return error("a mensagem está vazia");
  const now = Date.now();
  await env.DB.prepare("UPDATE messages SET content = ?, edited_at = ? WHERE id = ?").bind(content, now, id).run();
  const [updated] = await hydrate(env, [{ ...row, content, edited_at: now }], groupId, access.channel === null);
  await roomEvent(env, groupId, { type: "message.updated", message: updated, ...channelField(access.channel) });
  return json({ message: updated });
}

export async function deleteMessage(env: Env, user: User, groupId: string, id: string, channelId: string | null = null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  const row = await message(env, groupId, access.channel, id);
  if (!row) return error("mensagem não encontrada", 404);
  // Group owners and admins moderate; in a private conversation only the author deletes.
  const moderator = access.channel !== null && access.role !== "member";
  if (row.author_id !== user.id && !moderator) return error("você só pode apagar suas mensagens", 403);
  await env.DB.prepare("DELETE FROM messages WHERE id = ?").bind(id).run();
  await deleteImages(env, groupId, [row.image]);
  await roomEvent(env, groupId, { type: "message.deleted", message_id: id, total: await total(env, groupId, access.channel),
    ...channelField(access.channel) });
  return new Response(null, { status: 204 });
}

/// `POST …/messages/:id/reactions {emoji, add}`: adds or removes your reaction.
export async function react(request: Request, env: Env, user: User, groupId: string, id: string, channelId: string | null = null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  const input = await body<{ emoji?: unknown; add?: boolean }>(request);
  if (!isEmoji(input.emoji)) return error("reação inválida");
  if (!await message(env, groupId, access.channel, id)) return error("mensagem não encontrada", 404);
  if (input.add !== false) {
    const kinds = await env.DB.prepare("SELECT COUNT(DISTINCT emoji) count, SUM(emoji = ?) mine FROM message_reactions WHERE message_id = ?")
      .bind(input.emoji, id).first<{ count: number; mine: number | null }>();
    if (!kinds!.mine && kinds!.count >= MAX_REACTIONS) return error(`no máximo ${MAX_REACTIONS} reações diferentes por mensagem`, 409);
    await env.DB.prepare("INSERT OR IGNORE INTO message_reactions VALUES (?, ?, ?, ?)").bind(id, user.id, input.emoji, Date.now()).run();
  } else {
    await env.DB.prepare("DELETE FROM message_reactions WHERE message_id = ? AND user_id = ? AND emoji = ?").bind(id, user.id, input.emoji).run();
  }
  const reactions = (await reactionsFor(env, [id])).get(id) ?? [];
  await roomEvent(env, groupId, { type: "reactions.updated", message_id: id, reactions, ...channelField(access.channel) });
  return json({ reactions });
}

export async function typing(env: Env, user: User, groupId: string, channelId: string | null = null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  if (!await canTalk(env, access.channel, user.id, access.role)) return new Response(null, { status: 204 });
  await roomEvent(env, groupId, { type: "typing", user_id: user.id, ...channelField(access.channel) });
  return new Response(null, { status: 204 });
}
