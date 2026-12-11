import { Env } from "./lib";
import { verifiedGif } from "./gifs";

interface StreamInfo {
  user_id: string;
  display_name: string;
  video_track: string;
  audio_track?: string;
  width: number;
  height: number;
  fps: number;
  bitrate_kbps: number;
}
interface Attachment { user_id: string; group_id: string; last_seen: number; watching?: string[] }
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

const CLEANUP_GRACE_MS = 60_000;
const HEARTBEAT_TIMEOUT_MS = 60_000;
const MAX_STROKES_PER_STREAM = 120;
const MAX_PTS_PER_STROKE = 1200;
const strokeLifetimeMs = 20_000;
const maxDrawAllowed = 64;
const gifCooldownMs = 4000;
const maxWatched = 16;

export class Room implements DurableObject {
  private drawings: Record<string, StoredStroke[]> = {};
  private drawLocked: Record<string, boolean> = {};
  private drawAllowed: Record<string, string[]> = {};
  private reactTimes: Record<string, number[]> = {};
  private gifTimes: Record<string, number> = {};
  private alarmSet = false;
  constructor(private state: DurableObjectState, private env: Env) {}

  private async close(sessionId: string, mids: string[]) {
    if (!mids.length) return;
    await fetch(`https://rtc.live.cloudflare.com/v1/apps/${this.env.REALTIME_APP_ID}/sessions/${sessionId}/tracks/close`, {
      method: "PUT", headers: { authorization: `Bearer ${this.env.REALTIME_APP_SECRET}`, "content-type": "application/json" },
      body: JSON.stringify({ tracks: mids.map(mid => ({ mid })), force: true }),
    });
  }

  private async closeMedia(groupId: string, userId: string) {
    const subscriptions = await this.env.DB.prepare("SELECT id, session_id, mids FROM realtime_subscriptions WHERE group_id=? AND user_id=?")
      .bind(groupId,userId).all<{ id: string; session_id: string; mids: string }>();
    for (const row of subscriptions.results) {
      await this.close(row.session_id,JSON.parse(row.mids));
      await this.env.USAGE.get(this.env.USAGE.idFromName("account")).fetch("https://usage/stop", {
        method:"POST",body:JSON.stringify({id:row.id,group_id:groupId})
      });
    }
    const published=await this.env.DB.prepare("SELECT session_id FROM published_streams WHERE group_id=? AND user_id=?")
      .bind(groupId,userId).first<{session_id:string}>();
    // Track mids are per user, not per room: only this room's stream may drop them,
    // or joining another room (a new friend's DM) would orphan a live stream elsewhere.
    if(published){
      const mids=await this.env.DB.prepare("SELECT mid FROM published_track_mids WHERE user_id=?").bind(userId).all<{mid:string}>();
      await this.close(published.session_id,mids.results.map(row=>row.mid));
    }
    await this.env.DB.batch([
      this.env.DB.prepare("DELETE FROM realtime_subscriptions WHERE group_id=? AND user_id=?").bind(groupId,userId),
      ...(published?[this.env.DB.prepare("DELETE FROM published_track_mids WHERE user_id=?").bind(userId)]:[]),
      this.env.DB.prepare("DELETE FROM published_streams WHERE group_id=? AND user_id=?").bind(groupId,userId),
      this.env.DB.prepare("DELETE FROM realtime_sessions WHERE group_id=? AND user_id=?").bind(groupId,userId),
    ]);
  }

  private send(message: unknown, except?: string) {
    const text = JSON.stringify(message);
    for (const socket of this.state.getWebSockets()) {
      const user = (socket.deserializeAttachment() as Attachment).user_id;
      if (user !== except && socket.readyState === WebSocket.OPEN) socket.send(text);
    }
  }

  private async watching(): Promise<Watching> {
    const stored = await this.state.storage.get<Watching>("watching");
    if (stored) return stored;
    const old = await this.state.storage.get<Record<string, string>>("viewers") ?? {};
    return Object.fromEntries(Object.entries(old).map(([viewer, target]) => [viewer, [target]]));
  }

