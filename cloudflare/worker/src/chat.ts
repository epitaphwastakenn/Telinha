import { canTalk, Channel, channelAccess } from "./channels";
import { isEmoji } from "./emoji";
import { signedGif, StoredGif, verifiedGif } from "./gifs";
import { ChatImage, deleteImages, enforceStorageCap, recentImageQuery, storeImage } from "./images";
import { body, Env, error, json, marks, noContent, roomEvent, rowsOf, User, userColumns } from "./lib";
import { UserCall } from "./router";

const maxContent = 2000;
const pageSize = 50;
const maxReactions = 20;
/// Messages kept per chat (a text channel or a private conversation); each new one
/// past this deletes the oldest (and its picture), which keeps the database and the
/// picture storage small.
export const maxMessages = 1000;
/// Messages one person may send across all rooms in `burstMs`.
const burst = 10;
const burstMs = 10_000;
/// Characters of the answered message sent along with a reply, for its preview.
const replyPreview = 300;
const deleteChunk = 90;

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
const rowColumns = "id, author_id, content, gif, created_at, edited_at, reply_to, reply_ping, image";
const previewColumns = `id, author_id, substr(content, 1, ${replyPreview}) content, gif IS NOT NULL gif, image IS NOT NULL image`;

interface Reaction { emoji: string; users: string[] }
interface ReactionRow { message_id: string; emoji: string; user_id: string }
interface Preview { id: string; author_id: string; content: string; gif: number; image: number }
type Access = { role: string; channel: Channel | null };

/// Newlines normalized, control characters dropped, blank-line runs capped.
function clean(value: unknown) {
  return String(value ?? "")
    .replace(/\r\n?/g, "\n")
    .replace(/[\u0000-\u0008\u000B-\u001F\u007F]/g, "")
    .replace(/\n{4,}/g, "\n\n\n")
    .trim();
}

/// Who is asking, and which chat: a group's text channel (the one named, or its first
/// for older apps) or a private conversation (no channel).
const chatAccess = (env: Env, user: User, groupId: string, channelId: string | null) =>
  channelAccess(env, groupId, user.id, channelId, "text");

/// Room events name the channel so apps put them in the right chat.
const channelField = (channel: Channel | null) => channel ? { channel_id: channel.id } : {};

const reactionQuery = (env: Env, ids: string[]) =>
  env.DB.prepare(`SELECT message_id, emoji, user_id FROM message_reactions
    WHERE message_id IN (${marks(ids.length)}) ORDER BY created_at`).bind(...ids);

function groupReactions(rows: ReactionRow[]) {
  const grouped = new Map<string, Reaction[]>();
  for (const row of rows) {
    const list = grouped.get(row.message_id) ?? [];
    let entry = list.find(r => r.emoji === row.emoji);
    if (!entry) list.push(entry = { emoji: row.emoji, users: [] });
    entry.users.push(row.user_id);
    grouped.set(row.message_id, list);
  }
  return grouped;
}

const countQuery = (env: Env, groupId: string, channel: Channel | null) =>
  env.DB.prepare("SELECT COUNT(*) count FROM messages WHERE group_id = ? AND channel_id IS ?").bind(groupId, channel?.id ?? null);

const messageQuery = (env: Env, groupId: string, channel: Channel | null, id: string) =>
  env.DB.prepare(`SELECT ${rowColumns} FROM messages
    WHERE id = ? AND group_id = ? AND channel_id IS ?`).bind(id, groupId, channel?.id ?? null);

const countOf = (rows: unknown[]) => (rows[0] as { count: number }).count;

async function shape(env: Env, row: Row, author: User | null, reactions: Reaction[], replied: Preview | undefined, repliedAuthor: User | null, recent: boolean) {
  return {
    id: row.id, author_id: row.author_id, author, content: row.content,
    gif: row.gif ? await signedGif(env, JSON.parse(row.gif) as StoredGif) : null, created_at: row.created_at, edited_at: row.edited_at,
    reactions,
    reply_to: row.reply_to, reply_ping: row.reply_ping !== 0,
    reply: replied ? { id: replied.id, author_id: replied.author_id, author: repliedAuthor,
      content: replied.content, gif: replied.gif !== 0, image: replied.image !== 0 } : null,
    image: row.image ? { ...JSON.parse(row.image) as ChatImage, recent } : null,
  };
}

