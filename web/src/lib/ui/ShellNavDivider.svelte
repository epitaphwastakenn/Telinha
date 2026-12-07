<!-- A line between groups of the column (`shell::nav_divider`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { rgba } from '../theme';
  const p = $derived(app.palette);
</script>

<div style="flex-shrink:0;margin:8px;height:1px;background:{rgba(p.glass_border)}"></div>
