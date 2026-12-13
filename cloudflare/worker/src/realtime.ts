import { canTalk, channelAccess } from "./channels";
import { body, Env, error, json, member, noContent, roomEvent, usageCall, User } from "./lib";
import { UserCall } from "./router";
import { imageStorage } from "./images";
import { closeTracks as closeSfuTracks, sfu as call } from "./sfu";

const cameraKbps = 1200;

interface Camera {
  group_id: string;
  session_id: string;
  track: string;
  mid: string;
  width: number;
  height: number;
  channel_id: string | null;
}

const cameraOf = (env: Env, userId: string) =>
  env.DB.prepare("SELECT group_id, session_id, track, mid, width, height, channel_id FROM published_cameras WHERE user_id = ?").bind(userId).first<Camera>();

const cameraFields = (camera: Camera) => ({ camera_session_id: camera.session_id, camera_track: camera.track,
  camera_width: camera.width, camera_height: camera.height });

const cameraStream = (user: User, camera: Camera) => ({ user_id: user.id, display_name: user.display_name,
  session_id: camera.session_id, video_track: camera.track, width: camera.width, height: camera.height, fps: 30,
  bitrate_kbps: cameraKbps, camera_only: true });

async function dropCamera(env: Env, userId: string, camera: Camera) {
  const alone = await env.DB.prepare("SELECT 1 FROM published_streams WHERE user_id = ? AND session_id = ?").bind(userId, camera.session_id).first();
  await closeSfuTracks(env, camera.session_id, [camera.mid]);
  await env.DB.batch([
    env.DB.prepare("DELETE FROM published_cameras WHERE user_id = ? AND session_id = ?").bind(userId, camera.session_id),
    env.DB.prepare("DELETE FROM published_streams WHERE user_id = ? AND session_id = ?").bind(userId, camera.session_id),
    env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(camera.session_id, userId),
  ]);
  return !!alone;
}

async function owns(env: Env, sessionId: string, groupId: string, userId: string) {
  return env.DB.prepare("SELECT id FROM realtime_sessions WHERE id = ? AND group_id = ? AND user_id = ?")
    .bind(sessionId, groupId, userId).first();
}

export async function newSession({ env, user }: UserCall, groupId: string) {
  if (!await member(env, groupId, user.id)) return error("sem acesso ao grupo", 403);
  const { response, data } = await call(env, "/sessions/new", "POST");
  if (!response.ok) return json(data, response.status);
  await env.DB.prepare("INSERT INTO realtime_sessions VALUES (?, ?, ?, ?)")
    .bind(data.sessionId, groupId, user.id, Date.now()).run();
  return json(data, 201);
}

interface LowLayer {
  track: string;
  width: number;
  height: number;
  fps: number;
  bitrate_kbps: number;
}

function lowLayer(value: unknown): LowLayer | undefined {
  const low = value as Partial<LowLayer> | null | undefined;
  if (!low || typeof low.track !== "string" || !low.track || low.track.length > 128) return undefined;
  if (!cameraSize(low.width) || !cameraSize(low.height) || ![15, 30].includes(low.fps as number)) return undefined;
  if (typeof low.bitrate_kbps !== "number" || low.bitrate_kbps < 100 || low.bitrate_kbps > 3_000) return undefined;
  return { track: low.track, width: low.width!, height: low.height!, fps: low.fps!, bitrate_kbps: Math.round(low.bitrate_kbps) };
}

const lowMid = (env: Env, userId: string) =>
  env.DB.prepare("SELECT mid FROM published_track_mids WHERE user_id=? AND kind='video_low'").bind(userId).first<{ mid: string }>();

interface PublishInput {
  session_id: string;
  session_description: { sdp: string; type: "offer" };
  tracks: Array<{ mid: string; kind: "video" | "audio"; track_name: string }>;
  width: number;
  height: number;
  fps: number;
  bitrate_kbps: number;
  defer_activation?: boolean;
  channel_id?: string | null;
  low?: LowLayer | null;
}

