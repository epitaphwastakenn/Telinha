<script lang="ts">
  import { app } from '../../state.svelte';
  import { guides, rich, type Topic } from '../../guide';
  import { openUrl } from '../../open';
  import * as icons from '../../icons';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import Btn from '../Btn.svelte';
  import Shot from './Shot.svelte';

  let { topic }: { topic: Topic } = $props();

  const p = $derived(app.palette);
  const steps = $derived(guides[topic]);
</script>

<div class="guide">
  {#each steps as step, i (i)}
    <div class="step">
      <div class="number" style="border-radius:{rad(999)}px;background:{withAlpha(p.accent, 0.16)};border:1px solid {withAlpha(p.accent, 0.4)};color:{rgb(p.text)};font-size:{ts(FONT_SM)}px">{i + 1}</div>
      <div class="body">
        <div style="font-size:{ts(FONT)}px;line-height:1.45;color:{rgb(p.muted)}">
          {#each rich(step.text) as part, j (j)}{#if part.strong}<span style="font-weight:600;color:{rgb(p.text)}">{part.text}</span>{:else}{part.text}{/if}{/each}
        </div>
        {#if step.items}
          <div class="items">
            {#each step.items as item (item)}
              <div class="item selectable" style="border-radius:{rad(7)}px;background:{withAlpha(p.base, 0.45)};border:1px solid {rgba(p.glass_border)};font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}">{item}</div>
            {/each}
          </div>
        {/if}
        {#if step.link}
          {@const [label, url] = step.link}
          <Btn tone="secondary" glyph={icons.LINK} text={label} onclick={() => openUrl(url)} style="height:34px;align-self:flex-start" />
        {/if}
        {#if step.shot}<Shot name={step.shot} alt={`Passo ${i + 1}`} />{/if}
      </div>
    </div>
  {/each}
</div>

<style>
  .guide {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .step {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .number {
    width: 22px;
    height: 22px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 600;
  }
  .body {
    flex: 1 1 0%;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 1px;
  }
  .items {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .item {
    padding: 4px 8px;
    font-weight: 600;
  }
  .selectable {
    user-select: text;
    -webkit-user-select: text;
  }
</style>
