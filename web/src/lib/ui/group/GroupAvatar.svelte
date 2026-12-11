<!-- Group icon when one was uploaded, otherwise the colored initials tile (`widgets::group_avatar`
     and `group_glyph`). -->
<script lang="ts">
  import { iconUrl } from '../../api';
  import { rad, rgb, ts } from '../../theme';
  import { glyphInitials, groupColor } from '../../style';

  let { name, id = null, version = 0, size }: { name: string; id?: string | null; version?: number; size: number } = $props();
  let failed = $state(false);
  $effect(() => {
    void id;
    void version;
    failed = false;
  });
  const color = $derived(groupColor(name));
</script>

{#if id && version > 0 && !failed}
  <div class="noshrink" style="width:{size}px;height:{size}px;border-radius:{rad(size * 0.3)}px;overflow:hidden">
    <img src={iconUrl(id, version)} alt="" draggable="false" onerror={() => (failed = true)} style="width:{size}px;height:{size}px;object-fit:cover;border-radius:{rad(size * 0.3)}px" />
  </div>
{:else}
  <div
    class="noshrink center"
    style="width:{size}px;height:{size}px;border-radius:{rad(size * 0.3)}px;background:{rgb(color)};color:#ffffff;font-size:{ts(Math.max(size * 0.36, 10))}px;font-weight:600"
  >
    {glyphInitials(name)}
  </div>
{/if}
