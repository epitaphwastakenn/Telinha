import { Env, usageCall } from "./lib";
import { verifiedGif } from "./gifs";
import { closeTracks } from "./sfu";

interface StreamInfo {
  user_id: string;
  display_name: string;
  video_track: string;
  audio_track?: string;
  width: number;
  height: number;
  fps: number;
  bitrate_kbps: number;
  camera_only?: boolean;
  camera_session_id?: string;
  camera_track?: string;
  camera_width?: number;
  camera_height?: number;
}
interface Attachment { user_id: string; group_id: string; last_seen: number; watching?: string[]; passive?: boolean }
type Watching = Record<string, string[]>;
interface Pending { group_id: string; deadline: number }
interface StoredStroke {
  stroke_id: string;
  user_id: string;
  pts: [number, number][];
  color?: number;
  width?: number;
  at: number;
}
type Point = [number, number];
type Signal = Record<string, unknown> & { target: string };
type Message = Record<string, unknown>;

const cleanupGraceMs = 60_000;
const heartbeatTimeoutMs = 60_000;
const passiveTimeoutMs = 20 * 60_000;
const seenEveryMs = 10_000;
const maxStrokesPerStream = 120;
const maxPtsPerStroke = 1200;
const strokeLifetimeMs = 20_000;
const maxDrawAllowed = 64;
const gifCooldownMs = 4000;
const maxWatched = 16;
const maxReactsPerSecond = 10;
const maxLaserTrail = 24;
const maxDrawBatch = 64;
const quietEvents = new Set(["typing", "stage.ping", "stage.laser", "stage.draw", "stage.draw.clear", "stage.draw.lock"]);

const isUnit = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 1;
const isPoint = (value: unknown): value is Point => Array.isArray(value) && value.length === 2 && isUnit(value[0]) && isUnit(value[1]);
const intUpTo = (value: unknown, max: number) => typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= max ? value : undefined;
const colorOf = (value: unknown) => intUpTo(value, 0xffffff);
const strokeIdOf = (value: unknown) => typeof value === "string" && value.length > 0 && value.length <= 48 && /^[a-zA-Z0-9_-]+$/.test(value) ? value : undefined;
const given = <T>(key: string, value: T | undefined) => value !== undefined ? { [key]: value } : {};
const within = (value: unknown, low: number, high: number, fallback: number) => typeof value === "number" && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : fallback;
const isId = (value: unknown): value is string => typeof value === "string" && value.length > 0 && value.length <= 64;

export class Room implements DurableObject {
  private streams: Record<string, StreamInfo> = {};
  private watching: Watching = {};
  private pending: Record<string, Pending> = {};
  private drawAllowed: Record<string, string[]> = {};
  private drawings: Record<string, StoredStroke[]> = {};
  private reactTimes: Record<string, number[]> = {};
  private gifTimes: Record<string, number> = {};
  private awake: ReturnType<typeof setTimeout> | null = null;
  private loading?: Promise<void>;

