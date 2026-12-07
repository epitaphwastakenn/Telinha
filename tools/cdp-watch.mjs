// node cdp-watch.mjs [seconds] — reloads the Telinha web view on the phone and prints the
// exceptions and console errors it raises while starting.
import { execFileSync } from 'node:child_process';
const adb = 'E:/Android/Sdk/platform-tools/adb.exe';
const pid = execFileSync(adb, ['shell', 'pidof', 'app.telinha.desktop']).toString().trim();
execFileSync(adb, ['forward', 'tcp:9222', `localabstract:webview_devtools_remote_${pid}`]);
const page = (await (await fetch('http://localhost:9222/json')).json()).find((p) => p.type === 'page');
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener('open', r, { once: true }));
let id = 0;
const send = (method, params = {}) => ws.send(JSON.stringify({ id: ++id, method, params }));
ws.addEventListener('message', (m) => {
  const msg = JSON.parse(m.data);
  if (msg.method === 'Runtime.exceptionThrown') {
    const d = msg.params.exceptionDetails;
    console.log('EXCEPTION', d.text, JSON.stringify(d.exception?.preview ?? d.exception?.description ?? d.exception?.value).slice(0, 600));
    for (const f of d.stackTrace?.callFrames ?? []) console.log('   at', f.functionName, f.url.split('/').pop(), f.lineNumber, f.columnNumber);
  }
  if (msg.method === 'Runtime.consoleAPICalled' && ['error', 'warning'].includes(msg.params.type)) {
    console.log('CONSOLE', msg.params.type, msg.params.args.map((a) => a.value ?? a.description ?? JSON.stringify(a.preview)).join(' ').slice(0, 600));
  }
});
send('Runtime.enable');
send('Page.reload');
setTimeout(() => process.exit(0), Number(process.argv[2] ?? 10) * 1000);
