<!-- A group's icon when one was uploaded, otherwise the colored initials tile
     (`widgets::group_avatar`). -->
<script lang="ts">
  import { iconUrl } from '../api';
  import { rad } from '../theme';
  import GroupGlyph from './GroupGlyph.svelte';
  let { name, group, version = 0, size }: { name: string; group: string; version?: number; size: number } = $props();
  let failed = $state(false);
</script>

{#if version > 0 && !failed}
  <div class="noshrink" style="width:{size}px;height:{size}px;border-radius:{rad(size * 0.3)}px;overflow:hidden">
    <img src={iconUrl(group, version)} alt="" draggable="false" onerror={() => (failed = true)} style="width:{size}px;height:{size}px;object-fit:cover" />
  </div>
{:else}
  <GroupGlyph {name} {size} />
{/if}
