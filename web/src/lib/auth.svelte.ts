// The sign-in screen's state and logic: the `auth_*` fields of `SealScreenApp`, `switch_auth`
// and `submit_auth` (crates/app/src/main.rs, crates/app/src/ui/auth.rs), and what
// `Message::Auth` / `Message::Recovery` do with the answers.

import { invoke } from './api';
import { approach, onFrame } from './anim.svelte';
import { app } from './state.svelte';
import { motionSpeed } from './theme';
import type { Session } from './types';
import { isAddress, readInvite, serverHost } from './server';
import { tick } from 'svelte';

export type AuthMode = 'Login' | 'Recover' | 'Register' | 'Bootstrap' | 'Community' | 'Create';
export type AuthEntry = 'invite' | 'account';
/** The fields of the sign-in form (ids of the inputs: `auth-<field>`). */
export type AuthField = 'username' | 'display' | 'recovery' | 'password' | 'confirm' | 'invite' | 'target' | 'token' | 'subdomain';

class Auth {
  mode = $state<AuthMode>('Login');
  entry = $state<AuthEntry>('invite');
  username = $state('');
  password = $state('');
  passwordConfirm = $state('');
  recoveryInput = $state('');
  displayName = $state('');
  invite = $state('');
  target = $state('');
  owner = $state(false);
  /** A recovery request is in flight (`recovery_pending`). */
  recoveryPending = $state(false);
  /** The recovery code to show once (the modal stays until "Já guardei"). */
  recoveryCode = $state<string | null>(null);
  /** The form fading in (`auth_anim`). */
  anim = $state(0);
}

export const auth = new Auth();

onFrame((dt) => {
  auth.anim = approach(auth.anim, 1, 7, dt, motionSpeed(app.settings));
});

/** Moves the keyboard to a field (`set_field`). */
export function focusField(field: AuthField) {
  void tick().then(() => document.getElementById(`auth-${field}`)?.focus());
}

export function switchAuth(mode: AuthMode) {
  if (app.account.loading || auth.recoveryPending) return;
  auth.mode = mode;
  app.account.error = null;
  auth.password = '';
  auth.passwordConfirm = '';
  auth.recoveryInput = '';
  focusField(mode === 'Community' ? 'target' : mode === 'Create' ? 'token' : 'username');
}

export function switchEntry(entry: AuthEntry) {
  if (app.account.loading) return;
  auth.entry = entry;
  app.account.error = null;
  focusField('target');
}

interface Joined {
  server: string;
  code: string | null;
}

async function enterServer(joined: Joined) {
  const info = await invoke<{ servers: string[] }>('app_info');
  app.info.server = joined.server;
  app.info.servers = info.servers;
  app.info.configured = true;
  app.info.picking = false;
  auth.target = '';
  if (await invoke<boolean>('session_load')) {
    app.account.loading = false;
    void app.account.load();
    return;
  }
  app.account.loading = false;
  auth.invite = joined.code ?? '';
  auth.mode = joined.code && auth.entry === 'invite' ? 'Register' : 'Login';
  focusField('username');
}

async function joinServer(job: () => Promise<Joined>) {
  if (app.account.loading) return;
  app.account.loading = true;
  app.account.error = null;
  try {
    await enterServer(await job());
  } catch (e) {
    app.account.error = String(e);
    app.account.loading = false;
  }
}

export function connectServer() {
  if (!auth.target.trim()) return;
  if (auth.entry === 'account' && !isAddress(auth.target)) {
    app.account.error = 'Digite o endereço completo da comunidade, como suacomunidade.workers.dev.';
    return;
  }
  void joinServer(() => invoke<Joined>('server_connect', { target: auth.target }));
}

export function selectServer(server: string) {
  void joinServer(() => invoke('server_select', { server }).then(() => ({ server, code: null })));
}

export function keepServer() {
  if (!app.info.server) return;
  const server = app.info.server;
  void joinServer(() => Promise.resolve({ server, code: null }));
}

async function inviteCode(invite: string): Promise<string> {
  const read = readInvite(invite);
  if (!read.host || (app.info.server && read.host === serverHost(app.info.server))) return read.code;
  const joined = await invoke<Joined>('server_connect', { target: invite });
  const info = await invoke<{ servers: string[] }>('app_info');
  app.info.server = joined.server;
  app.info.servers = info.servers;
  return joined.code ?? read.code;
}

const bytes = (s: string) => new TextEncoder().encode(s).length;

export async function submitAuth() {
  if (auth.mode === 'Community') return connectServer();
  if (auth.mode === 'Create') return;
  if (app.account.loading || auth.recoveryPending || !app.info.configured) return;
  const mode = auth.mode;
  if (mode === 'Recover') {
    if (bytes(auth.password) < 8 || auth.password !== auth.passwordConfirm) {
      app.account.error = 'Use pelo menos 8 caracteres e confirme a mesma senha.';
      return;
    }
    auth.recoveryPending = true;
  }
  app.account.loading = true;
  app.account.error = null;
  const { username, password, displayName, invite, recoveryInput } = auth;
  try {
    if (mode === 'Recover') {
      const code = await invoke<string>('api_recover', { username, code: recoveryInput, password });
      onRecovered(code);
      return;
    }
    const session =
      mode === 'Login'
        ? await invoke<Session>('api_login', { username, password })
        : await invoke<Session>('api_register', {
            invite: mode === 'Bootstrap' ? invite : await inviteCode(invite), username, displayName, password, bootstrap: mode === 'Bootstrap',
          });
    // `Message::Auth(Ok)`: the session is adopted by the backend; the account loads.
    auth.password = '';
    auth.invite = '';
    auth.recoveryCode = session.recovery_code;
    app.account.loading = false;
    app.account.user = session.user;
    void app.account.load();
  } catch (e) {
    app.account.error = String(e);
    app.account.loading = false;
    auth.recoveryPending = false;
  }
}

/** `Message::Recovery(Ok)` when signed out: the password was reset. */
function onRecovered(code: string) {
  auth.recoveryPending = false;
  app.account.loading = false;
  auth.password = '';
  auth.passwordConfirm = '';
  auth.recoveryInput = '';
  auth.recoveryCode = code;
  if (!app.account.user) {
    // (`api.clear_session()`: `api_recover` never adopts a session, so nothing is left to clear.)
    auth.mode = 'Login';
    app.account.error = 'Senha redefinida. Entre com sua nova senha.';
    focusField('password');
  }
}

/**
 * Generates a new recovery code (`renew_recovery_code`, from the profile editor): shows it in
 * the modal and returns it. Throws the server's error text, which the profile shows itself.
 */
export async function renewRecoveryCode(password: string): Promise<string> {
  if (app.account.loading || auth.recoveryPending) throw new Error('');
  auth.recoveryPending = true;
  try {
    const code = await invoke<string>('api_renew_recovery_code', { password });
    auth.recoveryCode = code;
    return code;
  } finally {
    auth.recoveryPending = false;
  }
}

/** `Message::LoggedOut(Ok)`'s part in the form: it starts over on the user field. */
export function onLoggedOut() {
  focusField('username');
}
