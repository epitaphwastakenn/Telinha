<!-- The pictures attached in the composer, each with a way to take it out
     (`chat_pictures::attachments_strip`), and the hint over the chat while files are
     dragged onto it (`drop_hint`). Both are views of the same module: `kind="strip"` goes
     inside the composer box (above its field, after the reply bar), `kind="drop"` last in
     the chat view. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { extras, kilobytes, MAX_ATTACHMENTS } from '../chatExtras.svelte';
  import { FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { line, UPLOAD } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';

  let { kind = 'strip' }: { kind?: 'strip' | 'drop' } = $props();
  const p = $derived(app.palette);
</script>

{#if kind === 'strip'}
  {#if extras.attachments.length > 0 && !app.chat.editing}
    <div
      class="strip"
      style="border-radius:{rad(10)}px {rad(10)}px 0 0;background:{rgba(p.glass_elevated)}"
    >
      {#each extras.attachments as attachment (attachment.id)}
        {@const ready = attachment.ready}
        <div
          class="tile"
          style="border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.6)};border:1px solid {rgba(p.glass_border)}"
        >
          {#if ready}
            <img src={ready.thumb} alt="" draggable="false" />
          {:else}
            <LoadingDots color={p.muted} />
          {/if}
          <div class="label truncate" style="font-size:{ts(10.5)}px">
            {ready ? `${attachment.name} · ${kilobytes(ready.bytes)}` : 'Preparando…'}
          </div>
          <div
            class="remove"
            role="presentation"
            use:tip={'Tirar imagem'}
            onclick={(e) => {
              e.stopPropagation();
              extras.removeAttachment(attachment.id);
            }}
            style="--danger:{rgb(p.danger)}"
          >
            <LineIcon name={line.X} size={13} color="#ffffff" />
          </div>
        </div>
      {/each}
    </div>
  {/if}
{:else if extras.dropping && app.rooms.chatWritable() && app.info.features.images}
    <div
      class="drop"
      style="margin:10px;border-radius:{rad(16)}px;border:2px solid {rgb(p.accent)};background:{withAlpha(p.base, 0.82)}"
    >
      <div style="color:{rgb(p.accent)};display:flex"><Icon glyph={UPLOAD} size={36} /></div>
      <div style="font-size:{ts(18)}px;font-weight:600;color:{rgb(p.text)}">Solte para mandar</div>
      <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
        Até {MAX_ATTACHMENTS} imagens; elas são comprimidas antes de ir.
      </div>
    </div>
{/if}

<style>
  .strip {
    margin-bottom: -6px;
    padding: 10px 12px 16px;
    display: flex;
    gap: 12px;
  }
  .tile {
    position: relative;
    width: 112px;
    height: 112px;
    flex-shrink: 0;
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .tile img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .label {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    padding: 4px 8px;
    background: rgba(0, 0, 0, 0.55);
    color: #fff;
  }
  .remove {
    position: absolute;
    top: 5px;
    right: 5px;
    width: 24px;
    height: 24px;
    border-radius: var(--ctl-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: rgba(0, 0, 0, 0.6);
  }
  .remove:hover {
    background: var(--danger);
  }
  .drop {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }
</style>
