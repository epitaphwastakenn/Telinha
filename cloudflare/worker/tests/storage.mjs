import assert from "node:assert/strict";

const [base, storage] = process.argv.slice(2);
assert.ok(base, "Pass the local Worker URL");
assert.ok(storage === "d1" || storage === "r2", "Pass d1 (tests/wrangler.bare.jsonc) or r2 (wrangler.jsonc)");
const r2 = storage === "r2";
assert.equal(new URL(base).hostname, "127.0.0.1");

async function api(path, token, method = "GET", body, status = 200) {
  const response = await fetch(base + path, { method, headers: {
    "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}),
  }, body: body === undefined ? undefined : JSON.stringify(body) });
  const result = response.status === 204 ? null : await response.json();
  assert.equal(response.status, status, `${method} ${path}: ${JSON.stringify(result)}`);
  return result;
}

async function upload(path, token, bytes, status = 200) {
  const response = await fetch(base + path, { method: "PUT", headers: { authorization: `Bearer ${token}` }, body: bytes });
  assert.equal(response.status, status, `PUT ${path}: ${await response.clone().text()}`);
  return response.json();
}

async function download(path, token, type) {
  const response = await fetch(base + path, { headers: { authorization: `Bearer ${token}` } });
  assert.equal(response.status, 200, `GET ${path}`);
  assert.equal(response.headers.get("content-type"), type);
  return new Uint8Array(await response.arrayBuffer());
}

const png = Uint8Array.from(Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64"));
const bigGif = new Uint8Array(1_000_001);
bigGif.set(Buffer.from("GIF89a"));
const gif = new Uint8Array(200);
gif.set(Buffer.from("GIF89a"));

const meta = await api("/v1/meta");
assert.deepEqual(meta, { app: "telinha", protocol: 1, build: "dev", version: "dev", claimed: false, features: { images: r2, gifs: false, streams: false, camera: false, passive: true, layers: false } });

await api("/v1/auth/bootstrap", null, "POST", { username: "ana", display_name: "Ana", password: "local-test-password" }, 403);
const ana = await api("/v1/auth/bootstrap", null, "POST", { bootstrap_token: "bare-test",
  username: "ana", display_name: "Ana", password: "local-test-password" });

const usage = await api("/v1/usage", ana.token);
assert.equal(usage.metered, false);
assert.equal(usage.blocked, false);
assert.equal(usage.reserved_bytes, 0);

const withAvatar = await upload("/v1/me/avatar", ana.token, png);
assert.equal(withAvatar.user.avatar_version, 1);
assert.deepEqual(await download(`/v1/avatars/${ana.user.id}/1`, ana.token, "image/png"), png);
const animated = await upload("/v1/me/avatar", ana.token, gif);
assert.equal(animated.user.avatar_animated, 1);
assert.deepEqual(await download(`/v1/avatars/${ana.user.id}/2`, ana.token, "image/gif"), gif);
const large = await upload("/v1/me/avatar", ana.token, bigGif, r2 ? 200 : 413);
if (r2) assert.deepEqual(await download(`/v1/avatars/${ana.user.id}/3`, ana.token, "image/gif"), bigGif);
else assert.match(large.error, /R2/);
assert.equal((await api("/v1/me", ana.token)).user.avatar_version, r2 ? 3 : 2);

await upload("/v1/me/banner", ana.token, png);
assert.deepEqual(await download(`/v1/banners/${ana.user.id}/1`, ana.token, "image/png"), png);
await api("/v1/me/banner", ana.token, "DELETE");
await api(`/v1/banners/${ana.user.id}/1`, ana.token, "GET", undefined, 404);

const group = await api("/v1/groups", ana.token, "POST", { name: "Sem R2" }, 201);
await upload(`/v1/groups/${group.id}/icon`, ana.token, png);
assert.deepEqual(await download(`/v1/groups/${group.id}/icon/1`, ana.token, "image/png"), png);

const form = new FormData();
form.set("payload", JSON.stringify({ content: "foto", width: 1, height: 1 }));
form.set("image", new Blob([png]), "imagem.png");
form.set("preview", new Blob([png]), "previa.png");
const picture = await fetch(`${base}/v1/groups/${group.id}/messages`, { method: "POST", headers: { authorization: `Bearer ${ana.token}` }, body: form });
assert.equal(picture.status, r2 ? 201 : 503);
const text = await api(`/v1/groups/${group.id}/messages`, ana.token, "POST", { content: "oi" }, 201);
assert.equal(text.message.content, "oi");

await api("/v1/gifs", ana.token, "GET", undefined, 503);
const session = await api(`/v1/groups/${group.id}/realtime/session`, ana.token, "POST", {}, 503);
assert.match(session.error, /transmissão/);
await api(`/v1/groups/${group.id}`, ana.token, "DELETE", undefined, 204);

console.log(`storage ${storage} ok`);