  constructor(private state: DurableObjectState, private env: Env) {
    state.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  private ready() {
    return this.loading ??= this.load();
  }

  private async load() {
    const { storage } = this.state;
    const saved = await storage.get<unknown>(["streams", "watching", "viewers", "pending", "draw_allowed"]);
    const old = (saved.get("viewers") ?? {}) as Record<string, string>;
    this.streams = (saved.get("streams") ?? {}) as Record<string, StreamInfo>;
    this.watching = (saved.get("watching") ?? Object.fromEntries(Object.entries(old).map(([viewer, target]) => [viewer, [target]]))) as Watching;
    this.pending = (saved.get("pending") ?? {}) as Record<string, Pending>;
    this.drawAllowed = (saved.get("draw_allowed") ?? {}) as Record<string, string[]>;
    if (this.state.getWebSockets().length && await storage.getAlarm() === null) await storage.setAlarm(Date.now() + heartbeatTimeoutMs);
  }

  private saveStage() {
    return this.state.storage.put({ streams: this.streams, watching: this.watching });
  }

  private saveLocks() {
    return this.state.storage.put("draw_allowed", this.drawAllowed);
  }

  private saveWatching() {
    return this.state.storage.put("watching", this.watching);
  }

  private async closeMedia(groupId: string, userId: string) {
    const subscriptions = await this.env.DB.prepare("SELECT id, session_id, mids FROM realtime_subscriptions WHERE group_id=? AND user_id=?")
      .bind(groupId, userId).all<{ id: string; session_id: string; mids: string }>();
    for (const row of subscriptions.results) {
      await closeTracks(this.env, row.session_id, JSON.parse(row.mids));
      await usageCall(this.env, "stop", { id: row.id, group_id: groupId });
    }
    const published = await this.env.DB.prepare("SELECT session_id FROM published_streams WHERE group_id=? AND user_id=?")
      .bind(groupId, userId).first<{ session_id: string }>();
    // Track mids are per user, not per room: only this room's stream may drop them,
    // or joining another room (a new friend's DM) would orphan a live stream elsewhere.
    if (published) {
      const mids = await this.env.DB.prepare("SELECT mid FROM published_track_mids WHERE user_id=?").bind(userId).all<{ mid: string }>();
      await closeTracks(this.env, published.session_id, mids.results.map(row => row.mid));
    }
    const camera = await this.env.DB.prepare("SELECT session_id, mid FROM published_cameras WHERE group_id=? AND user_id=?")
      .bind(groupId, userId).first<{ session_id: string; mid: string }>();
    if (camera) await closeTracks(this.env, camera.session_id, [camera.mid]);
    await this.env.DB.batch([
      this.env.DB.prepare("DELETE FROM published_cameras WHERE group_id=? AND user_id=?").bind(groupId, userId),
      this.env.DB.prepare("DELETE FROM realtime_subscriptions WHERE group_id=? AND user_id=?").bind(groupId, userId),
      ...(published ? [this.env.DB.prepare("DELETE FROM published_track_mids WHERE user_id=?").bind(userId)] : []),
      this.env.DB.prepare("DELETE FROM published_streams WHERE group_id=? AND user_id=?").bind(groupId, userId),
      this.env.DB.prepare("DELETE FROM realtime_sessions WHERE group_id=? AND user_id=?").bind(groupId, userId),
    ]);
  }

  private send(message: unknown, except?: string) {
    const text = JSON.stringify(message);
    for (const socket of this.state.getWebSockets()) {
      const user = (socket.deserializeAttachment() as Attachment).user_id;
      if (user !== except && socket.readyState === WebSocket.OPEN) socket.send(text);
    }
  }

  private online() {
    return new Set(this.state.getWebSockets()
      .filter(socket => socket.readyState === WebSocket.OPEN)
      .map(socket => socket.deserializeAttachment() as Attachment)
      .filter(attachment => !attachment.passive)
      .map(attachment => attachment.user_id));
  }

  private lastSeen(socket: WebSocket, attachment: Attachment) {
    const answered = this.state.getWebSocketAutoResponseTimestamp(socket)?.getTime() ?? 0;
    return Math.max(attachment.last_seen, answered);
  }

  private forgetStage(userId: string) {
    delete this.drawings[userId];
    if (!(userId in this.drawAllowed)) return false;
    delete this.drawAllowed[userId];
    return true;
  }

  private mayDraw(target: string, userId: string) {
    const allowed = this.drawAllowed[target];
    return !allowed || userId === target || allowed.includes(userId);
  }

  private lastWatched() {
    return Object.fromEntries(Object.entries(this.watching).filter(([, targets]) => targets.length)
      .map(([viewer, targets]) => [viewer, targets[targets.length - 1]]));
  }

  private said(userId: string, without?: WebSocket) {
    const targets: string[] = [];
    for (const socket of this.state.getWebSockets(userId)) {
      if (socket === without || socket.readyState !== WebSocket.OPEN) continue;
      for (const target of (socket.deserializeAttachment() as Attachment).watching ?? []) if (!targets.includes(target)) targets.push(target);
    }
    return targets;
  }

  private retarget(viewer: string, next: string[], except?: string) {
    const { watching } = this;
    const before = watching[viewer] ?? [];
    const gone = before.filter(target => !next.includes(target));
    const added = next.filter(target => !before.includes(target));
    if (next.length) watching[viewer] = next;
    else delete watching[viewer];
    for (const target of gone) this.send({ type: "stream.unwatched", user_id: viewer, target }, except);
    const kept = gone.length ? next.filter(target => !added.includes(target)).slice(-1) : [];
    for (const target of [...kept, ...added]) this.send({ type: "stream.watched", user_id: viewer, target }, except);
    return gone.length > 0 || added.length > 0;
  }

  private forgetStream(userId: string) {
    const { watching } = this;
    for (const [viewer, targets] of Object.entries(watching)) {
      const rest = targets.filter(target => target !== userId);
      if (rest.length) watching[viewer] = rest;
      else delete watching[viewer];
    }
    for (const socket of this.state.getWebSockets()) {
      const attachment = socket.deserializeAttachment() as Attachment;
      if (attachment.watching?.includes(userId))
        socket.serializeAttachment({ ...attachment, watching: attachment.watching.filter(target => target !== userId) });
    }
  }

  private stayAwake() {
    if (this.awake) clearTimeout(this.awake);
    this.awake = setTimeout(() => { this.awake = null; }, strokeLifetimeMs);
  }

  async fetch(request: Request): Promise<Response> {
    await this.ready();
    const path = new URL(request.url).pathname;
    if (path === "/live") return this.join(request);
    if (path === "/event") return this.event(await request.json());
    if (path === "/notify") return this.notify(await request.json());
    if (path === "/revoke") return this.revoke(await request.text());
    if (path === "/revoke-all") return this.revokeAll(await request.text());
    if (path === "/cleanup") return this.cleanup(await request.text());
    if (path === "/quota") return this.quota(await request.json());
    return new Response("not found", { status: 404 });
  }

  private async join(request: Request) {
    const { storage } = this.state;
    const pair = new WebSocketPair();
    const userId = request.headers.get("x-user-id")!;
    const groupId = request.headers.get("x-group-id")!;
    const name = request.headers.get("x-display-name")!;
    const passive = request.headers.get("x-passive") === "1";
    if (!passive && this.pending[userId]) { delete this.pending[userId]; await storage.put("pending", this.pending); }
    // Reconexões (x-resume) preservam a mídia ativa; só um app recém-aberto limpa restos de sessões antigas.
    if (!passive && request.headers.get("x-resume") !== "1") {
      await this.closeMedia(groupId, userId);
      if (this.streams[userId]) {
        delete this.streams[userId];
        if (this.forgetStage(userId)) await this.saveLocks();
        this.forgetStream(userId);
        this.send({ type: "stream.stopped", user_id: userId });
      }
      this.retarget(userId, []);
      await this.saveStage();
    }
    this.state.acceptWebSocket(pair[1], [userId]);
    pair[1].serializeAttachment({ user_id: userId, group_id: groupId, last_seen: Date.now(), ...(passive ? { passive } : {}) });
    const alarm = await storage.getAlarm();
    const heartbeat = Date.now() + (passive ? passiveTimeoutMs : heartbeatTimeoutMs);
    if (alarm === null || alarm > heartbeat) await storage.setAlarm(heartbeat);
    const online = this.online();

    const { streams, watching, pending } = this;
    let late = false;
    for (const uid of new Set([...Object.keys(streams), ...Object.keys(watching)])) {
      if (online.has(uid) || pending[uid]) continue;
      pending[uid] = { group_id: groupId, deadline: Date.now() + cleanupGraceMs };
      late = true;
    }
    if (late) await storage.put("pending", pending);
    for (const [viewer, targets] of Object.entries(watching)) {
      const live = targets.filter(target => streams[target]);
      if (live.length) watching[viewer] = live;
      else delete watching[viewer];
    }
    await this.saveWatching();

    pair[1].send(JSON.stringify({ type: "room.snapshot", online: [...online], streams: Object.values(streams), viewers: this.lastWatched(), watching }));
    let unlocked = false;
    for (const [target, allowed] of Object.entries(this.drawAllowed)) {
      if (!this.streams[target]) {
        delete this.drawAllowed[target];
        unlocked = true;
        continue;
      }
      pair[1].send(JSON.stringify({ type: "stage.draw.lock", user_id: target, target, draw_locked: true, allowed }));
    }
    if (unlocked) await this.saveLocks();
    const cutoff = Date.now() - strokeLifetimeMs;
    for (const [target, list] of Object.entries(this.drawings)) {
      const fresh = this.streams[target] ? list.filter(stroke => stroke.at >= cutoff) : [];
      if (fresh.length === 0) {
        delete this.drawings[target];
        continue;
      }
      this.drawings[target] = fresh;
      for (const stroke of fresh) {
        pair[1].send(JSON.stringify({
          type: "stage.draw", user_id: stroke.user_id, target, stroke_id: stroke.stroke_id, pts: stroke.pts,
          ...given("color", stroke.color), ...given("width", stroke.width), done: true,
        }));
      }
    }
    if (!passive) this.send({ type: "member.online", user_id: userId, display_name: name }, userId);
    return new Response(null, { status: 101, webSocket: pair[0] });
  }

  private async event(event: { type: string; stream?: StreamInfo; user_id?: string; target?: string; display_name?: string }) {
    // Chat, typing and stage pointer events are only relayed; the stream bookkeeping below is not.
    if (!event.type.startsWith("stream.") && event.type !== "profile.updated") {
      this.send(event, quietEvents.has(event.type) ? event.user_id : undefined);
      return new Response(null, { status: 204 });
    }
    const { streams, watching } = this;
    const user = event.user_id;
    let told = false, locks = false;
    if (event.type === "stream.started" && event.stream) streams[event.stream.user_id] = event.stream;
    if (event.type === "stream.updated" && event.stream && streams[event.stream.user_id]) streams[event.stream.user_id] = event.stream;
    if (event.type === "stream.stopped" && user) {
      delete streams[user];
      locks = this.forgetStage(user);
      this.forgetStream(user);
    }
    if (event.type === "stream.watched" && user && event.target) {
      const target = event.target;
      told = this.retarget(user, [...(watching[user] ?? []).filter(other => other !== target), target]);
    }
    if (event.type === "stream.unwatched" && user) {
      const target = event.target;
      const rest = target ? (watching[user] ?? []).filter(other => other !== target && streams[other]) : [];
      for (const other of this.said(user)) if (streams[other] && !rest.includes(other)) rest.push(other);
      this.retarget(user, rest);
      told = true;
    }
    if (event.type === "profile.updated" && user && event.display_name && streams[user]) streams[user].display_name = event.display_name;
    await this.saveStage();
    if (locks) await this.saveLocks();
    if (!told) this.send(event);
    return new Response(null, { status: 204 });
  }

  private notify({ user_id, event }: { user_id: string; event: unknown }) {
    const sockets = this.state.getWebSockets(user_id).filter(socket => socket.readyState === WebSocket.OPEN);
    const text = JSON.stringify(event);
    for (const socket of sockets) socket.send(text);
    return new Response(null, { status: sockets.length ? 200 : 404 });
  }

  private async revoke(userId: string) {
    // Everyone (including the removed member) learns about it before the socket closes.
    this.send({ type: "member.removed", user_id: userId });
    for (const socket of this.state.getWebSockets(userId)) socket.close(4003, "membership revoked");
    const wasLive = !!this.streams[userId];
    delete this.streams[userId];
    if (this.forgetStage(userId)) await this.saveLocks();
    this.forgetStream(userId);
    if (wasLive) this.send({ type: "stream.stopped", user_id: userId });
    this.retarget(userId, []);
    await this.saveStage();
    return new Response(null, { status: 204 });
  }

  private async revokeAll(groupId: string) {
    // Older callers send no body; newer ones pass the group so live media is closed too.
    if (groupId) {
      for (const userId of new Set([...Object.keys(this.streams), ...Object.keys(this.watching)]))
        await this.closeMedia(groupId, userId).catch(console.error);
    }
    for (const socket of this.state.getWebSockets()) socket.close(4003, "group deleted");
    this.streams = {};
    this.watching = {};
    this.pending = {};
    this.drawings = {};
    this.drawAllowed = {};
    await this.state.storage.deleteAll();
    return new Response(null, { status: 204 });
  }

  private async cleanup(groupId: string) {
    const { streams, watching, pending } = this;
    const online = this.online();
    const gone = (userId: string) => !online.has(userId) && !pending[userId];
    const stale = new Set([...Object.keys(streams).filter(gone), ...Object.keys(watching).filter(gone)]);
    for (const userId of stale) await this.closeMedia(groupId, userId);
    let locks = false;
    for (const userId of stale) {
      delete streams[userId];
      if (this.forgetStage(userId)) locks = true;
    }
    for (const userId of stale) {
      this.forgetStream(userId);
      delete watching[userId];
    }
    await this.saveStage();
    if (locks) await this.saveLocks();
    for (const userId of stale) this.send({ type: "stream.stopped", user_id: userId });
    return Response.json({ cleaned: [...stale] });
  }

  private async quota(event: { type: string }) {
    this.send(event);
    if (event.type === "quota.blocked") {
      this.streams = {};
      this.watching = {};
      this.drawings = {};
      this.drawAllowed = {};
      await this.state.storage.delete(["streams", "viewers", "watching", "draw_allowed"]);
    }
    return new Response(null, { status: 204 });
  }

  async webSocketMessage(socket: WebSocket, message: string | ArrayBuffer) {
    await this.ready();
    const attachment = socket.deserializeAttachment() as Attachment;
    const now = Date.now();
    if (!(now - attachment.last_seen < seenEveryMs)) socket.serializeAttachment({ ...attachment, last_seen: now });
    if (message === "ping") {
      socket.send("pong");
      return;
    }
    if (typeof message !== "string" || !message.startsWith("{")) return;
    let parsed: Message;
    try { parsed = JSON.parse(message); } catch { return; }
    const user = attachment.user_id;
    if (parsed.type === "stream.watching" && Array.isArray(parsed.targets)) return this.watch(socket, attachment, parsed.targets);
    if (!isId(parsed.target)) return;
    const data = parsed as Signal;
    if (data.type === "stage.react") this.react(user, data, now);
    else if (data.type === "stage.gif") await this.gif(user, data, now);
    else if (data.type === "stage.ping" || data.type === "stage.laser") this.point(user, data);
    else if (data.type === "stage.draw.lock") await this.lock(user, data);
    else if (data.type === "stage.draw") this.draw(user, data, now);
    else if (data.type === "stage.draw.clear") this.clear(user, data);
  }

  private async watch(socket: WebSocket, attachment: Attachment, wanted: unknown[]) {
    const { streams, watching } = this;
    const user = attachment.user_id;
    const targets = [...new Set(wanted.filter(isId))].filter(id => id !== user && streams[id]).slice(0, maxWatched);
    const before = attachment.watching ?? [];
    socket.serializeAttachment({ ...attachment, last_seen: Date.now(), watching: targets });
    const said = this.said(user);
    const known = (watching[user] ?? []).filter(id => streams[id]);
    const next = [...known.filter(id => said.includes(id) || !before.includes(id)), ...said.filter(id => !known.includes(id))];
    if (this.retarget(user, next)) await this.saveWatching();
  }

  private react(user: string, data: Signal, now: number) {
    if (typeof data.emoji !== "string" || data.emoji.length < 1 || data.emoji.length > 16) return;
    const recent = (this.reactTimes[user] ?? []).filter(time => now - time < 1000);
    if (recent.length >= maxReactsPerSecond) return;
    recent.push(now);
    this.reactTimes[user] = recent;
    this.send({ type: "stage.react", user_id: user, target: data.target, emoji: data.emoji, ...given("color", colorOf(data.color)) }, user);
  }

  private async gif(user: string, data: Signal, now: number) {
    if (typeof data.cover !== "number" || !Number.isFinite(data.cover)) return;
    if (!this.mayDraw(data.target, user)) return;
    if (now - (this.gifTimes[user] ?? 0) < gifCooldownMs) return;
    this.gifTimes[user] = now;
    const gif = await verifiedGif(this.env, data.gif);
    if (!gif) return;
    const at = (value: unknown) => typeof value === "number" && Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0.5;
    this.send({ type: "stage.gif", user_id: user, target: data.target, gif, cover: Math.min(1, Math.max(0.1, data.cover)), x: at(data.x), y: at(data.y), cutout: data.cutout === true, seconds: within(data.seconds, 0.5, 5, 5), speed: within(data.speed, 0.25, 3, 1) }, user);
  }

  private point(user: string, data: Signal) {
    if (data.type === "stage.laser" && (data.x === null || data.x === undefined)) {
      this.send({ type: "stage.laser", user_id: user, target: data.target }, user);
      return;
    }
    if (!isUnit(data.x) || !isUnit(data.y)) return;
    const trail = data.type === "stage.laser" && Array.isArray(data.pts) ? data.pts.slice(-maxLaserTrail).filter(isPoint) : [];
    this.send({ type: data.type, user_id: user, target: data.target, x: data.x, y: data.y,
      ...given("color", colorOf(data.color)), ...given("style", intUpTo(data.style, 7)), ...given("pts", trail.length > 0 ? trail : undefined) }, user);
  }

  private async lock(user: string, data: Signal) {
    if (user !== data.target || typeof data.draw_locked !== "boolean") return;
    const allowed = data.draw_locked && Array.isArray(data.allowed)
      ? [...new Set(data.allowed.filter((id): id is string => typeof id === "string" && id.length > 0 && id.length <= 64))].slice(0, maxDrawAllowed)
      : [];
    if (data.draw_locked) {
      this.drawAllowed[data.target] = allowed;
      if (this.drawings[data.target]) {
        this.drawings[data.target] = this.drawings[data.target].filter(stroke => stroke.user_id === data.target || allowed.includes(stroke.user_id));
      }
    } else {
      delete this.drawAllowed[data.target];
    }
    await this.saveLocks();
    this.send({ type: "stage.draw.lock", user_id: user, target: data.target, draw_locked: data.draw_locked, ...given("allowed", allowed.length > 0 ? allowed : undefined) }, user);
  }

  private draw(user: string, data: Signal, now: number) {
    const strokeId = strokeIdOf(data.stroke_id);
    if (!strokeId || !this.mayDraw(data.target, user)) return;
    const pts = Array.isArray(data.pts) ? data.pts.slice(0, maxDrawBatch).filter(isPoint) : [];
    const done = data.done === true;
    if (pts.length === 0 && !done) return;
    const color = colorOf(data.color);
    const width = intUpTo(data.width, 3);

    const list = (this.drawings[data.target] = (this.drawings[data.target] ?? []).filter(stroke => now - stroke.at < strokeLifetimeMs));
    let stroke = list.find(s => s.stroke_id === strokeId && s.user_id === user);
    if (!stroke) {
      if (pts.length === 0) return;
      if (list.length >= maxStrokesPerStream) list.shift();
      stroke = { stroke_id: strokeId, user_id: user, pts: [], at: now, ...given("color", color), ...given("width", width) };
      list.push(stroke);
    } else {
      stroke.at = now;
      if (color !== undefined) stroke.color = color;
      if (width !== undefined) stroke.width = width;
    }
    const room = maxPtsPerStroke - stroke.pts.length;
    if (room > 0) stroke.pts.push(...pts.slice(0, room));
    this.stayAwake();

    this.send({ type: "stage.draw", user_id: user, target: data.target, stroke_id: strokeId,
      ...given("pts", pts.length > 0 ? pts : undefined), ...given("color", color), ...given("width", width), ...(done ? { done: true } : {}) }, user);
  }

  private clear(user: string, data: Signal) {
    const strokeId = strokeIdOf(data.stroke_id);
    // Only the user sharing `target` can wipe everyone's drawings on that stream.
    const clearAll = data.clear_all === true && user === data.target;
    const list = this.drawings[data.target];
    if (clearAll) {
      delete this.drawings[data.target];
    } else if (list) {
      const kept = strokeId
        ? list.filter(stroke => !(stroke.stroke_id === strokeId && stroke.user_id === user))
        : list.filter(stroke => stroke.user_id !== user);
      if (kept.length === 0) delete this.drawings[data.target];
      else this.drawings[data.target] = kept;
    }
    this.send({ type: "stage.draw.clear", user_id: user, target: data.target, ...given("stroke_id", strokeId), ...(clearAll ? { clear_all: true } : {}) }, user);
  }

  private async disconnect(socket: WebSocket) {
    const { user_id: userId, group_id: groupId, watching: before = [], passive } = socket.deserializeAttachment() as Attachment;
    if (passive) return;
    const connectedElsewhere = this.state.getWebSockets(userId)
      .some(other => other !== socket && other.readyState === WebSocket.OPEN && !(other.deserializeAttachment() as Attachment).passive);
    if (connectedElsewhere) {
      if (!before.length) return;
      const said = this.said(userId, socket);
      const known = this.watching[userId] ?? [];
      if (this.retarget(userId, known.filter(id => said.includes(id) || !before.includes(id)))) await this.saveWatching();
      return;
    }
    const { storage } = this.state;
    this.pending[userId] ??= { group_id: groupId, deadline: Date.now() + cleanupGraceMs };
    await storage.put("pending", this.pending);
    const alarm = await storage.getAlarm();
    if (alarm === null || alarm > this.pending[userId].deadline) await storage.setAlarm(this.pending[userId].deadline);
    this.send({ type: "member.offline", user_id: userId }, userId);
  }

  async webSocketClose(socket: WebSocket) {
    await this.ready();
    await this.disconnect(socket);
  }

  async webSocketError(socket: WebSocket) {
    await this.ready();
    await this.disconnect(socket);
  }

  async alarm() {
    await this.ready();
    const { storage } = this.state;
    const now = Date.now();
    let next: number | null = null;
    try {
      for (const socket of this.state.getWebSockets()) {
        if (socket.readyState !== WebSocket.OPEN) continue;
        const attachment = socket.deserializeAttachment() as Attachment;
        if (attachment.last_seen === undefined) {
          socket.serializeAttachment({ ...attachment, last_seen: now });
          continue;
        }
        if (now - this.lastSeen(socket, attachment) >= (attachment.passive ? passiveTimeoutMs : heartbeatTimeoutMs)) {
          socket.close(4000, "heartbeat timeout");
          await this.disconnect(socket);
        }
      }
      for (const [userId, entry] of Object.entries(this.pending)) {
        if (entry.deadline > now) { next = next === null ? entry.deadline : Math.min(next, entry.deadline); continue; }
        delete this.pending[userId];
        const fresh = this.state.getWebSockets(userId).some(socket => {
          const attachment = socket.deserializeAttachment() as Attachment;
          return socket.readyState === WebSocket.OPEN && !attachment.passive
            && (attachment.last_seen === undefined || now - this.lastSeen(socket, attachment) < heartbeatTimeoutMs);
        });
        if (fresh) continue;
        await this.closeMedia(entry.group_id, userId);
        if (this.streams[userId]) { delete this.streams[userId]; await storage.put("streams", this.streams); this.send({ type: "stream.stopped", user_id: userId }); }
        this.forgetStream(userId);
        this.retarget(userId, []);
        await this.saveWatching();
      }
      await storage.put("pending", this.pending);
    } finally {
      const open = this.state.getWebSockets().filter(socket => socket.readyState === WebSocket.OPEN);
      const active = open.some(socket => !(socket.deserializeAttachment() as Attachment).passive);
      if (open.length) next = Math.min(next ?? Infinity, now + (active ? heartbeatTimeoutMs : passiveTimeoutMs));
      if (next !== null) await storage.setAlarm(next);
    }
  }
}