export async function publish({ request, env, user }: UserCall, groupId: string) {
  const input = await body<PublishInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  if (![15, 30, 60].includes(input.fps) || input.bitrate_kbps < 500 || input.bitrate_kbps > 12_000)
    return error("perfil de transmissão inválido");
  const tracks = input.tracks.map(track => ({ location: "local", mid: track.mid, trackName: track.track_name, kind: track.kind }));
  const { response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", {
    sessionDescription: input.session_description, tracks,
  });
  if (!response.ok) return json(data, response.status);
  const failed = (name?: string) => (data.tracks ?? []).some((track: { trackName?: string; errorCode?: string }) =>
    track.trackName === name && track.errorCode);
  const wanted = lowLayer(input.low);
  const low = wanted && input.tracks.some(track => track.kind === "video" && track.track_name === wanted.track) && !failed(wanted.track)
    ? wanted : undefined;
  const video = input.tracks.find(track => track.kind === "video" && track.track_name !== wanted?.track)?.track_name;
  const audioName = input.tracks.find(track => track.kind === "audio")?.track_name;
  if (!video) return error("track de vídeo ausente");
  const audio = audioName && !failed(audioName) ? audioName : undefined;
  if (audioName && !audio) console.error(`publish audio track failed: ${JSON.stringify(data).slice(0, 800)}`);
  const kind = (track: { kind: string; track_name: string }) => track.track_name === wanted?.track ? "video_low" : track.kind;
  await env.DB.batch([
    ...[!audio && "audio", !low && "video_low"].filter(Boolean)
      .map(gone => env.DB.prepare("DELETE FROM published_track_mids WHERE user_id=? AND kind=?").bind(user.id, gone)),
    ...input.tracks
      .filter(track => kind(track) === "video" || (kind(track) === "audio" && audio) || (kind(track) === "video_low" && low))
      .map(track => env.DB.prepare(`INSERT INTO published_track_mids VALUES (?, ?, ?)
    ON CONFLICT(user_id, kind) DO UPDATE SET mid=excluded.mid`).bind(user.id, kind(track), track.mid)),
  ]);
  if (!input.defer_activation) {
    const metadata = { user_id: user.id, display_name: user.display_name, session_id: input.session_id,
      video_track: video, audio_track: audio, width: input.width, height: input.height,
      fps: input.fps, bitrate_kbps: input.bitrate_kbps, low };
    const saved = await saveStream(env, groupId, user, metadata, input.channel_id);
    if (saved instanceof Response) return saved;
  }
  return json(data);
}

/// Puts the stream live in a stream channel of the group (the one asked for, or the
/// first for apps before 0.6.3; none in a private conversation), if the user may stream there.
async function saveStream(env: Env, groupId: string, user: User, stream: {
  session_id: string; video_track: string; audio_track?: string; width: number; height: number;
  fps: number; bitrate_kbps: number; user_id: string; display_name: string; camera_only?: boolean; low?: LowLayer;
}, channelId?: string | null) {
  const access = await channelAccess(env, groupId, user.id, channelId, "stream");
  if (!access) return error("canal de transmissão não encontrado", 404);
  const { channel } = access;
  if (!await canTalk(env, channel, user.id, access.role))
    return error(`você não tem permissão para transmitir em ${channel?.name ?? "este canal"}`, 403);
  let camera = stream.camera_only ? null : await cameraOf(env, user.id);
  if (camera && camera.group_id !== groupId) {
    if (await dropCamera(env, user.id, camera)) await roomEvent(env, camera.group_id, { type: "stream.stopped", user_id: user.id });
    camera = null;
  }
  const metadata = { ...stream, ...(camera ? cameraFields(camera) : {}), channel_id: channel?.id };
  await env.DB.prepare(`INSERT INTO published_streams (user_id, group_id, session_id, video_track, audio_track,
      bitrate_kbps, metadata, created_at, channel_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(user_id) DO UPDATE SET group_id=excluded.group_id, session_id=excluded.session_id,
    video_track=excluded.video_track, audio_track=excluded.audio_track, bitrate_kbps=excluded.bitrate_kbps,
    metadata=excluded.metadata, created_at=excluded.created_at, channel_id=excluded.channel_id`)
    .bind(user.id, groupId, metadata.session_id, metadata.video_track, metadata.audio_track ?? null,
      metadata.bitrate_kbps, JSON.stringify(metadata), Date.now(), channel?.id ?? null).run();
  await roomEvent(env, groupId, { type: "stream.started", stream: metadata });
  return metadata;
}

