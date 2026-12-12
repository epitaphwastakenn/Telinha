import { Env, error } from "./lib";

const inlineCap = 1_000_000;

export interface StoredFile { body: ReadableStream | ArrayBuffer; type: string | null; etag: string }

/// The type of a picture, read from its first bytes.
export function pictureType(bytes: ArrayBuffer): string | null {
  const head = new Uint8Array(bytes, 0, Math.min(12, bytes.byteLength));
  const text = (from: number, to: number) => String.fromCharCode(...head.slice(from, to));
  if (head[0] === 0xFF && head[1] === 0xD8 && head[2] === 0xFF) return "image/jpeg";
  if ([137, 80, 78, 71, 13, 10, 26, 10].every((value, i) => head[i] === value)) return "image/png";
  if (text(0, 4) === "RIFF" && text(8, 12) === "WEBP") return "image/webp";
  if (text(0, 6) === "GIF87a" || text(0, 6) === "GIF89a") return "image/gif";
  return null;
}

export async function putFile(env: Env, key: string, data: ArrayBuffer, type: string): Promise<Response | null> {
  if (env.DOWNLOADS) {
    await env.DOWNLOADS.put(key, data, { httpMetadata: { contentType: type } });
    await env.DB.prepare("DELETE FROM files WHERE key = ?").bind(key).run();
    return null;
  }
  if (data.byteLength > inlineCap) return error("arquivo grande demais: sem o armazenamento R2, esta comunidade aceita até 1 MB", 413);
  await env.DB.prepare("INSERT OR REPLACE INTO files (key, type, data, updated_at) VALUES (?, ?, ?, ?)")
    .bind(key, type, data, Date.now()).run();
  return null;
}

export async function getFile(env: Env, key: string): Promise<StoredFile | null> {
  const object = await env.DOWNLOADS?.get(key);
  if (object) return { body: object.body, type: object.httpMetadata?.contentType ?? null, etag: object.httpEtag };
  const row = await env.DB.prepare("SELECT type, data, updated_at FROM files WHERE key = ?")
    .bind(key).first<{ type: string; data: ArrayBuffer | number[]; updated_at: number }>();
  if (!row) return null;
  const body = row.data instanceof ArrayBuffer ? row.data : Uint8Array.from(row.data).buffer;
  return { body, type: row.type, etag: `"${row.updated_at}"` };
}

export async function deleteFile(env: Env, key: string) {
  await env.DOWNLOADS?.delete(key);
  await env.DB.prepare("DELETE FROM files WHERE key = ?").bind(key).run();
}
