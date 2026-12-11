<!-- Group icon when one was uploaded, otherwise the colored initials tile (`widgets::group_avatar`). -->
<script lang="ts">
  import { iconUrl } from '../../api';
  import { rad, rgb, ts } from '../../theme';
  import { glyphInitials, groupColor } from '../../style';

  let { name, group, version = 0, size }: { name: string; group: string; version?: number; size: number } = $props();
  let failed = $state(false);
  const color = $derived(groupColor(name));
</script>

{#if version > 0 && !failed}
  <div class="noshrink" style="width:{size}px;height:{size}px;border-radius:{rad(size * 0.3)}px;overflow:hidden">
    <img src={iconUrl(group, version)} alt="" draggable="false" onerror={() => (failed = true)} style="width:100%;height:100%;object-fit:cover" />
  </div>
{:else}
  <div
    class="center noshrink"
    style="width:{size}px;height:{size}px;border-radius:{rad(size * 0.3)}px;background:{rgb(color)};color:#fff;font-size:{ts(Math.max(size * 0.36, 10))}px;font-weight:600"
  >
    {glyphInitials(name)}
  </div>
{/if}
