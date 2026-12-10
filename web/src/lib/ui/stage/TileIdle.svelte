<!-- What a stream tile shows until its video arrives (`stream_tile`'s else branch): who is
     live, with a button to watch (or to give up connecting). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, pulseValue, useClockWhen } from '../../anim.svelte';
  import { FONT_SM, rgb, ts } from '../../theme';
  import { glowCss } from '../../style';
  import * as icons from '../../icons';
  import { hooks } from '../../friends.svelte';
  import { avatarVersion, decorationOf, stage } from '../../stage.svelte';
  import type { StreamInfo } from '../../types';
  import Btn from '../Btn.svelte';
  import DecoratedAvatar from '../DecoratedAvatar.svelte';
  import LoadingDots from '../LoadingDots.svelte';

  let { stream }: { stream: StreamInfo } = $props();
  useClockWhen(() => app.settings.motion !== 0 && (!app.settings.still_art || stage.hovered_stream === stream.user_id));
  const p = $derived(app.palette);
  const id = $derived(stream.user_id);
  const isMe = $derived(app.me() === id);
  const connecting = $derived(app.watching.has(id));
  const beat = $derived(pulseValue(clock.t, 0.6));
  const artT = $derived(app.artT(stage.hovered_stream === id, clock.t));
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
    <div class="glow" style="box-shadow:{glowCss(p.danger, 0.35, 36)};opacity:{(0.1 + beat * 0.25) / 0.35}"></div>
    <DecoratedAvatar user={id} version={avatarVersion(id)} size={72} decoration={decorationOf(id)} t={artT} />
  </div>
  <div class="who">
    <div style="font-size:{ts(16)}px;font-weight:700;color:{rgb(app.nameColorFor(id, p.elevated, p.text))}">
      {isMe ? 'Sua transmissão' : stream.display_name}
    </div>
    <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      {stream.height}p · {stream.fps} FPS{stream.audio_track != null ? ' · com áudio' : ''}
    </div>
  </div>
  {#if connecting}
    <div class="action">
      <div style="display:flex;align-items:center;gap:8px;font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}">
        <LoadingDots color={p.accent} />
        Conectando ao vídeo
      </div>
      <Btn tone="ghost" text="Cancelar" style="height:28px" onclick={() => stage.stopWatching(id)} />
    </div>
  {:else}
    <div>
      <Btn
        tone="primary"
        glyph={icons.EYE}
        text={isMe ? 'Ver prévia' : 'Assistir'}
        style="height:38px;padding:0 20px"
        onclick={() => stage.watchStream(id)}
      />
    </div>
  {/if}
</div>

<style>
  .idle {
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
  .glow {
    position: absolute;
    inset: 0;
    border-radius: 9999px;
    pointer-events: none;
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
  }
</style>
