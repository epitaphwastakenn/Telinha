<!-- Configurações → Atalhos: what can be done without the mouse, and the shortcuts the user can
     change (`shortcuts_page`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import * as shortcuts from '../../shortcuts';
  import { stage } from '../../stage.svelte';
  import * as icons from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { FONT, FONT_SM, hover, hoverBorder, rad, rgb, rgba, ts } from '../../theme';
  import Btn from '../Btn.svelte';
  import Icon from '../Icon.svelte';
  import Kbd from '../Kbd.svelte';
  import Section from '../Section.svelte';
  import Card from './Card.svelte';
  import RecordingLabel from './RecordingLabel.svelte';

  /** A row: one the user can change, or one that stays as it is. */
  type Row = { edit: string } | { keys: string[]; action: string };
  const groups: [string, Row[]][] = [
    [
      'Navegação',
      [
        { edit: 'buscar' },
        { edit: 'sala-anterior' },
        { edit: 'sala-seguinte' },
        { edit: 'nao-lida-anterior' },
        { edit: 'nao-lida-seguinte' },
        { keys: ['Ctrl', '1–9'], action: 'Ir para o grupo' },
        { edit: 'pessoas' },
        { keys: ['Esc'], action: 'Fechar janela ou menu' },
      ],
    ],
    [
      'Chat',
      [
        { edit: 'buscar-chat' },
        { edit: 'caixa' },
        { keys: ['/'], action: 'Comandos: /gif, /spoiler, /shrug, /nperturbe e mais' },
        { keys: ['Qualquer tecla'], action: 'Começar a escrever no chat' },
        { keys: ['@', 'Tab'], action: 'Mencionar alguém' },
        { keys: ['Ctrl', 'V'], action: 'Colar uma imagem (ou arraste para o chat)' },
        { keys: ['Shift', 'Enter'], action: 'Quebrar a linha' },
        { keys: ['↑'], action: 'Editar sua última mensagem' },
        { keys: ['Esc'], action: 'Cancelar a resposta ou a edição, ou voltar ao fim do chat' },
        { keys: ['Clique direito'], action: 'Responder, copiar e mais' },
      ],
    ],
    [
      'Formatação',
      [
        { keys: ['Ctrl', 'B'], action: 'Negrito: **texto**' },
        { keys: ['Ctrl', 'I'], action: 'Itálico: *texto*' },
        { keys: ['Ctrl', 'E'], action: 'Código: `texto`' },
        { keys: ['```'], action: 'Bloco de código, com botão de copiar' },
        { keys: ['||'], action: 'Spoiler: ||texto||' },
        { keys: ['~~'], action: 'Riscado: ~~texto~~' },
        { keys: ['__'], action: 'Sublinhado: __texto__' },
        { keys: ['>'], action: 'Citação, no começo da linha' },
        { keys: ['#'], action: 'Título, no começo da linha' }
      ],
    ],
    [
      'Transmissões',
      [
        { edit: 'compartilhar' },
        { edit: 'tela-cheia' },
        { edit: 'limpar-tela' },
        { edit: 'anotacoes-tela' },
        { keys: ['Clique duplo'], action: 'Tela cheia na transmissão' },
        { keys: ['F'], action: 'Tela cheia, no palco' },
        { keys: ['M'], action: 'Silenciar a transmissão, no palco' },
        { keys: ['P'], action: 'Destacar a transmissão, no palco' },
        { keys: ['S'], action: 'Print da transmissão, no palco' },
        { keys: ['I'], action: 'Estatísticas da transmissão, no palco' },
        { keys: ['Clique direito'], action: 'Volume da transmissão' },
      ],
    ],
    [
      'App',
      [
        { edit: 'configuracoes' },
        { edit: 'perfil' },
        { keys: ['Ctrl', '+'], action: 'Aumentar o texto (Ctrl + − diminui, Ctrl + 0 volta ao normal)' },
        { keys: ['Clique duplo na borda'], action: 'Largura padrão do painel' },
      ],
    ],
  ];

  const p = $derived(app.palette);

  $effect(() => {
    stage.screen.hotkeysPaused = settingsUi.recording_shortcut != null;
    return () => (stage.screen.hotkeysPaused = false);
  });
</script>

{#snippet caps(keys: string[])}
  <div style="display:flex;align-items:center;gap:4px">
    {#each keys as key, i (i)}
      {#if i > 0}<div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">+</div>{/if}
      <Kbd text={key} />
    {/each}
  </div>
{/snippet}

<div style="display:flex;flex-direction:column;gap:16px">
  <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
    Clique num atalho com lápis e aperte as teclas novas (Esc cancela). Use Ctrl ou Alt com outra tecla, ou uma tecla F.
    Limpar a tela e ligar ou desligar os desenhos funcionam em qualquer programa enquanto você transmite.
  </div>
  {#each groups as [title, items] (title)}
    <Section label={title} />
    <Card gap={0} style="padding-top:4px;padding-bottom:4px">
      {#each items as row, index (index)}
        {@const id = 'edit' in row ? row.edit : null}
        {@const action = 'edit' in row ? (shortcuts.ACTIONS.find(([key]) => key === row.edit)?.[1] ?? '') : row.action}
        <div
          style="display:flex;align-items:center;gap:12px;padding:9px 0;{index > 0 ? `border-top:1px solid ${rgba(p.glass_border)};` : ''}"
        >
          <div style="flex:1 1 0%;font-size:{ts(FONT)}px;color:{rgb(p.text)}">{action}</div>
          {#if id}
            {@const recording = settingsUi.recording_shortcut === id}
            {@const custom = id in app.settings.shortcuts}
            {@const current = shortcuts.caps(shortcuts.keysOf(app.settings, id))}
            <div style="display:flex;align-items:center;gap:8px">
              <div
                class="edit"
                class:recording
                role="presentation"
                use:tip={'Trocar o atalho'}
                onclick={() => (settingsUi.recording_shortcut = recording ? null : id)}
                style="border-radius:{rad(8)}px;border:1px solid {recording ? rgb(p.accent) : rgba(p.glass_border)};{recording ? `background:${hover(p)};` : ''}--hover:{hover(p)};--hover-border:{hoverBorder(p)}"
              >
                {#if recording}
                  <RecordingLabel />
                {:else if current.length === 0}
                  <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Sem atalho</div>
                {:else}
                  {@render caps(current)}
                {/if}
                <div style="color:{rgb(p.muted)};display:flex"><Icon glyph={icons.EDIT} size={10} /></div>
              </div>
              {#if custom}
                <div
                  class="reset"
                  role="presentation"
                  use:tip={'Voltar ao padrão'}
                  onclick={() => settingsUi.resetShortcut(id)}
                  style="border-radius:{rad(7)}px;color:{rgb(p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
                >
                  <Icon glyph={icons.REFRESH} size={11} />
                </div>
              {/if}
            </div>
          {:else if 'keys' in row}
            {@render caps(row.keys)}
          {/if}
        </div>
      {/each}
    </Card>
  {/each}
  <div style="display:flex;justify-content:flex-end">
    <Btn tone="ghost" glyph={icons.REFRESH} text="Restaurar atalhos padrão" onclick={() => settingsUi.resetShortcuts()} />
  </div>
</div>

<style>
  .edit {
    height: 30px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .edit:hover {
    background: var(--hover) !important;
    border-color: var(--hover-border) !important;
  }
  .reset {
    width: 26px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .reset:hover {
    background: var(--hover);
    color: var(--text) !important;
  }
</style>
