import assert from "node:assert/strict";
import { build } from "esbuild";

const bundle = await build({ entryPoints: ["src/usage.ts"], bundle: true, write: false, format: "esm" });
const { Usage } = await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString("base64")}`);
let now = 1_000_000;
Date.now = () => now;
const closes = [];
globalThis.fetch = async (url, init) => {
  closes.push({ url: String(url), body: JSON.parse(init.body) });
  return new Response("{}");
};
function fixture(active = {}) {
  const data = new Map([["active", active]]);
  const rows = new Set();
  let alarm = null;
  let during = null;
  const storage = {
    get: async key => structuredClone(data.get(key)),
    put: async (key, value) => { data.set(key, structuredClone(value)); },
    setAlarm: async value => { alarm = value; },
  };
  const DB = { prepare: () => ({ all: async () => {
    const results = [...rows].map(id => ({ id }));
    if (during) await during();
    return { results };
  } }) };
  const usage = new Usage({ storage }, { DB, REALTIME_APP_ID: "app", REALTIME_APP_SECRET: "secret" });
  const post = (path, body) => usage.fetch(new Request(`https://usage/${path}`, { method: "POST", body: JSON.stringify(body) }));
  return { usage, rows, post, active: () => data.get("active"), alarm: () => alarm, during: fn => { during = fn; } };
}

{
  const u = fixture();
  await u.post("start", { id: "a", group_id: "g" });
  await u.post("bind", { id: "a", group_id: "g", session_id: "s", mids: ["0"] });
  closes.length = 0;
  await u.usage.alarm();
  assert.deepEqual(closes, []);
  assert.deepEqual(Object.keys(u.active()), ["a"]);
  assert.equal(u.alarm(), now + 60_000);
  u.rows.add("a");
  now += 600_000;
  await u.usage.alarm();
  assert.deepEqual(closes, []);
  assert.deepEqual(Object.keys(u.active()), ["a"]);
}

{
  const u = fixture();
  await u.post("start", { id: "a", group_id: "g" });
  await u.post("bind", { id: "a", group_id: "g", session_id: "s", mids: ["0", "1"] });
  closes.length = 0;
  now += 119_000;
  await u.usage.alarm();
  assert.deepEqual(closes, []);
  now += 1_000;
  await u.usage.alarm();
  assert.equal(closes.length, 1);
  assert.equal(closes[0].url, "https://rtc.live.cloudflare.com/v1/apps/app/sessions/s/tracks/close");
  assert.deepEqual(closes[0].body, { tracks: [{ mid: "0" }, { mid: "1" }], force: true });
  assert.deepEqual(u.active(), {});
}

{
  const u = fixture({ old: { group_id: "g", session_id: "s", mids: ["0"] }, kept: { group_id: "g", session_id: "t", mids: ["0"] } });
  u.rows.add("kept");
  closes.length = 0;
  await u.usage.alarm();
  assert.equal(closes.length, 1);
  assert.deepEqual(Object.keys(u.active()), ["kept"]);
}

{
  const u = fixture();
  await u.post("start", { id: "a", group_id: "g" });
  now += 300_000;
  u.during(async () => {
    u.during(null);
    await u.post("start", { id: "b", group_id: "g" });
    await u.post("bind", { id: "b", group_id: "g", session_id: "s", mids: ["0"] });
  });
  closes.length = 0;
  await u.usage.alarm();
  assert.deepEqual(closes, []);
  assert.deepEqual(u.active(), { b: { group_id: "g", session_id: "s", mids: ["0"], at: now } });
}

console.log("Usage alarm passed: a new subscription is not closed before it is recorded, an abandoned one still is");
