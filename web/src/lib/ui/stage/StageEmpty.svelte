<!-- The stage with nobody live (`stage`'s empty branch): a floating screen, what to do next,
     and a button to share your own. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { clock, pulseValue, useClockWhen } from '../../anim.svelte';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { glowCss, gradient } from '../../style';
  import * as icons from '../../icons';
  import { stage } from '../../stage.svelte';
  import Btn from '../Btn.svelte';
  import Icon from '../Icon.svelte';
  import LoadingDots from '../LoadingDots.svelte';

  useClockWhen(() => app.settings.motion !== 0 && !app.settings.still_art);
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const partner = $derived(app.dmPartner()?.user.display_name ?? null);
  // Your stream is starting on this very stage (not in another room or channel).
  const preparing = $derived(
    app.sharing &&
      app.sharing_group === (app.selected?.id ?? null) &&
      (app.sharing_channel == null || app.sharing_channel === app.stageChannelId()),
  );
  const locked = $derived.by(() => {
    const channel = app.currentStreamChannel();
    return channel && !app.canTalk(channel) ? channel.name : null;
  });
  const float = $derived(Math.sin(t * 1.2) * 6);
  const beat = $derived(pulseValue(t, 0.35));

  const title = $derived(
    preparing
      ? 'Preparando sua transmissão'
      : app.mobile
        ? 'Ninguém ao vivo agora'
        : partner
          ? `Transmita só para ${partner}`
          : locked
            ? 'Só alguns cargos transmitem aqui'
            : 'A próxima tela pode ser a sua',
  );
  const text = $derived(
    preparing
      ? 'Seu vídeo aparecerá aqui em instantes.'
      : partner && !app.mobile
        ? `Esta conversa é privada: só ${partner} pode assistir ao que você compartilhar aqui. Se ${partner} transmitir para você, a tela aparece neste lugar.`
        : locked
          ? `Em ${locked}, só alguns cargos compartilham a tela. Quando alguém deles entrar ao vivo, você ouvirá um aviso e poderá assistir.`
          : app.mobile
            ? 'Quando alguém entrar ao vivo, você ouvirá um aviso e poderá assistir aqui.'
            : 'Compartilhe uma tela com o grupo ou espere alguém começar. Quando alguém entrar ao vivo, você ouvirá um aviso.',
  );
</script>

{#snippet kbd(text: string)}
  <div
    style="padding:0 6px;height:20px;display:flex;align-items:center;border-radius:{rad(5)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};border-bottom-width:2px;font-size:{ts(10.5)}px;font-weight:600;color:{rgb(p.muted)}"
  >
    {text}
  </div>
{/snippet}

<div class="empty">
  <div
    style="position:relative;transform:translate3d(0,{float}px,0);width:104px;height:104px;border-radius:{rad(28)}px;display:flex;align-items:center;justify-content:center;background:{gradient(145, withAlpha(p.accent, 0.28), 0, withAlpha(p.accent, 0.06), 1, 104, 104)};border:1px solid {withAlpha(p.accent, 0.35)};color:{rgb(p.accent)}"
  >
    <div class="glow" style="border-radius:inherit;box-shadow:{glowCss(p.accent, 0.4, 44)};opacity:{0.5 + beat * 0.5}"></div>
    {#if preparing}
      <LoadingDots color={p.accent} />
    {:else}
      <Icon glyph={icons.SCREEN} size={42} />
    {/if}
  </div>
  <div style="margin-top:20px;font-weight:700;font-size:{ts(22)}px;color:{rgb(p.text)}">{title}</div>
  <div style="margin-top:8px;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">{text}</div>
  <!-- A phone cannot share its screen (yet): no button, no shortcut. -->
  {#if !app.sharing && locked == null && !app.mobile}
    <Btn
      tone="primary"
      glyph={icons.SCREEN}
      text="Compartilhar minha tela"
      style="margin-top:20px;height:40px;padding:0 20px"
      onclick={() => stage.toggleShare()}
    />
    <div style="margin-top:12px;display:flex;align-items:center;gap:4px;font-size:{ts(FONT_SM - 1)}px;color:{rgb(p.muted)}">
      ou pressione
      {@render kbd('Ctrl')}
      {@render kbd('Shift')}
      {@render kbd('S')}
    </div>
  {/if}
</div>

<style>
  .glow {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .empty {
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 16px;
    max-width: 440px;
  }
</style>
