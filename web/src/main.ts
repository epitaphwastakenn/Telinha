import './app.css';
import { mount } from 'svelte';
import { invoke } from '@tauri-apps/api/core';

// Errors go to %LOCALAPPDATA%\SealScreen\port.log as well.
const report = (...parts: unknown[]) =>
  void invoke('log', { line: `[${new Date().toISOString()}] ${parts.map((p) => (p instanceof Error ? `${p.message}\n${p.stack}` : typeof p === 'string' ? p : JSON.stringify(p))).join(' ')}` }).catch(() => {});
const error = console.error.bind(console);
console.error = (...parts: unknown[]) => {
  error(...parts);
  report(...parts);
};
addEventListener('error', (e) => report('error', e.message, e.filename, e.lineno));
addEventListener('unhandledrejection', (e) => report('rejection', e.reason));

// A desktop app, not a page: no browser menu, zoom or page keys.
addEventListener('contextmenu', (e) => e.preventDefault());
addEventListener('wheel', (e) => e.ctrlKey && e.preventDefault(), { passive: false });
addEventListener('keydown', (e) => {
  const k = e.key.toLowerCase();
  if (k === 'f5' || (e.ctrlKey && ['r', 'p', 'f', 'g', 'j', 'u', 's', '+', '-', '=', '0'].includes(k) && !e.shiftKey) || (e.ctrlKey && e.shiftKey && ['i', 'j', 'c'].includes(k))) {
    // Our own shortcuts still see it (they run in their listeners); the browser does not.
    e.preventDefault();
  }
});

const pip = new URLSearchParams(location.search).get('pip');
if (pip) {
  void import('./lib/ui/stage/PipWindow.svelte').then(({ default: PipWindow }) => mount(PipWindow, { target: document.getElementById('app')! }));
} else {
  void import('./App.svelte').then(({ default: App }) => mount(App, { target: document.getElementById('app')! }));
  void import('./lib/dump').then(({ maybeDump }) => maybeDump());
}
