import assert from "node:assert/strict";
import { build } from "esbuild";

const bundle = await build({ entryPoints: ["src/room.ts"], bundle: true, write: false, format: "esm" });
const { Room } = await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString("base64")}`);
const depth = Number(process.env.ROOM_DEPTH ?? 5);
const walks = Number(process.env.ROOM_WALKS ?? 1500);
const raceDepth = Number(process.env.ROOM_RACE_DEPTH ?? 4);
const walkLength = 40;
const firstSeed = Number(process.env.ROOM_SEED ?? 1);
const stepMs = 20_000;
const users = ["ana", "bia", "caio"];
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
let now = 0;
Date.now = () => now;

class Socket {
  static OPEN = 1;
  readyState = 1;
  messages = [];
  serializeAttachment(value) { this.attachment = structuredClone(value); }
  deserializeAttachment() { return structuredClone(this.attachment); }
  send(message) {
    if (this.readyState !== 1) throw new Error("send em socket fechado");
    this.messages.push(message);
  }
  close() { this.readyState = 3; }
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

function applyEvent(view, event) {
  const user = event.user_id;
  if (event.type === "room.snapshot") {
    view.online = new Set(event.online);
    view.streams = new Set(event.streams.map(stream => stream.user_id));
    view.viewers = structuredClone(event.watching);
  }
  if (event.type === "member.online") view.online.add(user);
  if (event.type === "member.offline") view.online.delete(user);
  if (event.type === "stream.started") { view.streams.add(event.stream.user_id); view.online.add(event.stream.user_id); }
  if (event.type === "stream.stopped") {
    view.streams.delete(user);
    for (const [viewer, targets] of Object.entries(view.viewers)) {
      const rest = targets.filter(target => target !== user);
      if (rest.length) view.viewers[viewer] = rest;
      else delete view.viewers[viewer];
    }
  }
  if (event.type === "stream.watched") {
    view.online.add(user);
    view.viewers[user] = [...(view.viewers[user] ?? []).filter(target => target !== event.target), event.target];
  }
  if (event.type === "stream.unwatched") {
    const rest = event.target ? (view.viewers[user] ?? []).filter(target => target !== event.target) : [];
    if (rest.length) view.viewers[user] = rest;
    else delete view.viewers[user];
  }
}

class World {
  constructor() {
    now = 1_000_000;
    this.data = new Map();
    this.sockets = [];
    this.alarmAt = null;
    this.clients = {};
    this.meanwhile = null;
    const storage = {
      get: async key => Array.isArray(key)
        ? new Map(key.filter(k => this.data.has(k)).map(k => [k, structuredClone(this.data.get(k))]))
        : structuredClone(this.data.get(key)),
      put: async (key, value) => {
        for (const [k, v] of typeof key === "string" ? [[key, value]] : Object.entries(key)) this.data.set(k, structuredClone(v));
      },
      delete: async key => { for (const k of [key].flat()) this.data.delete(k); },
      deleteAll: async () => this.data.clear(),
      getAlarm: async () => this.alarmAt,
      setAlarm: async value => { this.alarmAt = value; },
    };
    const state = {
      storage,
      getWebSockets: user => this.sockets.filter(socket => !user || socket.user === user),
      setWebSocketAutoResponse: () => {},
      getWebSocketAutoResponseTimestamp: socket => socket.answered ?? null,
      acceptWebSocket: (socket, [user]) => { socket.user = user; this.sockets.push(socket); },
    };
    const breathe = async () => {
      const action = this.meanwhile;
      this.meanwhile = null;
      if (action && this.enabled().some(option => same(option, action))) {
        this.raced = true;
        await this.act(action);
      }
    };
    const prepare = query => ({ bind: () => ({
      query,
      all: async () => { await breathe(); return { results: [] }; },
      first: async () => null,
    }) });
    this.room = new Room(state, { DB: { prepare, batch: async () => {} } });
  }

  get(key) { return this.data.get(key) ?? {}; }
  event(event) { return this.room.fetch(new Request("https://room/event", { method: "POST", body: JSON.stringify(event) })); }

  async connect(user, resume) {
    const headers = { "x-user-id": user, "x-group-id": "group", "x-display-name": user, ...(resume ? { "x-resume": "1" } : {}) };
    await this.room.fetch(new Request("https://room/live", { headers }));
    const socket = this.sockets.findLast(socket => socket.user === user);
    this.clients[user] = { socket, frozen: false, read: 0, view: { online: new Set(), streams: new Set(), viewers: {} } };
  }

  async closed(socket) {
    socket.readyState = 3;
    await this.room.webSocketClose(socket);
    this.sockets = this.sockets.filter(other => other !== socket);
  }

  enabled() {
    const actions = [["passa o tempo"]];
    const streams = this.get("streams");
    for (const user of users) {
      const client = this.clients[user];
      if (client?.revoked) continue;
      if (!client || client.socket.readyState !== 1 || client.frozen) {
        actions.push(["abre o app", user]);
        if (client) actions.push(["reconecta", user]);
        continue;
      }
      actions.push(["cai", user], ["some da rede", user]);
      if (user === "ana") actions.push([streams[user] ? "para de transmitir" : "transmite", user]);
      if (user === "bia") actions.push([streams[user] ? "para de transmitir" : "transmite", user], ["é removido", user]);
      for (const target of ["ana", "bia"]) {
        if (target === user || !streams[target]) continue;
        actions.push([(this.get("watching")[user] ?? []).includes(target) ? "para de assistir" : "assiste", user, target]);
      }
    }
    return actions;
  }

  async act([name, user, target]) {
    const client = this.clients[user];
    if (name === "abre o app" || name === "reconecta") {
      const old = client?.socket;
      await this.connect(user, name === "reconecta");
      if (old?.readyState === 1) await this.closed(old);
    }
    if (name === "cai") await this.closed(client.socket);
    if (name === "some da rede") client.frozen = true;
    if (name === "transmite") await this.event({ type: "stream.started", stream: { user_id: user, display_name: user } });
    if (name === "para de transmitir") await this.event({ type: "stream.stopped", user_id: user });
    if (name === "assiste" || name === "para de assistir") {
      const others = (this.get("watching")[user] ?? []).filter(id => id !== target);
      const targets = name === "assiste" ? [...others, target] : others;
      await this.room.webSocketMessage(client.socket, JSON.stringify({ type: "stream.watching", targets }));
      await this.event({ type: name === "assiste" ? "stream.watched" : "stream.unwatched", user_id: user, target });
    }
    if (name === "é removido") {
      client.revoked = true;
      await this.room.fetch(new Request("https://room/revoke", { method: "POST", body: user }));
    }
    if (name === "passa o tempo") {
      now += stepMs;
      for (const user of users) {
        const client = this.clients[user];
        if (client && !client.frozen && client.socket.readyState === 1) client.socket.answered = new Date(now);
      }
      if (this.alarmAt !== null && this.alarmAt <= now) {
        this.alarmAt = null;
        await this.room.alarm();
      }
    }
    for (const socket of this.sockets.filter(socket => socket.readyState !== 1)) await this.closed(socket);
    for (const client of Object.values(this.clients)) {
      for (; client.read < client.socket.messages.length; client.read++) {
        applyEvent(client.view, JSON.parse(client.socket.messages[client.read]));
      }
    }
  }

  check() {
    const open = new Set(this.sockets.filter(socket => socket.readyState === 1).map(socket => socket.user));
    const streams = Object.keys(this.get("streams")).sort();
    const watching = this.get("watching");
    const pending = this.get("pending");
    for (const [user, client] of Object.entries(this.clients)) {
      if (client.frozen || client.socket.readyState !== 1) continue;
      assert.deepEqual([...client.view.online].sort(), [...open].sort(), `${user} vê a lista de online errada`);
      assert.deepEqual([...client.view.streams].sort(), streams, `${user} vê as transmissões erradas`);
      assert.deepEqual(client.view.viewers, watching, `${user} vê os espectadores errados`);
    }
    for (const user of new Set([...streams, ...Object.keys(watching)])) {
      assert.ok(open.has(user) || pending[user], `${user} caiu e ninguém vai limpar`);
    }
    for (const [viewer, targets] of Object.entries(watching)) {
      for (const target of targets) assert.ok(streams.includes(target), `${viewer} assiste ${target}, que não transmite`);
    }
    for (const [user, entry] of Object.entries(pending)) {
      assert.ok(this.alarmAt !== null && this.alarmAt <= Math.max(entry.deadline, now), `limpeza de ${user} sem alarme`);
    }
  }

  async settle() {
    for (let i = 0; i < 18; i++) {
      await this.act(["passa o tempo"]);
      this.check();
    }
    const open = new Set(this.sockets.map(socket => socket.user));
    for (const user of Object.keys(this.clients)) {
      const client = this.clients[user];
      if (client.frozen) assert.ok(!this.sockets.includes(client.socket), `${user} sumiu e continua online`);
    }
    for (const user of [...Object.keys(this.get("streams")), ...Object.keys(this.get("watching"))]) assert.ok(open.has(user), `${user} virou fantasma`);
  }

  key() {
    const ages = Object.fromEntries(Object.entries(this.get("pending")).map(([user, entry]) => [user, entry.deadline - now]));
    const clients = users.map(user => {
      const client = this.clients[user];
      return client && [client.frozen, client.revoked, client.socket.readyState, [...client.view.online].sort(), [...client.view.streams].sort(), client.view.viewers];
    });
    const sockets = this.sockets.map(socket => [socket.user, now - Math.max(socket.attachment.last_seen, socket.answered?.getTime() ?? 0), socket.attachment.watching]);
    return JSON.stringify([Object.keys(this.get("streams")).sort(), this.get("watching"), ages, this.alarmAt && this.alarmAt - now, clients, sockets]);
  }
}

async function replay(path) {
  const world = new World();
  for (const user of users) await world.act(["abre o app", user]);
  for (const action of path) {
    if (!world.enabled().some(option => same(option, action))) return { skipped: true };
    try {
      await world.act(action);
      world.check();
    } catch (error) {
      return { error };
    }
  }
  return { world };
}

async function fails(path) {
  const { world, error, skipped } = await replay(path);
  if (skipped) return null;
  if (error) return error;
  try { await world.settle(); } catch (error) { return error; }
  return null;
}

async function shrink(path) {
  for (let i = 0; i < path.length;) {
    const shorter = path.toSpliced(i, 1);
    if (await fails(shorter)) { path = shorter; i = 0; } else i++;
  }
  return path;
}

function report(path, error, extra = "") {
  const steps = path.map((action, i) => `  ${i + 1}. ${describe(action)}`);
  console.error(`Regra quebrada: ${error.message}\nMenor caminho (com ana, bia e caio online):\n${steps.join("\n")}${extra}`);
  process.exit(1);
}

const describe = action => `${action.length > 1 ? `${action[1]} ` : ""}${action[0]}${action[2] ? ` ${action[2]}` : ""}`;

async function raceOptions(path) {
  const { world } = await replay(path);
  if (world.alarmAt === null) return [];
  const options = world.enabled().filter(([name]) => name !== "passa o tempo");
  for (const user of users) for (const name of ["abre o app", "reconecta", "cai"]) options.push([name, user]);
  return options.filter((action, i) => options.findIndex(other => same(other, action)) === i);
}

let states = 0;
let races = 0;
const seen = new Set();
let frontier = [[]];
for (let level = 0; level <= depth; level++) {
  const next = [];
  for (const path of frontier) {
    const { world, error } = await replay(path);
    if (error) report(path, error);
    const key = world.key();
    if (seen.has(key)) continue;
    seen.add(key);
    states++;
    const options = world.enabled();
    try { await world.settle(); } catch (error) { report(path, error, "\n  depois, 6 minutos sem mais nada"); }
    if (level < raceDepth) for (const action of await raceOptions(path)) {
      const raced = (await replay(path)).world;
      raced.meanwhile = action;
      try { await raced.settle(); } catch (error) { report(path, error, `\n  depois, na limpeza de quem sumiu: ${describe(action)}`); }
      if (raced.raced) races++;
    }
    if (level < depth) for (const action of options) next.push([...path, action]);
  }
  frontier = next;
}

function randomFrom(seed) {
  let state = seed >>> 0;
  return limit => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) % limit;
  };
}

for (let seed = firstSeed; seed < firstSeed + walks; seed++) {
  const pick = randomFrom(seed);
  const world = new World();
  const path = [];
  let failed = false;
  for (const user of users) await world.act(["abre o app", user]);
  try {
    for (let i = 0; i < walkLength; i++) {
      const options = world.enabled();
      path.push(options[pick(options.length)]);
      await world.act(path.at(-1));
      world.check();
    }
    await world.settle();
  } catch { failed = true; }
  if (failed) {
    const small = await shrink(path);
    report(small, await fails(small), `\nSemente: ROOM_SEED=${seed}`);
  }
}

console.log(`Room model passed: ${states} estados até ${depth} ações, ${races} corridas com a limpeza, ${walks} caminhos aleatórios de ${walkLength}.`);