/// Adds author profiles (also of people who left the group), reactions, GIF signatures,
/// the previews of the messages replied to, and whether each picture is among the
/// newest of its group (`dm`: a private conversation), which show by themselves.
function hydration(env: Env, rows: Row[], groupId: string, dm: boolean) {
  const ids = rows.map(r => r.id);
  const authorIds = [...new Set(rows.map(r => r.author_id))];
  const replyIds = [...new Set(rows.flatMap(r => r.reply_to ? [r.reply_to] : []))];
  const pictures = rows.some(r => r.image);
  const statements = [
    reactionQuery(env, ids),
    env.DB.prepare(`SELECT ${userColumns} FROM users u WHERE u.id IN (${marks(authorIds.length)})`).bind(...authorIds),
    ...(replyIds.length ? [
      env.DB.prepare(`SELECT ${previewColumns} FROM messages WHERE id IN (${marks(replyIds.length)})`).bind(...replyIds),
      env.DB.prepare(`SELECT ${userColumns} FROM users u WHERE u.id IN
        (SELECT author_id FROM messages WHERE id IN (${marks(replyIds.length)}))`).bind(...replyIds),
    ] : []),
    ...(pictures ? [recentImageQuery(env, groupId, dm)] : []),
  ];
  const build = (results: unknown[][]) => {
    const reactions = groupReactions(results[0] as ReactionRow[]);
    const people = [...results[1] as User[], ...(replyIds.length ? results[3] as User[] : [])];
    const byId = new Map(people.map(person => [person.id, person]));
    const replies = new Map((replyIds.length ? results[2] as Preview[] : []).map(r => [r.id, r]));
    const recent = new Set((pictures ? results[replyIds.length ? 4 : 2] as { id: string }[] : []).map(r => r.id));
    return Promise.all(rows.map(row => {
      const replied = row.reply_to ? replies.get(row.reply_to) : undefined;
      return shape(env, row, byId.get(row.author_id) ?? null, reactions.get(row.id) ?? [], replied,
        replied ? byId.get(replied.author_id) ?? null : null, recent.has(row.id));
    }));
  };
  return { statements, build };
}

async function hydrate(env: Env, rows: Row[], groupId: string, dm: boolean) {
  if (!rows.length) return [];
  const plan = hydration(env, rows, groupId, dm);
  return plan.build(await rowsOf(env, plan.statements));
}

/// Deletes the oldest messages beyond `maxMessages` (and their pictures), returning
/// their ids.
async function trim(env: Env, groupId: string, channel: Channel | null) {
  const old = await env.DB.prepare(`SELECT id, image FROM messages WHERE group_id = ? AND channel_id IS ?
    ORDER BY created_at DESC, id DESC LIMIT -1 OFFSET ?`).bind(groupId, channel?.id ?? null, maxMessages)
    .all<{ id: string; image: string | null }>();
  await deleteImages(env, groupId, old.results.map(row => row.image));
  const ids = old.results.map(row => row.id);
  for (let i = 0; i < ids.length; i += deleteChunk) {
    const chunk = ids.slice(i, i + deleteChunk);
    await env.DB.prepare(`DELETE FROM messages WHERE id IN (${marks(chunk.length)})`).bind(...chunk).run();
  }
  return ids;
}

/// `GET …/messages?before=<ms>&before_id=<id>`: the newest page, or the one before a message.
export async function listMessages({ url, env, user }: UserCall, groupId: string, channelId: string | null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("canal não encontrado", 404);
  const before = Number(url.searchParams.get("before"));
  const beforeId = url.searchParams.get("before_id") ?? "";
  const channel = access.channel?.id ?? null;
  const [found, counted] = await rowsOf(env, [before > 0
    ? env.DB.prepare(`SELECT ${rowColumns} FROM messages
        WHERE group_id = ? AND channel_id IS ? AND (created_at < ? OR (created_at = ? AND id < ?))
        ORDER BY created_at DESC, id DESC LIMIT ?`).bind(groupId, channel, before, before, beforeId, pageSize + 1)
    : env.DB.prepare(`SELECT ${rowColumns} FROM messages
        WHERE group_id = ? AND channel_id IS ? ORDER BY created_at DESC, id DESC LIMIT ?`).bind(groupId, channel, pageSize + 1),
    countQuery(env, groupId, access.channel)]);
  const rows = found as Row[];
  const page = rows.slice(0, pageSize).reverse();
  return json({ messages: await hydrate(env, page, groupId, access.channel === null), has_more: rows.length > pageSize,
    total: countOf(counted), limit: maxMessages });
}

type Input = { content?: string; gif?: unknown; nonce?: string; reply_to?: unknown; reply_ping?: unknown; width?: unknown; height?: unknown };

