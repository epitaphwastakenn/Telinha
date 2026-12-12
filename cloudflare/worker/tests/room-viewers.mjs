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
  attachment = { user_id: "", group_id: "group", last_seen: now };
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

function world(stored = {}) {
  const data = new Map(Object.entries({ streams: {}, pending: {}, ...stored }));
  let sockets = [];
  let alarm = null;
  const storage = {
    get: async key => Array.isArray(key)
      ? new Map(key.filter(k => data.has(k)).map(k => [k, structuredClone(data.get(k))]))
      : structuredClone(data.get(key)),
    put: async (key, value) => {
      for (const [k, v] of typeof key === "string" ? [[key, value]] : Object.entries(key)) data.set(k, structuredClone(v));
    },
    delete: async key => { for (const k of [key].flat()) data.delete(k); },
    deleteAll: async () => data.clear(),
    getAlarm: async () => alarm, setAlarm: async value => { alarm = value; },
  };
  const state = { storage, getWebSockets: user => sockets.filter(s => !user || s.attachment.user_id === user), acceptWebSocket: socket => sockets.push(socket),
    setWebSocketAutoResponse: () => {}, getWebSocketAutoResponseTimestamp: () => null };
  const closed = [];
  const DB = { prepare: query => ({ bind: (...args) => ({ query, args, all: async () => ({ results: [] }), first: async () => null }) }),
    batch: async statements => { closed.push(...statements); } };
  const w = {
    data, closed,
    room: new Room(state, { DB }),
    hibernate() { w.room = new Room(state, { DB }); },
    restart() { sockets = []; w.room = new Room(state, { DB }); },
    async connect(user, resume = true) {
      await w.room.fetch(new Request("https://room/live", { headers: { "x-user-id": user, "x-group-id": "group", "x-display-name": user, ...(resume ? { "x-resume": "1" } : {}) } }));
      return sockets.at(-1);
    },
    async event(event) { await w.room.fetch(new Request("https://room/event", { method: "POST", body: JSON.stringify(event) })); },
    async says(socket, targets) { await w.room.webSocketMessage(socket, JSON.stringify({ type: "stream.watching", targets })); },
    async closes(socket) { socket.close(); await w.room.webSocketClose(socket); },
    watching: () => data.get("watching") ?? {},
  };
  return w;
}
const started = user => ({ type: "stream.started", stream: { user_id: user, display_name: user } });
const stopped = user => ({ type: "stream.stopped", user_id: user });
const watched = (viewer, target) => ({ type: "stream.watched", user_id: viewer, target });
const unwatched = (viewer, target) => ({ type: "stream.unwatched", user_id: viewer, target });
const about = (socket, viewer) => socket.messages.filter(m => m.user_id === viewer && (m.type === "stream.watched" || m.type === "stream.unwatched")).map(m => `${m.type.slice(7)} ${m.target}`);

async function twoStreams() {
  const w = world();
  const p = await w.connect("p", false);
  await w.connect("q", false);
  await w.connect("v", false);
  for (const event of [started("p"), started("q"), watched("v", "p"), watched("v", "q")]) await w.event(event);
  return { w, p };
}

{
  const { w } = await twoStreams();
  assert.deepEqual(w.watching(), { v: ["p", "q"] });
  await w.event(stopped("q"));
  assert.deepEqual(w.watching(), { v: ["p"] });
  const snapshot = (await w.connect("late", false)).messages[0];
  assert.deepEqual(snapshot.watching, { v: ["p"] });
  assert.deepEqual(snapshot.viewers, { v: "p" });
}

{
  const { w, p } = await twoStreams();
  w.hibernate();
  p.messages.length = 0;
  await w.event(unwatched("v", "q"));
  assert.deepEqual(w.watching(), { v: ["p"] });
  assert.deepEqual(about(p, "v"), ["unwatched q", "watched p"]);
  await w.event(unwatched("v", "p"));
  assert.deepEqual(w.watching(), {});
  assert.deepEqual(about(p, "v"), ["unwatched q", "watched p", "unwatched p"]);
}

{
  const w = world({ streams: { p: { user_id: "p" } }, viewers: { v: "p" } });
  await w.connect("p");
  const snapshot = (await w.connect("v")).messages[0];
  assert.deepEqual(snapshot.watching, { v: ["p"] });
  assert.deepEqual(snapshot.viewers, { v: "p" });
  assert.deepEqual(w.watching(), { v: ["p"] });
}

for (const first of ["p", "v"]) {
  const w = world({ streams: { p: { user_id: "p" } }, watching: { v: ["p"] } });
  const second = first === "p" ? "v" : "p";
  const snapshot = (await w.connect(first)).messages[0];
  assert.deepEqual(snapshot.streams.map(s => s.user_id), ["p"]);
  assert.deepEqual(snapshot.watching, { v: ["p"] });
  assert.ok(w.data.get("pending")[second]);
  assert.equal(w.closed.length, 0);
  await w.connect(second);
  assert.deepEqual(w.data.get("pending"), {});
  now += 120_000;
  await w.room.alarm();
  assert.ok(w.data.get("streams").p);
  assert.deepEqual(w.watching(), { v: ["p"] });
}