export async function activate({ request, env, user }: UserCall, groupId: string) {
  const input = await body<{ session_id: string; video_track: string; audio_track?: string;
    width: number; height: number; fps: number; bitrate_kbps: number; channel_id?: string | null; low?: LowLayer | null }>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const audioMid = input.audio_track
    ? await env.DB.prepare("SELECT mid FROM published_track_mids WHERE user_id=? AND kind='audio'").bind(user.id).first()
    : null;
  const wanted = lowLayer(input.low);
  const low = wanted && await lowMid(env, user.id) ? wanted : undefined;
  const { channel_id, ...stream } = input;
  const saved = await saveStream(env, groupId, user, { session_id: stream.session_id, video_track: stream.video_track,
    audio_track: audioMid ? stream.audio_track : undefined, width: stream.width, height: stream.height, fps: stream.fps,
    bitrate_kbps: stream.bitrate_kbps, user_id: user.id, display_name: user.display_name, low }, channel_id);
  return saved instanceof Response ? saved : json(saved);
}

// O espectador avisa quando o primeiro quadro foi decodificado; só então o grupo ouve o aviso.
export async function ready({ request, env, user }: UserCall, groupId: string) {
  const input = await body<{ publisher_id: string }>(request);
  if (!input.publisher_id || !await member(env, groupId, user.id)) return error("sem acesso ao grupo", 403);
  await roomEvent(env, groupId, { type: "stream.ready", user_id: user.id, target: input.publisher_id });
  return noContent();
}

interface SubscribeInput {
  session_id: string;
  publisher_id: string;
  quality?: "low" | "high";
}

