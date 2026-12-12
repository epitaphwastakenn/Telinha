<!-- The title bar (`widgets::titlebar`): where you are, the quick search, and the
     window buttons. Same surface as the group rail below it. -->
<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { app, isDm } from '../state.svelte';
  import { railBg, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import * as icons from '../icons';
  import { line } from '../icons';
  import Ambilight from './Ambilight.svelte';
  import Icon from './Icon.svelte';
  import LiveBadge from './LiveBadge.svelte';
  import Badge from './Badge.svelte';
  import LineIcon from './LineIcon.svelte';
  import { inbox } from '../inbox.svelte';
  import { quickSwitcher } from '../quickSwitcher.svelte';
  import { shown } from '../shortcuts';
  import { tip } from '../tooltip.svelte';

  let { subtitle, live, scrim, cinema = false }: { subtitle: string | null; live: boolean; scrim: number; cinema?: boolean } = $props();
  const p = $derived(app.palette);
  const win = getCurrentWindow();
  const place = $derived.by(() => {
    const group = app.rooms.selected;
    if (!group || isDm(group)) return null;
    if (app.rooms.stageView) return app.rooms.currentStreamChannel()?.name ?? null;
    const channel = app.rooms.currentTextChannel();
    return channel ? `# ${channel.name}` : null;
  });
  const searchKeys = $derived(shown(app.settings, 'buscar'));
</script>

<div class="bar rel noshrink" class:cinema style="background:{cinema ? '#000000' : railBg(p)};border-bottom:1px solid {cinema ? 'transparent' : rgba(p.glass_border)}">
  <Ambilight behind />
  <div class="side drag" data-tauri-drag-region>
    <img src="/brand.png" alt="" width="20" height="20" style="object-fit:contain;flex-shrink:0;pointer-events:none" />
    {#if subtitle}
      <div class="truncate" style="font-size:{ts(12)}px;font-weight:{place ? 400 : 600};color:{rgb(place ? p.muted : p.text)};pointer-events:none">{subtitle}</div>
      {#if place}
        <div style="font-size:{ts(12)}px;color:{rgb(p.muted)};opacity:0.6;pointer-events:none">/</div>
        <div class="truncate" style="font-size:{ts(12)}px;font-weight:600;color:{rgb(p.text)};pointer-events:none">{place}</div>
      {/if}
    {:else}
      <div style="font-weight:600;font-size:{ts(13)}px;color:{rgb(p.text)};pointer-events:none">Telinha</div>
    {/if}
    {#if live}
      <LiveBadge label="TRANSMITINDO" />
    {/if}
  </div>
  {#if app.account.user && app.layout.viewportW >= 860}
    <div
      class="find"
      role="presentation"
      onclick={() => quickSwitcher.show()}
      style="border-radius:{rad(8)}px;border:1px solid {rgba(p.glass_border)};background:{withAlpha(p.base, 0.4)};font-size:{ts(12)}px;color:{rgb(p.muted)};--text:{rgb(p.text)}"
    >
      <LineIcon name={line.SEARCH} size={13} />
      <div class="truncate grow">Buscar ou ir para…</div>
      {#if searchKeys}<div class="noshrink" style="font-size:{ts(10.5)}px;opacity:0.8">{searchKeys}</div>{/if}
    </div>
  {/if}
  <div class="side">
    <div class="drag grow" data-tauri-drag-region></div>
    {#if app.account.user}
      <button class="win inbox-button" use:tip={{ text: 'Caixa de entrada', keys: shown(app.settings, 'caixa') }} style="--fg:{rgb(inbox.open ? p.text : p.muted)};--hover-bg:{rgba(p.glass_elevated)};--hover-fg:{rgb(p.text)}" onclick={() => inbox.toggle()}>
        <LineIcon name={line.INBOX} size={17} />
        {#if inbox.unread > 0}<div class="count"><Badge count={inbox.unread} /></div>{/if}
      </button>
    {/if}
    <button class="win" style="--fg:{rgb(p.muted)};--hover-bg:{rgba(p.glass_elevated)};--hover-fg:{rgb(p.text)}" onclick={() => win.minimize()}>
      <Icon glyph={icons.CHROME_MIN} size={10} />
    </button>
    <button class="win" style="--fg:{rgb(p.muted)};--hover-bg:{rgba(p.glass_elevated)};--hover-fg:{rgb(p.text)}" onclick={() => win.toggleMaximize()}>
      <Icon glyph={app.window.maximized ? icons.CHROME_RESTORE : icons.CHROME_MAX} size={10} />
    </button>
    <button class="win" style="--fg:{rgb(p.muted)};--hover-bg:#c42b1c;--hover-fg:#ffffff" onclick={() => win.close()}>
      <Icon glyph={icons.CHROME_CLOSE} size={10} />
    </button>
  </div>
  {#if scrim > 0.001}
    <div class="inset0" style="background:{withAlpha(0, scrim)};pointer-events:none"></div>
  {/if}
</div>

<style>
  .bar {
    isolation: isolate;
    height: 38px;
    width: 100%;
    display: flex;
    align-items: center;
    transition: background-color 0.32s var(--ease);
  }
  .bar.cinema > :global(*) {
    opacity: 0.22;
    transition: opacity 0.2s var(--ease);
  }
  .bar.cinema:hover > :global(*) {
    opacity: 1;
  }
  .side {
    flex: 1 1 0%;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
  }
  .drag {
    height: 100%;
    min-width: 0;
  }
  .side.drag {
    padding: 0 12px;
    gap: 8px;
  }
  .find {
    width: min(340px, 30vw);
    height: 26px;
    flex-shrink: 0;
    padding: 0 9px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    transition: color var(--hover-time) var(--ease);
  }
  .find:hover {
    color: var(--text) !important;
  }
  .win {
    width: 46px;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg);
    flex-shrink: 0;
  }
  .win:hover {
    background: var(--hover-bg);
    color: var(--hover-fg);
  }
  .inbox-button {
    position: relative;
  }
  .count {
    position: absolute;
    top: 3px;
    right: 5px;
  }
</style>
