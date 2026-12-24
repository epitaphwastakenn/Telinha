<!-- What a stream tile shows until its video arrives (`stream_tile`'s else branch): who is
     live, with a button to watch (or to give up connecting). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, useClockWhen } from '../../anim.svelte';
  import { FONT_SM, rgb, ts, type Palette } from '../../theme';
  import * as icons from '../../icons';
  import { hooks } from '../../friends.svelte';
  import { avatarVersion, decorationOf, fontOf, stage } from '../../stage.svelte';
  import { nameStyle } from '../../fonts';
  import type { StreamInfo } from '../../types';
  import Btn from '../Btn.svelte';
  import DecoratedAvatar from '../DecoratedAvatar.svelte';
  import LoadingDots from '../LoadingDots.svelte';

  let { stream, covered = false, palette = null }: { stream: StreamInfo; covered?: boolean; palette?: Palette | null } = $props();
  useClockWhen(() => app.settings.motion !== 0 && (!app.settings.still_art || stage.tiles.hovered === stream.user_id));
  const p = $derived(palette ?? app.palette);
  const id = $derived(stream.user_id);
  const isMe = $derived(app.account.me() === id);
  const connecting = $derived(app.rooms.watching.has(id));
  const artT = $derived(app.motion.artT(stage.tiles.hovered === id, clock.t));
</script>

<div class="idle">
  <div
    class="avatar pointer"
    role="presentation"
    onclick={(e) => {
      e.stopPropagation();
      hooks.openProfileCard(id, e.clientX, e.clientY);
    }}
  >
    <DecoratedAvatar user={id} version={avatarVersion(id)} size={72} decoration={decorationOf(id)} t={artT} />
  </div>
  <div class="who">
    <div style="{isMe ? `font-size:${ts(16)}px;` : nameStyle(fontOf(id), 16)}font-weight:600;color:{rgb(app.account.nameColorFor(id, p.elevated, p.text))};{palette ? '--name-fx-shade:0%' : ''}">
      {isMe ? (stream.camera_only ? 'Sua câmera' : 'Sua transmissão') : stream.display_name}
    </div>
    <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      {stream.camera_only ? 'Câmera ao vivo' : `${Math.min(stream.width, stream.height)}p · ${stream.fps} FPS${stream.audio_track != null ? ' · com áudio' : ''}`}
    </div>
  </div>
  {#if connecting}
    <div class="action" class:covered>
      <div style="display:flex;align-items:center;gap:8px;font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}">
        <LoadingDots color={p.accent} />
        Conectando ao vídeo
      </div>
      <Btn tone="ghost" text="Cancelar" style="height:28px" onclick={() => stage.watch.stop(id)} />
    </div>
  {:else if !(isMe && app.layout.mobile && !stream.camera_only)}
    <div>
      <Btn
        tone="primary"
        glyph={icons.EYE}
        text={isMe ? 'Ver prévia' : 'Assistir'}
        style="height:36px;padding:0 16px"
        onclick={() => stage.watch.start(id)}
      />
    </div>
  {/if}
</div>

<style>
  .idle {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 16px;
  }
  .avatar {
    position: relative;
    border-radius: 9999px;
  }
  .who {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
  }
  .action {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    transition: opacity 0.25s;
  }
  .action.covered {
    opacity: 0;
    pointer-events: none;
  }
</style>
