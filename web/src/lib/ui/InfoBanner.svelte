<!-- An informative strip with the info glyph (`widgets::banner`). -->
<script lang="ts">
  import { app } from '../state.svelte';
  import * as icons from '../icons';
  import { FONT_MD, rad, rgb, ts, withAlpha } from '../theme';
  import Icon from './Icon.svelte';
  let { text }: { text: string } = $props();
  const p = $derived(app.palette);
</script>

<div
  style="padding:8px 12px;border-radius:{rad(12)}px;display:flex;align-items:center;gap:8px;background:{withAlpha(p.accent, 0.1)};border:1px solid {withAlpha(p.accent, 0.45)}"
>
  <div style="color:{rgb(p.accent)};display:flex"><Icon glyph={icons.INFO} size={14} /></div>
  <div style="flex:1 1 0%;font-size:{ts(FONT_MD - 1)}px;color:{rgb(p.text)}">{text}</div>
</div>
