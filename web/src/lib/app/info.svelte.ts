import type { Features } from './types';

export class InfoStore {
  version = $state('');
  configured = $state(true);
  server = $state<string | null>(null);
  servers = $state<string[]>([]);
  picking = $state(false);
  features = $state<Features>({ images: true, gifs: true, streams: true });
}
