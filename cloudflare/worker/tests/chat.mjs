// Run against a fresh local Worker started with
//   --var BOOTSTRAP_TOKEN:chat-test --var KLIPY_API_KEY:chat-test-key
// Usage: node tests/chat.mjs <worker url> <persistence dir>
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHmac } from "node:crypto";
import { isEmoji } from "../src/emoji.ts";

const [base, persistence] = process.argv.slice(2);
assert.ok(base && persistence, "Pass the local Worker URL and its persistence directory");
function sql(command) {
  return JSON.parse(execFileSync(process.execPath, ["node_modules/wrangler/bin/wrangler.js",
    "d1", "execute", "DB", "--local", "--persist-to", persistence,
    "--command", command, "--json"], { encoding: "utf8" }))[0].results;
}
async function api(path, token, method = "GET", body, status = 200) {
  const response = await fetch(base + path, { method, headers: {
    "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}),
  }, body: body === undefined ? undefined : JSON.stringify(body) });
  const result = response.status === 204 ? null : await response.json();
  assert.equal(response.status, status, `${method} ${path}: ${JSON.stringify(result)}`);
  return result;
}

for (const emoji of ["😂", "👍🏽", "🇧🇷", "1️⃣", "👩‍💻", "❤️"]) assert.ok(isEmoji(emoji), emoji);
for (const text of ["", "a", "ok👍", " 😂", "<b>", "😂".repeat(20)]) assert.ok(!isEmoji(text), text);

const password = "local-test-password";
const ana = await api("/v1/auth/bootstrap", null, "POST", { bootstrap_token: "chat-test",
  username: "ana", display_name: "Ana", password });
const group = await api("/v1/groups", ana.token, "POST", { name: "Filmes" }, 201);
const join = async (username) => {
  const invite = await api(`/v1/groups/${group.id}/invites`, ana.token, "POST", {}, 201);
  return api("/v1/auth/register", null, "POST", { invite_code: invite.code, username,
    display_name: username.toUpperCase(), password });
};
const bia = await join("bia");
const caio = await join("caio");
const room = `/v1/groups/${group.id}`;

// Sending, validation and who may read.
const first = await api(`${room}/messages`, bia.token, "POST", { content: "  oi\r\n\n\n\n\ngente  ", nonce: "n1" }, 201);
assert.equal(first.message.content, "oi\n\n\ngente");
assert.equal(first.message.nonce, "n1");
assert.equal(first.message.author.username, "bia");
await api(`${room}/messages`, bia.token, "POST", { content: "   " }, 400);
await api(`${room}/messages`, bia.token, "POST", { content: "x".repeat(2001) }, 400);
await api(`${room}/messages`, bia.token, "POST", { content: "😀".repeat(2000) }, 201);
await api(`${room}/typing`, caio.token, "POST", {}, 204);

// GIFs: only ones signed by the Worker's GIF search are accepted.
const gif = { url: "https://static.klipy.com/gifs/cat.gif", width: 220, height: 124, title: "gato" };
const sig = createHmac("sha256", "chat-test-key").update(`${gif.url}|${gif.width}|${gif.height}`).digest("hex").slice(0, 32);
await api(`${room}/messages`, ana.token, "POST", { gif: { ...gif, sig: "0".repeat(32) } }, 400);
await api(`${room}/messages`, ana.token, "POST", { gif: { ...gif, url: "https://evil.example/x.gif", sig } }, 400);
const withGif = await api(`${room}/messages`, ana.token, "POST", { content: "olha", gif: { ...gif, sig } }, 201);
// Message GIFs come back signed, so others can favorite them and send them again.
assert.deepEqual(withGif.message.gif, { ...gif, sig });

// Editing: only the author.
await api(`${room}/messages/${first.message.id}`, ana.token, "PATCH", { content: "hack" }, 403);
const edited = await api(`${room}/messages/${first.message.id}`, bia.token, "PATCH", { content: "oi gente" });
assert.equal(edited.message.content, "oi gente");
assert.ok(edited.message.edited_at);

// Reactions.
await api(`${room}/messages/${first.message.id}/reactions`, caio.token, "POST", { emoji: "abc" }, 400);
await api(`${room}/messages/${first.message.id}/reactions`, caio.token, "POST", { emoji: "😂", add: true });
await api(`${room}/messages/${first.message.id}/reactions`, ana.token, "POST", { emoji: "😂", add: true });
let reacted = await api(`${room}/messages/${first.message.id}/reactions`, ana.token, "POST", { emoji: "👍", add: true });
assert.deepEqual(reacted.reactions, [{ emoji: "😂", users: [caio.user.id, ana.user.id] }, { emoji: "👍", users: [ana.user.id] }]);
reacted = await api(`${room}/messages/${first.message.id}/reactions`, ana.token, "POST", { emoji: "👍", add: false });
assert.equal(reacted.reactions.length, 1);

