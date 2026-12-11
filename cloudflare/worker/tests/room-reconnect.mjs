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
    get: async key => structuredClone(data.get(key)),
    put: async (key, value) => {
      for (const [k, v] of typeof key === "string" ? [[key, value]] : Object.entries(key))
        data.set(k, structuredClone(v));
    },
    getAlarm: async () => alarm, setAlarm: async value => { alarm = value; },
  };
  const state = { storage, getWebSockets: user => sockets.filter(s => !user || s.attachment.user_id === user),
    acceptWebSocket: socket => sockets.push(socket) };
  const DB = { prepare: query => ({ bind: (...args) => ({ query, args,
    all: async () => ({ results: [] }), first: async () => null }) }),
    batch: async statements => { writes.push(...statements); } };
  return { room: new Room(state, { DB }), data, sockets, writes, alarm: () => alarm };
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
console.log("Room reconnect passed: publisher/viewer resume, joining/cleanup during grace, duplicate close, heartbeat cleanup, explicit stop and stage pointers.");
