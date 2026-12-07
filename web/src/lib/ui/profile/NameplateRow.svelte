<!-- A list row as others see it: avatar, name and the nameplate behind them (`profile::nameplate_row`). -->
<script lang="ts">
  import type { ProfileInfo } from '../../profile.svelte';
  import { rad, readableName, rgb, rgba, ts, type Palette } from '../../theme';
  import { nameStyle } from '../../fonts';
  import Nameplate from '../Nameplate.svelte';
  import ProfileAvatar from './ProfileAvatar.svelte';

  let { id, draft, p, t }: { id: string | null; draft: ProfileInfo; p: Palette; t: number } = $props();
  const nameColor = $derived(draft.name_color != null ? readableName(draft.name_color, p.panel) : p.text);
</script>

<div
  class="rel noshrink"
  style="height:50px;padding:0 10px;border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};display:flex;align-items:center;gap:10px"
>
  <Nameplate {id} radius={10} {t} />
  <div class="rel"><ProfileAvatar src={draft.avatar} size={32} decoration={draft.decoration} {t} /></div>
  <div class="grow rel">
    <div class="truncate" style="{nameStyle(draft.font, 14)}font-weight:600;color:{rgb(nameColor)}">{draft.display_name}</div>
    <div style="font-size:{ts(11)}px;color:{rgb(p.muted)}">Online</div>
  </div>
</div>