// Deleting: authors, and group admins/owners for anyone.
const caioMessage = await api(`${room}/messages`, caio.token, "POST", { content: "spam" }, 201);
await api(`${room}/messages/${caioMessage.message.id}`, bia.token, "DELETE", undefined, 403);
await api(`${room}/messages/${caioMessage.message.id}`, ana.token, "DELETE", undefined, 204);
await api(`${room}/messages/${caioMessage.message.id}`, ana.token, "DELETE", undefined, 404);

// Listing and paging (older rows inserted directly to skip the send rate limit).
const values = Array.from({ length: 60 }, (_, i) =>
  `('old-${String(i).padStart(2, "0")}', '${group.id}', '${ana.user.id}', 'antiga ${i}', NULL, ${1000 + i}, NULL, (SELECT id FROM channels WHERE group_id = '${group.id}' AND kind = 'text'))`).join(",");
sql(`INSERT INTO messages (id, group_id, author_id, content, gif, created_at, edited_at, channel_id) VALUES ${values}`);
let page = await api(`${room}/messages`, caio.token);
assert.equal(page.messages.length, 50);
assert.ok(page.has_more);
assert.equal(page.messages.at(-1).id, withGif.message.id);
assert.equal(page.messages.at(-1).gif.sig, sig);
assert.equal(page.messages.find(m => m.id === first.message.id).reactions[0].users.length, 2);
const oldest = page.messages[0];
page = await api(`${room}/messages?before=${oldest.created_at}&before_id=${oldest.id}`, caio.token);
assert.equal(page.messages.length, 13);
assert.equal(page.has_more, false);
assert.equal(page.messages[0].content, "antiga 0");

// Replies: the answered message comes along for its preview, the ping can be turned
// off, and deleting the original leaves the reply pointing at nothing.
const question = await api(`${room}/messages`, bia.token, "POST", { content: "quem vem hoje?" }, 201);
assert.equal(question.message.reply_to, null);
assert.equal(question.message.reply, null);
const answer = await api(`${room}/messages`, ana.token, "POST",
  { content: `eu, <@${bia.user.id}>`, reply_to: question.message.id, reply_ping: false, nonce: "r1" }, 201);
assert.equal(answer.message.reply_to, question.message.id);
assert.equal(answer.message.reply_ping, false);
assert.equal(answer.message.nonce, "r1");
assert.equal(answer.message.author.username, "ana");
assert.deepEqual({ ...answer.message.reply, author: answer.message.reply.author.username },
  { id: question.message.id, author_id: bia.user.id, author: "bia", content: "quem vem hoje?", gif: false, image: false });
const pinged = await api(`${room}/messages`, caio.token, "POST", { content: "eu também", reply_to: question.message.id }, 201);
assert.equal(pinged.message.reply_ping, true);
await api(`${room}/messages`, ana.token, "POST", { content: "?", reply_to: "nao-existe" }, 404);
page = await api(`${room}/messages`, caio.token);
assert.equal(page.messages.find(m => m.id === answer.message.id).reply.content, "quem vem hoje?");
await api(`${room}/messages/${question.message.id}`, bia.token, "DELETE", undefined, 204);
page = await api(`${room}/messages`, caio.token);
const orphan = page.messages.find(m => m.id === answer.message.id);
assert.equal(orphan.reply_to, question.message.id);
assert.equal(orphan.reply, null);
await api(`${room}/messages/${pinged.message.id}`, caio.token, "DELETE", undefined, 204);

// Rate limit per author.
// ("spam" above may still count, so the limit hits after 9 or 10 more.)
let burst = 0, last;
do {
  last = await fetch(`${base}${room}/messages`, { method: "POST", headers: {
    "content-type": "application/json", authorization: `Bearer ${caio.token}` }, body: JSON.stringify({ content: `r${burst}` }) });
  if (last.status === 201) burst++;
} while (last.status === 201 && burst < 20);
assert.equal(last.status, 429);
assert.ok(burst === 9 || burst === 10, `limite após ${burst}`);

// Private conversations: only the two friends, and history goes away with the friendship.
await api("/v1/friends", ana.token, "POST", { username: "bia" }, 201);
const { dm_id } = await api(`/v1/friends/${ana.user.id}/accept`, bia.token, "POST", {});
const dm = `/v1/groups/${dm_id}`;
const secret = await api(`${dm}/messages`, ana.token, "POST", { content: "só pra você" }, 201);
await api(`${dm}/messages`, caio.token, "GET", undefined, 404);
await api(`${dm}/messages`, caio.token, "POST", { content: "oi" }, 403);
await api(`${dm}/messages/${secret.message.id}`, bia.token, "DELETE", undefined, 403);
assert.equal((await api(`${dm}/messages`, bia.token)).messages[0].content, "só pra você");
await api(`/v1/friends/${bia.user.id}`, ana.token, "DELETE", undefined, 204);
assert.deepEqual(sql(`SELECT id FROM messages WHERE group_id = '${dm_id}'`), []);
await api(`${room}/messages`, null, "GET", undefined, 401);

