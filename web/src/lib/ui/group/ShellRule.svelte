<!-- Line between the blocks of a page (`shell::rule`). -->
<script lang="ts">
  import { app } from '../../state.svelte';
  import { rgba } from '../../theme';

  const p = $derived(app.palette);
</script>

<div style="flex-shrink:0;height:1px;background:{rgba(p.glass_border)}"></div>