  private lastWatched(watching: Watching) {
    return Object.fromEntries(Object.entries(watching).filter(([, targets]) => targets.length)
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

  private retarget(watching: Watching, viewer: string, next: string[], except?: string) {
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

  private forgetStream(watching: Watching, userId: string) {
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

  async fetch(request: Request): Promise<Response> {
    const path = new URL(request.url).pathname;
    if (path === "/live") {
      const pair = new WebSocketPair();
      const userId = request.headers.get("x-user-id")!;
      const groupId = request.headers.get("x-group-id")!;
      const name = request.headers.get("x-display-name")!;
      const pending = await this.state.storage.get<Record<string, Pending>>("pending") ?? {};
      if (pending[userId]) { delete pending[userId]; await this.state.storage.put("pending", pending); }
      // Reconexões (x-resume) preservam a mídia ativa; só um app recém-aberto limpa restos de sessões antigas.
      if (request.headers.get("x-resume") !== "1") {
        await this.closeMedia(groupId,userId);
        const current=await this.state.storage.get<Record<string,StreamInfo>>("streams")??{};
        const watchers = await this.watching();
        if(current[userId]){delete current[userId];delete this.drawings[userId];delete this.drawLocked[userId];delete this.drawAllowed[userId];this.forgetStream(watchers,userId);this.send({type:"stream.stopped",user_id:userId});}
        this.retarget(watchers, userId, []);
        await this.state.storage.put({ streams: current, watching: watchers });
      }
      this.state.acceptWebSocket(pair[1], [userId]);
      pair[1].serializeAttachment({user_id:userId,group_id:groupId,last_seen:Date.now()});
      const alarm = await this.state.storage.getAlarm();
      const heartbeat = Date.now() + HEARTBEAT_TIMEOUT_MS;
      if (alarm === null || alarm > heartbeat) await this.state.storage.setAlarm(heartbeat);
      this.alarmSet = true;
      const streams = await this.state.storage.get<Record<string, StreamInfo>>("streams") ?? {};
      const watching = await this.watching();
      const onlineSet = new Set(this.state.getWebSockets()
        .filter(ws => ws.readyState === WebSocket.OPEN)
        .map(ws => (ws.deserializeAttachment() as Attachment).user_id));

      const waiting = await this.state.storage.get<Record<string, Pending>>("pending") ?? {};
      let late = false;
      for (const uid of new Set([...Object.keys(streams), ...Object.keys(watching)])) {
        if (onlineSet.has(uid) || waiting[uid]) continue;
        waiting[uid] = { group_id: groupId, deadline: Date.now() + CLEANUP_GRACE_MS };
        late = true;
      }
      if (late) await this.state.storage.put("pending", waiting);
      for (const [viewer, targets] of Object.entries(watching)) {
        const live = targets.filter(target => streams[target]);
        if (live.length) watching[viewer] = live;
        else delete watching[viewer];
      }
      await this.state.storage.put("watching", watching);

      pair[1].send(JSON.stringify({
        type: "room.snapshot",
        online: [...onlineSet],
        streams: Object.values(streams),
        viewers: this.lastWatched(watching),
        watching,
      }));
      for (const [target, locked] of Object.entries(this.drawLocked)) {
        if (!streams[target]) {
          delete this.drawLocked[target];
          delete this.drawAllowed[target];
          continue;
        }
        if (locked) {
          pair[1].send(JSON.stringify({
            type: "stage.draw.lock",
            user_id: target,
            target,
            draw_locked: true,
            allowed: this.drawAllowed[target] ?? [],
          }));
        }
      }
      const cutoff = Date.now() - strokeLifetimeMs;
      for (const [target, list] of Object.entries(this.drawings)) {
        if (!streams[target]) {
          delete this.drawings[target];
          continue;
        }
        const fresh = list.filter(stroke => stroke.at >= cutoff);
        if (fresh.length === 0) {
          delete this.drawings[target];
          continue;
        }
        this.drawings[target] = fresh;
        for (const stroke of fresh) {
          pair[1].send(JSON.stringify({
            type: "stage.draw",
            user_id: stroke.user_id,
            target,
            stroke_id: stroke.stroke_id,
            pts: stroke.pts,
            ...(stroke.color !== undefined ? { color: stroke.color } : {}),
            ...(stroke.width !== undefined ? { width: stroke.width } : {}),
            done: true,
          }));
        }
      }
      this.send({ type: "member.online", user_id: userId, display_name: name }, userId);
      return new Response(null, { status: 101, webSocket: pair[0] });
    }
    if (path === "/event") {
      const event = await request.json<{ type: string; stream?: StreamInfo; user_id?: string;
        target?: string; display_name?: string; avatar_version?: number }>();
      // Chat, typing and stage pointer events are only relayed; the stream bookkeeping below is not.
      if (!event.type.startsWith("stream.") && event.type !== "profile.updated") {
        const omitSender = event.type === "typing" || event.type === "stage.ping" || event.type === "stage.laser" || event.type === "stage.draw" || event.type === "stage.draw.clear" || event.type === "stage.draw.lock";
        this.send(event, omitSender ? event.user_id : undefined);
        return new Response(null, { status: 204 });
      }
      const streams = await this.state.storage.get<Record<string, StreamInfo>>("streams") ?? {};
      const watching = await this.watching();
      let told = false;
      if (event.type === "stream.started" && event.stream) streams[event.stream.user_id] = event.stream;
      if (event.type === "stream.stopped" && event.user_id) {
        delete streams[event.user_id];
        delete this.drawings[event.user_id];
        delete this.drawLocked[event.user_id];
        delete this.drawAllowed[event.user_id];
        this.forgetStream(watching, event.user_id);
      }
      if (event.type === "stream.watched" && event.user_id && event.target) {
        const target = event.target;
        told = this.retarget(watching, event.user_id, [...(watching[event.user_id] ?? []).filter(t => t !== target), target]);
      }
      if (event.type === "stream.unwatched" && event.user_id) {
        const target = event.target;
        const rest = target ? (watching[event.user_id] ?? []).filter(t => t !== target && streams[t]) : [];
        for (const other of this.said(event.user_id)) if (streams[other] && !rest.includes(other)) rest.push(other);
        this.retarget(watching, event.user_id, rest);
        told = true;
      }
      if (event.type === "profile.updated" && event.user_id && event.display_name && streams[event.user_id])
        streams[event.user_id].display_name = event.display_name;
      await this.state.storage.put({ streams, watching });
      if (!told) this.send(event);
      return new Response(null, { status: 204 });
    }
    if (path === "/notify") {
      const { user_id, event } = await request.json<{ user_id: string; event: unknown }>();
      const sockets = this.state.getWebSockets(user_id).filter(socket => socket.readyState === WebSocket.OPEN);
      const text = JSON.stringify(event);
      for (const socket of sockets) socket.send(text);
      return new Response(null, { status: sockets.length ? 200 : 404 });
    }
    if (path === "/revoke") {
      const userId = await request.text();
      // Everyone (including the removed member) learns about it before the socket closes.
      this.send({ type: "member.removed", user_id: userId });
      for (const socket of this.state.getWebSockets(userId)) socket.close(4003, "membership revoked");
      const streams = await this.state.storage.get<Record<string, StreamInfo>>("streams") ?? {};
      delete streams[userId];
      delete this.drawings[userId];
      delete this.drawLocked[userId];delete this.drawAllowed[userId];
      const watching = await this.watching();
      this.forgetStream(watching, userId);
      delete watching[userId];
      await this.state.storage.put({ streams, watching });
      return new Response(null, { status: 204 });
    }
    if (path === "/revoke-all") {
      // Older callers send no body; newer ones pass the group so live media is closed too.
      const groupId = await request.text();
      if (groupId) {
        const streams = await this.state.storage.get<Record<string, StreamInfo>>("streams") ?? {};
        const watching = await this.watching();
        for (const userId of new Set([...Object.keys(streams), ...Object.keys(watching)]))
          await this.closeMedia(groupId, userId).catch(console.error);
      }
      for (const socket of this.state.getWebSockets()) socket.close(4003, "group deleted");
      this.drawings = {};
      this.drawLocked = {};
      this.drawAllowed = {};
      await this.state.storage.deleteAll();
      return new Response(null, { status: 204 });
    }
    if (path === "/cleanup") {
      const groupId = await request.text();
      const pending = await this.state.storage.get<Record<string, Pending>>("pending") ?? {};
      const online = new Set(this.state.getWebSockets()
        .filter(socket => socket.readyState === WebSocket.OPEN)
        .map(socket => (socket.deserializeAttachment() as Attachment).user_id));
      const streams = await this.state.storage.get<Record<string, StreamInfo>>("streams") ?? {};
      const watching = await this.watching();
      const stale = new Set([
        ...Object.keys(streams).filter(userId => !online.has(userId) && !pending[userId]),
        ...Object.keys(watching).filter(userId => !online.has(userId) && !pending[userId]),
      ]);
      for (const userId of stale) await this.closeMedia(groupId, userId);
      for (const userId of stale) { delete streams[userId]; delete this.drawings[userId]; delete this.drawLocked[userId];delete this.drawAllowed[userId]; }
      for (const userId of stale) { this.forgetStream(watching, userId); delete watching[userId]; }
      await this.state.storage.put({ streams, watching });
      for (const userId of stale) this.send({ type: "stream.stopped", user_id: userId });
      return Response.json({ cleaned: [...stale] });
    }
    if (path === "/quota") {
      const event = await request.json();
      this.send(event);
      if ((event as { type: string }).type === "quota.blocked") {
        this.drawings = {};
        this.drawLocked = {};
        this.drawAllowed = {};
        await this.state.storage.delete("streams");
        await this.state.storage.delete("viewers");
        await this.state.storage.delete("watching");
      }
      return new Response(null, { status: 204 });
    }
    return new Response("not found", { status: 404 });
  }

  async webSocketMessage(socket: WebSocket, message: string | ArrayBuffer) {
    const attachment = socket.deserializeAttachment() as Attachment;
    socket.serializeAttachment({ ...attachment, last_seen: Date.now() });
    if (!this.alarmSet) {
      if (await this.state.storage.getAlarm() === null) await this.state.storage.setAlarm(Date.now() + HEARTBEAT_TIMEOUT_MS);
      this.alarmSet = true;
    }
    if (message === "ping") {
      socket.send("pong");
      return;
    }
    if (typeof message === "string" && message.startsWith("{")) {
      let data: {
        type?: unknown;
        target?: unknown;
        targets?: unknown;
        x?: unknown;
        y?: unknown;
        color?: unknown;
        style?: unknown;
        pts?: unknown;
        stroke_id?: unknown;
        width?: unknown;
        done?: unknown;
        clear_all?: unknown;
        draw_locked?: unknown;
        allowed?: unknown;
        emoji?: unknown;
        gif?: unknown;
        cover?: unknown;
        cutout?: unknown;
        seconds?: unknown;
        speed?: unknown;
      };
      try { data = JSON.parse(message); } catch { return; }

      if (data.type === "stream.watching" && Array.isArray(data.targets)) {
        const streams = await this.state.storage.get<Record<string, StreamInfo>>("streams") ?? {};
        const targets = [...new Set(data.targets.filter((id): id is string => typeof id === "string" && id.length > 0 && id.length <= 64))]
          .filter(id => id !== attachment.user_id && streams[id]).slice(0, maxWatched);
        const before = attachment.watching ?? [];
        socket.serializeAttachment({ ...attachment, last_seen: Date.now(), watching: targets });
        const watching = await this.watching();
        const said = this.said(attachment.user_id);
        const known = (watching[attachment.user_id] ?? []).filter(id => streams[id]);
        const next = [...known.filter(id => said.includes(id) || !before.includes(id)), ...said.filter(id => !known.includes(id))];
        if (this.retarget(watching, attachment.user_id, next)) await this.state.storage.put("watching", watching);
        return;
      }
      if (typeof data.target !== "string" || data.target.length === 0 || data.target.length > 64) return;

      if (data.type === "stage.react" && typeof data.emoji === "string" && data.emoji.length >= 1 && data.emoji.length <= 16) {
        const now = Date.now();
        const recent = (this.reactTimes[attachment.user_id] ?? []).filter(t => now - t < 1000);
        if (recent.length >= 10) return;
        recent.push(now);
        this.reactTimes[attachment.user_id] = recent;
        const color = typeof data.color === "number" && Number.isInteger(data.color) && data.color >= 0 && data.color <= 0xffffff ? data.color : undefined;
        this.send({
          type: "stage.react",
          user_id: attachment.user_id,
          target: data.target,
          emoji: data.emoji,
          ...(color !== undefined ? { color } : {}),
        }, attachment.user_id);
        return;
      }

      if (data.type === "stage.gif" && typeof data.cover === "number" && Number.isFinite(data.cover)) {
        if (this.drawLocked[data.target] && attachment.user_id !== data.target && !(this.drawAllowed[data.target] ?? []).includes(attachment.user_id)) return;
        const now = Date.now();
        if (now - (this.gifTimes[attachment.user_id] ?? 0) < gifCooldownMs) return;
        this.gifTimes[attachment.user_id] = now;
        const gif = await verifiedGif(this.env, data.gif);
        if (!gif) return;
        const at = (value: unknown) => typeof value === "number" && Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0.5;
        const within = (value: unknown, low: number, high: number, fallback: number) => typeof value === "number" && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : fallback;
        this.send({ type: "stage.gif", user_id: attachment.user_id, target: data.target, gif, cover: Math.min(1, Math.max(0.1, data.cover)), x: at(data.x), y: at(data.y), cutout: data.cutout === true, seconds: within(data.seconds, 0.5, 5, 5), speed: within(data.speed, 0.25, 3, 1) }, attachment.user_id);
        return;
      }

      if (data.type === "stage.ping" || data.type === "stage.laser") {
        if (data.type === "stage.laser" && (data.x === null || data.x === undefined)) {
          this.send({ type: "stage.laser", user_id: attachment.user_id, target: data.target }, attachment.user_id);
          return;
        }
        if (typeof data.x === "number" && typeof data.y === "number" && Number.isFinite(data.x) && Number.isFinite(data.y) && data.x >= 0 && data.x <= 1 && data.y >= 0 && data.y <= 1) {
          const color = typeof data.color === "number" && Number.isInteger(data.color) && data.color >= 0 && data.color <= 0xffffff ? data.color : undefined;
          const style = typeof data.style === "number" && Number.isInteger(data.style) && data.style >= 0 && data.style <= 7 ? data.style : undefined;
          let pts: [number, number][] | undefined;
          if (data.type === "stage.laser" && Array.isArray(data.pts)) {
            const valid = data.pts.slice(-24).filter((p): p is [number, number] => Array.isArray(p) && p.length === 2 && typeof p[0] === "number" && typeof p[1] === "number" && Number.isFinite(p[0]) && Number.isFinite(p[1]) && p[0] >= 0 && p[0] <= 1 && p[1] >= 0 && p[1] <= 1);
            if (valid.length > 0) pts = valid;
          }
          this.send({ type: data.type, user_id: attachment.user_id, target: data.target, x: data.x, y: data.y, ...(color !== undefined ? { color } : {}), ...(style !== undefined ? { style } : {}), ...(pts !== undefined ? { pts } : {}) }, attachment.user_id);
        }
        return;
      }

      if (data.type === "stage.draw.lock" && attachment.user_id === data.target && typeof data.draw_locked === "boolean") {
        const allowed = data.draw_locked && Array.isArray(data.allowed)
          ? [...new Set(data.allowed.filter((id): id is string => typeof id === "string" && id.length > 0 && id.length <= 64))].slice(0, maxDrawAllowed)
          : [];
        if (data.draw_locked) {
          this.drawLocked[data.target] = true;
          this.drawAllowed[data.target] = allowed;
          if (this.drawings[data.target]) {
            this.drawings[data.target] = this.drawings[data.target].filter(s => s.user_id === data.target || allowed.includes(s.user_id));
          }
        } else {
          delete this.drawLocked[data.target];
          delete this.drawAllowed[data.target];
        }
        this.send({
          type: "stage.draw.lock",
          user_id: attachment.user_id,
          target: data.target,
          draw_locked: data.draw_locked,
          ...(allowed.length > 0 ? { allowed } : {}),
        }, attachment.user_id);
        return;
      }

      if (data.type === "stage.draw" && typeof data.stroke_id === "string" && data.stroke_id.length > 0 && data.stroke_id.length <= 48 && /^[a-zA-Z0-9_-]+$/.test(data.stroke_id)) {
        if (this.drawLocked[data.target] && attachment.user_id !== data.target && !(this.drawAllowed[data.target] ?? []).includes(attachment.user_id)) return;
        const validPts: [number, number][] = Array.isArray(data.pts)
          ? data.pts.slice(0, 64).filter((p): p is [number, number] => Array.isArray(p) && p.length === 2 && typeof p[0] === "number" && typeof p[1] === "number" && Number.isFinite(p[0]) && Number.isFinite(p[1]) && p[0] >= 0 && p[0] <= 1 && p[1] >= 0 && p[1] <= 1)
          : [];
        const done = data.done === true;
        if (validPts.length === 0 && !done) return;
        const color = typeof data.color === "number" && Number.isInteger(data.color) && data.color >= 0 && data.color <= 0xffffff ? data.color : undefined;
        const width = typeof data.width === "number" && Number.isInteger(data.width) && data.width >= 0 && data.width <= 3 ? data.width : undefined;

        const now = Date.now();
        const list = (this.drawings[data.target] = (this.drawings[data.target] ?? []).filter(s => now - s.at < strokeLifetimeMs));
        let stroke = list.find(s => s.stroke_id === data.stroke_id && s.user_id === attachment.user_id);
        if (!stroke) {
          if (validPts.length === 0) return;
          if (list.length >= MAX_STROKES_PER_STREAM) list.shift();
          stroke = { stroke_id: data.stroke_id, user_id: attachment.user_id, pts: [], at: now, ...(color !== undefined ? { color } : {}), ...(width !== undefined ? { width } : {}) };
          list.push(stroke);
        } else {
          stroke.at = now;
          if (color !== undefined) stroke.color = color;
          if (width !== undefined) stroke.width = width;
        }
        if (validPts.length > 0) {
          const room = MAX_PTS_PER_STROKE - stroke.pts.length;
          if (room > 0) stroke.pts.push(...validPts.slice(0, room));
        }

        this.send({
          type: "stage.draw",
          user_id: attachment.user_id,
          target: data.target,
          stroke_id: data.stroke_id,
          ...(validPts.length > 0 ? { pts: validPts } : {}),
          ...(color !== undefined ? { color } : {}),
          ...(width !== undefined ? { width } : {}),
          ...(done ? { done: true } : {}),
        }, attachment.user_id);
        return;
      }

      if (data.type === "stage.draw.clear") {
        const strokeId = typeof data.stroke_id === "string" && data.stroke_id.length > 0 && data.stroke_id.length <= 48 && /^[a-zA-Z0-9_-]+$/.test(data.stroke_id) ? data.stroke_id : undefined;
        // Only the user sharing `target` can wipe everyone's drawings on that stream.
        const clearAll = data.clear_all === true && attachment.user_id === data.target;
        if (clearAll) {
          delete this.drawings[data.target];
        } else if (this.drawings[data.target]) {
          this.drawings[data.target] = strokeId
            ? this.drawings[data.target].filter(s => !(s.stroke_id === strokeId && s.user_id === attachment.user_id))
            : this.drawings[data.target].filter(s => s.user_id !== attachment.user_id);
          if (this.drawings[data.target].length === 0) delete this.drawings[data.target];
        }
        this.send({
          type: "stage.draw.clear",
          user_id: attachment.user_id,
          target: data.target,
          ...(strokeId ? { stroke_id: strokeId } : {}),
          ...(clearAll ? { clear_all: true } : {}),
        }, attachment.user_id);
        return;
      }
    }
  }

  private async disconnect(socket: WebSocket) {
    const {user_id:userId,group_id:groupId}=socket.deserializeAttachment() as Attachment;
    const connectedElsewhere = this.state.getWebSockets(userId)
      .some(other => other !== socket && other.readyState === WebSocket.OPEN);
    if (!connectedElsewhere) {
      const pending = await this.state.storage.get<Record<string, Pending>>("pending") ?? {};
      pending[userId] ??= { group_id: groupId, deadline: Date.now() + CLEANUP_GRACE_MS };
      await this.state.storage.put("pending", pending);
      const alarm = await this.state.storage.getAlarm();
      if (alarm === null || alarm > pending[userId].deadline) await this.state.storage.setAlarm(pending[userId].deadline);
      this.alarmSet = true;
      this.send({ type: "member.offline", user_id: userId }, userId);
      return;
    }
    const before = (socket.deserializeAttachment() as Attachment).watching ?? [];
    if (!before.length) return;
    const said = this.said(userId, socket);
    const watching = await this.watching();
    const known = watching[userId] ?? [];
    if (this.retarget(watching, userId, known.filter(id => said.includes(id) || !before.includes(id)))) await this.state.storage.put("watching", watching);
  }

  async webSocketClose(socket: WebSocket) { await this.disconnect(socket); }
  async webSocketError(socket: WebSocket) { await this.disconnect(socket); }

  async alarm() {
    this.alarmSet = false;
    const now = Date.now();
    let next: number | null = null;
    const sockets = this.state.getWebSockets();
    for (const socket of sockets) {
      if (socket.readyState !== WebSocket.OPEN) continue;
      const attachment = socket.deserializeAttachment() as Attachment;
      if (attachment.last_seen === undefined) {
        socket.serializeAttachment({...attachment,last_seen:now});
        continue;
      }
      if (now - attachment.last_seen >= HEARTBEAT_TIMEOUT_MS) {
        socket.close(4000, "heartbeat timeout");
        await this.disconnect(socket);
      }
    }
    const pending = await this.state.storage.get<Record<string, Pending>>("pending") ?? {};
    for (const [userId, entry] of Object.entries(pending)) {
      if (entry.deadline > now) { next = next === null ? entry.deadline : Math.min(next, entry.deadline); continue; }
      delete pending[userId];
      const fresh = this.state.getWebSockets(userId).some(socket => {
        const attachment = socket.deserializeAttachment() as Attachment;
        return socket.readyState === WebSocket.OPEN
          && (attachment.last_seen === undefined || now - attachment.last_seen < HEARTBEAT_TIMEOUT_MS);
      });
      if (fresh) continue;
      await this.closeMedia(entry.group_id, userId);
      const streams = await this.state.storage.get<Record<string, StreamInfo>>("streams") ?? {};
      if (streams[userId]) { delete streams[userId]; await this.state.storage.put("streams", streams); this.send({ type: "stream.stopped", user_id: userId }); }
      const watching = await this.watching();
      this.forgetStream(watching, userId);
      this.retarget(watching, userId, []);
      await this.state.storage.put("watching", watching);
    }
    await this.state.storage.put("pending", pending);
    if (this.state.getWebSockets().length) next = Math.min(next ?? Infinity, now + HEARTBEAT_TIMEOUT_MS);
    if (next !== null) {
      await this.state.storage.setAlarm(next);
      this.alarmSet = true;
    }
  }
}
