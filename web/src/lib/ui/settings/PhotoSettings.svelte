<!-- Compact 3-card Backdrop studio (`photo_card`, `effects_card`, `finish_card`):
     file & Klipy GIF picker, expandable framing, 4 core adjustments, style presets,
     toggleable effect pills with inline sliders, edge fade & mouse parallax. -->
<script lang="ts">
  import { media } from '../../api';
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import { EFFECT_SPECS, fadeDegrees, PHOTO_PRESETS, sliderLabel, type EffectSpec, type SliderKind } from '../../settingsModel';
  import * as icons from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Btn from '../Btn.svelte';
  import Icon from '../Icon.svelte';
  import LoadingDots from '../LoadingDots.svelte';
  import SliderBar from '../SliderBar.svelte';
  import TextField from '../TextField.svelte';
  import Card from './Card.svelte';
  import GradientEditor from './GradientEditor.svelte';
  import RowText from './RowText.svelte';
  import ToggleRow from './ToggleRow.svelte';

  const p = $derived(app.palette);
  const backdrop = $derived(app.settings.backdrop);
  const loaded = $derived(settingsUi.photo && backdrop && settingsUi.photo.file === backdrop.file ? settingsUi.photo : null);
  const offCenter = $derived(!!backdrop && (backdrop.x !== 50 || backdrop.y !== 50 || backdrop.zoom !== 100));

  const current = $derived(settingsUi.photoStyle());
  const activePreset = $derived(settingsUi.activePhotoPreset());
  const openSpecs = $derived(EFFECT_SPECS.filter((s) => settingsUi.effectIsOpen(s)));

  const fading = $derived(!!backdrop && backdrop.fade !== 'none');
  const auto = $derived(!backdrop || backdrop.fade_color == null);
  const edge = $derived(settingsUi.photoEdgeColor() ?? p.base);
  const currentDeg = $derived(backdrop ? fadeDegrees(backdrop) : null);

  let nameInput = $state<HTMLInputElement | null>(null);
  $effect(() => {
    if (settingsUi.style_naming && nameInput) {
      nameInput.focus();
      nameInput.select();
    }
  });

  function closeOrResetEffect(kind: SliderKind, def: number) {
    settingsUi.setSliderValue(kind, def);
    settingsUi.bg_open_effects = settingsUi.bg_open_effects.filter((k) => k !== kind);
    app.saveSettings();
  }
</script>