/// A message with a picture comes as a form: its fields in `payload` (the same JSON
/// as other messages, plus the picture's size), the picture and its preview.
async function readMessage(request: Request): Promise<{ input: Input; picture: { image: File; preview: File } | null } | Response> {
  if (!request.headers.get("content-type")?.startsWith("multipart/form-data")) return { input: await body<Input>(request), picture: null };
  const form = await request.formData();
  const [payload, image, preview] = [form.get("payload"), form.get("image"), form.get("preview")];
  if (typeof payload !== "string" || !(image instanceof File) || !(preview instanceof File)) return error("envio de imagem inválido");
  let input: Input;
  try { input = JSON.parse(payload) as Input; } catch { return error("envio de imagem inválido"); }
  if (input === null || typeof input !== "object") return error("envio de imagem inválido");
  return { input, picture: { image, preview } };
}

async function beforeSending(env: Env, user: User, access: Access, groupId: string, replyTo: string | null, now: number) {
  const channel = access.channel?.id ?? null;
  const [recent, replied, authors] = await rowsOf(env, [
    env.DB.prepare("SELECT COUNT(*) count FROM messages WHERE author_id = ? AND created_at > ?").bind(user.id, now - burstMs),
    ...(replyTo ? [
      env.DB.prepare(`SELECT ${previewColumns} FROM messages WHERE id = ? AND group_id = ? AND channel_id IS ?`).bind(replyTo, groupId, channel),
      env.DB.prepare(`SELECT ${userColumns} FROM users u WHERE u.id =
        (SELECT author_id FROM messages WHERE id = ? AND group_id = ? AND channel_id IS ?)`).bind(replyTo, groupId, channel),
    ] : []),
  ]);
  return { sent: countOf(recent), replied: replied?.[0] as Preview | undefined, repliedAuthor: (authors?.[0] ?? null) as User | null };
}

export async function sendMessage({ request, env, user }: UserCall, groupId: string, channelId: string | null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  if (!await canTalk(env, access.channel, user.id, access.role))
    return error("você não tem permissão para mandar mensagens neste canal", 403);
  const read = await readMessage(request);
  if (read instanceof Response) return read;
  const { input, picture } = read;
  const content = clean(input.content);
  if ([...content].length > maxContent) return error(`a mensagem pode ter até ${maxContent} caracteres`);
  const gif = input.gif && !picture ? await verifiedGif(env, input.gif) : null;
  if (input.gif && !picture && !gif) return error("GIF inválido");
  if (!content && !gif && !picture) return error("a mensagem está vazia");
  const replyTo = typeof input.reply_to === "string" && input.reply_to ? input.reply_to.slice(0, 64) : null;
  const now = Date.now();
  const { sent: recent, replied, repliedAuthor } = await beforeSending(env, user, access, groupId, replyTo, now);
  if (replyTo && !replied) return error("a mensagem respondida não existe mais", 404);
  const replyPing = replyTo && input.reply_ping === false ? 0 : 1;
  if (recent >= burst) return error("calma! espere alguns segundos para mandar mais mensagens", 429);
  const stored = picture ? await storeImage(env, groupId, picture.image, picture.preview, input.width, input.height) : null;
  if (stored instanceof Response) return stored;
  const id = crypto.randomUUID();
  const row: Row = { id, author_id: user.id, content, gif: gif ? JSON.stringify(gif) : null, created_at: now,
    edited_at: null, reply_to: replyTo, reply_ping: replyPing, image: stored ? JSON.stringify(stored) : null };
  let count: number;
  try {
    const [, counted] = await rowsOf(env, [
      env.DB.prepare(`INSERT INTO messages (id, group_id, author_id, content, gif, created_at, edited_at, channel_id,
        reply_to, reply_ping, image) VALUES (?, ?, ?, ?, ?, ?, NULL, ?, ?, ?, ?)`)
        .bind(id, groupId, user.id, content, row.gif, now, access.channel?.id ?? null, replyTo, replyPing, row.image),
      countQuery(env, groupId, access.channel),
    ]);
    count = countOf(counted);
  } catch (failure) {
    await deleteImages(env, groupId, [row.image]);
    throw failure;
  }
  // The nonce lets the sender swap its pending copy for this one; it is not stored.
  const nonce = typeof input.nonce === "string" ? input.nonce.slice(0, 64) : null;
  const sent = { ...await shape(env, row, user, [], replied, repliedAuthor, true), nonce };
  const trimmed = count > maxMessages ? await trim(env, groupId, access.channel) : [];
  count -= trimmed.length;
  await roomEvent(env, groupId, { type: "message.created", message: sent, trimmed, total: count, ...channelField(access.channel) });
  if (stored) await announceRemoved(env, await enforceStorageCap(env));
  return json({ message: sent, trimmed, total: count }, 201);
}

