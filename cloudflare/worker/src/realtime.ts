import { canTalk, resolveChannel } from "./channels";
import { body, Env, error, json, member, User } from "./lib";

const base = (env: Env) => `https://rtc.live.cloudflare.com/v1/apps/${env.REALTIME_APP_ID}`;

async function call(env: Env, path: string, method: string, value?: unknown) {
  if (!env.REALTIME_APP_ID || !env.REALTIME_APP_SECRET)
    return { response: Response.json(null, { status: 503 }), data: { error: "a transmissão não foi configurada nesta comunidade" } };
  const response = await fetch(base(env) + path, {
    method,
    headers: {
      authorization: `Bearer ${env.REALTIME_APP_SECRET}`,
      "content-type": "application/json",
    },
    body: value === undefined ? undefined : JSON.stringify(value),
  });
  const text = await response.text();
  if (!response.ok) console.error(`Realtime ${method} ${path}: ${response.status} ${text}`);
  return { response, data: text ? JSON.parse(text) : {} };
}

async function owns(env: Env, sessionId: string, groupId: string, userId: string) {
  return env.DB.prepare("SELECT id FROM realtime_sessions WHERE id = ? AND group_id = ? AND user_id = ?")
    .bind(sessionId, groupId, userId).first();
}

export async function newSession(env: Env, user: User, groupId: string) {
  if (!await member(env, groupId, user.id)) return error("sem acesso ao grupo", 403);
  const { response, data } = await call(env, "/sessions/new", "POST");
  if (!response.ok) return json(data, response.status);
  await env.DB.prepare("INSERT INTO realtime_sessions VALUES (?, ?, ?, ?)")
    .bind(data.sessionId, groupId, user.id, Date.now()).run();
  return json(data, 201);
}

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
}

export async function publish(request: Request, env: Env, user: User, groupId: string) {
  const input = await body<PublishInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  if (![15, 30, 60].includes(input.fps) || input.bitrate_kbps < 500 || input.bitrate_kbps > 12_000)
    return error("perfil de transmissão inválido");
  const tracks = input.tracks.map(track => ({ location: "local", mid: track.mid, trackName: track.track_name, kind: track.kind }));
  const { response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", {
    sessionDescription: input.session_description, tracks,
  });
  if (!response.ok) return json(data, response.status);
  const video = input.tracks.find(track => track.kind === "video")?.track_name;
  const audioName = input.tracks.find(track => track.kind === "audio")?.track_name;
  if (!video) return error("track de vídeo ausente");
  const audioFailed = (data.tracks ?? []).some((track: { trackName?: string; errorCode?: string }) =>
    track.trackName === audioName && track.errorCode);
  const audio = audioName && !audioFailed ? audioName : undefined;
  if (audioName && !audio) console.error(`publish audio track failed: ${JSON.stringify(data).slice(0, 800)}`);
  if (!audio) {
    await env.DB.prepare("DELETE FROM published_track_mids WHERE user_id=? AND kind='audio'").bind(user.id).run();
  }
  await env.DB.batch(input.tracks
    .filter(track => track.kind !== "audio" || audio)
    .map(track => env.DB.prepare(`INSERT INTO published_track_mids VALUES (?, ?, ?)
    ON CONFLICT(user_id, kind) DO UPDATE SET mid=excluded.mid`).bind(user.id, track.kind, track.mid)));
  if (!input.defer_activation) {
    const metadata = { user_id: user.id, display_name: user.display_name, session_id: input.session_id,
      video_track: video, audio_track: audio, width: input.width, height: input.height,
      fps: input.fps, bitrate_kbps: input.bitrate_kbps };
    const saved = await saveStream(env, groupId, user, metadata, input.channel_id);
    if (saved instanceof Response) return saved;
  }
  return json(data);
}

/// Puts the stream live in a stream channel of the group (the one asked for, or the
/// first for apps before 0.6.3; none in a private conversation), if the user may stream there.
async function saveStream(env: Env, groupId: string, user: User, stream: {
  session_id: string; video_track: string; audio_track?: string; width: number; height: number;
  fps: number; bitrate_kbps: number; user_id: string; display_name: string;
}, channelId?: string | null) {
  const access = await member(env, groupId, user.id);
  const channel = await resolveChannel(env, groupId, channelId, "stream");
  if (!access || channel === "invalid") return error("canal de transmissão não encontrado", 404);
  if (!await canTalk(env, channel, user.id, access.role))
    return error(`você não tem permissão para transmitir em ${channel?.name ?? "este canal"}`, 403);
  const metadata = { ...stream, channel_id: channel?.id };
  await env.DB.prepare(`INSERT INTO published_streams (user_id, group_id, session_id, video_track, audio_track,
      bitrate_kbps, metadata, created_at, channel_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(user_id) DO UPDATE SET group_id=excluded.group_id, session_id=excluded.session_id,
    video_track=excluded.video_track, audio_track=excluded.audio_track, bitrate_kbps=excluded.bitrate_kbps,
    metadata=excluded.metadata, created_at=excluded.created_at, channel_id=excluded.channel_id`)
    .bind(user.id, groupId, metadata.session_id, metadata.video_track, metadata.audio_track ?? null,
      metadata.bitrate_kbps, JSON.stringify(metadata), Date.now(), channel?.id ?? null).run();
  await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/event", {
    method: "POST", body: JSON.stringify({ type: "stream.started", stream: metadata })
  });
  return metadata;
}

