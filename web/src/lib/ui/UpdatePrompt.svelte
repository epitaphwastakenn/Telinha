<script lang="ts">
  import { app } from '../state.svelte';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import * as icons from '../icons';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';

  const p = $derived(app.palette);
  const offer = $derived(app.update_offer!);
  const install = $derived(app.update_install);
  const busy = $derived(install.kind === 'downloading');
</script>

<div class="overlay" style="background:{withAlpha(0, 0.7)}">
  <div class="panel" style="border-radius:{rad(18)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};color:{rgb(p.text)}">
    <div class="center" style="width:48px;height:48px;border-radius:{rad(14)}px;background:{withAlpha(p.accent, 0.15)};color:{rgb(p.accent)}">
      <Icon glyph={icons.DOWNLOAD} size={22} />
    </div>
    <div>
      <div style="font-size:{ts(20)}px;font-weight:700">Telinha {offer.version} disponível</div>
      <div style="margin-top:4px;font-size:{ts(FONT)}px;line-height:1.45;color:{rgb(p.muted)}">
        {offer.notes || 'Há uma versão nova do Telinha.'}
      </div>
    </div>
    {#if install.kind === 'downloading'}
      <div>
        <div class="track" style="background:{rgba(p.glass_border)}">
          <div style="width:{Math.round(install.fraction * 100)}%;height:100%;border-radius:999px;background:{rgb(p.accent)}"></div>
        </div>
        <div style="margin-top:6px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Baixando… {Math.round(install.fraction * 100)}%</div>
      </div>
    {:else if install.kind === 'opened'}
      <div style="font-size:{ts(FONT_SM + 0.5)}px;line-height:1.45;color:{rgb(p.muted)}">
        O Android abriu o instalador. Toque em Atualizar para concluir. Se ele pedir, permita que o Telinha instale apps.
      </div>
    {:else if install.kind === 'failed'}
      <div style="font-size:{ts(FONT_SM + 0.5)}px;line-height:1.45;color:{rgb(p.danger)}">{install.error}</div>
    {:else}
      <div style="font-size:{ts(FONT_SM + 0.5)}px;line-height:1.45;color:{rgb(p.muted)}">
        O Telinha baixa a atualização e o Android pede a sua confirmação para instalar. Sua conta e suas conversas continuam como estão.
      </div>
    {/if}
    {#if !busy}
      <div style="display:flex;gap:8px">
        <Btn tone="primary" glyph={icons.DOWNLOAD} text={install.kind === 'idle' ? 'Atualizar' : install.kind === 'opened' ? 'Abrir de novo' : 'Tentar de novo'} onclick={() => app.installUpdate()} style="flex:1 1 0%" />
        <Btn tone="secondary" text="Depois" onclick={() => app.dismissUpdate()} style="flex:1 1 0%" />
      </div>
    {/if}
  </div>
</div>

<style>
  .overlay {
    position: absolute;
    inset: 0;
    z-index: 1900;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .panel {
    width: 440px;
    max-width: 100%;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .track {
    height: 6px;
    border-radius: 999px;
    overflow: hidden;
  }
</style>
