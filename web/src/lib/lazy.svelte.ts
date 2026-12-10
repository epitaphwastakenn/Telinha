import type { Component } from 'svelte';

export interface LazyView {
  readonly component: Component<any> | null;
  request(): void;
}

export function lazy(load: () => Promise<{ default: Component<any> }>): LazyView {
  let component = $state.raw<Component<any> | null>(null);
  let pending = false;
  return {
    get component() {
      return component;
    },
    request() {
      if (component || pending) return;
      pending = true;
      load()
        .then((m) => (component = m.default))
        .catch((e) => console.error('lazy', e))
        .finally(() => (pending = false));
    },
  };
}
