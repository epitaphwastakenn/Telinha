<!-- Decorated avatar with a status dot in the corner (`decorations::status_avatar`). -->
<script lang="ts">
  import DecoratedAvatar from './DecoratedAvatar.svelte';
  import { rgb } from '../theme';
  let {
    user = null,
    version = 0,
    size,
    decoration = null,
    t,
    status,
    panel,
  }: { user?: string | null; version?: number; size: number; decoration?: string | null; t: number; status: number; panel: number } = $props();
  const dot = $derived(Math.max(size * 0.32, 9));
</script>

<div class="rel noshrink">
  <DecoratedAvatar {user} {version} {size} {decoration} {t} />
  <div
    class="abs"
    style="right:-1px;bottom:-1px;width:{dot}px;height:{dot}px;border-radius:9999px;background:{rgb(status)};border:2px solid {rgb(panel)}"
  ></div>
</div>
