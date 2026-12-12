<script lang="ts">
  import { app, messageLimit } from '../../state.svelte';
  import { rgb, ts } from '../../theme';
  import { limitNote, storedLabel, typingLine as typingLineOf } from '../../chat/labels';
  import LoadingDots from '../LoadingDots.svelte';
  import { chatScope } from './scope.svelte';

  const scope = chatScope();
  const p = $derived(scope.palette);
  const chat = $derived(scope.chat);
  const typing = $derived(Object.keys(app.chat.typing[scope.room] ?? {}).map((u) => app.account.displayName(u)));
  const typingLine = $derived(typingLineOf(typing));
  const stored = $derived(chat?.total ?? 0);
  const limit = $derived(chat && chat.limit > 0 ? chat.limit : messageLimit);
  const note = $derived(limitNote(stored, limit, app.layout.columns.content < 700, p.danger, p.muted));
</script>

<div class="under-note" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
  {#if typingLine}
    <LoadingDots color={p.muted} style="opacity:0.8" />
    <div style="font-weight:600">{typingLine}</div>
  {/if}
  <div class="grow"></div>
  <div style="display:flex;align-items:center;gap:8px;min-width:0">
    {#if note.warning}
      <div class="truncate" style="color:{rgb(note.color)}">{note.warning}</div>
    {/if}
    {#if note.warning}
      <div class="noshrink" style="color:{rgb(note.color)};font-weight:600">{storedLabel(stored, limit)}</div>
    {/if}
  </div>
</div>

<style>
  .under-note {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 0;
    height: 16px;
    display: flex;
    align-items: center;
    gap: 8px;
    pointer-events: none;
  }
</style>