/// Tells the rooms of messages whose pictures were deleted for space, so the apps that
/// show them say so instead of trying to download them.
async function announceRemoved(env: Env, removed: { id: string; group_id: string; channel_id: string | null }[]) {
  for (const { id, group_id, channel_id } of removed) {
    const row = await env.DB.prepare(`SELECT ${rowColumns} FROM messages WHERE id = ?`).bind(id).first<Row>();
    if (!row) continue;
    const [updated] = await hydrate(env, [row], group_id, channel_id === null);
    await roomEvent(env, group_id, { type: "message.updated", message: updated, ...(channel_id ? { channel_id } : {}) });
  }
}

export async function editMessage({ request, env, user }: UserCall, groupId: string, id: string, channelId: string | null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  const row = await messageQuery(env, groupId, access.channel, id).first<Row>();
  if (!row) return error("mensagem não encontrada", 404);
  if (row.author_id !== user.id) return error("você só pode editar suas mensagens", 403);
  const content = clean((await body<{ content?: string }>(request)).content);
  if ([...content].length > maxContent) return error(`a mensagem pode ter até ${maxContent} caracteres`);
  if (!content && !row.gif && !row.image) return error("a mensagem está vazia");
  const now = Date.now();
  const plan = hydration(env, [{ ...row, content, edited_at: now }], groupId, access.channel === null);
  const results = await rowsOf(env, [
    env.DB.prepare("UPDATE messages SET content = ?, edited_at = ? WHERE id = ?").bind(content, now, id),
    ...plan.statements,
  ]);
  const [updated] = await plan.build(results.slice(1));
  await roomEvent(env, groupId, { type: "message.updated", message: updated, ...channelField(access.channel) });
  return json({ message: updated });
}

export async function deleteMessage({ env, user }: UserCall, groupId: string, id: string, channelId: string | null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  const row = await messageQuery(env, groupId, access.channel, id).first<Row>();
  if (!row) return error("mensagem não encontrada", 404);
  // Group owners and admins moderate; in a private conversation only the author deletes.
  const moderator = access.channel !== null && access.role !== "member";
  if (row.author_id !== user.id && !moderator) return error("você só pode apagar suas mensagens", 403);
  const [, counted] = await rowsOf(env, [
    env.DB.prepare("DELETE FROM messages WHERE id = ?").bind(id),
    countQuery(env, groupId, access.channel),
  ]);
  await deleteImages(env, groupId, [row.image]);
  await roomEvent(env, groupId, { type: "message.deleted", message_id: id, total: countOf(counted), ...channelField(access.channel) });
  return noContent();
}

/// `POST …/messages/:id/reactions {emoji, add}`: adds or removes your reaction.
export async function react({ request, env, user }: UserCall, groupId: string, id: string, channelId: string | null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  const input = await body<{ emoji?: unknown; add?: boolean }>(request);
  if (!isEmoji(input.emoji)) return error("reação inválida");
  const [found, kinds] = await rowsOf(env, [
    env.DB.prepare("SELECT 1 FROM messages WHERE id = ? AND group_id = ? AND channel_id IS ?").bind(id, groupId, access.channel?.id ?? null),
    env.DB.prepare("SELECT COUNT(DISTINCT emoji) count, SUM(emoji = ?) mine FROM message_reactions WHERE message_id = ?").bind(input.emoji, id),
  ]);
  if (!found.length) return error("mensagem não encontrada", 404);
  const { count, mine } = kinds[0] as { count: number; mine: number | null };
  const adding = input.add !== false;
  if (adding && !mine && count >= maxReactions) return error(`no máximo ${maxReactions} reações diferentes por mensagem`, 409);
  const [, rows] = await rowsOf(env, [
    adding
      ? env.DB.prepare("INSERT OR IGNORE INTO message_reactions VALUES (?, ?, ?, ?)").bind(id, user.id, input.emoji, Date.now())
      : env.DB.prepare("DELETE FROM message_reactions WHERE message_id = ? AND user_id = ? AND emoji = ?").bind(id, user.id, input.emoji),
    reactionQuery(env, [id]),
  ]);
  const reactions = groupReactions(rows as ReactionRow[]).get(id) ?? [];
  await roomEvent(env, groupId, { type: "reactions.updated", message_id: id, reactions, ...channelField(access.channel) });
  return json({ reactions });
}

export async function typing({ env, user }: UserCall, groupId: string, channelId: string | null) {
  const access = await chatAccess(env, user, groupId, channelId);
  if (!access) return error("sem acesso ao canal", 403);
  if (!await canTalk(env, access.channel, user.id, access.role)) return noContent();
  await roomEvent(env, groupId, { type: "typing", user_id: user.id, ...channelField(access.channel) });
  return noContent();
}
