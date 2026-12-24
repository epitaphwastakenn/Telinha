import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const wrangler = "node_modules/wrangler/bin/wrangler.js";
const bare = "tests/wrangler.bare.jsonc";
const suites = [
  { file: "room-reconnect.mjs" },
  { file: "room-viewers.mjs" },
  { file: "room-model.mjs" },
  { file: "usage-alarm.mjs" },
  { file: "gifs.mjs" },
  { file: "channels.mjs", vars: { BOOTSTRAP_TOKEN: "channels-test" }, persistence: true },
  { file: "camera.mjs", vars: { BOOTSTRAP_TOKEN: "camera-test", REALTIME_APP_ID: "app", REALTIME_APP_SECRET: "secret", REALTIME_API: "http://127.0.0.1:8799" }, persistence: true },
  { file: "chat.mjs", vars: { BOOTSTRAP_TOKEN: "chat-test", KLIPY_API_KEY: "chat-test-key" }, persistence: true },
  { file: "customization.mjs", vars: { BOOTSTRAP_TOKEN: "customization-test" } },
  { file: "friends.mjs", vars: { BOOTSTRAP_TOKEN: "friends-test" } },
  { file: "image-cap.mjs", vars: { BOOTSTRAP_TOKEN: "cap-test", IMAGE_STORAGE_CAP: "400" } },
  { file: "sessions.mjs", vars: { BOOTSTRAP_TOKEN: "session-test" }, persistence: true },
  { file: "storage.mjs", vars: { BOOTSTRAP_TOKEN: "bare-test" }, config: bare, extra: ["d1"] },
  { file: "storage.mjs", vars: { BOOTSTRAP_TOKEN: "bare-test" }, extra: ["r2"] },
];
const only = process.argv.slice(2);
const env = { ...process.env, CI: "1", WRANGLER_SEND_METRICS: "false" };

function stop(child) {
  if (process.platform === "win32") {
    try { execFileSync("taskkill", ["/pid", String(child.pid), "/T", "/F"], { stdio: "ignore" }); } catch {}
  } else {
    child.kill();
  }
}

async function healthy(base) {
  for (let attempt = 0; attempt < 120; attempt++) {
    try {
      if ((await fetch(`${base}/health`)).ok) return true;
    } catch {}
    await new Promise(resolve => setTimeout(resolve, 500));
  }
  return false;
}

async function serve(suite, port, run) {
  const persistence = mkdtempSync(join(tmpdir(), "telinha-test-"));
  const config = suite.config ? ["--config", suite.config] : [];
  execFileSync(process.execPath, [wrangler, "d1", "migrations", "apply", "DB", "--local", "--persist-to", persistence, ...config], { env, stdio: "ignore" });
  const vars = Object.entries(suite.vars).flatMap(([name, value]) => ["--var", `${name}:${value}`]);
  const child = spawn(process.execPath, [wrangler, "dev", "--local", "--port", String(port), "--persist-to", persistence, ...config, ...vars], { env, stdio: "ignore" });
  const base = `http://127.0.0.1:${port}`;
  try {
    if (!await healthy(base)) throw new Error(`o Worker local não subiu na porta ${port}`);
    run([base, ...(suite.persistence ? [persistence] : []), ...(suite.extra ?? [])]);
  } finally {
    stop(child);
    await new Promise(resolve => setTimeout(resolve, 500));
    rmSync(persistence, { recursive: true, force: true, maxRetries: 5 });
  }
}

let failed = 0;
let port = 8800;
for (const suite of suites) {
  const label = [suite.file, ...(suite.extra ?? [])].join(" ");
  if (only.length && !only.some(name => label.includes(name))) continue;
  const run = args => execFileSync(process.execPath, [`tests/${suite.file}`, ...args], { env, stdio: "inherit" });
  try {
    if (suite.vars) await serve(suite, port++, run);
    else run([]);
  } catch (failure) {
    failed++;
    console.error(`FALHOU: ${label}\n${failure.message}`);
  }
}
if (failed) process.exit(1);
console.log("Todos os testes do Worker passaram.");
