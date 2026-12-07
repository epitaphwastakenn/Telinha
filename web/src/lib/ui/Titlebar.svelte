<!-- The title bar (`widgets::titlebar`): the app's name and where you are, and the
     window buttons. Same surface as the group rail below it, with no line between them. -->
<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { app } from '../state.svelte';
  import { railBg, rgb, rgba, ts, withAlpha } from '../theme';
  import * as icons from '../icons';
  import { line } from '../icons';
  import Icon from './Icon.svelte';
  import LiveBadge from './LiveBadge.svelte';
  import Badge from './Badge.svelte';
  import LineIcon from './LineIcon.svelte';
  import { inbox } from '../inbox.svelte';
  import { shown } from '../shortcuts';
  import { tip } from '../tooltip.svelte';

  let { subtitle, live, scrim, cinema = false }: { subtitle: string | null; live: boolean; scrim: number; cinema?: boolean } = $props();
  const p = $derived(app.palette);
  const win = getCurrentWindow();
</script>

<div class="bar rel noshrink" class:cinema style="background:{cinema ? '#000000' : railBg(p)}">
  <div class="drag" data-tauri-drag-region>
    <img src="/brand.png" alt="" width="20" height="20" style="object-fit:contain;flex-shrink:0;pointer-events:none" />
    <div style="font-weight:600;font-size:{ts(13)}px;color:{rgb(p.text)};pointer-events:none">Telinha</div>
    {#if subtitle}
      <div style="color:{rgba(p.glass_border)};pointer-events:none">/</div>
      <div class="truncate" style="font-size:{ts(12)}px;color:{rgb(p.muted)};pointer-events:none">{subtitle}</div>
    {/if}
    {#if live}
      <LiveBadge label="TRANSMITINDO" />
    {/if}
  </div>
  {#if app.user}
    <button class="win inbox-button" use:tip={{ text: 'Caixa de entrada', keys: shown(app.settings, 'caixa') }} style="--fg:{rgb(inbox.open ? p.accent : p.muted)};--hover-bg:{rgba(p.glass_elevated)};--hover-fg:{rgb(p.text)}" onclick={() => inbox.toggle()}>
      <LineIcon name={line.INBOX} size={17} />
      {#if inbox.unread > 0}<div class="count"><Badge count={inbox.unread} /></div>{/if}
    </button>
  {/if}
  <button class="win" style="--fg:{rgb(p.muted)};--hover-bg:{rgba(p.glass_elevated)};--hover-fg:{rgb(p.text)}" onclick={() => win.minimize()}>
    <Icon glyph={icons.CHROME_MIN} size={10} />
  </button>
  <button class="win" style="--fg:{rgb(p.muted)};--hover-bg:{rgba(p.glass_elevated)};--hover-fg:{rgb(p.text)}" onclick={() => win.toggleMaximize()}>
    <Icon glyph={app.maximized ? icons.CHROME_RESTORE : icons.CHROME_MAX} size={10} />
  </button>
  <button class="win" style="--fg:{rgb(p.muted)};--hover-bg:#c42b1c;--hover-fg:#ffffff" onclick={() => win.close()}>
    <Icon glyph={icons.CHROME_CLOSE} size={10} />
  </button>
  {#if scrim > 0.001}
    <div class="inset0" style="background:{withAlpha(0, scrim)};pointer-events:none"></div>
  {/if}
</div>

<style>
  .bar {
    height: 40px;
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
  .drag {
    flex: 1 1 0%;
    min-width: 0;
    height: 100%;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 8px;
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
