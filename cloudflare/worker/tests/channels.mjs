// Run against a fresh local Worker started with
//   --var BOOTSTRAP_TOKEN:channels-test
// Usage: node tests/channels.mjs <worker url> <persistence dir>
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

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

const password = "local-test-password";
const ana = await api("/v1/auth/bootstrap", null, "POST", { bootstrap_token: "channels-test",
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

// A new group starts with #chat and a stage, and no custom roles.
let details = await api(room, bia.token);
assert.deepEqual(details.channels.map(c => [c.kind, c.name, c.restricted, c.roles]),
  [["stream", "palco", false, []], ["text", "chat", false, []]]);
assert.deepEqual(details.roles, []);
assert.deepEqual(details.members.map(m => m.roles), [[], [], []]);
const chat = details.channels.find(c => c.kind === "text");
const stage = details.channels.find(c => c.kind === "stream");

// Only the owner and admins create, rename and delete channels.
await api(`${room}/channels`, bia.token, "POST", { kind: "text", name: "avisos" }, 403);
await api(`${room}/channels`, ana.token, "POST", { kind: "voice", name: "x" }, 400);
await api(`${room}/channels`, ana.token, "POST", { kind: "text", name: "   " }, 400);
await api(`${room}/channels`, ana.token, "POST", { kind: "text", name: "x".repeat(33) }, 400);
const news = (await api(`${room}/channels`, ana.token, "POST", { kind: "text", name: "  avisos   gerais " }, 201)).channel;
assert.equal(news.name, "avisos gerais");
const cinema = (await api(`${room}/channels`, ana.token, "POST", { kind: "stream", name: "Cinema" }, 201)).channel;
await api(`${room}/members/${bia.user.id}`, ana.token, "PATCH", { role: "admin" });
const renamed = await api(`${room}/channels/${cinema.id}`, bia.token, "PATCH", { name: "Sala de cinema" });
assert.equal(renamed.channel.name, "Sala de cinema");
await api(`${room}/members/${bia.user.id}`, ana.token, "PATCH", { role: "member" });
await api(`${room}/channels/${cinema.id}`, bia.token, "PATCH", { name: "hack" }, 403);
details = await api(room, caio.token);
assert.deepEqual(details.channels.filter(c => c.kind === "text").map(c => c.name), ["chat", "avisos gerais"]);

// Roles: the built-in Admin plus the ones the group creates.
await api(`${room}/roles`, bia.token, "POST", { name: "Mod" }, 403);
await api(`${room}/roles`, ana.token, "POST", { name: "Admin" }, 400);
await api(`${room}/roles`, ana.token, "POST", { name: "Mod", color: 0x1000000 }, 400);
const mod = (await api(`${room}/roles`, ana.token, "POST", { name: "Moderação", color: 0x3BA55C }, 201)).role;
const vip = (await api(`${room}/roles`, ana.token, "POST", { name: "VIP" }, 201)).role;
assert.equal(vip.color, null);
const edited = await api(`${room}/roles/${vip.id}`, ana.token, "PATCH", { name: "Convidado VIP", color: 0xF5B942 });
assert.deepEqual([edited.role.name, edited.role.color], ["Convidado VIP", 0xF5B942]);
await api(`${room}/members/${caio.user.id}/roles`, bia.token, "PUT", { roles: [mod.id] }, 403);
await api(`${room}/members/${caio.user.id}/roles`, ana.token, "PUT", { roles: ["nope"] }, 400);
const given = await api(`${room}/members/${caio.user.id}/roles`, ana.token, "PUT", { roles: [mod.id, vip.id, mod.id] });
assert.deepEqual(given.roles.sort(), [mod.id, vip.id].sort());
// A channel can be created already restricted.
const staff = (await api(`${room}/channels`, ana.token, "POST", { kind: "text", name: "equipe", restricted: true, roles: [mod.id] }, 201)).channel;
assert.deepEqual([staff.restricted, staff.roles], [true, [mod.id]]);
await api(`${room}/channels`, ana.token, "POST", { kind: "text", name: "x", roles: ["nope"] }, 400);
await api(`${room}/channels/${staff.id}`, ana.token, "DELETE", undefined, 204);

// Who may talk: a restricted channel takes the owner, admins and its roles.
await api(`${room}/channels/${news.id}`, ana.token, "PATCH", { restricted: true, roles: ["nope"] }, 400);
const locked = await api(`${room}/channels/${news.id}`, ana.token, "PATCH", { restricted: true, roles: [mod.id] });
assert.deepEqual([locked.channel.restricted, locked.channel.roles], [true, [mod.id]]);
const newsRoom = `${room}/channels/${news.id}`;
await api(`${newsRoom}/messages`, bia.token, "POST", { content: "posso?" }, 403);
await api(`${newsRoom}/messages`, caio.token, "POST", { content: "aviso do mod" }, 201);
await api(`${newsRoom}/messages`, ana.token, "POST", { content: "aviso da dona" }, 201);
await api(`${newsRoom}/typing`, bia.token, "POST", {}, 204);
// Everyone still reads and reacts.
const read = await api(`${newsRoom}/messages`, bia.token);
assert.deepEqual(read.messages.map(m => m.content), ["aviso do mod", "aviso da dona"]);
assert.equal(read.total, 2);
await api(`${newsRoom}/messages/${read.messages[0].id}/reactions`, bia.token, "POST", { emoji: "👍", add: true });

// Each text channel has its own history; the channel-less route is the first one.
await api(`${room}/channels/${chat.id}/messages`, bia.token, "POST", { content: "no chat" }, 201);
await api(`${room}/messages`, bia.token, "POST", { content: "app antigo" }, 201);
assert.deepEqual((await api(`${room}/messages`, caio.token)).messages.map(m => m.content), ["no chat", "app antigo"]);
assert.equal((await api(`${newsRoom}/messages`, caio.token)).messages.length, 2);
// A message is only reachable through its own channel.
const other = (await api(`${room}/messages`, caio.token)).messages[0];
await api(`${newsRoom}/messages/${other.id}`, ana.token, "DELETE", undefined, 404);
await api(`${room}/channels/${cinema.id}/messages`, bia.token, "GET", undefined, 404);
await api(`${room}/channels/nope/messages`, bia.token, "GET", undefined, 404);

// Streaming follows the same rule in stream channels.
await api(`${room}/channels/${cinema.id}`, ana.token, "PATCH", { restricted: true, roles: [vip.id] });
const session = (userId) => {
  const id = `s-${userId.slice(0, 8)}`;
  sql(`INSERT OR IGNORE INTO realtime_sessions VALUES ('${id}', '${group.id}', '${userId}', 0)`);
  return { session_id: id, video_track: "v", width: 1280, height: 720, fps: 30, bitrate_kbps: 2500 };
};
await api(`${room}/realtime/activate`, bia.token, "POST", { ...session(bia.user.id), channel_id: cinema.id }, 403);
const live = await api(`${room}/realtime/activate`, caio.token, "POST", { ...session(caio.user.id), channel_id: cinema.id });
assert.equal(live.channel_id, cinema.id);
const legacy = await api(`${room}/realtime/activate`, bia.token, "POST", session(bia.user.id));
assert.equal(legacy.channel_id, stage.id);
await api(`${room}/realtime/activate`, bia.token, "POST", { ...session(bia.user.id), channel_id: news.id }, 404);
assert.deepEqual(sql(`SELECT channel_id FROM published_streams WHERE user_id = '${caio.user.id}'`), [{ channel_id: cinema.id }]);
// A channel someone is streaming in stays until the stream ends.
await api(`${room}/channels/${cinema.id}`, ana.token, "DELETE", undefined, 409);
sql(`DELETE FROM published_streams WHERE user_id = '${caio.user.id}'`);

// Deleting: never the last channel of a kind; messages go with the channel.
await api(`${room}/channels/${news.id}`, caio.token, "DELETE", undefined, 403);
await api(`${room}/channels/${news.id}`, ana.token, "DELETE", undefined, 204);
assert.deepEqual(sql(`SELECT id FROM messages WHERE channel_id = '${news.id}'`), []);
await api(`${room}/channels/${chat.id}`, ana.token, "DELETE", undefined, 409);
await api(`${room}/channels/${cinema.id}`, ana.token, "DELETE", undefined, 204);
await api(`${room}/channels/${stage.id}`, ana.token, "DELETE", undefined, 409);

// Deleting a role takes it from members and channels.
await api(`${room}/roles/${vip.id}`, ana.token, "DELETE", undefined, 204);
details = await api(room, ana.token);
assert.deepEqual(details.roles.map(r => r.name), ["Moderação"]);
assert.deepEqual(details.members.find(m => m.id === caio.user.id).roles, [mod.id]);
// Leaving the group drops the member's roles.
await api(`${room}/members/${caio.user.id}`, ana.token, "DELETE", undefined, 204);
assert.deepEqual(sql(`SELECT role_id FROM member_roles WHERE user_id = '${caio.user.id}'`), []);

// Private conversations keep a single chat and have no channels or roles.
await api("/v1/friends", ana.token, "POST", { username: "bia" }, 201);
const { dm_id } = await api(`/v1/friends/${ana.user.id}/accept`, bia.token, "POST", {});
const dm = `/v1/groups/${dm_id}`;
await api(`${dm}/messages`, ana.token, "POST", { content: "oi" }, 201);
assert.equal((await api(`${dm}/messages`, bia.token)).messages[0].content, "oi");
await api(`${dm}/channels/${chat.id}/messages`, ana.token, "GET", undefined, 404);
await api(`${dm}/channels`, ana.token, "POST", { kind: "text", name: "x" }, 403);
await api(`${dm}/roles`, ana.token, "POST", { name: "x" }, 403);
details = await api(dm, bia.token);
assert.deepEqual([details.channels, details.roles], [[], []]);
console.log("Channels and roles: defaults, management rights, names, roles, who may talk and stream, separate histories, older apps, deletion and private conversations passed.");
