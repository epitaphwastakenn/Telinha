// Run against a fresh local Worker with BOOTSTRAP_TOKEN=customization-test.
import assert from "node:assert/strict";
import { isAppearance, isTheme, isColor } from "../src/appearance-schema.ts";

const colors = { base: 0x151321, panel: 0x211E30, elevated: 0x302A43, accent: 0xA78BFA,
  text: 0xF5F1FF, muted: 0xB3A9CA, border: 0x473D60 };
const theme = { name: "Test theme", dark: colors, light: { ...colors, base: 0xFFFFFF } };
const appearance = { mode: "Dark", design: theme, custom_themes: [theme] };
assert.ok(isAppearance(appearance));
for (const color of [-1, 0x1000000, 1.5, "#FF0000", null]) assert.ok(!isColor(color));
assert.ok(!isTheme({ ...theme, name: " " }));
assert.ok(!isTheme({ ...theme, dark: { ...colors, unknown: 0 } }));
assert.ok(!isAppearance({ ...appearance, custom_themes: Array(25).fill(theme) }));
assert.ok(!isAppearance({ ...appearance, mode: "System" }));
const gradient = { angle: 135, start: 0, end: 1, strength: 0.85, dark: [0x6D45D1, 0x1A1030], light: [0xC9B8F5, 0xF5F2FC] };
assert.ok(isTheme({ ...theme, gradient }));
assert.ok(isAppearance({ ...appearance, design: { ...theme, gradient } }));
for (const bad of [{ ...gradient, angle: 400 }, { ...gradient, start: 0.8, end: 0.2 }, { ...gradient, strength: 2 },
  { ...gradient, dark: [0x1000000, 0] }, { ...gradient, light: [0] }, { ...gradient, extra: 1 }, null])
  assert.ok(!isTheme({ ...theme, gradient: bad }));
assert.ok(!isTheme({ ...theme, other: 1 }));

const base = process.argv[2];
assert.ok(base, "Pass the local Worker URL");
async function api(path, token, method = "GET", body, status = 200) {
  const response = await fetch(base + path, { method, headers: {
    "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}),
  }, body: body === undefined ? undefined : JSON.stringify(body) });
  const result = await response.json();
  assert.equal(response.status, status, `${method} ${path}: ${JSON.stringify(result)}`);
  return result;
}
const owner = await api("/v1/auth/bootstrap", null, "POST", { bootstrap_token: "customization-test",
  username: "theme_owner", display_name: "Theme Owner", password: "local-test-password" });
const group = await api("/v1/groups", owner.token, "POST", { name: "Theme test" }, 201);
const invite = await api(`/v1/groups/${group.id}/invites`, owner.token, "POST", {}, 201);
const member = await api("/v1/auth/register", null, "POST", { invite_code: invite.code,
  username: "theme_member", display_name: "Theme Member", password: "local-test-password" });
const path = `/v1/groups/${group.id}`;
await api("/v1/me", owner.token, "PATCH", { display_name: "Colored Owner", name_color: 0xFF55AA });
await api("/v1/me", owner.token, "PATCH", { display_name: "Legacy Client" });
assert.equal((await api("/v1/me", owner.token)).user.name_color, 0xFF55AA);
assert.equal((await api(path, member.token)).members.find(m => m.id === owner.user.id).name_color, 0xFF55AA);
for (const name_color of [-1, 0x1000000, "red"])
  await api("/v1/me", owner.token, "PATCH", { display_name: "Owner", name_color }, 400);
await api("/v1/me/appearance", owner.token, "PATCH", appearance);
assert.deepEqual((await api("/v1/me/appearance", owner.token)).appearance, appearance);
assert.equal((await api("/v1/me/appearance", member.token)).appearance, null);
await api("/v1/me/appearance", null, "GET", undefined, 401);
await api("/v1/me/appearance", owner.token, "PATCH", { ...appearance, custom_themes: Array(25).fill(theme) }, 400);
await api("/v1/me/appearance", owner.token, "PATCH", { ...appearance, extra: "x".repeat(32768) }, 400);
await api(path + "/theme", owner.token, "PATCH", { theme }, 404);
assert.equal((await api(path, member.token)).theme, null);
await api("/v1/me", owner.token, "PATCH", { display_name: "Themed Owner", profile_theme: "galaxia", nameplate: "galaxia", decoration: "galaxia" });
await api("/v1/me", owner.token, "PATCH", { display_name: "Legacy Client" });
assert.equal((await api("/v1/me", owner.token)).user.profile_theme, "galaxia");
assert.equal((await api(path, member.token)).members.find(m => m.id === owner.user.id).profile_theme, "galaxia");
await api("/v1/me", owner.token, "PATCH", { display_name: "Owner", profile_theme: "Galaxia!" }, 400);
await api("/v1/me", owner.token, "PATCH", { display_name: "Owner", profile_theme: null });
assert.equal((await api("/v1/me", owner.token)).user.profile_theme, null);
await api("/v1/me", owner.token, "PATCH", { display_name: "Owner", name_color: null });
assert.equal((await api("/v1/me", owner.token)).user.name_color, null);
console.log("Customization API: profile colors, compatibility, privacy, permissions, theme persistence and validation passed.");
