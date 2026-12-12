<!-- Configurações → Tema: mode, themes, the accent color and the sync with the account
     (`appearance_page`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import * as icons from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { PRESET_NAMES, preset } from '../../theme';
  import Btn from '../Btn.svelte';
  import ShellBlock from '../ShellBlock.svelte';
  import ShellRule from '../ShellRule.svelte';
  import AccentPicker from './AccentPicker.svelte';
  import ModePicker from './ModePicker.svelte';
  import ThemeCard from './ThemeCard.svelte';

  const busy = $derived(settingsUi.editor.pending);
  const columns = $derived(app.layout.viewportW < 820 ? 2 : app.layout.viewportW < 1040 ? 3 : 4);
  const presets = PRESET_NAMES.map((_, index) => preset(index));
</script>

<div style="display:flex;flex-direction:column;gap:24px">
  <ShellBlock title="Modo" description={app.layout.mobile ? 'Claro, escuro, preto absoluto para telas OLED, ou o mesmo que o celular.' : 'Claro, escuro, preto absoluto para telas OLED, ou o mesmo que o Windows.'}>
    <ModePicker />
  </ShellBlock>
  <ShellRule />
  <ShellBlock title="Tema" description="Cada tema traz a própria cor de destaque. Crie os seus ou importe de alguém.">
    <div style="display:grid;grid-template-columns:repeat({columns}, minmax(0, 1fr));gap:12px">
      {#each presets as design (design.name)}
        <ThemeCard {design} />
      {/each}
      {#each app.settings.custom_themes as design, index (index)}
        <ThemeCard {design} custom={index} />
      {/each}
    </div>
    <div style="display:flex;flex-wrap:wrap;gap:8px">
      <Btn tone="secondary" glyph={icons.ADD} text="Criar tema" style="height:32px" onclick={() => settingsUi.createTheme()} />
      <Btn tone="secondary" glyph={icons.EDIT} text="Editar atual" style="height:32px" onclick={() => settingsUi.editTheme()} />
      <Btn
        tone="secondary"
        glyph={icons.DOWNLOAD}
        text="Importar"
        style="height:32px"
        tip="Lê o JSON de um tema da área de transferência"
        onclick={(e) => void settingsUi.importTheme(e.clientX, e.clientY)}
      />
    </div>
  </ShellBlock>
  <ShellRule />
  <ShellBlock
    title="Cor de destaque"
    description="Troca a cor do tema em botões, seleção e indicadores. Escolher outro tema volta para a cor dele."
  >
    <AccentPicker />
  </ShellBlock>
  <ShellRule />
  <ShellBlock title="Sincronizar com a conta" description="Leve sua aparência e seus temas para outros computadores.">
    <div style="display:flex;flex-wrap:wrap;gap:8px">
      <Btn
        tone="secondary"
        glyph={icons.UPLOAD}
        text="Salvar na conta"
        style="height:32px;opacity:{busy ? 0.4 : 1}"
        onclick={() => !busy && settingsUi.saveToAccount()}
      />
      <Btn
        tone="secondary"
        glyph={icons.DOWNLOAD}
        text="Carregar da conta"
        style="height:32px;opacity:{busy ? 0.4 : 1}"
        onclick={() => !busy && settingsUi.loadFromAccount()}
      />
    </div>
  </ShellBlock>
</div>
