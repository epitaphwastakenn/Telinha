<!-- On a phone, the top of a big dialog's column (its first page): a way back out of the
     dialog besides the system's back button. Nothing on the PC. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { hover, rad, rgb, ts } from '../theme';
  import * as icons from '../icons';
  import Icon from './Icon.svelte';

  let { onclick }: { onclick: () => void } = $props();
  const p = $derived(app.palette);
</script>

{#if app.layout.mobile}
  <div
    class="back noshrink pointer"
    role="presentation"
    {onclick}
    style="border-radius:{rad(8)}px;font-size:{ts(15)}px;color:{rgb(p.text)};--hover:{hover(p)}"
  >
    <Icon glyph={icons.BACK} size={14} />
    Voltar
  </div>
{/if}

<style>
  .back {
    height: 40px;
    margin-bottom: 4px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 600;
    align-self: flex-start;
  }
  .back:active {
    background: var(--hover);
  }
</style>