export async function subscribe({ request, env, user }: UserCall, groupId: string) {
  const input = await body<SubscribeInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const live = await env.DB.prepare("SELECT session_id, video_track, audio_track, bitrate_kbps, metadata FROM published_streams WHERE user_id = ? AND group_id = ?")
    .bind(input.publisher_id, groupId).first<{ session_id: string; video_track: string; audio_track?: string; bitrate_kbps: number; metadata: string }>();
  if (!live) {
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(input.session_id,user.id).run();
    return error("transmissão não encontrada", 404);
  }
  const low = input.quality === "low" ? lowLayer(JSON.parse(live.metadata).low) : undefined;
  const stream = low ? { ...live, video_track: low.track, bitrate_kbps: low.bitrate_kbps } : live;
  const subscriptionId = crypto.randomUUID();
  const stopUsage = () => usageCall(env, "stop", { id: subscriptionId, group_id: groupId });
  const usageResponse = await usageCall(env, "start", { id: subscriptionId, group_id: groupId, bitrate_bps: stream.bitrate_kbps * 1000 });
  if (!usageResponse.ok) return error("limite mensal gratuito atingido", 429);

  const tracks: Array<{ location: "remote"; sessionId: string; trackName: string }> = [
    { location: "remote", sessionId: stream.session_id, trackName: stream.video_track },
  ];
  let { response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", { tracks });
  // O SFU da Cloudflare rejeita pulls recém-criados com internal_error transiente; repete o vídeo uma vez.
  const videoInternal = (track: { trackName?: string; errorCode?: string }) =>
    track.trackName === stream.video_track && track.errorCode === "internal_error";
  if (response.ok && (data.tracks ?? []).some(videoInternal)) {
    await new Promise(resolve => setTimeout(resolve, 1000));
    ({ response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", { tracks }));
  }
  if (!response.ok) {
    await stopUsage();
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(input.session_id,user.id).run();
    const errMsg = data?.errorDescription || data?.error || data?.message || "falha ao conectar ao Cloudflare Realtime";
    return json({ error: errMsg, ...data }, response.status);
  }
  // Falha só derruba a assinatura se for na track de vídeo; áudio indisponível segue sem som.
  const videoResult = (data.tracks ?? []).find((track: { trackName?: string }) => track.trackName === stream.video_track);
  const trackError = videoResult && (videoResult.errorCode || videoResult.errorDescription) ? videoResult : null;
  if (trackError || !data.sessionDescription) {
    console.error(`subscribe fail: ${JSON.stringify(data).slice(0, 800)}`);
    await stopUsage();
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(input.session_id, user.id).run();
    const errMsg = trackError?.errorDescription || trackError?.errorCode || "a trilha de vídeo não está disponível no Cloudflare Realtime";
    return json({ error: `o Cloudflare Realtime não entregou a trilha de vídeo (${errMsg})`, ...data }, 400);
  }
  const mids = (data.tracks ?? [])
    .filter((track: { mid?: string; errorCode?: string }) => track.mid && !track.errorCode)
    .map((track: { mid?: string }) => track.mid)
    .filter((mid: unknown): mid is string => typeof mid === "string" && mid.length > 0);
  await usageCall(env, "bind", { id: subscriptionId, group_id: groupId, session_id: input.session_id, mids });
  await env.DB.prepare("INSERT INTO realtime_subscriptions VALUES (?, ?, ?, ?, ?)")
    .bind(subscriptionId, groupId, user.id, input.session_id, JSON.stringify(mids)).run();
  await roomEvent(env, groupId, { type: "stream.watched", user_id: user.id, target: input.publisher_id });
  return json({ ...data, subscription_id: subscriptionId, quality: low ? "low" : "high" });
}

interface CameraInput {
  session_id: string;
  session_description: { sdp: string; type: "offer" };
  mid: string;
  track_name: string;
  width: number;
  height: number;
  channel_id?: string | null;
}

const cameraSize = (value: unknown) => typeof value === "number" && Number.isInteger(value) && value >= 16 && value <= 4096;

export async function camera({ request, env, user }: UserCall, groupId: string) {
  const input = await body<CameraInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  if (typeof input.mid !== "string" || !input.mid || typeof input.track_name !== "string" || !input.track_name
    || !cameraSize(input.width) || !cameraSize(input.height)) return error("câmera inválida");
  const old = await cameraOf(env, user.id);
  const live = await env.DB.prepare("SELECT group_id, session_id, metadata FROM published_streams WHERE user_id = ?")
    .bind(user.id).first<{ group_id: string; session_id: string; metadata: string }>();
  const screen = live && live.session_id !== old?.session_id ? live : null;
  if (screen && screen.group_id !== groupId) return error("você já está transmitindo em outro lugar", 409);
  const { response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", {
    sessionDescription: input.session_description, tracks: [{ location: "local", mid: input.mid, trackName: input.track_name }],
  });
  if (!response.ok) return json(data, response.status);
  if (!data.sessionDescription || (data.tracks ?? []).some((track: { errorCode?: string }) => track.errorCode)) {
    console.error(`camera publish failed: ${JSON.stringify(data).slice(0, 800)}`);
    return error("o Cloudflare Realtime recusou a câmera", 502);
  }
  if (old && old.session_id !== input.session_id && await dropCamera(env, user.id, old) && old.group_id !== groupId)
    await roomEvent(env, old.group_id, { type: "stream.stopped", user_id: user.id });
  const row: Camera = { group_id: groupId, session_id: input.session_id, track: input.track_name, mid: input.mid,
    width: input.width, height: input.height, channel_id: input.channel_id ?? null };
  await env.DB.prepare(`INSERT INTO published_cameras (user_id, group_id, session_id, track, mid, width, height, channel_id, created_at)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(user_id) DO UPDATE SET group_id=excluded.group_id, session_id=excluded.session_id, track=excluded.track,
    mid=excluded.mid, width=excluded.width, height=excluded.height, channel_id=excluded.channel_id, created_at=excluded.created_at`)
    .bind(user.id, groupId, row.session_id, row.track, row.mid, row.width, row.height, row.channel_id, Date.now()).run();
  if (screen) {
    const metadata = { ...JSON.parse(screen.metadata), ...cameraFields(row) };
    await env.DB.prepare("UPDATE published_streams SET metadata = ? WHERE user_id = ?").bind(JSON.stringify(metadata), user.id).run();
    await roomEvent(env, groupId, { type: "stream.updated", stream: metadata });
  } else {
    const saved = await saveStream(env, groupId, user, cameraStream(user, row), input.channel_id);
    if (saved instanceof Response) {
      await dropCamera(env, user.id, row);
      return saved;
    }
  }
  return json(data);
}

export async function subscribeCamera({ request, env, user }: UserCall, groupId: string) {
  const input = await body<SubscribeInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const forget = () => env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(input.session_id, user.id).run();
  const source = await env.DB.prepare("SELECT session_id, track FROM published_cameras WHERE user_id = ? AND group_id = ?")
    .bind(input.publisher_id, groupId).first<{ session_id: string; track: string }>();
  if (!source) {
    await forget();
    return json({});
  }
  const subscriptionId = crypto.randomUUID();
  const usageResponse = await usageCall(env, "start", { id: subscriptionId, group_id: groupId, bitrate_bps: cameraKbps * 1000 });
  if (!usageResponse.ok) {
    await forget();
    return error("limite mensal gratuito atingido", 429);
  }
  const { response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", {
    tracks: [{ location: "remote", sessionId: source.session_id, trackName: source.track }],
  });
  if (!response.ok || !data.sessionDescription || (data.tracks ?? []).some((track: { errorCode?: string }) => track.errorCode)) {
    await usageCall(env, "stop", { id: subscriptionId, group_id: groupId });
    await forget();
    return json({});
  }
  const mids = (data.tracks ?? []).map((track: { mid?: string }) => track.mid).filter(Boolean);
  await usageCall(env, "bind", { id: subscriptionId, group_id: groupId, session_id: input.session_id, mids });
  await env.DB.prepare("INSERT INTO realtime_subscriptions VALUES (?, ?, ?, ?, ?)")
    .bind(subscriptionId, groupId, user.id, input.session_id, JSON.stringify(mids)).run();
  return json({ ...data, subscription_id: subscriptionId });
}

async function cameraStopped(env: Env, groupId: string, userId: string, sessionId: string) {
  const live = await env.DB.prepare("SELECT session_id, metadata FROM published_streams WHERE user_id = ? AND group_id = ?")
    .bind(userId, groupId).first<{ session_id: string; metadata: string }>();
  await env.DB.prepare("DELETE FROM published_cameras WHERE user_id = ? AND session_id = ?").bind(userId, sessionId).run();
  if (!live) return;
  if (live.session_id === sessionId) {
    await env.DB.prepare("DELETE FROM published_streams WHERE user_id = ? AND group_id = ?").bind(userId, groupId).run();
    await roomEvent(env, groupId, { type: "stream.stopped", user_id: userId });
    return;
  }
  const { camera_session_id, camera_track, camera_width, camera_height, ...metadata } = JSON.parse(live.metadata);
  if (camera_session_id !== sessionId) return;
  await env.DB.prepare("UPDATE published_streams SET metadata = ? WHERE user_id = ?").bind(JSON.stringify(metadata), userId).run();
  await roomEvent(env, groupId, { type: "stream.updated", stream: metadata });
}

async function screenStopped(env: Env, groupId: string, user: User, sessionId: string) {
  const live = await env.DB.prepare("SELECT session_id, channel_id FROM published_streams WHERE user_id = ? AND group_id = ?")
    .bind(user.id, groupId).first<{ session_id: string; channel_id: string | null }>();
  const camera = await cameraOf(env, user.id);
  if (camera && live?.session_id === camera.session_id && camera.session_id !== sessionId) return;
  if (camera?.group_id === groupId && camera.session_id !== sessionId) {
    const saved = await saveStream(env, groupId, user, cameraStream(user, camera), live?.channel_id ?? camera.channel_id);
    if (!(saved instanceof Response)) return;
    await dropCamera(env, user.id, camera);
  }
  await env.DB.prepare("DELETE FROM published_streams WHERE user_id = ? AND group_id = ?").bind(user.id, groupId).run();
  await roomEvent(env, groupId, { type: "stream.stopped", user_id: user.id });
}

export async function subscribeAudio({ request, env, user }: UserCall, groupId: string) {
  const input = await body<SubscribeInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const stream = await env.DB.prepare("SELECT session_id, audio_track FROM published_streams WHERE user_id=? AND group_id=?")
    .bind(input.publisher_id, groupId).first<{ session_id: string; audio_track?: string }>();
  if (!stream?.audio_track) {
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id=? AND user_id=?").bind(input.session_id, user.id).run();
    return json({});
  }
  const subscriptionId = crypto.randomUUID();
  await usageCall(env, "start", { id: subscriptionId, group_id: groupId, bitrate_bps: 128_000 });
  const { response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", {
    tracks: [{ location: "remote", sessionId: stream.session_id, trackName: stream.audio_track }],
  });
  if (!response.ok || !data.sessionDescription) {
    await usageCall(env, "stop", { id: subscriptionId, group_id: groupId });
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id=? AND user_id=?").bind(input.session_id, user.id).run();
    return json({});
  }
  const mids = (data.tracks ?? []).map((track: { mid?: string }) => track.mid).filter(Boolean);
  await usageCall(env, "bind", { id: subscriptionId, group_id: groupId, session_id: input.session_id, mids });
  await env.DB.prepare("INSERT INTO realtime_subscriptions VALUES (?, ?, ?, ?, ?)")
    .bind(subscriptionId, groupId, user.id, input.session_id, JSON.stringify(mids)).run();
  return json({ ...data, subscription_id: subscriptionId });
}

