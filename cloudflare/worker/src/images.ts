import { pictureType } from "./files";
import { Env, error, member } from "./lib";
import { UserCall } from "./router";

/// A picture sent in chat, as kept with its message. `removed`: deleted to keep the
/// storage under its cap (the message stays, saying so).
export interface ChatImage { id: string; width: number; height: number; bytes: number; animated: boolean; removed?: boolean }

/// Limits for what the app uploads (it compresses pictures to well under these).
const maxImage = 3_000_000;
const maxGif = 4_000_000;
const maxPreview = 400_000;
/// The newest pictures of a group (or private conversation) show by themselves; older
/// ones are only downloaded when someone asks for them.
export const recentGroup = 50;
export const recentDm = 10;
/// The chat pictures of everyone together may take this much storage; past it the
/// oldest go, down to `capSlack` of it, so it is not done again on every picture.
const defaultStorageCap = 3_000_000_000;
const capSlack = 0.97;
/// Kept pictures (not removed), in SQL.
const kept = "image IS NOT NULL AND json_extract(image, '$.removed') IS NULL";

export const imageKey = (groupId: string, id: string, preview = false) =>
  `images/${groupId}/${id}${preview ? ".preview" : ""}`;

const size = (value: unknown) => typeof value === "number" && Number.isInteger(value) && value > 0 && value <= 20_000;

/// Checks and stores a picture and its preview for a message of `groupId`.
export async function storeImage(env: Env, groupId: string, image: File, preview: File, width: unknown, height: unknown):
  Promise<ChatImage | Response> {
  if (!env.DOWNLOADS) return error("esta comunidade não aceita imagens no chat", 503);
  if (!size(width) || !size(height)) return error("tamanho da imagem inválido");
  const [full, small] = [await image.arrayBuffer(), await preview.arrayBuffer()];
  const type = pictureType(full), previewType = pictureType(small);
  if (!type || !previewType) return error("a imagem precisa ser JPEG, PNG, WebP ou GIF");
  const animated = type === "image/gif";
  if (full.byteLength > (animated ? maxGif : maxImage))
    return error(animated ? "GIF grande demais (máximo 4 MB)" : "imagem grande demais (máximo 3 MB)", 413);
  if (small.byteLength > maxPreview) return error("prévia da imagem grande demais", 413);
  const id = crypto.randomUUID();
  await env.DOWNLOADS.put(imageKey(groupId, id), full, { httpMetadata: { contentType: type } });
  await env.DOWNLOADS.put(imageKey(groupId, id, true), small, { httpMetadata: { contentType: previewType } });
  return { id, width: width as number, height: height as number, bytes: full.byteLength + small.byteLength, animated };
}

/// Deletes the pictures (and previews) of these messages of `groupId`.
export async function deleteImages(env: Env, groupId: string, images: (string | null)[]) {
  const keys = images.flatMap(json => {
    if (!json) return [];
    const { id } = JSON.parse(json) as ChatImage;
    return [imageKey(groupId, id), imageKey(groupId, id, true)];
  });
  for (let i = 0; i < keys.length; i += 1000) await env.DOWNLOADS?.delete(keys.slice(i, i + 1000));
}

/// Deletes every picture of a group or private conversation that is going away.
export async function purgeImages(env: Env, groupId: string) {
  if (!env.DOWNLOADS) return;
  let cursor: string | undefined;
  do {
    const listed = await env.DOWNLOADS.list({ prefix: `images/${groupId}/`, cursor });
    if (listed.objects.length) await env.DOWNLOADS.delete(listed.objects.map(object => object.key));
    cursor = listed.truncated ? listed.cursor : undefined;
  } while (cursor);
}

/// Messages (by id) holding the newest pictures of a chat's group: those show by
/// themselves, older ones wait for a click.
export const recentImageQuery = (env: Env, groupId: string, dm: boolean) =>
  env.DB.prepare(`SELECT id FROM messages WHERE group_id = ? AND ${kept}
    ORDER BY created_at DESC, id DESC LIMIT ?`).bind(groupId, dm ? recentDm : recentGroup);

/// `GET …/images/:id[?preview]`: a picture of a chat the user belongs to.
export async function getImage({ url, env, user }: UserCall, groupId: string, id: string) {
  const preview = url.searchParams.has("preview");
  if (!await member(env, groupId, user.id)) return error("sem acesso", 403);
  const file = await env.DOWNLOADS?.get(imageKey(groupId, id, preview));
  if (!file) return error("imagem não encontrada", 404);
  // Pictures never change: the app keeps its own copy, and so may any cache on the way.
  return new Response(file.body, { headers: { "content-type": file.httpMetadata?.contentType ?? "image/jpeg",
    "cache-control": "private, max-age=31536000, immutable", etag: file.httpEtag } });
}

/// Bytes the chat pictures take in storage, for the usage page.
export async function imageStorage(env: Env) {
  const row = await env.DB.prepare(`SELECT COALESCE(SUM(json_extract(image, '$.bytes')), 0) bytes, COUNT(*) count
    FROM messages WHERE ${kept}`).first<{ bytes: number; count: number }>();
  return { bytes: row?.bytes ?? 0, count: row?.count ?? 0, cap: storageCap(env) };
}

function storageCap(env: Env) {
  const cap = Number(env.IMAGE_STORAGE_CAP);
  return cap > 0 ? cap : defaultStorageCap;
}

/// Once the chat pictures pass the storage cap, deletes the oldest of them (from any
/// chat) until they are back under it. Their messages stay, marked as having had a
/// picture. Returns the messages changed, for their rooms to hear.
export async function enforceStorageCap(env: Env) {
  const cap = storageCap(env);
  let { bytes } = await imageStorage(env);
  const changed: { id: string; group_id: string; channel_id: string | null }[] = [];
  while (bytes > cap * capSlack) {
    const oldest = await env.DB.prepare(`SELECT id, group_id, channel_id, image FROM messages WHERE ${kept}
      ORDER BY created_at, id LIMIT 50`).all<{ id: string; group_id: string; channel_id: string | null; image: string }>();
    if (!oldest.results.length) break;
    for (const row of oldest.results) {
      if (bytes <= cap * capSlack) break;
      const image = JSON.parse(row.image) as ChatImage;
      await deleteImages(env, row.group_id, [row.image]);
      await env.DB.prepare("UPDATE messages SET image = ? WHERE id = ?")
        .bind(JSON.stringify({ ...image, bytes: 0, removed: true }), row.id).run();
      bytes -= image.bytes;
      changed.push(row);
    }
  }
  return changed;
}
