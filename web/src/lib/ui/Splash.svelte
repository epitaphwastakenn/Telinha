<!-- Startup screen while a saved session is restored (`splash.rs`): glass over the
     background, dissolving into the app once it is ready. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, easeOutCubic, pulseValue, useClock } from '../anim.svelte';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { glowCss } from '../style';

  const TIPS = [
    'Ctrl+K busca qualquer grupo em um instante.',
    'Clique duplo em uma transmissão abre a tela cheia.',
    'Arraste as bordas laterais para ajustar a largura dos painéis.',
    'Clique direito numa transmissão ajusta só o volume dela.',
    'Ctrl+Shift+S começa ou para de compartilhar sua tela.',
    'Em Configurações → Interface dá para mudar o tamanho do texto.',
    'Assistir à própria transmissão mostra uma prévia local, sem atraso.',
    'Ctrl+1 a Ctrl+9 pulam direto para seus grupos.',
    'Numa conversa privada, o botão de chat da transmissão deixa a tela ocupar o lugar do chat.',
  ];
  const seed = Math.floor((performance.timeOrigin * 1000) % 1_000_000_000);
  const tip = TIPS[seed % TIPS.length];

  useClock();
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const fade = $derived(easeOutCubic(app.splash_anim));
  const slow = $derived(t > 6);
  // While an update downloads or installs (`updater::Status`).
  const update = $derived(
    app.update_status.kind === 'downloading'
      ? { label: `ATUALIZANDO PARA V${app.update_status.version}`, fraction: app.update_status.fraction }
      : app.update_status.kind === 'installing'
        ? { label: `INSTALANDO V${app.update_status.version}`, fraction: 1 }
        : null,
  );
</script>

<div
  class="splash"
  style="opacity:{fade};background:{rgba(p.glass_base)};pointer-events:{app.splash_anim > 0.01 ? 'auto' : 'none'}"
>
  <div class="inset0" style="background:linear-gradient(180deg, {withAlpha(p.accent, 0.1)} 0%, {withAlpha(p.accent, 0)} 60%)"></div>
  <div class="rel center" style="width:120px;height:120px;margin-top:{(1 - fade) * -12}px">
    {#each [0, 1, 2] as i (i)}
      {@const angle = t * 3.2 + i * 0.55}
      {@const size = 8 - i * 2}
      <div
        class="abs"
        style="left:{60 + 46 * Math.cos(angle) - size / 2}px;top:{60 + 46 * Math.sin(angle) - size / 2}px;width:{size}px;height:{size}px;border-radius:9999px;background:{withAlpha(p.accent, 1 - i * 0.3)}"
      ></div>
    {/each}
    <div
      class="center"
      style="width:72px;height:72px;border-radius:{rad(22)}px;background:{withAlpha(p.accent, 0.1)};border:1px solid {withAlpha(p.accent, 0.3)};box-shadow:{glowCss(p.accent, 0.2 + 0.25 * pulseValue(t, 0.7), 30)}"
    >
      <img src="/brand.png" alt="" width="44" height="44" style="object-fit:contain" />
    </div>
  </div>
  {#if update}
    <div class="rel" style="margin-top:20px;font-size:{ts(FONT_SM - 1)}px;font-weight:700;color:{rgb(p.accent)}">{update.label}</div>
    <div class="rel" style="margin-top:12px;width:260px;height:6px;border-radius:9999px;background:{withAlpha(p.muted, 0.2)}">
      <div style="height:100%;width:{Math.min(Math.max(update.fraction, 0.02), 1) * 100}%;border-radius:9999px;background:{rgb(p.accent)};box-shadow:{glowCss(p.accent, 0.5, 8)}"></div>
    </div>
    <div class="rel" style="margin-top:8px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      {Math.round(update.fraction * 100)}% · o app reinicia sozinho ao terminar
    </div>
  {:else}
    <div class="rel" style="margin-top:20px;font-size:{ts(FONT_SM - 1)}px;font-weight:700;color:{rgb(p.muted)}">
      {slow ? 'AINDA CONECTANDO…' : 'CARREGANDO'}
    </div>
    <div class="rel" style="margin-top:8px;max-width:360px;text-align:center;font-size:{ts(FONT)}px;color:{rgb(p.text)}">
      {slow ? 'O servidor está demorando para responder. Verifique sua conexão.' : tip}
    </div>
  {/if}
</div>

<style>
  .splash {
    position: absolute;
    top: 40px;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 3000;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }
</style>
