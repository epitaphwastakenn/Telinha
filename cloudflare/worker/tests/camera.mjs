import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createServer } from "node:http";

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

const calls = [];
let sessions = 0;
const sfu = createServer((request, response) => {
  let text = "";
  request.on("data", chunk => text += chunk);
  request.on("end", () => {
    const input = text ? JSON.parse(text) : {};
    const path = request.url.replace("/apps/app", "");
    calls.push({ method: request.method, path, input });
    let output = {};
    if (path === "/sessions/new") output = { sessionId: `session-${++sessions}` };
    else if (path.endsWith("/tracks/new")) {
      const pull = input.tracks.some(track => track.location === "remote");
      output = { sessionDescription: { type: pull ? "offer" : "answer", sdp: "v=0" },
        tracks: input.tracks.map((track, index) => ({ mid: track.mid ?? String(index), trackName: track.trackName, sessionId: track.sessionId })) };
    }
    response.writeHead(200, { "content-type": "application/json" });
    response.end(JSON.stringify(output));
  });
});
await new Promise(resolve => sfu.listen(8799, "127.0.0.1", resolve));

try {
  const password = "local-test-password";
  const ana = await api("/v1/auth/bootstrap", null, "POST", { bootstrap_token: "camera-test",
    username: "ana", display_name: "Ana", password });
  const group = await api("/v1/groups", ana.token, "POST", { name: "Filmes" }, 201);
  const invite = await api(`/v1/groups/${group.id}/invites`, ana.token, "POST", {}, 201);
  const bia = await api("/v1/auth/register", null, "POST", { invite_code: invite.code, username: "bia", display_name: "Bia", password });
  const room = `/v1/groups/${group.id}`;
  const stage = (await api(room, bia.token)).channels.find(channel => channel.kind === "stream");
  const session = async (who) => (await api(`${room}/realtime/session`, who.token, "POST", {}, 201)).sessionId;
  const offer = { sdp: "v=0", type: "offer" };
  const stream = () => {
    const [row] = sql(`SELECT session_id, video_track, channel_id, metadata FROM published_streams WHERE user_id = '${bia.user.id}'`);
    return row ? { ...row, metadata: JSON.parse(row.metadata) } : null;
  };
  const cameras = () => sql(`SELECT session_id, track, mid, group_id FROM published_cameras WHERE user_id = '${bia.user.id}'`);
  const turnOn = async (track, status = 200) => {
    const id = await session(bia);
    await api(`${room}/realtime/camera`, bia.token, "POST", { session_id: id, session_description: offer, mid: "0",
      track_name: track, width: 1280, height: 720, channel_id: stage.id }, status);
    return id;
  };
  const close = (id, flags) => api(`${room}/realtime/sessions/${id}/tracks`, bia.token, "DELETE", { tracks: [{ mid: "0" }], ...flags });

  const foreign = await session(ana);
  await api(`${room}/realtime/camera`, bia.token, "POST", { session_id: foreign, session_description: offer, mid: "0",
    track_name: "cam", width: 1280, height: 720 }, 403);
  const sized = await session(bia);
  await api(`${room}/realtime/camera`, bia.token, "POST", { session_id: sized, session_description: offer, mid: "0",
    track_name: "cam", width: 0, height: 720 }, 400);
  assert.deepEqual(cameras(), []);

  const first = await turnOn("cam-1");
  assert.deepEqual(cameras(), [{ session_id: first, track: "cam-1", mid: "0", group_id: group.id }]);
  let live = stream();
  assert.equal(live.session_id, first);
  assert.equal(live.video_track, "cam-1");
  assert.equal(live.channel_id, stage.id);
  assert.equal(live.metadata.camera_only, true);
  assert.equal(live.metadata.camera_track, undefined);
  let viewer = await session(ana);
  let pulled = await api(`${room}/realtime/subscribe`, ana.token, "POST", { session_id: viewer, publisher_id: bia.user.id });
  assert.ok(pulled.subscription_id);
  assert.deepEqual(calls.at(-1).input.tracks, [{ location: "remote", sessionId: first, trackName: "cam-1" }]);

  const screen = await session(bia);
  await api(`${room}/realtime/publish`, bia.token, "POST", { session_id: screen, session_description: offer,
    tracks: [{ mid: "0", kind: "video", track_name: "screen-v" }], width: 1920, height: 1080, fps: 60, bitrate_kbps: 6000, channel_id: stage.id });
  live = stream();
  assert.equal(live.session_id, screen);
  assert.equal(live.video_track, "screen-v");
  assert.equal(live.metadata.camera_only, undefined);
  assert.equal(live.metadata.camera_session_id, first);
  assert.equal(live.metadata.camera_track, "cam-1");
  assert.equal(cameras().length, 1);
  viewer = await session(ana);
  pulled = await api(`${room}/realtime/subscribe/camera`, ana.token, "POST", { session_id: viewer, publisher_id: bia.user.id });
  assert.ok(pulled.subscription_id);
  assert.deepEqual(calls.at(-1).input.tracks, [{ location: "remote", sessionId: first, trackName: "cam-1" }]);

  await close(first, { camera: true });
  assert.deepEqual(cameras(), []);
  live = stream();
  assert.equal(live.session_id, screen);
  assert.equal(live.metadata.camera_track, undefined);
  assert.equal(live.metadata.camera_session_id, undefined);
  viewer = await session(ana);
  assert.deepEqual(await api(`${room}/realtime/subscribe/camera`, ana.token, "POST", { session_id: viewer, publisher_id: bia.user.id }), {});

  const second = await turnOn("cam-2");
  live = stream();
  assert.equal(live.session_id, screen);
  assert.equal(live.metadata.camera_session_id, second);
  assert.equal(live.metadata.camera_track, "cam-2");

  const third = await turnOn("cam-3");
  assert.deepEqual(cameras().map(row => row.session_id), [third]);
  assert.equal(stream().metadata.camera_track, "cam-3");
  assert.ok(calls.some(call => call.path === `/sessions/${second}/tracks/close`));

  await close(screen, { publishing: true });
  live = stream();
  assert.equal(live.session_id, third);
  assert.equal(live.video_track, "cam-3");
  assert.equal(live.metadata.camera_only, true);
  assert.equal(live.channel_id, stage.id);

  await close(third, { camera: true });
  assert.equal(stream(), null);
  assert.deepEqual(cameras(), []);

  const alone = await session(bia);
  await api(`${room}/realtime/publish`, bia.token, "POST", { session_id: alone, session_description: offer,
    tracks: [{ mid: "0", kind: "video", track_name: "screen-2" }], width: 1920, height: 1080, fps: 60, bitrate_kbps: 6000, channel_id: stage.id });
  assert.equal(stream().metadata.camera_track, undefined);
  await close(alone, { publishing: true });
  assert.equal(stream(), null);

  const layered = await session(bia);
  const low = { track: "screen-low", width: 854, height: 480, fps: 30, bitrate_kbps: 800 };
  const both = [{ mid: "0", kind: "video", track_name: "screen-3" }, { mid: "1", kind: "video", track_name: "screen-low" }];
  await api(`${room}/realtime/publish`, bia.token, "POST", { session_id: layered, session_description: offer, tracks: both,
    width: 1920, height: 1080, fps: 60, bitrate_kbps: 6000, defer_activation: true, low });
  assert.equal(stream(), null);
  const mids = () => sql(`SELECT kind, mid FROM published_track_mids WHERE user_id = '${bia.user.id}' ORDER BY kind`);
  assert.deepEqual(mids(), [{ kind: "video", mid: "0" }, { kind: "video_low", mid: "1" }]);
  const activation = { session_id: layered, video_track: "screen-3", width: 1920, height: 1080, fps: 60, bitrate_kbps: 6000, channel_id: stage.id };
  await api(`${room}/realtime/activate`, bia.token, "POST", { ...activation, low });
  live = stream();
  assert.equal(live.video_track, "screen-3");
  assert.deepEqual(live.metadata.low, low);
  viewer = await session(ana);
  pulled = await api(`${room}/realtime/subscribe`, ana.token, "POST", { session_id: viewer, publisher_id: bia.user.id });
  assert.equal(pulled.quality, "high");
  assert.deepEqual(calls.at(-1).input.tracks, [{ location: "remote", sessionId: layered, trackName: "screen-3" }]);
  viewer = await session(ana);
  pulled = await api(`${room}/realtime/subscribe`, ana.token, "POST", { session_id: viewer, publisher_id: bia.user.id, quality: "low" });
  assert.equal(pulled.quality, "low");
  assert.deepEqual(calls.at(-1).input.tracks, [{ location: "remote", sessionId: layered, trackName: "screen-low" }]);
  await api(`${room}/realtime/activate`, bia.token, "POST", { ...activation, low: { ...low, bitrate_kbps: 90_000 } });
  assert.equal(stream().metadata.low, undefined);
  viewer = await session(ana);
  pulled = await api(`${room}/realtime/subscribe`, ana.token, "POST", { session_id: viewer, publisher_id: bia.user.id, quality: "low" });
  assert.equal(pulled.quality, "high");
  await close(layered, { publishing: true });
  assert.equal(stream(), null);

  const plain = await session(bia);
  await api(`${room}/realtime/publish`, bia.token, "POST", { session_id: plain, session_description: offer,
    tracks: [{ mid: "0", kind: "video", track_name: "screen-4" }], width: 1280, height: 720, fps: 30, bitrate_kbps: 2500, defer_activation: true });
  assert.deepEqual(mids(), [{ kind: "video", mid: "0" }]);
  await api(`${room}/realtime/activate`, bia.token, "POST", { session_id: plain, video_track: "screen-4", width: 1280, height: 720, fps: 30,
    bitrate_kbps: 2500, channel_id: stage.id, low });
  assert.equal(stream().metadata.low, undefined);
  await close(plain, { publishing: true });
  assert.equal(stream(), null);

  const role = (await api(`${room}/roles`, ana.token, "POST", { name: "Elenco", color: null }, 201)).role;
  await api(`${room}/channels/${stage.id}`, ana.token, "PATCH", { restricted: true, roles: [role.id] });
  await turnOn("cam-4", 403);
  assert.equal(stream(), null);
  assert.deepEqual(cameras(), []);

  console.log("camera and layers: ok");
} finally {
  sfu.close();
}