export async function activate(request: Request, env: Env, user: User, groupId: string) {
  const input = await body<{ session_id: string; video_track: string; audio_track?: string;
    width: number; height: number; fps: number; bitrate_kbps: number; channel_id?: string | null }>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const audioMid = input.audio_track
    ? await env.DB.prepare("SELECT mid FROM published_track_mids WHERE user_id=? AND kind='audio'").bind(user.id).first()
    : null;
  const { channel_id, ...stream } = input;
  const saved = await saveStream(env, groupId, user, { session_id: stream.session_id, video_track: stream.video_track,
    audio_track: audioMid ? stream.audio_track : undefined, width: stream.width, height: stream.height, fps: stream.fps,
    bitrate_kbps: stream.bitrate_kbps, user_id: user.id, display_name: user.display_name }, channel_id);
  return saved instanceof Response ? saved : json(saved);
}

// O espectador avisa quando o primeiro quadro foi decodificado; só então o grupo ouve o aviso.
export async function ready(request: Request, env: Env, user: User, groupId: string) {
  const input = await body<{ publisher_id: string }>(request);
  if (!input?.publisher_id || !await member(env, groupId, user.id)) return error("sem acesso ao grupo", 403);
  await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/event", {
    method: "POST", body: JSON.stringify({ type: "stream.ready", user_id: user.id, target: input.publisher_id })
  });
  return new Response(null, { status: 204 });
}

interface SubscribeInput {
  session_id: string;
  publisher_id: string;
}

export async function subscribe(request: Request, env: Env, user: User, groupId: string) {
  const input = await body<SubscribeInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const stream = await env.DB.prepare("SELECT * FROM published_streams WHERE user_id = ? AND group_id = ?")
    .bind(input.publisher_id, groupId).first<{ session_id: string; video_track: string; audio_track?: string; bitrate_kbps: number }>();
  if (!stream) {
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(input.session_id,user.id).run();
    return error("transmissão não encontrada", 404);
  }
  const subscriptionId = crypto.randomUUID();
  const usage = env.USAGE.get(env.USAGE.idFromName("account"));
  const usageResponse = await usage.fetch("https://usage/start", { method: "POST", body: JSON.stringify({
    id: subscriptionId, group_id: groupId, bitrate_bps: stream.bitrate_kbps * 1000
  }) });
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
    await usage.fetch("https://usage/stop", { method: "POST", body: JSON.stringify({ id: subscriptionId, group_id: groupId }) });
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(input.session_id,user.id).run();
    const errMsg = data?.errorDescription || data?.error || data?.message || "falha ao conectar ao Cloudflare Realtime";
    return json({ error: errMsg, ...data }, response.status);
  }
  // Falha só derruba a assinatura se for na track de vídeo; áudio indisponível segue sem som.
  const videoResult = (data.tracks ?? []).find((track: { trackName?: string }) => track.trackName === stream.video_track);
  const trackError = videoResult && (videoResult.errorCode || videoResult.errorDescription) ? videoResult : null;
  if (trackError || !data.sessionDescription) {
    console.error(`subscribe fail: ${JSON.stringify(data).slice(0, 800)}`);
    await usage.fetch("https://usage/stop", { method: "POST", body: JSON.stringify({ id: subscriptionId, group_id: groupId }) });
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id = ? AND user_id = ?").bind(input.session_id, user.id).run();
    const errMsg = trackError?.errorDescription || trackError?.errorCode || "a trilha de vídeo não está disponível no Cloudflare Realtime";
    return json({ error: `o Cloudflare Realtime não entregou a trilha de vídeo (${errMsg})`, ...data }, 400);
  }
  const mids = (data.tracks ?? [])
    .filter((track: { mid?: string; errorCode?: string }) => track.mid && !track.errorCode)
    .map((track: { mid?: string }) => track.mid)
    .filter((mid: unknown): mid is string => typeof mid === "string" && mid.length > 0);
  await usage.fetch("https://usage/bind", { method: "POST", body: JSON.stringify({
    id: subscriptionId, group_id: groupId, session_id: input.session_id,
    mids,
  }) });
  await env.DB.prepare("INSERT INTO realtime_subscriptions VALUES (?, ?, ?, ?, ?)")
    .bind(subscriptionId, groupId, user.id, input.session_id, JSON.stringify(mids)).run();
  await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/event", {
    method: "POST", body: JSON.stringify({ type: "stream.watched", user_id: user.id, target: input.publisher_id })
  });
  return json({ ...data, subscription_id: subscriptionId });
}

