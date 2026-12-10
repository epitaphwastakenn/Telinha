<!-- Configurações → Sons: sound effects, their volume and which events make one
     (`sounds_page`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { previewSound, settingsUi } from '../../settings.svelte';
  import { MESSAGE_SOUND, SOUND_EVENTS } from '../../settingsModel';
  import { tip } from '../../tooltip.svelte';
  import { hover, rgb, rgba } from '../../theme';
  import Icon from '../Icon.svelte';
  import Section from '../Section.svelte';
  import SliderBar from '../SliderBar.svelte';
  import Card from './Card.svelte';
  import RowText from './RowText.svelte';
  import ToggleRow from './ToggleRow.svelte';

  const p = $derived(app.palette);
  const s = $derived(app.settings);
</script>

<div style="display:flex;flex-direction:column;gap:16px">
  <Card gap={0}>
    <ToggleRow
      title="Efeitos sonoros"
      description="Avisos curtos quando algo acontece no grupo."
      on={s.sounds}
      toggle={() => (app.settings.sounds = !app.settings.sounds)}
    />
  </Card>
  <Card opacity={s.sounds ? 1 : 0.5}>
    <RowText title="Volume dos efeitos" description="Não altera o áudio das transmissões." />
    <SliderBar kind="SoundVolume" label="{s.sound_volume}%" />
  </Card>
  <Card opacity={s.sounds ? 1 : 0.5}>
    <RowText title="Volume das mensagens" description="Só o som de mensagem recebida, em grupos e conversas privadas." />
    <SliderBar kind="MessageVolume" label="{settingsUi.messageVolume()}%" />
  </Card>
  <Section label="EVENTOS" style="margin-top:8px" />
  <Card gap={0} opacity={s.sounds ? 1 : 0.5}>
    {#each SOUND_EVENTS as [file, title, description], bit (file)}
      {@const on = (s.sound_events & (1 << bit)) !== 0}
      {@const volume = file === MESSAGE_SOUND ? settingsUi.messageVolume() : s.sound_volume}
      <div style="display:flex;align-items:center;gap:8px">
        <div style="flex:1 1 0%;min-width:0">
          <ToggleRow {title} {description} {on} toggle={() => (app.settings.sound_events ^= 1 << bit)} />
        </div>
        <div
          class="listen"
          role="presentation"
          use:tip={'Ouvir'}
          onclick={() => previewSound(file, volume)}
          style="color:{rgb(p.muted)};background:{rgba(p.glass_elevated)};--hover:{hover(p)};--accent:{rgb(p.accent)}"
        >
          <Icon glyph={'\u{E768}'} size={11} />
        </div>
      </div>
    {/each}
  </Card>
</div>

<style>
  .listen {
    margin-left: 12px;
    width: 30px;
    height: 30px;
    flex-shrink: 0;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .listen:hover {
    color: var(--accent) !important;
    background: var(--hover) !important;
  }
</style>
