<script lang="ts">
  import { app, streamChannelOf } from '../state.svelte';
  import { avatarVersion, stage } from '../stage.svelte';
  import { FONT, hover, motionMs, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Avatar from './Avatar.svelte';
  import Btn from './Btn.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const group = $derived(app.selected);
  const me = $derived(app.me());
  let dismissed = $state<string[]>([]);
  const streams = $derived((group ? app.room_streams[group.id] ?? [] : []).filter((s) => s.user_id !== me && !dismissed.includes(s.session_id)));
  const first = $derived(streams[0]);
  const text = $derived.by(() => {
    if (!first) return '';
    if (streams.length === 1) return `${first.display_name} está ao vivo`;
    if (streams.length === 2) return `${first.display_name} e ${streams[1].display_name} estão ao vivo`;
    return `${first.display_name} e mais ${streams.length - 1} estão ao vivo`;
  });

  function watch() {
    if (!group || !first) return;
    const channel = streamChannelOf(group, first);
    if (channel) app.chat.stream_channel[group.id] = channel;
    app.refreshStreams();
    app.showStage(true);
    stage.watchStream(first.user_id);
  }
</script>

{#if first}
  <div class="bar pop" style="border-bottom:1px solid {rgba(p.glass_border)};background:{withAlpha(p.danger, 0.1)};animation-duration:{motionMs(app.settings, 200)}ms">
    <div class="dot" style="background:{rgb(p.danger)};--glow:{withAlpha(p.danger, 0.5)}"></div>
    <div class="faces">
      {#each streams.slice(0, 3) as stream, i (stream.user_id)}
        <div style="margin-left:{i === 0 ? 0 : -8}px"><Avatar user={stream.user_id} version={avatarVersion(stream.user_id)} size={24} /></div>
      {/each}
    </div>
    <div class="truncate grow" style="font-size:{ts(FONT)}px;font-weight:600;color:{rgb(p.text)}">{text}</div>
    <Btn tone="primary" text="Assistir" style="height:28px" onclick={watch} />
    <div class="x center" role="presentation" use:tip={'Dispensar'} onclick={() => (dismissed = [...dismissed, ...streams.map((s) => s.session_id)])} style="border-radius:{rad(7)}px;--hover:{hover(p)}">
      <LineIcon name={line.X} size={14} color={rgb(p.muted)} />
    </div>
  </div>
{/if}

<style>
  .bar {
    flex-shrink: 0;
    height: 42px;
    padding: 0 12px 0 16px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .dot {
    width: 8px;
    height: 8px;
    flex-shrink: 0;
    border-radius: 9999px;
    animation: live-pulse 1.4s ease-in-out infinite;
  }
  @keyframes live-pulse {
    50% {
      box-shadow: 0 0 0 5px var(--glow);
    }
  }
  .faces {
    display: flex;
    flex-shrink: 0;
  }
  .x {
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    cursor: pointer;
  }
  .x:hover {
    background: var(--hover);
  }
</style>