{#snippet swatch(color: number)}
  <div
    style="width:13px;height:13px;border-radius:9999px;background:{rgb(color)};border:1px solid {withAlpha(0xffffff, 0.25)}"
  ></div>
{/snippet}

{#snippet pill(on: boolean, tooltipText: string | null, click: () => void, body: import('svelte').Snippet, extraStyle: string = '')}
  <div
    class="bg-pill pointer"
    role="button"
    tabindex="-1"
    use:tip={tooltipText}
    onkeydown={() => {}}
    onclick={click}
    style="height:26px;padding:0 10px;border-radius:var(--ctl);display:flex;align-items:center;gap:6px;font-size:{ts(FONT_SM)}px;font-weight:{on ? 600 : 500};background:{on ? withAlpha(p.accent, 0.18) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.75) : rgba(p.glass_border)};color:{rgb(on ? p.text : p.muted)};--hover-text:{rgb(p.text)};--hover-border:{withAlpha(p.accent, 0.55)};{extraStyle}"
  >
    {@render body()}
  </div>
{/snippet}

{#snippet compactSlider(title: string, kind: SliderKind, resetTo: number | null = null, closable: boolean = false)}
  {@const val = settingsUi.sliderValue(kind)}
  {@const modified = resetTo != null && val !== resetTo}
  <div style="display:flex;flex-direction:column;gap:2px">
    <div style="display:flex;align-items:center;justify-content:space-between;gap:6px">
      <div style="font-size:{ts(FONT_SM)}px;font-weight:500;color:{rgb(p.muted)}">{title}</div>
      <div style="display:flex;align-items:center;gap:4px">
        {#if modified && !closable}
          <div
            class="mini-act pointer"
            role="presentation"
            use:tip={'Voltar ao padrão'}
            onclick={() => {
              if (resetTo != null) {
                settingsUi.setSliderValue(kind, resetTo);
                app.saveSettings();
              }
            }}
            style="color:{rgb(p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
          >
            <Icon glyph={icons.REFRESH} size={9} />
          </div>
        {/if}
        {#if closable && resetTo != null}
          <div
            class="mini-act pointer"
            role="presentation"
            use:tip={'Desativar efeito'}
            onclick={() => closeOrResetEffect(kind, resetTo)}
            style="color:{rgb(p.muted)};--hover:{withAlpha(p.danger, 0.2)};--text:{rgb(p.danger)}"
          >
            <Icon glyph={icons.CLOSE} size={8} />
          </div>
        {/if}
      </div>
    </div>
    <SliderBar {kind} />
  </div>
{/snippet}

{#if !backdrop}
  <div style="display:flex;flex-direction:column;gap:12px">
    <Card>
      <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap">
        <RowText title="Foto ou GIF" description="Coloque uma imagem ou GIF animado atrás do vidro." />
        <div style="display:flex;align-items:center;gap:8px">
          {#if !app.layout.mobile}
            {#if settingsUi.backdrop_gif_loading}
              <Btn tone="secondary" style="width:88px;height:32px">
                <LoadingDots color={p.accent} />
              </Btn>
            {:else}
              <Btn
                tone="secondary"
                glyph={icons.SEARCH}
                text="Klipy"
                tip="Buscar um GIF animado no Klipy"
                style="height:32px"
                onclick={() => settingsUi.openBackdropGifPicker()}
              />
            {/if}
          {/if}
          <Btn
            tone="secondary"
            glyph={icons.UPLOAD}
            text="Escolher imagem"
            style="height:32px"
            onclick={() => void settingsUi.choosePhoto()}
          />
        </div>
      </div>
    </Card>
    <GradientEditor />
  </div>
{:else}
  <div style="display:flex;flex-direction:column;gap:12px">
    <!-- Card 1: Image bar, expandable framing, and 4 core sliders -->
    <Card gap={10}>
      <div style="display:flex;align-items:center;gap:12px;flex-wrap:wrap">
        <div
          class="center"
          style="width:76px;height:46px;flex-shrink:0;border-radius:{rad(8)}px;overflow:hidden;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)}"
        >
          {#if loaded}
            <img
              src={media(loaded.path)}
              alt=""
              draggable="false"
              data-animated={loaded.animated ? 'true' : 'false'}
              style="width:100%;height:100%;object-fit:cover"
            />
          {:else}
            <LoadingDots color={p.accent} />
          {/if}
        </div>
        <div style="flex:1 1 0%;min-width:140px">
          <RowText title="Imagem de fundo" description="Luz, cor e suavização básicas." />
        </div>
        <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap">
          {#snippet frameBody()}
            <Icon glyph={icons.FULLSCREEN} size={11} />
            <span>Enquadrar</span>
          {/snippet}
          {@render pill(
            settingsUi.bg_framing_open || offCenter,
            'Ajustar zoom e posição da imagem',
            () => (settingsUi.bg_framing_open = !settingsUi.bg_framing_open),
            frameBody,
            'height:30px;padding:0 12px;',
          )}
          {#if !app.layout.mobile}
            {#if settingsUi.backdrop_gif_loading}
              <Btn tone="secondary" style="width:74px;height:30px">
                <LoadingDots color={p.accent} />
              </Btn>
            {:else}
              <Btn
                tone="secondary"
                glyph={icons.SEARCH}
                text="Klipy"
                tip="Buscar um GIF animado no Klipy"
                style="height:30px;padding:0 12px"
                onclick={() => settingsUi.openBackdropGifPicker()}
              />
            {/if}
          {/if}
          <Btn
            tone="secondary"
            glyph={icons.UPLOAD}
            text="Trocar"
            style="height:30px;padding:0 12px"
            onclick={() => void settingsUi.choosePhoto()}
          />
          <Btn
            tone="ghost"
            glyph={icons.DELETE}
            text="Remover"
            style="height:30px;padding:0 10px"
            onclick={() => void settingsUi.removePhoto()}
          />
        </div>
      </div>

      {#if settingsUi.bg_framing_open}
        <div
          style="padding:10px;border-radius:{rad(10)}px;background:{withAlpha(p.base, 0.35)};border:1px solid {rgba(p.glass_border)};display:flex;flex-direction:column;gap:6px"
        >
          <div style="display:flex;align-items:center;gap:16px">
            <div style="flex:1 1 0%;min-width:0">
              {@render compactSlider('Zoom', 'PhotoZoom', 100)}
            </div>
            {#if offCenter}
              <Btn
                tone="ghost"
                glyph={icons.REFRESH}
                text="Centralizar"
                style="height:26px;padding:0 10px"
                onclick={() => settingsUi.centerPhotoFraming()}
              />
            {/if}
          </div>
          <div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));column-gap:16px;row-gap:6px">
            {@render compactSlider('Horizontal', 'PhotoX', 50)}
            {@render compactSlider('Vertical', 'PhotoY', 50)}
          </div>
        </div>
      {/if}

      <div style="height:1px;background:{rgba(p.glass_border)}"></div>
      <div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));column-gap:16px;row-gap:8px">
        {@render compactSlider('Visibilidade', 'PhotoStrength', 100)}
        {@render compactSlider('Desfoque', 'PhotoBlur', 0)}
        {@render compactSlider('Brilho', 'PhotoBrightness', 100)}
        {@render compactSlider('Saturação', 'PhotoSaturation', 100)}
      </div>
    </Card>

    <!-- Card 2: Style presets, compact effect pills, and inline sliders only for active effects -->
    <Card gap={10}>
      <div style="display:flex;flex-wrap:wrap;align-items:center;gap:6px">
        <div style="margin-right:4px;font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">Estilo</div>
        {#snippet origBody()}Original{/snippet}
        {@render pill(current.kind === 'original', 'A imagem como ela é, sem nenhum efeito', () => settingsUi.applyOriginalStyle(), origBody)}

        {#each PHOTO_PRESETS as presetItem, i (presetItem.name)}
          {#snippet presetBody()}{presetItem.name}{/snippet}
          {@render pill(
            current.kind !== 'original' && activePreset === i,
            presetItem.description,
            () => settingsUi.applyPhotoPreset(i),
            presetBody,
          )}
        {/each}

        {#each app.settings.photo_styles as style, i (i)}
          {@const on = current.kind === 'saved' && current.index === i}
          {@const tweaked = on && current.tweaked}
          <div
            class="bg-pill saved-pill pointer"
            role="button"
            tabindex="-1"
            use:tip={tweaked ? 'Ajustado desde que foi aplicado. Clique para restaurar ou salve com o mesmo nome.' : null}
            onkeydown={() => {}}
            onclick={() => settingsUi.applySavedStyle(i)}
            style="height:26px;padding:0 10px;border-radius:var(--ctl);display:flex;align-items:center;gap:6px;font-size:{ts(FONT_SM)}px;font-weight:{on ? 600 : 500};background:{on ? withAlpha(p.accent, 0.18) : rgba(p.glass_elevated)};border:1px solid {on ? withAlpha(p.accent, 0.75) : rgba(p.glass_border)};color:{rgb(on ? p.text : p.muted)};--hover-text:{rgb(p.text)};--hover-border:{withAlpha(p.accent, 0.55)}"
          >
            <span>{style.name}</span>
            {#if tweaked}
              <span style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">·</span>
            {/if}
            <div
              class="del-x"
              role="presentation"
              use:tip={'Apagar estilo'}
              onclick={(e) => {
                e.stopPropagation();
                settingsUi.deletePhotoStyle(i);
              }}
              style="--danger:{withAlpha(p.danger, 0.25)}"
            >
              <Icon glyph={icons.CLOSE} size={7} />
            </div>
          </div>
        {/each}

        {#if !settingsUi.style_naming}
          {#snippet saveBody()}
            <Icon glyph={icons.ADD} size={8.5} />
            <span>Salvar</span>
          {/snippet}
          {@render pill(false, 'Guarda o visual atual como um estilo seu', () => settingsUi.startNamingStyle(), saveBody)}
        {/if}
      </div>

      {#if settingsUi.style_naming}
        <div style="display:flex;align-items:flex-end;gap:8px">
          <div style="flex:1 1 0%">
            <TextField bind:value={settingsUi.style_name} bind:input={nameInput} placeholder="Nome do estilo, ex.: Noite chuvosa" />
          </div>
          <Btn tone="primary" glyph={icons.CHECK} text="Salvar" style="height:32px" onclick={() => settingsUi.savePhotoStyle()} />
          <Btn tone="ghost" text="Cancelar" style="height:32px" onclick={() => (settingsUi.style_naming = false)} />
        </div>
      {/if}

      <div style="height:1px;background:{rgba(p.glass_border)}"></div>

      <div style="display:flex;flex-wrap:wrap;align-items:center;gap:6px">
        <div style="margin-right:4px;font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">Efeitos</div>
        {#each EFFECT_SPECS as spec (spec.kind)}
          {@const open = settingsUi.effectIsOpen(spec)}
          {@const val = settingsUi.sliderValue(spec.kind)}
          {#snippet efBody()}{open ? `${spec.name} ${sliderLabel(spec.kind, val)}` : spec.name}{/snippet}
          {@render pill(open, spec.tooltip, () => settingsUi.toggleEffectPill(spec), efBody)}
        {/each}
        {#if openSpecs.length > 0}
          <div
            class="clear-btn pointer"
            role="presentation"
            onclick={() => settingsUi.clearPhotoEffectsOnly()}
            style="height:26px;padding:0 8px;border-radius:var(--ctl);display:flex;align-items:center;font-size:{ts(FONT_SM - 0.5)}px;font-weight:500;color:{rgb(p.muted)};--danger-text:{rgb(p.danger)};--danger-bg:{withAlpha(p.danger, 0.12)}"
          >
            Limpar
          </div>
        {/if}
      </div>

      {#if openSpecs.length > 0}
        <div style="height:1px;background:{rgba(p.glass_border)}"></div>
        <div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));column-gap:16px;row-gap:8px">
          {#each openSpecs as spec (spec.kind)}
            {@render compactSlider(spec.name, spec.kind, spec.default, true)}
          {/each}
        </div>
      {/if}
    </Card>

    <!-- Card 3: Edge fade and mouse parallax -->
    <Card gap={8}>
      <ToggleRow
        title="Dissolver numa cor"
        description="Funde suavemente uma das bordas da imagem."
        on={fading}
        toggle={() => settingsUi.toggleFade()}
      />
      {#if fading}
        <div style="display:flex;flex-wrap:wrap;align-items:center;gap:6px">
          {#each [['↓ Baixo', 'bottom', 180], ['↑ Cima', 'top', 0], ['← Esq', 'left', 270], ['→ Dir', 'right', 90]] as [label, dir, deg] (deg)}
            {#snippet dirBody()}{label}{/snippet}
            {@render pill(
              currentDeg === deg,
              null,
              () => {
                if (app.settings.backdrop) {
                  app.settings.backdrop.fade = dir as 'bottom' | 'top' | 'left' | 'right';
                  app.settings.backdrop.fade_angle = deg as number;
                  app.saveSettings();
                }
              },
              dirBody,
            )}
          {/each}
          <div style="width:1px;height:16px;margin:0 4px;background:{rgba(p.glass_border)}"></div>
          {#snippet autoBody()}{@render swatch(edge)}<span>Da imagem</span>{/snippet}
          {@render pill(
            auto,
            null,
            () => {
              if (app.settings.backdrop) {
                app.settings.backdrop.fade_color = null;
                app.saveSettings();
              }
            },
            autoBody,
          )}
          {#snippet themeBody()}{@render swatch(p.base)}<span>Do tema</span>{/snippet}
          {@render pill(
            backdrop.fade_color === p.base,
            null,
            () => {
              if (app.settings.backdrop) {
                app.settings.backdrop.fade_color = p.base;
                app.saveSettings();
              }
            },
            themeBody,
          )}
          {#snippet customBody()}{@render swatch(backdrop.fade_color ?? edge)}<span>Personalizada</span>{/snippet}
          {@render pill(
            !auto && backdrop.fade_color !== p.base,
            null,
            () => settingsUi.openPicker({ kind: 'fadeColor' }),
            customBody,
          )}
        </div>
        <div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));column-gap:16px;row-gap:8px">
          {@render compactSlider('Ângulo', 'PhotoFadeAngle')}
          {@render compactSlider('Alcance', 'PhotoFadeSize', 45)}
        </div>
      {/if}

      {#if !app.layout.mobile}
        <div style="height:1px;background:{rgba(p.glass_border)}"></div>
        <ToggleRow
          title="Mover com o mouse"
          description="Desliza sutilmente no fundo conforme o cursor se move."
          on={backdrop.parallax}
          toggle={() => {
            if (app.settings.backdrop) {
              app.settings.backdrop.parallax = !app.settings.backdrop.parallax;
              app.saveSettings();
            }
          }}
        />
        {#if backdrop.parallax}
          {@render compactSlider('Intensidade do movimento', 'PhotoParallax', 40)}
        {/if}
      {/if}
    </Card>
  </div>
{/if}

<style>
  .bg-pill:hover {
    color: var(--hover-text) !important;
    border-color: var(--hover-border) !important;
  }
  .mini-act {
    width: 18px;
    height: 18px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .mini-act:hover {
    background: var(--hover);
    color: var(--text) !important;
  }
  .del-x {
    width: 14px;
    height: 14px;
    margin-right: -4px;
    border-radius: var(--ctl-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
  }
  .saved-pill:hover .del-x {
    opacity: 1;
  }
  .del-x:hover {
    background: var(--danger) !important;
  }
  .clear-btn:hover {
    color: var(--danger-text) !important;
    background: var(--danger-bg) !important;
  }
</style>
