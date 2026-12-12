import { Channel as IpcChannel } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { animating } from '../anim.svelte';
import { invoke } from '../api';
import type { App } from './app.svelte';
import { quietUpdateEvery } from './constants';
import type { UpdateInstall, UpdateOffer, UpdateStatus } from './types';

export class UpdateStore {
  /** The update check, as the splash shows it (`updater::Status`). */
  status = $state<UpdateStatus>({ kind: 'checking' });
  offer = $state<UpdateOffer | null>(null);
  install = $state<UpdateInstall>({ kind: 'idle' });
  /** The version the updater came from, when it just installed this one. */
  updatedFrom: string | null = null;
  private lastCheck = Date.now();

  constructor(private app: App) {}

  downloading(): boolean {
    return this.status.kind === 'downloading' || this.status.kind === 'installing';
  }

  async quietCheck() {
    if (Date.now() - this.lastCheck < quietUpdateEvery || this.app.rooms.sharing || this.app.rooms.watching.size > 0) return;
    if (await getCurrentWindow().isVisible().catch(() => true)) return;
    this.lastCheck = Date.now();
    const events = new IpcChannel<{ kind: string }>();
    void invoke('update_check', { onEvent: events }).catch(() => {});
  }

  /** Starts the update check (`updater::start`): a newer release downloads under the
   * splash, then the app restarts into it. */
  check() {
    void invoke<string | null>('updated_from').then((from) => (this.updatedFrom = from));
    const events = new IpcChannel<
      { kind: 'idle' } | { kind: 'available'; version: string; notes: string } | { kind: 'downloading'; version: string; fraction: number } | { kind: 'installing'; version: string } | { kind: 'failed'; error: string }
    >();
    events.onmessage = (event) => {
      if (event.kind === 'available') {
        this.offer = { version: event.version, notes: event.notes };
        this.status = { kind: 'settled' };
      } else if (event.kind === 'downloading') this.status = { kind: 'downloading', version: event.version, fraction: event.fraction };
      else if (event.kind === 'installing') this.status = { kind: 'installing', version: event.version };
      else {
        if (event.kind === 'failed') console.error('[Atualização]', event.error);
        this.status = { kind: 'settled' };
      }
      animating();
    };
    void invoke('update_check', { onEvent: events }).catch(() => (this.status = { kind: 'settled' }));
  }

  installUpdate() {
    if (this.install.kind === 'downloading') return;
    this.install = { kind: 'downloading', fraction: 0 };
    const events = new IpcChannel<{ kind: 'idle' } | { kind: 'downloading'; fraction: number } | { kind: 'installing' } | { kind: 'failed'; error: string }>();
    events.onmessage = (event) => {
      if (event.kind === 'downloading') this.install = { kind: 'downloading', fraction: event.fraction };
      else if (event.kind === 'installing') this.install = { kind: 'opened' };
      else if (event.kind === 'failed') this.install = { kind: 'failed', error: event.error };
      else this.offer = null;
    };
    void invoke('update_install', { onEvent: events }).catch((e) => (this.install = { kind: 'failed', error: String(e) }));
  }

  dismiss() {
    if (this.install.kind === 'downloading') return;
    this.offer = null;
    this.install = { kind: 'idle' };
  }
}
