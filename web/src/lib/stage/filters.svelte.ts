import { animating } from '../anim.svelte';
import { app } from '../state.svelte';
import { DEFAULT_STREAM_FILTER, isFilterActive, normalizeFilter, type FilterPresetId, type StreamFilterConfig } from '../videoFilters';
import type { Stage } from './stage.svelte';

export class FilterStore {
  /** Stream user_id whose live Anti-HDR / image filter popover is open. */
  menuStream = $state<string | null>(null);
  menuX = $state(0);
  menuY = $state(0);

  constructor(private stage: Stage) {}

  of(userId: string): StreamFilterConfig {
    return normalizeFilter(app.settings.stream_filters?.[userId]);
  }

  set(userId: string, next: StreamFilterConfig) {
    const filters = { ...(app.settings.stream_filters ?? {}) };
    if (!isFilterActive(next) || next.preset === 'none') {
      delete filters[userId];
    } else {
      filters[userId] = { ...next };
    }
    app.settings.stream_filters = filters;
    app.saveSettings();
  }

  applyPreset(userId: string, preset: FilterPresetId, config: StreamFilterConfig) {
    this.set(userId, { ...config, preset });
  }

  reset(userId: string) {
    this.set(userId, { ...DEFAULT_STREAM_FILTER });
  }

  toggleMenu(userId: string, x: number, y: number) {
    if (this.menuStream === userId) {
      this.menuStream = null;
      return;
    }
    this.stage.volume.menu = null;
    this.stage.controls.moreMenu = null;
    this.stage.reactions.barStream = null;
    this.menuStream = userId;
    this.menuX = Math.min(Math.max(x - 148, 12), Math.max(app.layout.viewportW - 308, 12));
    this.menuY = Math.min(Math.max(y + 12, 44), Math.max(app.layout.viewportH - 370, 44));
    animating();
  }

  closeMenu() {
    this.menuStream = null;
  }
}
