<!-- The stage with nobody live (`stage`'s empty branch): a floating screen, what to do next,
     and a button to share your own. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT, FONT_SM, rad, readableName, rgb, rgba, ts } from '../../theme';
  import * as icons from '../../icons';
  import { line } from '../../icons';
  import { stage } from '../../stage.svelte';
  import Btn from '../Btn.svelte';
  import Icon from '../Icon.svelte';
  import LineIcon from '../LineIcon.svelte';
  import LoadingDots from '../LoadingDots.svelte';

  const p = $derived(app.palette);
  const partner = $derived(app.friends.dmPartner()?.user.display_name ?? null);
  // Your stream is starting on this very stage (not in another room or channel).
  const preparing = $derived(
    app.rooms.sharing &&
      app.rooms.sharingGroup === (app.rooms.selected?.id ?? null) &&
      (app.rooms.sharingChannel == null || app.rooms.sharingChannel === app.rooms.stageChannelId()),
  );
  const locked = $derived.by(() => {
    const channel = app.rooms.currentStreamChannel();
    return channel && !app.rooms.canTalk(channel) ? channel.name : null;
  });

  const title = $derived(
    preparing
      ? 'Preparando sua transmissão'
      : partner && !app.layout.mobile
        ? `Transmita só para ${partner}`
        : locked && !app.layout.mobile
          ? 'Só alguns cargos transmitem aqui'
          : 'Ninguém ao vivo agora',
  );
  const text = $derived(
    preparing
      ? 'Seu vídeo aparece aqui em instantes'
      : partner && !app.layout.mobile
        ? `Esta conversa é privada: só ${partner} pode assistir ao que você compartilhar aqui. Se ${partner} transmitir para você, a tela aparece neste lugar.`
        : locked
          ? `Em ${locked}, só alguns cargos compartilham a tela. Quando alguém deles entrar ao vivo, você ouvirá um aviso e poderá assistir.`
          : app.layout.mobile
            ? `Quando alguém entrar ao vivo, você ouvirá um aviso e poderá assistir aqui.${app.info.features.camera ? ' Você também pode ligar a sua câmera.' : ''}`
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
  <div class="center" style="height:32px;color:{rgb(p.muted)}">
    {#if preparing}
      <LoadingDots color={p.accent} />
    {:else}
      <Icon glyph={icons.SCREEN} size={28} />
    {/if}
  </div>
  <div style="margin-top:16px;font-weight:600;font-size:{ts(18)}px;color:{rgb(p.text)}">{title}</div>
  <div style="margin-top:8px;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">{text}</div>
  <!-- A phone cannot share its screen (yet): no button, no shortcut. -->
  {#if !app.rooms.sharing && locked == null && !app.layout.mobile}
    <Btn
      tone="primary"
      glyph={icons.SCREEN}
      text="Compartilhar minha tela"
      style="margin-top:20px;height:36px;padding:0 16px"
      onclick={() => stage.share.toggle()}
    />
    <div style="margin-top:12px;display:flex;align-items:center;gap:4px;font-size:{ts(FONT_SM - 1)}px;color:{rgb(p.muted)}">
      ou pressione
      {@render kbd('Ctrl')}
      {@render kbd('Shift')}
      {@render kbd('S')}
    </div>
  {/if}
  {#if app.info.features.camera && !app.rooms.sharing && locked == null && !stage.camera.on}
    <Btn tone={app.layout.mobile ? 'primary' : 'secondary'} style="margin-top:{app.layout.mobile ? 20 : 12}px;height:36px;padding:0 16px" onclick={() => stage.camera.toggle()}>
      <LineIcon name={line.VIDEO} size={15} color={app.layout.mobile ? rgb(readableName(0xffffff, p.accent)) : rgb(p.text)} />
      {stage.camera.starting ? 'Ligando a câmera…' : 'Ligar minha câmera'}
    </Btn>
  {/if}
</div>

<style>
  .empty {
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 16px;
    max-width: 440px;
  }
</style>
