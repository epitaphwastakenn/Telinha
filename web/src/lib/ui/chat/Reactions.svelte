<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT_SM, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { tip } from '../../tooltip.svelte';
  import { extras } from '../../chatExtras.svelte';
  import { reactionLine } from '../../chat/labels';
  import type { ChatMessage } from '../../types';
  import { chatScope } from './scope.svelte';

  let { message }: { message: ChatMessage } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const me = $derived(scope.me);
</script>

{#if message.reactions.length}
  <div style="margin-top:4px;display:flex;flex-wrap:wrap;gap:4px">
    {#each message.reactions as reaction (reaction.emoji)}
      {@const mine = reaction.users.includes(me)}
      <div
        class="reaction"
        role="presentation"
        onclick={(e) => {
          e.stopPropagation();
          extras.toggleReaction(message.id, reaction.emoji);
        }}
        use:tip={reactionLine(reaction.users.map((u) => app.account.displayName(u)), reaction.emoji)}
        style="height:24px;padding:0 6px;border-radius:{rad(8)}px;background:{mine ? withAlpha(p.accent, 0.18) : rgba(p.glass_elevated)};border:1px solid {mine ? withAlpha(p.accent, 0.8) : 'transparent'};--hover:{withAlpha(p.accent, 0.5)}"
      >
        <div style="font-size:{ts(15)}px">{reaction.emoji}</div>
        <div style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(mine ? p.accent : p.muted)}">{reaction.users.length}</div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .reaction {
    display: flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
  }
  .reaction:hover {
    border-color: var(--hover) !important;
  }
</style>
