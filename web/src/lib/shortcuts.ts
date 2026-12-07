// Keyboard shortcuts the user can change (crates/app/src/ui/shortcuts.rs). A binding is
// lowercase keys joined by `-`, modifiers first: `ctrl-shift-s`, `f11`.

import type { Settings } from './theme';

/** (id saved in the settings, what it does, default keys) */
export const ACTIONS: [string, string, string][] = [
  ['buscar', 'Busca rápida: ir para qualquer lugar', 'ctrl-k'],
  ['buscar-chat', 'Buscar nesta conversa', 'ctrl-f'],
  ['caixa', 'Caixa de entrada: menções e salvas', 'ctrl-shift-m'],
  ['sala-anterior', 'Canal ou conversa anterior', 'alt-up'],
  ['sala-seguinte', 'Próximo canal ou conversa', 'alt-down'],
  ['nao-lida-anterior', 'Não lida anterior', 'shift-alt-up'],
  ['nao-lida-seguinte', 'Próxima não lida', 'shift-alt-down'],
  ['pessoas', 'Expandir ou recolher pessoas', 'ctrl-u'],
  ['compartilhar', 'Compartilhar ou parar sua tela', 'ctrl-shift-s'],
  ['tela-cheia', 'Tela cheia na transmissão fixada', 'f11'],
  ['limpar-tela', 'Limpar desenhos e GIFs da tela', 'ctrl-shift-f9'],
  ['anotacoes-tela', 'Ligar ou desligar desenhos e GIFs na sua tela', 'ctrl-shift-f10'],
  ['configuracoes', 'Configurações', 'ctrl-,'],
  ['perfil', 'Editar perfil', 'ctrl-p'],
];

export const globalActions = ['limpar-tela', 'anotacoes-tela'];

/** The keys of action `id`: the user's, or the default. */
export function keysOf(settings: Settings, id: string): string {
  const own = settings.shortcuts[id];
  if (own !== undefined) return own;
  return ACTIONS.find(([key]) => key === id)?.[2] ?? '';
}

function keyName(part: string): string {
  const names: Record<string, string> = {
    ctrl: 'Ctrl', shift: 'Shift', alt: 'Alt', space: 'Espaço', enter: 'Enter', tab: 'Tab',
    up: '↑', down: '↓', left: '←', right: '→',
  };
  return names[part] ?? part.toUpperCase();
}

function split(keys: string): string[] {
  const parts: string[] = [];
  let rest = keys;
  for (const modifier of ['ctrl-', 'shift-', 'alt-']) {
    if (rest.startsWith(modifier)) {
      parts.push(modifier.slice(0, -1));
      rest = rest.slice(modifier.length);
    }
  }
  if (rest) parts.push(rest);
  return parts;
}

/** The keys of a binding as written on the keyboard, one per key cap. */
export function caps(keys: string): string[] {
  return split(keys).map(keyName);
}

/** A binding as one line: "Ctrl+Shift+S". */
export function shown(settings: Settings, id: string): string {
  return caps(keysOf(settings, id)).join('+');
}

/** GPUI's name for the key of a DOM key event. */
export function keyOf(e: KeyboardEvent): string {
  const names: Record<string, string> = {
    Escape: 'escape', Enter: 'enter', Tab: 'tab', Backspace: 'backspace', Delete: 'delete', ' ': 'space',
    ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Home: 'home', End: 'end',
    Control: 'control', Shift: 'shift', Alt: 'alt', Meta: 'platform', PageUp: 'pageup', PageDown: 'pagedown',
  };
  if (names[e.key]) return names[e.key];
  if (/^F\d+$/.test(e.key)) return e.key.toLowerCase();
  // With Ctrl, the letter of the key itself (Ctrl+Shift+S gives "S").
  if (e.code.startsWith('Key')) return e.code.slice(3).toLowerCase();
  if (e.code.startsWith('Digit')) return e.code.slice(5);
  return e.key.toLowerCase();
}

/** A key press as a binding, when it can be one. */
export function binding(key: string, ctrl: boolean, shift: boolean, alt: boolean): string | null {
  if (['control', 'shift', 'alt', 'escape', 'backspace', 'delete', '', 'platform'].includes(key)) return null;
  const fn = key.length >= 2 && key.startsWith('f') && /^\d+$/.test(key.slice(1));
  if (!fn && !ctrl && !alt) return null;
  return `${ctrl ? 'ctrl-' : ''}${shift ? 'shift-' : ''}${alt ? 'alt-' : ''}${key}`;
}

/** The action bound to this key press. */
export function action(settings: Settings, key: string, ctrl: boolean, shift: boolean, alt: boolean): string | null {
  const pressed = binding(key, ctrl, shift, alt);
  if (!pressed) return null;
  return ACTIONS.map(([id]) => id).find((id) => keysOf(settings, id) === pressed) ?? null;
}

/** Binds `keys` to action `id`; returns the name of the action that had them, if any. */
export function assign(settings: Settings, id: string, pressed: string): string | null {
  const taken = ACTIONS.find(([other]) => other !== id && keysOf(settings, other) === pressed);
  const fallback = ACTIONS.find(([key]) => key === id)?.[2];
  const shortcuts = { ...settings.shortcuts };
  if (pressed === fallback) delete shortcuts[id];
  else shortcuts[id] = pressed;
  if (taken) {
    const [other] = taken;
    delete shortcuts[other];
    const otherDefault = taken[2];
    if (otherDefault === (shortcuts[id] ?? fallback)) shortcuts[other] = '';
  }
  settings.shortcuts = shortcuts;
  return taken ? taken[1] : null;
}