// Each chat keeps 1000 messages: past that, sending deletes the oldest.
const full = await api("/v1/groups", ana.token, "POST", { name: "Cheio" }, 201);
sql(`WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 999)
  INSERT INTO messages (id, group_id, author_id, content, gif, created_at, edited_at, channel_id)
  SELECT printf('bulk-%04d', i), '${full.id}', '${ana.user.id}', 'm' || i, NULL, 5000 + i, NULL,
    (SELECT id FROM channels WHERE group_id = '${full.id}' AND kind = 'text') FROM n`);
assert.equal((await api(`/v1/groups/${full.id}/messages`, ana.token)).total, 1000);
const overflow = await api(`/v1/groups/${full.id}/messages`, ana.token, "POST", { content: "mil e um" }, 201);
assert.deepEqual(overflow.trimmed, ["bulk-0000"]);
assert.equal(overflow.total, 1000);
const kept = await api(`/v1/groups/${full.id}/messages`, ana.token);
assert.equal(kept.total, 1000);
assert.equal(kept.limit, 1000);
assert.deepEqual(sql(`SELECT id FROM messages WHERE id = 'bulk-0000'`), []);

// Pictures: sent as a form with their preview, private to their chat, deleted with
// their message, and only the newest ones of a chat marked to show by themselves.
await new Promise(resolve => setTimeout(resolve, 10_500));
const png = Uint8Array.from(Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64"));
async function sendPicture(chat, token, fields, image = png, status = 201) {
  const form = new FormData();
  form.set("payload", JSON.stringify(fields));
  form.set("image", new Blob([image]), "imagem.png");
  form.set("preview", new Blob([png]), "previa.png");
  const response = await fetch(`${base}${chat}/messages`, { method: "POST", headers: { authorization: `Bearer ${token}` }, body: form });
  const result = await response.json();
  assert.equal(response.status, status, JSON.stringify(result));
  return result;
}
const picture = (chat, token, id, preview = false) =>
  fetch(`${base}${chat}/images/${id}${preview ? "?preview" : ""}`, { headers: { authorization: `Bearer ${token}` } });
const photo = await sendPicture(room, bia.token, { content: "olha a foto", width: 1, height: 1, nonce: "p1" });
assert.equal(photo.message.content, "olha a foto");
assert.equal(photo.message.nonce, "p1");
assert.deepEqual({ ...photo.message.image, id: "x" }, { id: "x", width: 1, height: 1, bytes: png.length * 2, animated: false, recent: true });
const seen = await picture(room, caio.token, photo.message.image.id);
assert.equal(seen.status, 200);
assert.equal(seen.headers.get("content-type"), "image/png");
assert.deepEqual(new Uint8Array(await seen.arrayBuffer()), png);
assert.equal((await picture(room, ana.token, photo.message.image.id, true)).status, 200);
await sendPicture(room, bia.token, { width: 1, height: 1 }, new TextEncoder().encode("isto não é imagem"), 400);
await sendPicture(room, bia.token, { width: 0, height: 1 }, png, 400);
const caption = await api(`${room}/messages/${photo.message.id}`, bia.token, "PATCH", { content: "" });
assert.equal(caption.message.content, "");
assert.ok(caption.message.image);
await api(`${room}/messages/${photo.message.id}`, bia.token, "DELETE", undefined, 204);
assert.equal((await picture(room, caio.token, photo.message.image.id)).status, 404);

await api("/v1/friends", ana.token, "POST", { username: "bia" }, 201);
const again = await api(`/v1/friends/${ana.user.id}/accept`, bia.token, "POST", {});
const pair = `/v1/groups/${again.dm_id}`;
const sent = [];
for (let i = 0; i < 11; i++) sent.push((await sendPicture(pair, i % 2 ? bia.token : ana.token, { width: 1, height: 1 })).message);
assert.equal((await picture(pair, caio.token, sent[0].image.id)).status, 403);
const shown = (await api(`${pair}/messages`, bia.token)).messages;
assert.deepEqual(shown.map(m => m.image.recent), [false, ...Array(10).fill(true)]);
await api(`/v1/friends/${bia.user.id}`, ana.token, "DELETE", undefined, 204);
assert.equal((await picture(pair, ana.token, sent[5].image.id)).status, 403);
console.log("Chat API: sending, validation, signed GIFs, edits, reactions, moderation, paging, replies, rate limit, private history, pictures and the 1000-message limit passed.");
