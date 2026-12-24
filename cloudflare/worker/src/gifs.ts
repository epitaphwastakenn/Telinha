import { Env, error, hex, json, sameText, sha256 } from "./lib";
import { UserCall } from "./router";

const klipy = "https://api.klipy.com/api/v1";
const perPage = 24;

/// A GIF as the app sees it: `url` for chat, `preview` (smaller) for the picker.
export interface Gif {
  id: string;
  title: string;
  url: string;
  width: number;
  height: number;
  preview: string;
  preview_width: number;
  preview_height: number;
  /// HMAC of url and size: only GIFs handed out here can be sent in a message, so
  /// a message can never make other people's apps download an arbitrary URL.
  sig: string;
}

interface KlipyMedia { url?: string; width?: number; height?: number }
type KlipyFile = Record<string, { gif?: KlipyMedia; webp?: KlipyMedia } | undefined>;

let signer: { secret: string; key: CryptoKey } | null = null;

async function signingKey(secret: string) {
  if (signer?.secret === secret) return signer.key;
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  signer = { secret, key };
  return key;
}

async function sign(env: Env, url: string, width: number, height: number) {
  const key = await signingKey(env.KLIPY_API_KEY!);
  const mac = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(`${url}|${width}|${height}`));
  return hex(mac).slice(0, 32);
}

function size(value: unknown) {
  const n = Math.round(Number(value));
  return Number.isFinite(n) && n > 0 && n <= 4096 ? n : 0;
}

const usable = (media: KlipyMedia | undefined) => typeof media?.url === "string" && media.url.startsWith("https://");

function pick(file: KlipyFile | undefined, order: string[], kinds: ("gif" | "webp")[]) {
  for (const name of order) {
    const kind = kinds.find(kind => usable(file?.[name]?.[kind]));
    if (kind) return file![name]![kind]!;
  }
  return null;
}

/// `GET /v1/gifs?q=` — trending when `q` is empty, search otherwise (Klipy, ads removed).
export async function searchGifs({ url, env, user }: UserCall) {
  if (!env.KLIPY_API_KEY) return error("os GIFs ainda não foram configurados no servidor", 503);
  const q = (url.searchParams.get("q") ?? "").replace(/\s+/g, " ").trim().slice(0, 100);
  const page = Math.min(Math.max(Math.trunc(Number(url.searchParams.get("page")) || 1), 1), 50);
  const params = new URLSearchParams({ page: String(page), per_page: String(perPage),
    customer_id: (await sha256(user.id)).slice(0, 24) });
  if (q) params.set("q", q);
  const response = await fetch(`${klipy}/${env.KLIPY_API_KEY}/gifs/${q ? "search" : "trending"}?${params}`);
  if (!response.ok) {
    console.error(`Klipy ${response.status}: ${(await response.text()).slice(0, 300)}`);
    return error("o Klipy não respondeu agora", 502);
  }
  const body = await response.json<{ data?: { data?: unknown[]; has_next?: boolean } | unknown[] }>();
  const items = (Array.isArray(body.data) ? body.data : body.data?.data ?? []) as Array<Record<string, unknown>>;
  const gifs: Gif[] = [];
  for (const item of items) {
    if (item?.type === "ad") continue;
    const file = item.file as KlipyFile | undefined;
    const full = pick(file, ["md", "sm", "hd", "xs"], ["gif"]);
    const small = pick(file, ["sm", "xs", "md"], ["webp", "gif"]);
    if (!full || !small) continue;
    const [width, height] = [size(full.width), size(full.height)];
    if (!width || !height) continue;
    gifs.push({
      id: String(item.id ?? item.slug ?? full.url), title: String(item.title ?? "").slice(0, 120),
      url: full.url!, width, height,
      preview: small.url!, preview_width: size(small.width) || width, preview_height: size(small.height) || height,
      sig: await sign(env, full.url!, width, height),
    });
  }
  const hasNext = !Array.isArray(body.data) && !!body.data?.has_next;
  return json({ gifs, has_next: hasNext });
}

/// Returns the stored form of a GIF picked from `searchGifs`, or null if it was not.
export async function verifiedGif(env: Env, value: unknown) {
  if (!env.KLIPY_API_KEY || typeof value !== "object" || value === null) return null;
  const gif = value as Partial<Gif>;
  const [width, height] = [size(gif.width), size(gif.height)];
  if (typeof gif.url !== "string" || !gif.url.startsWith("https://") || !width || !height) return null;
  if (typeof gif.sig !== "string" || !sameText(gif.sig, await sign(env, gif.url, width, height))) return null;
  return { url: gif.url, width, height, title: String(gif.title ?? "").slice(0, 120) };
}

export type StoredGif = NonNullable<Awaited<ReturnType<typeof verifiedGif>>>;

/// A message's GIF as sent to apps: signed again, so people can favorite it and send
/// it themselves (it was verified when it was first sent).
export async function signedGif(env: Env, gif: StoredGif) {
  return env.KLIPY_API_KEY ? { ...gif, sig: await sign(env, gif.url, gif.width, gif.height) } : gif;
}
