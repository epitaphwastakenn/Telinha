<!-- Startup screen while a saved session is restored (`splash.rs`): glass over the
     background, dissolving into the app once it is ready. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, easeOutCubic, useClock } from '../anim.svelte';
  import { FONT, FONT_SM, rgb, rgba, ts, withAlpha } from '../theme';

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
  const phoneTips = [
    'Deslize para a direita para ver seus grupos e canais.',
    'Toque duas vezes numa transmissão para abrir a tela cheia.',
    'Use dois dedos para dar zoom numa transmissão.',
    'Segure o dedo numa mensagem para responder, copiar e mais.',
    'Em Configurações → Interface dá para mudar o tamanho do texto.',
  ];
  const seed = Math.floor((performance.timeOrigin * 1000) % 1_000_000_000);
  const tips = $derived(app.layout.mobile ? phoneTips : TIPS);
  const tip = $derived(tips[seed % tips.length]);

  useClock();
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const fade = $derived(easeOutCubic(app.boot.splashAnim));
  const slow = $derived(t > 6);
  // While an update downloads or installs (`updater::Status`).
  const update = $derived(
    app.updates.status.kind === 'downloading'
      ? { label: `Atualizando para v${app.updates.status.version}`, fraction: app.updates.status.fraction }
      : app.updates.status.kind === 'installing'
        ? { label: `Instalando v${app.updates.status.version}`, fraction: 1 }
        : null,
  );
</script>

<div
  class="splash"
  style="opacity:{fade};background:{rgba(p.glass_base)};pointer-events:{app.boot.splashAnim > 0.01 ? 'auto' : 'none'}"
>
  <div class="rel center" style="width:120px;height:120px;margin-top:{(1 - fade) * -12}px">
    {#each [0, 1, 2] as i (i)}
      {@const angle = t * 3.2 + i * 0.55}
      {@const size = 8 - i * 2}
      <div
        class="abs"
        style="left:{60 + 46 * Math.cos(angle) - size / 2}px;top:{60 + 46 * Math.sin(angle) - size / 2}px;width:{size}px;height:{size}px;border-radius:9999px;background:{withAlpha(p.accent, 1 - i * 0.3)}"
      ></div>
    {/each}
    <img src="/brand.png" alt="" width="48" height="48" style="object-fit:contain" />
  </div>
  {#if update}
    <div class="rel" style="margin-top:20px;font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(p.accent)}">{update.label}</div>
    <div class="rel" style="margin-top:12px;width:260px;height:6px;border-radius:9999px;background:{withAlpha(p.muted, 0.2)}">
      <div style="height:100%;width:{Math.min(Math.max(update.fraction, 0.02), 1) * 100}%;border-radius:9999px;background:{rgb(p.accent)}"></div>
    </div>
    <div class="rel" style="margin-top:8px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      {Math.round(update.fraction * 100)}% · o app reinicia sozinho ao terminar
    </div>
  {:else}
    <div class="rel" style="margin-top:20px;font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(p.muted)}">
      {slow ? 'Ainda conectando…' : 'Carregando'}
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
