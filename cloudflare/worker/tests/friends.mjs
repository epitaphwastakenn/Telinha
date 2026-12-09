// Run against a fresh local Worker with BOOTSTRAP_TOKEN=friends-test.
import assert from "node:assert/strict";

const base = process.argv[2];
assert.ok(base, "Pass the local Worker URL");
async function api(path, token, method = "GET", body, status = 200) {
  const response = await fetch(base + path, { method, headers: {
    "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}),
  }, body: body === undefined ? undefined : JSON.stringify(body) });
  const result = response.status === 204 ? null : await response.json();
  assert.equal(response.status, status, `${method} ${path}: ${JSON.stringify(result)}`);
  return result;
}
const password = "local-test-password";
const ana = await api("/v1/auth/bootstrap", null, "POST", { bootstrap_token: "friends-test",
  username: "ana", display_name: "Ana", password });
const group = await api("/v1/groups", ana.token, "POST", { name: "Filmes" }, 201);
const join = async (username) => {
  const invite = await api(`/v1/groups/${group.id}/invites`, ana.token, "POST", {}, 201);
  return api("/v1/auth/register", null, "POST", { invite_code: invite.code, username,
    display_name: username.toUpperCase(), password });
};
const bia = await join("bia");
const caio = await join("caio");

// Requests by @username, with the usual mistakes rejected.
await api("/v1/friends", ana.token, "POST", { username: "@ninguem" }, 404);
await api("/v1/friends", ana.token, "POST", { username: "ana" }, 400);
await api("/v1/friends", ana.token, "POST", { username: "a b" }, 400);
const sent = await api("/v1/friends", ana.token, "POST", { username: "@BIA" }, 201);
assert.equal(sent.status, "pending");
await api("/v1/friends", ana.token, "POST", { username: "bia" }, 409);
let list = await api("/v1/friends", bia.token);
assert.equal(list.incoming.length, 1);
assert.equal(list.incoming[0].user.username, "ana");
assert.deepEqual(list.incoming[0].mutual_groups.map(g => [g.id, g.name]), [[group.id, "Filmes"]]);
assert.equal((await api("/v1/friends", ana.token)).outgoing[0].user.id, bia.user.id);

// Accepting opens a private two-person room that stays out of the group list.
const accepted = await api(`/v1/friends/${ana.user.id}/accept`, bia.token, "POST", {});
assert.equal(accepted.status, "accepted");
list = await api("/v1/friends", ana.token);
assert.equal(list.friends.length, 1);
assert.equal(list.friends[0].dm_id, accepted.dm_id);
assert.equal(list.friends[0].user.username, "bia");
assert.deepEqual((await api("/v1/groups", ana.token)).groups.map(g => g.id), [group.id]);
const dm = await api(`/v1/groups/${accepted.dm_id}`, bia.token);
assert.equal(dm.kind, "dm");
assert.deepEqual(dm.members.map(m => m.username).sort(), ["ana", "bia"]);
assert.ok(dm.members.every(m => m.role === "member"));

// Nobody else can reach the private room, and it cannot be managed like a group.
await api(`/v1/groups/${accepted.dm_id}`, caio.token, "GET", undefined, 404);
await api(`/v1/groups/${accepted.dm_id}/realtime/session`, caio.token, "POST", {}, 403);
await api(`/v1/groups/${accepted.dm_id}/invites`, ana.token, "POST", {}, 403);
await api(`/v1/groups/${accepted.dm_id}`, ana.token, "PATCH", { name: "x" }, 403);
await api(`/v1/groups/${accepted.dm_id}`, ana.token, "DELETE", undefined, 403);
await api(`/v1/groups/${accepted.dm_id}/members/${bia.user.id}`, ana.token, "DELETE", undefined, 403);

// A request back to someone who already asked accepts it.
await api("/v1/friends", caio.token, "POST", { username: "ana" }, 201);
const crossed = await api("/v1/friends", ana.token, "POST", { username: "caio" });
assert.equal(crossed.status, "accepted");
assert.ok(crossed.dm_id);
assert.equal((await api("/v1/friends", ana.token)).friends.length, 2);
await api("/v1/friends", caio.token, "POST", { username: "ana" }, 409);

// Declining, cancelling and unfriending; unfriending closes the private room.
await api("/v1/friends", bia.token, "POST", { username: "caio" }, 201);
await api(`/v1/friends/${bia.user.id}`, caio.token, "DELETE", undefined, 204);
assert.equal((await api("/v1/friends", bia.token)).outgoing.length, 0);
await api(`/v1/friends/${bia.user.id}/accept`, caio.token, "POST", {}, 404);
await api(`/v1/friends/${bia.user.id}`, ana.token, "DELETE", undefined, 204);
await api(`/v1/groups/${accepted.dm_id}`, ana.token, "GET", undefined, 404);
assert.equal((await api("/v1/friends", bia.token)).friends.length, 0);
await api(`/v1/friends/${bia.user.id}`, ana.token, "DELETE", undefined, 404);

// Live: a request, its answer and a new member reach the people connected, as they happen.
const live = (token, room) => new Promise((resolve, reject) => {
  const socket = new WebSocket(`${base.replace(/^http/, "ws")}/v1/groups/${room}/live`, { headers: { authorization: `Bearer ${token}` } });
  const seen = [];
  const waiting = [];
  socket.addEventListener("message", ({ data }) => {
    if (data === "pong") return;
    seen.push(JSON.parse(data));
    for (const check of [...waiting]) check();
  });
  socket.addEventListener("error", () => reject(new Error("live socket failed")));
  socket.addEventListener("open", () => resolve({
    close: () => socket.close(),
    next: (type) => new Promise((found, late) => {
      const timer = setTimeout(() => late(new Error(`no ${type} event`)), 5000);
      const check = () => {
        const at = seen.findIndex(event => event.type === type);
        if (at < 0) return;
        clearTimeout(timer);
        waiting.splice(waiting.indexOf(check), 1);
        found(seen.splice(at, 1)[0]);
      };
      waiting.push(check);
      check();
    }),
  }));
});
const anaLive = await live(ana.token, group.id);
const biaLive = await live(bia.token, group.id);
await anaLive.next("room.snapshot");
await biaLive.next("room.snapshot");
await api("/v1/friends", ana.token, "POST", { username: "bia" }, 201);
await biaLive.next("friends.updated");
await api(`/v1/friends/${ana.user.id}/accept`, bia.token, "POST", {});
await anaLive.next("friends.updated");
await api(`/v1/friends/${bia.user.id}`, ana.token, "DELETE", undefined, 204);
await biaLive.next("friends.updated");
const dani = await join("dani");
assert.equal((await anaLive.next("member.joined")).user_id, dani.user.id);
assert.equal((await biaLive.next("member.joined")).user_id, dani.user.id);
const second = await api("/v1/groups", ana.token, "POST", { name: "Séries" }, 201);
const anaSecond = await live(ana.token, second.id);
const code = (await api(`/v1/groups/${second.id}/invites`, ana.token, "POST", {}, 201)).code;
await api(`/v1/invites/${code}/accept`, dani.token, "POST", {});
assert.equal((await anaSecond.next("member.joined")).user_id, dani.user.id);
for (const socket of [anaLive, biaLive, anaSecond]) socket.close();
console.log("Friends API: requests by username, auto-accept, private rooms, isolation, removal and live updates passed.");
