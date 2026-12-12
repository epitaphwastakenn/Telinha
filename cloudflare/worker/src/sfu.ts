import { Env } from "./lib";

const base = (env: Env) => `${env.REALTIME_API ?? "https://rtc.live.cloudflare.com/v1"}/apps/${env.REALTIME_APP_ID}`;

export async function sfu(env: Env, path: string, method: string, value?: unknown) {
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

export async function closeTracks(env: Env, sessionId: string, mids: string[]) {
  if (!mids.length) return;
  await fetch(`${base(env)}/sessions/${sessionId}/tracks/close`, {
    method: "PUT", headers: { authorization: `Bearer ${env.REALTIME_APP_SECRET}`, "content-type": "application/json" },
    body: JSON.stringify({ tracks: mids.map(mid => ({ mid })), force: true }),
  });
}
