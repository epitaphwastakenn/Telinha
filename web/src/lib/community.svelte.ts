import { Channel } from '@tauri-apps/api/core';
import { invoke } from './api';
import { app } from './state.svelte';
import { auth, focusField } from './auth.svelte';

export type Step = 'account' | 'subdomain' | 'database' | 'migrations' | 'storage' | 'realtime' | 'worker' | 'online';

export const steps: [Step, string][] = [
  ['account', 'Conferindo a conta'],
  ['subdomain', 'Reservando o endereço'],
  ['database', 'Criando o banco de dados'],
  ['migrations', 'Preparando as tabelas'],
  ['storage', 'Preparando o armazenamento'],
  ['realtime', 'Ligando a transmissão'],
  ['worker', 'Publicando o servidor'],
  ['online', 'Esperando o servidor responder'],
];

export interface Account {
  id: string;
  name: string;
  subdomain: string | null;
  deployed: boolean;
  storage: boolean;
  storage_enabled: boolean;
}

interface Features {
  images: boolean;
  gifs: boolean;
  streams: boolean;
  camera?: boolean;
  passive?: boolean;
  layers?: boolean;
}

interface Deployed {
  server: string;
  bootstrap_token: string;
  claimed: boolean;
  features: Features;
}

export type Stage = 'intro' | 'account' | 'images' | 'storage' | 'token' | 'confirm';

class Setup {
  stage = $state<Stage>('intro');
  images = $state(false);
  token = $state('');
  account = $state<Account | null>(null);
  subdomain = $state('');
  storage = $state(false);
  klipy = $state('');
  step = $state<Step | null>(null);
  working = $state(false);
}

export const setup = new Setup();

function watch(): Channel<Step> {
  const channel = new Channel<Step>();
  channel.onmessage = (step) => (setup.step = step);
  return channel;
}

function stages(): Stage[] {
  return setup.images ? ['intro', 'account', 'images', 'storage', 'token', 'confirm'] : ['intro', 'account', 'images', 'token', 'confirm'];
}

export function stageProgress(): [number, number] {
  const order = stages();
  return [Math.max(order.indexOf(setup.stage), 0), order.length - 1];
}

export function goStage(stage: Stage) {
  if (app.account.loading || setup.working) return;
  app.account.error = null;
  if (stage !== 'confirm') setup.account = null;
  setup.stage = stage;
  if (stage === 'token') focusField('token');
}

export function nextStage() {
  const order = stages();
  const at = order.indexOf(setup.stage);
  if (at >= 0 && at < order.length - 2) goStage(order[at + 1]);
}

export function previousStage(): boolean {
  const order = stages();
  const at = order.indexOf(setup.stage);
  if (at <= 0) return false;
  goStage(order[at - 1]);
  return true;
}

export function resetSetup() {
  setup.stage = 'intro';
  setup.account = null;
  setup.step = null;
  setup.working = false;
}

export async function inspectToken() {
  if (app.account.loading || !setup.token.trim()) return;
  app.account.loading = true;
  app.account.error = null;
  try {
    const account = await invoke<Account>('community_inspect', { token: setup.token });
    setup.account = account;
    setup.storage = account.storage_enabled && (setup.images || account.storage);
    setup.stage = 'confirm';
    if (!account.subdomain) focusField('subdomain');
  } catch (e) {
    app.account.error = String(e);
  } finally {
    app.account.loading = false;
  }
}

export async function deployCommunity() {
  const account = setup.account;
  if (app.account.loading || !account) return;
  const subdomain = setup.subdomain.trim().toLowerCase();
  if (!account.subdomain && !/^[a-z0-9](?:[a-z0-9-]{1,61}[a-z0-9])$/.test(subdomain)) {
    app.account.error = 'Escolha um nome para o endereço: de 3 a 63 letras minúsculas, números ou hífens.';
    return;
  }
  app.account.loading = true;
  app.account.error = null;
  setup.working = true;
  setup.step = 'account';
  try {
    const options = { token: setup.token, subdomain: account.subdomain ? null : subdomain, storage: setup.storage, klipy_key: setup.klipy.trim() || null };
    const deployed = await invoke<Deployed>('community_deploy', { options, onStep: watch() });
    const info = await invoke<{ servers: string[] }>('app_info');
    app.info.server = deployed.server;
    app.info.servers = info.servers;
    app.info.configured = true;
    app.info.picking = false;
    app.info.features = deployed.features;
    setup.token = '';
    setup.klipy = '';
    resetSetup();
    auth.owner = !deployed.claimed;
    auth.invite = deployed.claimed ? '' : deployed.bootstrap_token;
    auth.mode = deployed.claimed ? 'Login' : 'Bootstrap';
    focusField('username');
  } catch (e) {
    app.account.error = String(e);
    setup.working = false;
    setup.step = null;
  } finally {
    app.account.loading = false;
  }
}

class Admin {
  known = $state(false);
  outdated = $state(false);
  features = $state<Features>({ images: false, gifs: false, streams: false });
  klipy = $state('');
  step = $state<Step | null>(null);
  working = $state(false);
  error = $state<string | null>(null);
}

export const admin = new Admin();

export async function loadAdmin() {
  try {
    const found = await invoke<{ outdated: boolean; features: Features } | null>('community_admin');
    admin.known = found != null;
    if (found) {
      admin.outdated = found.outdated;
      admin.features = found.features;
    }
  } catch {
    admin.known = false;
  }
}

export async function updateCommunity(change: { storage?: boolean; klipyKey?: string } = {}) {
  if (admin.working) return;
  admin.working = true;
  admin.error = null;
  const channel = new Channel<Step>();
  channel.onmessage = (step) => (admin.step = step);
  try {
    const deployed = await invoke<Deployed>('community_update', { storage: change.storage ?? admin.features.images, klipyKey: change.klipyKey ?? null, onStep: channel });
    admin.features = deployed.features;
    admin.outdated = false;
    admin.klipy = '';
    app.info.features = deployed.features;
  } catch (e) {
    admin.error = String(e);
  } finally {
    admin.working = false;
    admin.step = null;
  }
}
