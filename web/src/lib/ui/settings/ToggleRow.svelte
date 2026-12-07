<!-- A row with a switch (`toggle_row`): the whole row is the button; it changes the setting
     and saves. -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { settingsUi } from '../../settings.svelte';
  import { hover, rad } from '../../theme';
  import Switch from '../Switch.svelte';
  import RowText from './RowText.svelte';

  let {
    title,
    description,
    on,
    toggle,
  }: { title: string; description: string; on: boolean; toggle: () => void } = $props();
  const p = $derived(app.palette);
</script>

<div
  class="row"
  role="presentation"
  onclick={() => settingsUi.toggleSetting(toggle)}
  style="border-radius:{rad(10)}px;--hover:{hover(p)}"
>
  <RowText {title} {description} />
  <Switch {on} />
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    margin: 0 -12px;
    cursor: pointer;
    transition: background-color var(--hover-time) var(--ease);
  }
  .row:hover {
    background: var(--hover);
  }
</style>