export async function subscribeAudio(request: Request, env: Env, user: User, groupId: string) {
  const input = await body<SubscribeInput>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const stream = await env.DB.prepare("SELECT session_id, audio_track FROM published_streams WHERE user_id=? AND group_id=?")
    .bind(input.publisher_id, groupId).first<{ session_id: string; audio_track?: string }>();
  if (!stream?.audio_track) {
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id=? AND user_id=?").bind(input.session_id, user.id).run();
    return json({});
  }
  const subscriptionId = crypto.randomUUID();
  const usage = env.USAGE.get(env.USAGE.idFromName("account"));
  await usage.fetch("https://usage/start", { method: "POST", body: JSON.stringify({
    id: subscriptionId, group_id: groupId, bitrate_bps: 128_000
  }) });
  const { response, data } = await call(env, `/sessions/${input.session_id}/tracks/new`, "POST", {
    tracks: [{ location: "remote", sessionId: stream.session_id, trackName: stream.audio_track }],
  });
  if (!response.ok || !data.sessionDescription) {
    await usage.fetch("https://usage/stop", { method: "POST", body: JSON.stringify({ id: subscriptionId, group_id: groupId }) });
    await env.DB.prepare("DELETE FROM realtime_sessions WHERE id=? AND user_id=?").bind(input.session_id, user.id).run();
    return json({});
  }
  const mids = (data.tracks ?? []).map((track: { mid?: string }) => track.mid).filter(Boolean);
  await usage.fetch("https://usage/bind", {
    method: "POST", body: JSON.stringify({ id: subscriptionId, group_id: groupId, session_id: input.session_id, mids })
  });
  await env.DB.prepare("INSERT INTO realtime_subscriptions VALUES (?, ?, ?, ?, ?)")
    .bind(subscriptionId, groupId, user.id, input.session_id, JSON.stringify(mids)).run();
  return json({ ...data, subscription_id: subscriptionId });
}

export async function renegotiate(request: Request, env: Env, user: User, groupId: string) {
  const input = await body<{ session_id: string; session_description: { sdp: string; type: "answer" } }>(request);
  if (!await owns(env, input.session_id, groupId, user.id)) return error("sessão inválida", 403);
  const { response, data } = await call(env, `/sessions/${input.session_id}/renegotiate`, "PUT", { sessionDescription: input.session_description });
  return json(data, response.status);
}

export async function closeTracks(request: Request, env: Env, user: User, groupId: string, sessionId: string) {
  if (!await owns(env, sessionId, groupId, user.id)) return error("sessão inválida", 403);
  const input = await body<{ tracks: Array<{ mid: string }>; subscription_id?: string; publishing?: boolean; publisher_id?: string; paused?: boolean }>(request);
  const { response, data } = await call(env, `/sessions/${sessionId}/tracks/close`, "PUT", { tracks: input.tracks, force: true });
  if (input.subscription_id) await env.USAGE.get(env.USAGE.idFromName("account")).fetch("https://usage/stop", {
    method: "POST", body: JSON.stringify({ id: input.subscription_id, group_id: groupId })
  });
  if (input.subscription_id) await env.DB.prepare("DELETE FROM realtime_subscriptions WHERE id = ? AND user_id = ?")
    .bind(input.subscription_id, user.id).run();
  // A paused video (the viewer switched to the chat, minimized…) still counts as watching.
  if (input.subscription_id && !input.paused) await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/event", {
    method: "POST", body: JSON.stringify({ type: "stream.unwatched", user_id: user.id, target: input.publisher_id })
  });
  if (input.publishing) {
    await env.DB.prepare("DELETE FROM published_streams WHERE user_id = ? AND group_id = ?").bind(user.id, groupId).run();
    await env.ROOMS.get(env.ROOMS.idFromName(groupId)).fetch("https://room/event", {
      method: "POST", body: JSON.stringify({ type: "stream.stopped", user_id: user.id })
    });
  }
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
  await env.DB.batch([
    env.DB.prepare("DELETE FROM realtime_subscriptions WHERE group_id=? AND user_id=?").bind(groupId, userId),
    env.DB.prepare("DELETE FROM published_track_mids WHERE user_id=?").bind(userId),
    env.DB.prepare("DELETE FROM realtime_sessions WHERE group_id=? AND user_id=?").bind(groupId, userId),
  ]);
}

export async function usage(env: Env) {
  return env.USAGE.get(env.USAGE.idFromName("account")).fetch("https://usage/status");
}
