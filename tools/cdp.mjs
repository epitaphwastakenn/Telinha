// node cdp.mjs "<js expression>" — evaluates it in the Telinha web view on the phone
// (adb forwards its DevTools socket to localhost:9222) and prints the JSON result.
import { execFileSync } from 'node:child_process';
const adb = 'E:/Android/Sdk/platform-tools/adb.exe';
const pid = execFileSync(adb, ['shell', 'pidof', 'app.telinha.desktop']).toString().trim();
execFileSync(adb, ['forward', 'tcp:9222', `localabstract:webview_devtools_remote_${pid}`]);
const pages = await (await fetch('http://localhost:9222/json')).json();
const page = pages.find((p) => p.type === 'page') ?? pages[0];
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener('open', r, { once: true }));
const expression = process.argv[2];
ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, returnByValue: true, awaitPromise: true } }));
ws.addEventListener('message', (m) => {
  const msg = JSON.parse(m.data);
  if (msg.id !== 1) return;
  const r = msg.result?.result;
  console.log(r?.value !== undefined ? JSON.stringify(r.value, null, 1) : JSON.stringify(msg.result ?? msg.error));
  ws.close();
  process.exit(0);
});
