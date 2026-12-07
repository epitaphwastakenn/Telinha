// Run against a fresh local Worker started with
//   --var BOOTSTRAP_TOKEN:cap-test --var IMAGE_STORAGE_CAP:400
// Usage: node tests/image-cap.mjs <worker url>
import assert from "node:assert/strict";

const [base] = process.argv.slice(2);
assert.ok(base, "Pass the local Worker URL");
async function api(path, token, method = "GET", body, status = 200) {
  const response = await fetch(base + path, { method, headers: {
    "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}),
  }, body: body === undefined ? undefined : JSON.stringify(body) });
  const result = response.status === 204 ? null : await response.json();
  assert.equal(response.status, status, `${method} ${path}: ${JSON.stringify(result)}`);
  return result;
}
// 70 bytes: each picture (with a preview of the same size) takes 140.
const png = Uint8Array.from(Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64"));
async function sendPicture(chat, token, content) {
  const form = new FormData();
  form.set("payload", JSON.stringify({ content, width: 1, height: 1 }));
  form.set("image", new Blob([png]), "imagem.png");
  form.set("preview", new Blob([png]), "previa.png");
  const response = await fetch(`${base}${chat}/messages`, { method: "POST", headers: { authorization: `Bearer ${token}` }, body: form });
  assert.equal(response.status, 201);
  return (await response.json()).message;
}

const ana = await api("/v1/auth/bootstrap", null, "POST", { bootstrap_token: "cap-test",
  username: "ana", display_name: "Ana", password: "local-test-password" });
const group = await api("/v1/groups", ana.token, "POST", { name: "Fotos" }, 201);
const room = `/v1/groups/${group.id}`;
const first = await sendPicture(room, ana.token, "primeira");
const second = await sendPicture(room, ana.token, "segunda");
// 280 bytes: under the cap.
assert.ok(!(await api(`${room}/messages`, ana.token)).messages.some(m => m.image.removed));
const third = await sendPicture(room, ana.token, "terceira");
// 420 bytes passed 400: the oldest picture went (back to 280, under 97% of the cap),
// its message stays.
const messages = (await api(`${room}/messages`, ana.token)).messages;
const [a, b, c] = [first, second, third].map(sent => messages.find(m => m.id === sent.id));
assert.deepEqual([a.image.removed, a.image.bytes, a.content], [true, 0, "primeira"]);
assert.ok(!b.image.removed && !c.image.removed);
const picture = id => fetch(`${base}${room}/images/${id}`, { headers: { authorization: `Bearer ${ana.token}` } });
assert.equal((await picture(first.image.id)).status, 404);
assert.equal((await picture(second.image.id)).status, 200);
// Removed pictures no longer count among the newest ones.
assert.equal(a.image.recent, false);
console.log("Image storage cap: the oldest pictures go past the cap, their messages stay.");