{
  const w = world({ streams: { p: { user_id: "p" } }, watching: { v: ["p"] } });
  const v = await w.connect("v");
  now += 60_001;
  v.attachment.last_seen = now;
  await w.room.alarm();
  assert.deepEqual(w.data.get("streams"), {});
  assert.deepEqual(w.watching(), {});
  assert.ok(v.messages.some(m => m.type === "stream.stopped" && m.user_id === "p"));
}

{
  const w = world();
  const p = await w.connect("p", false);
  const v = await w.connect("v", false);
  await w.event(started("p"));
  await w.says(v, ["p", "p", "v", "ghost", 7]);
  assert.deepEqual(w.watching(), { v: ["p"] });
  assert.deepEqual(v.attachment.watching, ["p"]);
  assert.deepEqual(about(p, "v"), ["watched p"]);
  await w.says(v, ["p"]);
  await w.event(watched("v", "p"));
  assert.deepEqual(about(p, "v"), ["watched p", "watched p"]);
  await w.says(v, []);
  await w.event(unwatched("v", "p"));
  assert.deepEqual(w.watching(), {});
  assert.deepEqual(about(p, "v"), ["watched p", "watched p", "unwatched p"]);
}

{
  const w = world({ streams: { p: { user_id: "p" } } });
  const p = await w.connect("p");
  const v = await w.connect("v");
  await w.event(watched("v", "p"));
  await w.says(v, ["p"]);
  await w.event(unwatched("v", "p"));
  assert.deepEqual(w.watching(), { v: ["p"] });
  assert.deepEqual(about(p, "v"), ["watched p"]);
  await w.says(v, []);
  assert.deepEqual(w.watching(), {});
}

{
  const w = world({ streams: { p: { user_id: "p" } } });
  const p = await w.connect("p");
  const pc = await w.connect("v");
  const phone = await w.connect("v");
  await w.event(watched("v", "p"));
  await w.says(pc, ["p"]);
  assert.deepEqual(w.watching(), { v: ["p"] });
  await w.says(phone, ["p"]);
  await w.event(unwatched("v", "p"));
  await w.says(phone, []);
  assert.deepEqual(w.watching(), { v: ["p"] });
  assert.deepEqual(about(p, "v"), ["watched p"]);
  await w.closes(phone);
  assert.deepEqual(w.watching(), { v: ["p"] });
  const again = await w.connect("v");
  await w.says(again, []);
  await w.closes(pc);
  assert.deepEqual(w.watching(), {});
  assert.deepEqual(about(p, "v"), ["watched p", "unwatched p"]);
}

{
  const w = world({ streams: { p: { user_id: "p" } } });
  await w.connect("p");
  const old = await w.connect("v");
  const fresh = await w.connect("v");
  await w.event(watched("v", "p"));
  await w.says(fresh, []);
  assert.deepEqual(w.watching(), { v: ["p"] });
  await w.closes(fresh);
  assert.deepEqual(w.watching(), { v: ["p"] });
  await w.event(unwatched("v", "p"));
  assert.deepEqual(w.watching(), {});
  assert.equal(old.attachment.watching, undefined);
}

{
  const w = world({ streams: { p: { user_id: "p" }, q: { user_id: "q" } } });
  const p = await w.connect("p");
  await w.connect("q");
  const v = await w.connect("v");
  await w.says(v, ["q"]);
  await w.event(watched("v", "p"));
  await w.says(v, ["q"]);
  await w.says(v, []);
  assert.deepEqual(w.watching(), { v: ["p"] });
  assert.deepEqual(about(p, "v"), ["watched q", "watched p", "unwatched q", "watched p"]);
  await w.event(unwatched("v", "p"));
  assert.deepEqual(w.watching(), {});
}

{
  const w = world({ streams: { p: { user_id: "p" } } });
  await w.connect("p");
  const v = await w.connect("v");
  await w.says(v, ["p"]);
  await w.event(stopped("p"));
  assert.deepEqual(w.watching(), {});
  assert.deepEqual(v.attachment.watching, []);
  await w.event(started("p"));
  assert.deepEqual(w.watching(), {});
}

{
  const w = world({ streams: { p: { user_id: "p" } }, watching: { v: ["p"] } });
  const p = await w.connect("p");
  await w.connect("v");
  p.messages.length = 0;
  await w.connect("v", false);
  assert.deepEqual(w.watching(), {});
  assert.deepEqual(about(p, "v"), ["unwatched p"]);
}

console.log("Room viewers passed: several streams per viewer, hibernation, rooms stored before 1.0.6, restart grace, what apps say they watch, a stream still connecting, two apps of one account and stopped streams.");