export async function renegotiate({ request, env, user }: UserCall, groupId: string) {
  const input = await body<{ session_id: string; session_description: { sdp: string; type: "answer" } }>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const { response, data } = await call(env, `/sessions/${input.session_id}/renegotiate`, "PUT", { sessionDescription: input.session_description });
  return json(data, response.status);
}

export async function closeTracks({ request, env, user }: UserCall, groupId: string, sessionId: string) {
  if (!await owns(env, sessionId, groupId, user.id)) return error("sessão inválida", 403);
  const input = await body<{ tracks: Array<{ mid: string }>; subscription_id?: string; publishing?: boolean; camera?: boolean; publisher_id?: string; paused?: boolean }>(request);
  const { response, data } = await call(env, `/sessions/${sessionId}/tracks/close`, "PUT", { tracks: input.tracks, force: true });
  if (input.subscription_id) await usageCall(env, "stop", { id: input.subscription_id, group_id: groupId });
  if (input.subscription_id) await env.DB.prepare("DELETE FROM realtime_subscriptions WHERE id = ? AND user_id = ?")
    .bind(input.subscription_id, user.id).run();
  // A paused video (the viewer switched to the chat, minimized…) still counts as watching.
  if (input.subscription_id && !input.paused) await roomEvent(env, groupId, { type: "stream.unwatched", user_id: user.id, target: input.publisher_id });
  if (input.camera) await cameraStopped(env, groupId, user.id, sessionId);
  if (input.publishing) await screenStopped(env, groupId, user, sessionId);
  await env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(sessionId,user.id).run();
  return json(data, response.status);
}

