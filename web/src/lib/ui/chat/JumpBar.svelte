<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT_SM, rad, readableName, rgb, ts } from '../../theme';
  import { line } from '../../icons';
  import { jumpLabel } from '../../chat/labels';
  import LineIcon from '../LineIcon.svelte';

  let { newBelow, toPresent }: { newBelow: number; toPresent: () => void } = $props();
  const p = $derived(app.palette);
</script>

<div class="rel" style="height:0">
  <div
    class="jump"
    role="presentation"
    onclick={toPresent}
    style="border-radius:{rad(8)}px;background:{rgb(p.accent)};font-size:{ts(FONT_SM)}px;color:{rgb(readableName(0xffffff, p.accent))}"
  >
    {jumpLabel(newBelow)}
    <div style="display:flex;align-items:center;gap:4px">
      Ir para o presente
      <LineIcon name={line.ARROW_DOWN} size={14} color={rgb(readableName(0xffffff, p.accent))} />
    </div>
  </div>
</div>

<style>
  .jump {
    position: absolute;
    bottom: 6px;
    left: 16px;
    right: 16px;
    height: 30px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
    font-weight: 600;
  }
</style>
