<!-- The phone layout's header button that slides a side panel in: `left` the groups and
     channels, `right` the members. Nothing on the PC. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { hover, rad, rgb } from '../theme';
  import { line } from '../icons';
  import LineIcon from './LineIcon.svelte';

  let { side }: { side: 'left' | 'right' } = $props();
  const p = $derived(app.palette);
</script>

{#if app.layout.mobile}
  <div
    class="button noshrink pointer"
    role="presentation"
    onclick={() => (app.layout.mobilePanel = app.layout.mobilePanel === side ? 'none' : side)}
    style="border-radius:{rad(8)}px;--hover:{hover(p)}"
  >
    <LineIcon name={side === 'left' ? line.MENU : line.USERS} size={20} color={rgb(p.muted)} />
  </div>
{/if}

<style>
  .button {
    width: 36px;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .button:active {
    background: var(--hover);
  }
</style>