export async function revokeRealtime(env: Env, groupId: string, userId: string) {
  const published = await env.DB.prepare(`SELECT r.id session_id, json_group_array(p.mid) mids FROM realtime_sessions r
    JOIN published_track_mids p ON p.user_id=r.user_id WHERE r.group_id=? AND r.user_id=? GROUP BY r.id`)
    .bind(groupId, userId).all<{ session_id: string; mids: string }>();
  const subscriptions = await env.DB.prepare("SELECT session_id, mids FROM realtime_subscriptions WHERE group_id=? AND user_id=?")
    .bind(groupId, userId).all<{ session_id: string; mids: string }>();
  for (const row of [...published.results, ...subscriptions.results]) await call(env, `/sessions/${row.session_id}/tracks/close`, "PUT", {
    tracks: JSON.parse(row.mids).map((mid: string) => ({ mid })), force: true,
  });
  const camera = await cameraOf(env, userId);
  if (camera?.group_id === groupId) await dropCamera(env, userId, camera);
  await env.DB.batch([
    env.DB.prepare("DELETE FROM realtime_subscriptions WHERE group_id=? AND user_id=?").bind(groupId, userId),
    env.DB.prepare("DELETE FROM published_track_mids WHERE user_id=?").bind(userId),
    env.DB.prepare("DELETE FROM realtime_sessions WHERE group_id=? AND user_id=?").bind(groupId, userId),
  ]);
}

/// The streams' monthly traffic, and what the chat pictures keep in storage.
export async function usage({ env }: UserCall) {
  const status = await (await usageCall(env, "status")).json<Record<string, unknown>>();
  const images = await imageStorage(env);
  return json({ ...status, images_bytes: images.bytes, images_count: images.count, images_cap: images.cap });
}
