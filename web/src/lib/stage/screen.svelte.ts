import { invoke } from '../api';
import { caps, keysOf } from '../shortcuts';
import { app } from '../state.svelte';
import { toast } from '../toasts.svelte';
import type { Stage } from './stage.svelte';

export class ScreenStore {
  hotkeysPaused = $state(false);
  private hotkeysWarned = '';

  constructor(private stage: Stage) {}

  clearAnnotations() {
    void invoke('screen_ping_clear').catch(() => {});
  }

  toggleAnnotations() {
    const on = !app.settings.show_screen_annotations;
    app.settings.show_screen_annotations = on;
    if (on) this.stage.draw.syncScreen();
    else this.clearAnnotations();
    app.saveSettings();
    toast('info', on ? 'Desenhos e GIFs ligados na sua tela.' : 'Desenhos e GIFs desligados na sua tela.');
  }

  runHotkey(id: string) {
    if (id === 'limpar-tela') this.stage.draw.clearOnSharedScreen();
    else if (id === 'anotacoes-tela') this.toggleAnnotations();
  }

  setHotkeys(bindings: [string, string][]) {
    void invoke<string[]>('hotkeys_set', { bindings }).then((failed) => {
      const taken = failed.map((id) => caps(keysOf(app.settings, id)).join('+')).join(' e ');
      if (taken && taken !== this.hotkeysWarned) toast('error', `${taken} já ${failed.length > 1 ? 'estão' : 'está'} em uso por outro programa: fora do Telinha não vai funcionar.`);
      this.hotkeysWarned = taken;
    }).catch(() => {});
  }
}
