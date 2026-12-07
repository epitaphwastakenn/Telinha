<!-- The share-screen dialog (`share::share_modal`): the screens with their pictures, the
     sound and picture quality, and the start button. Mount it in the room layout, after
     the main area (`room_view`'s `share_modal`), when a group or conversation is open. -->
<script lang="ts">
  import { snap } from '../snap';
  let snapShift = $state('0px 0px');
  import { app } from '../state.svelte';
  import { easeOutQuint } from '../anim.svelte';
  import { active, FONT_MD, FONT_SM, hover, hoverBorder, rad, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss, glowCss } from '../style';
  import * as icons from '../icons';
  import {
    AUDIO_ALL_APPS,
    AUDIO_DESKTOP,
    AUDIO_NONE,
    AUDIO_SELECTED,
    RATES,
    RES,
    stage,
  } from '../stage.svelte';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import Dropdown from './stage/Dropdown.svelte';

  const p = $derived(app.palette);
  const anim = $derived(app.share_modal_anim);
  const eased = $derived(easeOutQuint(anim));
  const selected = $derived(stage.selectedMonitor());
  const audioCount = $derived(stage.audioCount());
  const mode = $derived(stage.share_audio_mode);
  const ready = $derived(stage.shareReady());
  const audio = $derived(
    mode === AUDIO_NONE
      ? 'Sem áudio'
      : mode === AUDIO_DESKTOP
        ? 'Som dos aplicativos'
        : audioCount === 0
          ? 'Nenhum app com áudio selecionado'
          : `Áudio de ${audioCount} app(s)`,
  );
  const partner = $derived(app.dmPartner());
  const liveEditing = $derived(app.sharing);
  const subtitle = $derived(
    liveEditing
      ? 'Troque tela, nitidez, FPS ou áudio sem derrubar sua transmissão'
      : partner
        ? `Só para ${partner.user.display_name} · ninguém mais pode assistir`
        : `Para o grupo ${app.selected?.name ?? ''}`,
  );
  const selectedPreview = $derived(selected ? stage.share_previews[selected[1].handle] : undefined);
  const modes: [number, string, string][] = [
    [AUDIO_NONE, 'Sem áudio', 'Compartilha apenas a imagem da tela.'],
    [AUDIO_DESKTOP, 'Todos os apps', 'Inclui novos apps com som. Discord e Telinha ficam de fora.'],
    [AUDIO_SELECTED, 'Escolher apps', 'Você marca exatamente quais apps terão áudio.'],
    [AUDIO_ALL_APPS, 'Tocando agora', 'Usa a lista de apps tocando no momento da atualização.'],
  ];
  const resolutionHints = [
    'Uso mínimo de internet; menos detalhes.',
    'Mais leve para conexões limitadas.',
    'Bom equilíbrio entre nitidez e uso de internet.',
    'Mais detalhes para textos e vídeos.',
    'Máximo de detalhes; exige mais da conexão.',
  ];
  const rateHints = [
    'Para apresentações e telas com pouco movimento.',
    'Boa fluidez para o uso diário.',
    'Movimento mais suave; usa mais recursos.',
  ];
  const description = $derived(modes.find(([m]) => m === mode)?.[2] ?? '');

  $effect(() => {
    if (!app.share_open) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Enter' || (e.target as HTMLElement | null)?.closest?.('input, textarea')) return;
      if (!stage.shareReady()) return;
      e.preventDefault();
      e.stopPropagation();
      if (app.sharing) stage.applyLiveShareModal();
      else stage.startShare();
    };
    addEventListener('keydown', key, true);
    return () => removeEventListener('keydown', key, true);
  });
  const isSelected = $derived(mode === AUDIO_SELECTED);
  const apps = $derived(stage.share_audio_apps.filter((a) => isSelected || a.playing));
</script>

