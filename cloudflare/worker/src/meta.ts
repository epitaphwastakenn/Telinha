import { Env } from "./lib";

declare const TELINHA_BUILD: string | undefined;
declare const TELINHA_VERSION: string | undefined;

const protocol = 1;
const build = typeof TELINHA_BUILD === "string" ? TELINHA_BUILD : "dev";
const version = typeof TELINHA_VERSION === "string" ? TELINHA_VERSION : "dev";
const projectUrl = "https://github.com/epitaphwastakenn/Telinha";

export async function meta(env: Env) {
  const claimed = !!await env.DB.prepare("SELECT 1 FROM users LIMIT 1").first();
  return { app: "telinha", protocol, build, version, claimed, features: {
    images: !!env.DOWNLOADS,
    gifs: !!env.KLIPY_API_KEY,
    streams: !!(env.REALTIME_APP_ID && env.REALTIME_APP_SECRET),
    camera: !!(env.REALTIME_APP_ID && env.REALTIME_APP_SECRET),
    passive: true,
    layers: !!(env.REALTIME_APP_ID && env.REALTIME_APP_SECRET),
  } };
}

export function invitePage(url: URL) {
  const link = `${url.origin}${url.pathname}`;
  const page = `<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<title>Convite do Telinha</title>
<style>
  body { margin: 0; min-height: 100vh; display: flex; align-items: center; justify-content: center; padding: 16px; box-sizing: border-box; background: #101216; color: #e8eaf0; font: 15px/1.6 "Segoe UI", system-ui, sans-serif; }
  main { width: 440px; max-width: 100%; padding: 28px; box-sizing: border-box; border-radius: 20px; background: #181b22; border: 1px solid #2a2f3a; }
  h1 { margin: 0 0 8px; font-size: 22px; }
  p { margin: 0 0 16px; color: #a4abba; }
  ol { margin: 0 0 20px; padding-left: 20px; }
  li { margin-bottom: 6px; }
  code { display: block; padding: 12px; border-radius: 12px; background: #101216; border: 1px solid #2a2f3a; font: 13px Consolas, monospace; word-break: break-all; }
  a, button { display: block; width: 100%; margin-top: 12px; padding: 12px; box-sizing: border-box; border-radius: 12px; border: 0; text-align: center; text-decoration: none; font: 600 15px "Segoe UI", system-ui, sans-serif; cursor: pointer; }
  a { background: #5b8cff; color: #fff; }
  button { background: #242935; color: #e8eaf0; }
</style>
</head>
<body>
<main>
  <h1>Você recebeu um convite</h1>
  <p>Alguém chamou você para uma comunidade no Telinha.</p>
  <ol>
    <li>Baixe e abra o Telinha.</li>
    <li>Escolha <b>Tenho um convite</b>.</li>
    <li>Cole este link:</li>
  </ol>
  <code id="link"></code>
  <button id="copy" type="button">Copiar link</button>
  <a href="${projectUrl}/releases/latest">Baixar o Telinha</a>
</main>
<script>
  const link = ${JSON.stringify(link)};
  document.getElementById("link").textContent = link;
  const copy = document.getElementById("copy");
  copy.onclick = () => navigator.clipboard.writeText(link).then(() => { copy.textContent = "Copiado!"; });
</script>
</body>
</html>`;
  return new Response(page, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "referrer-policy": "no-referrer", "x-frame-options": "DENY" } });
}
