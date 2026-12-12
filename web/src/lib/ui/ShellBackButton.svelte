<!-- On a phone, the button on a dialog page's header that goes back to the dialog's
     column (see mobileShell). Nothing on the PC. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { hover, rad, rgb } from '../theme';
  import * as icons from '../icons';
  import { mobileShell } from '../mobileShell.svelte';
  import Icon from './Icon.svelte';

  const p = $derived(app.palette);
</script>

{#if app.layout.mobile}
  <div
    class="back noshrink pointer"
    role="presentation"
    onclick={() => (mobileShell.page = false)}
    style="border-radius:{rad(8)}px;color:{rgb(p.muted)};--hover:{hover(p)}"
  >
    <Icon glyph={icons.BACK} size={14} />
  </div>
{/if}

<style>
  .back {
    width: 32px;
    height: 32px;
    margin-left: -6px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .back:active {
    background: var(--hover);
  }
</style>