{#snippet section(label: string, style: string = '')}
  <div style="font-size:{ts(FONT_SM - 1)}px;font-weight:700;color:{rgb(p.muted)};{style}">{label}</div>
{/snippet}

{#snippet banner(text: string)}
  <div
    style="padding:8px 12px;border-radius:{rad(12)}px;display:flex;align-items:center;gap:8px;background:{withAlpha(p.accent, 0.1)};border:1px solid {withAlpha(p.accent, 0.45)}"
  >
    <div style="color:{rgb(p.accent)}"><Icon glyph={icons.INFO} size={14} /></div>
    <div style="flex:1 1 0%;font-size:{ts(FONT_MD - 1)}px;color:{rgb(p.text)}">{text}</div>
  </div>
{/snippet}

{#snippet choice(title: string, on: boolean, pick: () => void)}
  <div
    class="choice pointer"
    role="button"
    tabindex="-1"
    onkeydown={() => {}}
    onclick={pick}
    style="border-radius:{rad(9)}px;border:1px solid {on ? rgb(p.accent) : rgba(p.glass_border)};background:{on ? active(p) : rgba(p.glass_elevated)};--hover-border:{hoverBorder(p)}"
  >
    <div style="width:16px;height:16px;flex-shrink:0;border-radius:9999px;border:1px solid {rgb(on ? p.accent : p.muted)};display:flex;align-items:center;justify-content:center">
      {#if on}<div style="width:8px;height:8px;border-radius:9999px;background:{rgb(p.text)}"></div>{/if}
    </div>
    <div style="flex:1 1 0%;min-width:0;font-size:{ts(13)}px;font-weight:600">{title}</div>
  </div>
{/snippet}

{#if anim > 0.01}
  <div class="wrap" role="presentation" style="pointer-events:{app.share_open ? 'auto' : 'none'}" onmousedown={(e) => app.share_open && e.button === 0 && stage.closeShare()}>
    <!-- The app behind, dimmed and softly blurred on the GPU compositor. -->
    <div class="scrim" style="background:{withAlpha(0, 0.36 * anim)};opacity:{eased};backdrop-filter:blur(7px);-webkit-backdrop-filter:blur(7px)"></div>
    <div
      class="modal"
      use:snap={{ moves: eased, set: (t) => (snapShift = t) }}
      role="dialog"
      tabindex="-1"
      onmousedown={(e) => e.stopPropagation()}
      style="translate:{snapShift};transform:translate3d(0, {(1 - eased) * 20}px, 0) scale({0.97 + 0.03 * eased});border-radius:{rad(18)}px;background:{withAlpha(p.panel, 0.64)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.2)};color:{rgb(p.text)};opacity:{eased};backdrop-filter:blur(28px);-webkit-backdrop-filter:blur(28px);will-change:transform,opacity"
    >
      <div class="head" style="border-bottom:1px solid {rgba(p.glass_border)}">
        <div
          style="width:42px;height:42px;border-radius:{rad(12)}px;background:{hover(p)};border:1px solid {withAlpha(p.accent, 0.3)};color:{rgb(p.accent)};display:flex;align-items:center;justify-content:center"
        >
          <Icon glyph={icons.SCREEN} size={19} />
        </div>
        <div style="flex:1 1 0%;min-width:0">
          <div style="font-size:{ts(20)}px;font-weight:700">{liveEditing ? 'Ajustar transmissão ao vivo' : 'Compartilhar tela'}</div>
          <div class="truncate" style="margin-top:4px;font-size:{ts(13)}px;color:{rgb(p.muted)}">{subtitle}</div>
        </div>
        <Btn
          tone="secondary"
          glyph={icons.REFRESH}
          text={stage.share_sources_loading ? 'Atualizando' : 'Atualizar'}
          onclick={stage.share_sources_loading ? undefined : () => stage.refreshShareSources()}
        />
        <Btn tone="ghost" glyph={icons.CLOSE} style="width:36px;padding:0" onclick={() => stage.closeShare()} />
      </div>

      <div class="middle">
        <div class="screens scroll-y">
          {@render section('1 · ESCOLHA UMA TELA')}
          <div style="font-size:{ts(13)}px;color:{rgb(p.muted)}">Tudo que aparecer nesta tela será compartilhado.</div>
          {#if stage.share_sources_loading}
            <div style="padding:16px 0;display:flex;align-items:center;gap:12px;font-size:{ts(13)}px;color:{rgb(p.muted)}">
              <LoadingDots color={p.accent} />
              Buscando telas e aplicativos
            </div>
          {:else if stage.share_error}
            {@render banner(stage.share_error)}
          {:else if stage.share_monitors.length === 0}
            {@render banner('Nenhuma tela disponível. Conecte um monitor e use Atualizar.')}
          {:else}
            <div>
              <div class="grid">
                {#each stage.share_monitors as monitor, index (monitor.handle)}
                  {@const on = monitor.handle === stage.share_monitor}
                  {@const preview = stage.share_previews[monitor.handle]}
                  <div
                    class="monitor pointer"
                    role="button"
                    tabindex="-1"
                    onkeydown={() => {}}
                    onclick={() => (stage.share_monitor = monitor.handle)}
                    style="border-radius:{rad(14)}px;border:1px solid {on ? rgb(p.accent) : rgba(p.glass_border)};background:{on ? active(p) : rgba(p.glass_elevated)};{on
                      ? `box-shadow:${glowCss(p.accent, 0.25, 16)};`
                      : ''}--hover-border:{hoverBorder(p)}"
                  >
                    <div style="display:flex;justify-content:space-between;align-items:center;padding-bottom:8px">
                      <div style="font-size:{ts(13)}px;font-weight:600">Tela {index + 1}</div>
                      <div
                        style="width:20px;height:20px;border-radius:9999px;display:flex;align-items:center;justify-content:center;border:1px solid {on ? rgb(p.accent) : rgba(p.glass_border)};{on
                          ? `background:${rgb(p.accent)};color:${rgb(readableName(0xffffff, p.accent))};`
                          : ''}"
                      >
                        {#if on}<Icon glyph={icons.CHECK} size={9} />{/if}
                      </div>
                    </div>
                    <div class="preview" style="border-radius:{rad(9)}px">
                      {#if preview && 'ok' in preview}
                        <img src={preview.ok} alt="" draggable="false" style="width:100%;height:100%;object-fit:contain" />
                      {:else if preview}
                        <div style="padding:8px;font-size:{ts(12)}px;color:#bbc3d0">Prévia indisponível</div>
                      {:else}
                        <LoadingDots color={0xbbc3d0} />
                      {/if}
                    </div>
                    <div class="truncate" style="margin-top:8px;font-size:{ts(13)}px;font-weight:500">{monitor.name}</div>
                    <div style="margin-top:4px;font-size:{ts(11)}px;color:{rgb(p.muted)}">
                      {monitor.width} × {monitor.height}{monitor.primary ? ' · Principal' : ''}
                    </div>
                  </div>
                {/each}
              </div>
            </div>
            <div style="font-size:{ts(12)}px;color:{rgb(p.muted)}">
              Prévias locais do momento da atualização. Nada é transmitido antes de iniciar.
            </div>
          {/if}
          {#if selectedPreview && 'err' in selectedPreview}
            {@render banner(`Não foi possível gerar a prévia: ${selectedPreview.err}`)}
          {/if}
        </div>

        <div class="config scroll-y" style="border-left:1px solid {rgba(p.glass_border)}">
          {@render section('2 · CONFIGURE A TRANSMISSÃO')}
          {@render section('ÁUDIO', 'margin-top:16px;margin-bottom:8px;')}
          <div style="display:flex;flex-direction:column;gap:8px">
            <div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));gap:8px">
              {#each modes as [m, title] (m)}
                {@render choice(title, mode === m, () => (stage.share_audio_mode = m))}
              {/each}
            </div>
            <div style="font-size:{ts(12)}px;color:{rgb(p.muted)}">{description}</div>
            {#if isSelected || mode === AUDIO_ALL_APPS}
              {@render section(isSelected ? 'MARQUE OS APLICATIVOS' : 'APLICATIVOS INCLUÍDOS', 'margin-top:8px;')}
              <div class="apps scroll-y">
                {#each apps as appInfo (appInfo.name)}
                  {@const on = !isSelected || stage.share_audio_selected.includes(appInfo.name)}
                  <div
                    class="app"
                    class:pick={isSelected}
                    role="button"
                    tabindex="-1"
                    onkeydown={() => {}}
                    onclick={isSelected ? () => stage.toggleAudioApp(appInfo.name) : undefined}
                    style="border-radius:{rad(9)}px;background:{on ? active(p) : rgba(p.glass_elevated)};--hover-bg:{hover(p)}"
                  >
                    <div
                      style="width:18px;height:18px;flex-shrink:0;border-radius:{rad(3)}px;border:1px solid {rgb(p.muted)};display:flex;align-items:center;justify-content:center"
                    >
                      {on ? '✓' : ''}
                    </div>
                    <div class="truncate" style="flex:1 1 0%;min-width:0;font-size:{ts(13)}px">{appInfo.name}</div>
                    <div style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{appInfo.playing ? 'Tocando' : 'Aberto'}</div>
                  </div>
                {/each}
              </div>
              {#if apps.length === 0}
                <div style="font-size:{ts(12)}px;color:{rgb(p.muted)}">Nenhum app encontrado. Abra um app e use Atualizar.</div>
              {/if}
              {#if isSelected && stage.share_audio_selected.length === 0}
                <div style="font-size:{ts(12)}px;color:{rgb(p.muted)}">Selecione pelo menos um app ou escolha Sem áudio.</div>
              {/if}
            {/if}
          </div>
          <div style="margin-top:20px;display:flex;flex-direction:column;gap:8px">
            {@render section('NITIDEZ')}
            <Dropdown items={RES} selected={stage.resolution} width={300} onpick={(i) => (stage.resolution = i)} />
            <div style="font-size:{ts(12)}px;color:{rgb(p.muted)}">{resolutionHints[stage.resolution]}</div>
            {@render section('MOVIMENTO', 'margin-top:8px;')}
            <Dropdown items={RATES} selected={stage.fps} width={300} onpick={(i) => (stage.fps = i)} />
            <div style="font-size:{ts(12)}px;color:{rgb(p.muted)}">{rateHints[stage.fps]}</div>
          </div>
        </div>
      </div>

      <div class="foot" style="border-top:1px solid {rgba(p.glass_border)}">
        <div style="flex:1 1 0%;min-width:0">
          <div class="truncate" style="font-size:{ts(13)}px;font-weight:600">
            {selected
              ? `Tela ${selected[0] + 1} · ${selected[1].name} · ${RES[stage.resolution]} · ${RATES[stage.fps]}`
              : 'Selecione uma tela para continuar'}
          </div>
          <div style="margin-top:4px;font-size:{ts(12)}px;color:{rgb(p.muted)}">{audio}</div>
        </div>
        <Btn tone="ghost" text="Cancelar" onclick={() => stage.closeShare()} />
        <Btn
          tone="primary"
          glyph={liveEditing ? icons.CHECK : icons.SCREEN}
          text={liveEditing ? 'Aplicar agora' : 'Iniciar transmissão'}
          style="height:40px;padding:0 20px;opacity:{ready ? 1 : 0.4}"
          onclick={ready ? () => (liveEditing ? stage.applyLiveShareModal() : stage.startShare()) : undefined}
        />
      </div>
    </div>
  </div>
{/if}

<style>
  .wrap {
    position: absolute;
    inset: 0;
    z-index: 800;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .scrim {
    position: absolute;
    inset: 0;
  }
  .modal {
    position: relative;
    width: 850px;
    max-width: 96%;
    height: 94%;
    max-height: 680px;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .head {
    flex-shrink: 0;
    padding: 20px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .middle {
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
  }
  .screens {
    flex: 1 1 0%;
    min-width: 0;
    min-height: 0;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .config {
    width: 340px;
    flex-shrink: 0;
    min-height: 0;
    padding: 20px;
  }
  .foot {
    flex-shrink: 0;
    padding: 16px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .monitor {
    min-width: 0;
    padding: 10px;
  }
  .monitor:hover,
  .choice:hover {
    border-color: var(--hover-border) !important;
  }
  .preview {
    width: 100%;
    height: 96px;
    overflow: hidden;
    background: #000000;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .choice {
    height: 38px;
    padding: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .apps {
    max-height: 144px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .app {
    flex-shrink: 0;
    padding: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .app.pick {
    cursor: pointer;
  }
  .app.pick:hover {
    background: var(--hover-bg) !important;
  }
</style>
