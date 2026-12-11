<!-- The theme editor: live preview, variant, name and the seven colors (`theme_editor`). -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import { parseColor } from '../../settingsModel';
  import * as icons from '../../icons';
  import { elevationCss } from '../../style';
  import { designColors, FONT_SM, hover, hoverBorder, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Btn from '../Btn.svelte';
  import ColorWheel from '../ColorWheel.svelte';
  import TextField from '../TextField.svelte';
  import Card from './Card.svelte';
  import ModePicker from './ModePicker.svelte';
  import RowText from './RowText.svelte';
  import ThemePreview from './ThemePreview.svelte';

  const p = $derived(app.palette);
  const editor = $derived(settingsUi.editor);
  const labels = ['Fundo', 'Painéis', 'Controles', 'Destaque', 'Texto', 'Texto secundário', 'Bordas'];

  const draftColors = $derived.by(() => {
    try {
      return designColors(settingsUi.draftTheme(), editor.mode);
    } catch {
      return { base: p.base, panel: p.panel, elevated: p.elevated, accent: p.accent, text: p.text, muted: p.muted, border: p.border };
    }
  });

  const colorAt = (i: number) => {
    try {
      return parseColor(editor.colors[i]);
    } catch {
      return p.elevated;
    }
  };

  let input = $state<HTMLInputElement | null>(null);
  onMount(() => {
    input?.focus();
    if (editor.name === 'Meu tema') input?.select();
  });
</script>

<div style="display:flex;flex-direction:column;gap:16px">
  <Card>
    <RowText title="Prévia ao vivo" description="O app inteiro já usa o rascunho enquanto você edita." />
    <ThemePreview colors={draftColors} gradient={settingsUi.draftGradient()} mode={editor.mode} height={150} />
  </Card>
  <Card>
    <RowText title="Variante" />
    <ModePicker />
  </Card>
  <Card>
    <TextField label="Nome do tema" placeholder="Nome do tema" bind:value={editor.name} bind:input />
    <div style="display:grid;grid-template-columns:repeat(4, minmax(0, 1fr));gap:12px">
      {#each labels as label, i (i)}
        <div
          class="tile"
          role="presentation"
          onclick={() => settingsUi.openPicker({ kind: 'themeColor', index: i })}
          style="border-radius:{rad(12)}px;background:{rgba(p.glass_elevated)};border:1px solid {rgba(p.glass_border)};--hover:{hover(p)};--hover-border:{hoverBorder(p)}"
        >
          <div
            style="position:relative;height:44px;border-radius:{rad(8)}px;background:{rgb(colorAt(i))};border:1px solid {withAlpha(0xffffff, 0.15)};box-shadow:{elevationCss(0.3)}"
          >
            <div style="position:absolute;right:4px;bottom:4px"><ColorWheel size={16} /></div>
          </div>
          <div class="truncate" style="font-size:{ts(FONT_SM - 0.5)}px;font-weight:500;color:{rgb(p.text)}">{label}</div>
        </div>
      {/each}
    </div>
  </Card>
  <div style="display:flex;gap:8px">
    <Btn tone="primary" glyph={icons.CHECK} text="Salvar tema" onclick={() => settingsUi.saveCustomTheme()} />
    <Btn tone="secondary" glyph={icons.COPY} text="Copiar JSON" onclick={() => void settingsUi.exportTheme()} />
    <div style="flex:1 1 0%"></div>
    <Btn tone="ghost" text="Descartar" onclick={() => settingsUi.close()} />
  </div>
</div>

<style>
  .tile {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    cursor: pointer;
  }
  .tile:hover {
    border-color: var(--hover-border) !important;
    background: var(--hover) !important;
  }
</style>
