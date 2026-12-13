import assert from "node:assert/strict";
import { build } from "esbuild";

const bundle = await build({ entryPoints: ["src/room.ts"], bundle: true, write: false, format: "esm" });
const { Room } = await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString("base64")}`);
let now = 1_000_000;
Date.now = () => now;
class Socket {
  static OPEN = 1;
  readyState = 1;
  messages = [];
  constructor(user = "", seen = now) { this.attachment = { user_id: user, group_id: "group", last_seen: seen }; }
  deserializeAttachment() { return structuredClone(this.attachment); }
  serializeAttachment(value) { this.attachment = structuredClone(value); }
  send(message) { this.messages.push(JSON.parse(message)); }
  close() { this.readyState = 2; }
}
globalThis.WebSocket = Socket;
globalThis.WebSocketPair = class { constructor() { this[0] = new Socket(); this[1] = new Socket(); } };
globalThis.WebSocketRequestResponsePair = class { constructor(request, response) { this.request = request; this.response = response; } };
const NativeResponse = Response;
globalThis.Response = class extends NativeResponse {
  constructor(body, init) {
    if (init?.status === 101) return { status: 101, webSocket: init.webSocket };
    super(body, init);
  }
};
function fixture() {
  const data = new Map(Object.entries({ streams: { publisher: { user_id: "publisher" } },
    watching: { viewer: ["publisher"] }, pending: {} }));
  const sockets = [new Socket("publisher"), new Socket("viewer")];
  let alarm = null;
  const writes = [];
  const storage = {
    get: async key => Array.isArray(key)
      ? new Map(key.filter(k => data.has(k)).map(k => [k, structuredClone(data.get(k))]))
      : structuredClone(data.get(key)),
    put: async (key, value) => {
      for (const [k, v] of typeof key === "string" ? [[key, value]] : Object.entries(key))
        data.set(k, structuredClone(v));
    },
    delete: async key => { for (const k of [key].flat()) data.delete(k); },
    deleteAll: async () => data.clear(),
    getAlarm: async () => alarm, setAlarm: async value => { alarm = value; },
  };
  const answered = new Map();
  const state = { storage, getWebSockets: user => sockets.filter(s => !user || s.attachment.user_id === user),
    acceptWebSocket: socket => sockets.push(socket),
    setWebSocketAutoResponse: pair => { state.autoResponse = pair; },
    getWebSocketAutoResponseTimestamp: socket => answered.get(socket) ?? null };
  const DB = { prepare: query => ({ bind: (...args) => ({ query, args,
    all: async () => ({ results: [] }), first: async () => null }) }),
    batch: async statements => { writes.push(...statements); } };
  return { room: new Room(state, { DB }), data, sockets, writes, alarm: () => alarm, state, answered };
}
async function connect(room, user, resume = true) {
  return room.fetch(new Request("https://room/live", { headers: {
    "x-user-id": user, "x-group-id": "group", "x-display-name": user, ...(resume ? { "x-resume": "1" } : {}),
  } }));
}

const reconnect = fixture();
reconnect.sockets[0].close();
await reconnect.room.webSocketClose(reconnect.sockets[0]);
const deadline = reconnect.data.get("pending").publisher.deadline;
now += 5_000;
await reconnect.room.webSocketError(reconnect.sockets[0]);
assert.equal(reconnect.data.get("pending").publisher.deadline, deadline);
await connect(reconnect.room, "newcomer", false);
const snapshot = reconnect.sockets.at(-1).messages[0];
assert.equal(snapshot.streams[0].user_id, "publisher");
assert.equal(snapshot.viewers.viewer, "publisher");
assert.ok(!snapshot.online.includes("publisher"));
await reconnect.room.fetch(new Request("https://room/cleanup", { method: "POST", body: "group" }));
assert.ok(reconnect.data.get("streams").publisher);
assert.ok(!reconnect.writes.some(s => s.args.includes("publisher")));
await connect(reconnect.room, "publisher");
assert.ok(!reconnect.data.get("pending").publisher);
assert.ok(reconnect.data.get("streams").publisher);
assert.deepEqual(reconnect.data.get("watching").viewer, ["publisher"]);

const viewer = fixture();
viewer.sockets[1].close();
await viewer.room.webSocketClose(viewer.sockets[1]);
assert.deepEqual(viewer.data.get("watching").viewer, ["publisher"]);
await connect(viewer.room, "viewer");
assert.deepEqual(viewer.data.get("watching").viewer, ["publisher"]);

const timeout = fixture();
timeout.sockets[0].attachment.last_seen = now - 60_001;
await timeout.room.alarm();
assert.ok(timeout.data.get("pending").publisher);
assert.ok(timeout.data.get("streams").publisher);
assert.equal(timeout.alarm(), now + 60_000);
now += 60_001;
timeout.sockets[1].attachment.last_seen = now;
await timeout.room.alarm();
assert.ok(!timeout.data.get("streams").publisher);
assert.deepEqual(timeout.data.get("watching"), {});
assert.ok(timeout.writes.some(s => s.query.startsWith("DELETE FROM published_streams") && s.args.includes("publisher")));
assert.ok(timeout.sockets[1].messages.some(m => m.type === "stream.stopped"));

const explicit = fixture();
await explicit.room.fetch(new Request("https://room/event", { method: "POST",
  body: JSON.stringify({ type: "stream.stopped", user_id: "publisher" }) }));
assert.deepEqual(explicit.data.get("streams"), {});
assert.deepEqual(explicit.data.get("watching"), {});

const pointer = fixture();
await pointer.room.webSocketMessage(pointer.sockets[1], JSON.stringify({ type: "stage.ping", target: "publisher", x: 0.25, y: 0.75 }));
assert.deepEqual(pointer.sockets[0].messages.at(-1), { type: "stage.ping", user_id: "viewer", target: "publisher", x: 0.25, y: 0.75 });
assert.equal(pointer.sockets[1].messages.length, 0);
await pointer.room.webSocketMessage(pointer.sockets[1], JSON.stringify({ type: "stage.laser", target: "publisher", x: 0.5, y: 0.5 }));
assert.deepEqual(pointer.sockets[0].messages.at(-1), { type: "stage.laser", user_id: "viewer", target: "publisher", x: 0.5, y: 0.5 });
await pointer.room.webSocketMessage(pointer.sockets[1], JSON.stringify({ type: "stage.laser", target: "publisher", x: null, y: null }));
assert.deepEqual(pointer.sockets[0].messages.at(-1), { type: "stage.laser", user_id: "viewer", target: "publisher" });
const answering = fixture();
assert.deepEqual({ ...answering.state.autoResponse }, { request: "ping", response: "pong" });
answering.sockets[0].attachment.last_seen = now - 60_001;
answering.answered.set(answering.sockets[0], new Date(now - 15_000));
await answering.room.alarm();
assert.deepEqual(answering.data.get("pending") ?? {}, {});
assert.equal(answering.sockets[0].readyState, 1);

const locked = fixture();
await locked.room.webSocketMessage(locked.sockets[0], JSON.stringify({ type: "stage.draw.lock", target: "publisher", draw_locked: true, allowed: ["friend"] }));
assert.deepEqual(locked.data.get("draw_allowed"), { publisher: ["friend"] });
await locked.room.webSocketMessage(locked.sockets[1], JSON.stringify({ type: "stage.draw", target: "publisher", stroke_id: "s1", pts: [[0.1, 0.2]] }));
assert.ok(!locked.sockets[0].messages.some(m => m.type === "stage.draw"));
const state = locked.state;
const woken = new Room(state, { DB: {} });
await woken.fetch(new Request("https://room/live", { headers: { "x-user-id": "friend", "x-group-id": "group", "x-display-name": "friend", "x-resume": "1" } }));
assert.deepEqual(locked.sockets.at(-1).messages.find(m => m.type === "stage.draw.lock"),
  { type: "stage.draw.lock", user_id: "publisher", target: "publisher", draw_locked: true, allowed: ["friend"] });
await woken.webSocketMessage(locked.sockets[1], JSON.stringify({ type: "stage.draw", target: "publisher", stroke_id: "s2", pts: [[0.1, 0.2]] }));
assert.ok(!locked.sockets[0].messages.some(m => m.type === "stage.draw"));
await woken.webSocketMessage(locked.sockets[0], JSON.stringify({ type: "stage.draw.lock", target: "publisher", draw_locked: false }));
assert.deepEqual(locked.data.get("draw_allowed"), {});

const passive = fixture();
passive.sockets[0].close();
await passive.room.webSocketClose(passive.sockets[0]);
const grace = passive.data.get("pending").publisher.deadline;
const before = passive.sockets[1].messages.length;
await passive.room.fetch(new Request("https://room/live", { headers: { "x-user-id": "publisher", "x-group-id": "group", "x-display-name": "publisher", "x-passive": "1" } }));
const quiet = passive.sockets.at(-1);
assert.equal(quiet.attachment.passive, true);
assert.ok(!quiet.messages[0].online.includes("publisher"));
assert.equal(passive.data.get("pending").publisher.deadline, grace);
assert.ok(passive.data.get("streams").publisher);
assert.ok(!passive.sockets[1].messages.slice(before).some(m => m.type === "member.online"));
await passive.room.fetch(new Request("https://room/event", { method: "POST", body: JSON.stringify({ type: "message.created", message: { id: "m1" } }) }));
assert.equal(quiet.messages.at(-1).type, "message.created");
passive.sockets[1].close();
now += 5 * 60_000;
await passive.room.alarm();
assert.equal(quiet.readyState, 1);
assert.equal(passive.alarm(), now + 20 * 60_000);
now += 16 * 60_000;
await passive.room.alarm();
assert.equal(quiet.readyState, 2);
await passive.room.webSocketClose(quiet);
assert.ok(!passive.sockets[1].messages.slice(before).some(m => m.type === "member.offline"));
const kept = fixture();
await kept.room.fetch(new Request("https://room/live", { headers: { "x-user-id": "viewer", "x-group-id": "group", "x-display-name": "viewer", "x-passive": "1" } }));
kept.sockets[1].close();
await kept.room.webSocketClose(kept.sockets[1]);
assert.ok(kept.data.get("pending").viewer);
assert.ok(kept.sockets[0].messages.some(m => m.type === "member.offline" && m.user_id === "viewer"));

console.log("Room reconnect passed: publisher/viewer resume, joining/cleanup during grace, duplicate close, heartbeat cleanup, explicit stop, stage pointers, answered pings as heartbeat, the draw lock surviving a wake-up and passive connections that neither show as online nor hold media.");
