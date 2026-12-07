import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

const [base, persistence] = process.argv.slice(2);
assert.ok(base && persistence, "Pass the local Worker URL and isolated persistence directory");
assert.equal(new URL(base).hostname, "127.0.0.1");
function sql(command) {
  return JSON.parse(execFileSync(process.execPath, ["node_modules/wrangler/bin/wrangler.js",
    "d1", "execute", "DB", "--local", "--persist-to", persistence,
    "--command", command, "--json"], { encoding: "utf8" }))[0].results;
}
async function api(path, token, body, status = 200) {
  const response = await fetch(base + path, { method: body ? "POST" : "GET", headers: {
    "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}),
  }, body: body ? JSON.stringify(body) : undefined });
  assert.equal(response.status, status, path);
  return status === 204 ? null : response.json();
}
const credentials = { username: "session_test", password: "session-test-password" };
const first = await api("/v1/auth/bootstrap", null, { ...credentials,
  display_name: "Session Test", bootstrap_token: "session-test" });
const second = await api("/v1/auth/login", null, credentials);
assert.deepEqual(sql("SELECT expires_at FROM sessions"), [{ expires_at: 0 }, { expires_at: 0 }]);
await api("/v1/me", first.token);
await api("/v1/me", second.token);
sql("UPDATE sessions SET expires_at = 1");
await api("/v1/me", first.token);
await api("/v1/me", second.token);
execFileSync(process.execPath, ["node_modules/wrangler/bin/wrangler.js", "d1", "execute", "DB",
  "--local", "--persist-to", persistence, "--file", "migrations/0006_non_expiring_sessions.sql"]);
assert.deepEqual(sql("SELECT expires_at FROM sessions"), [{ expires_at: 0 }, { expires_at: 0 }]);
await api("/v1/me", first.token);
await api("/v1/me", null, null, 401);
await api("/v1/me", "invalid-token", null, 401);
await api("/v1/auth/logout", first.token, {}, 204);
await api("/v1/me", first.token, null, 401);
await api("/v1/me", second.token);
const third = await api("/v1/auth/login", null, credentials);
const recoveredCode = await api("/v1/auth/recover", null, { username: credentials.username,
  recovery_code: first.recovery_code, password: "replacement-password" });
await api("/v1/me", second.token, null, 401);
await api("/v1/me", third.token, null, 401);
await api("/v1/auth/login", null, credentials, 401);
const recovered = await api("/v1/auth/login", null, { ...credentials, password: "replacement-password" });
await api("/v1/me", recovered.token);
await api("/v1/me/recovery-code", null, { password: "replacement-password" }, 401);
await api("/v1/me/recovery-code", recovered.token, { password: "wrong-password" }, 403);
const nextCode = await api("/v1/me/recovery-code", recovered.token, { password: "replacement-password" });
await api("/v1/me", recovered.token);
await api("/v1/auth/recover", null, { username: credentials.username,
  recovery_code: recoveredCode.recovery_code, password: "another-password" }, 403);
await api("/v1/auth/recover", null, { username: "nonexistent",
  recovery_code: nextCode.recovery_code, password: "another-password" }, 403);
await api("/v1/auth/recover", null, { username: credentials.username,
  recovery_code: nextCode.recovery_code, password: "short" }, 400);
const attempts = await Promise.all(["concurrent-password-a", "concurrent-password-b"].map(async password => {
  const response = await fetch(base + "/v1/auth/recover", { method: "POST",
    headers: { "content-type": "application/json" }, body: JSON.stringify({
      username: ` @${credentials.username.toUpperCase()} `, recovery_code: ` ${nextCode.recovery_code} `, password,
    }) });
  return { status: response.status, password, body: await response.json() };
}));
assert.deepEqual(attempts.map(a => a.status).sort(), [200, 403]);
await api("/v1/me", recovered.token, null, 401);
const winner = attempts.find(a => a.status === 200);
const loser = attempts.find(a => a.status === 403);
await api("/v1/auth/login", null, { ...credentials, password: loser.password }, 401);
await api("/v1/auth/login", null, { ...credentials, password: winner.password });
await api("/v1/auth/recover", null, { ...credentials, password: "unused-password",
  recovery_code: nextCode.recovery_code }, 403);
assert.equal(sql("SELECT COUNT(*) AS count FROM recovery_codes WHERE used_at IS NULL")[0].count, 1);
await api("/v1/auth/recover", null, { ...credentials, password: "final-password",
  recovery_code: winner.body.recovery_code });
console.log("Sessions and recovery passed: revocation, renewal, password proof, code rotation, replay and concurrent redemption.");
