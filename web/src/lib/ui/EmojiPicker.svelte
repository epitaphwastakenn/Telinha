<!-- The emoji picker (`chat::emoji_panel`): search, category tabs, the grid of emojis in
     rows of nine, and a footer naming the emoji under the mouse. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { app } from '../state.svelte';
  import { extras } from '../chatExtras.svelte';
  import { CATEGORIES, code, emojiRows, find, search } from '../emoji';
  import { FONT, FONT_SM, hover, rad, railBg, rgb, rgba, ts } from '../theme';
  import { line, SEARCH } from '../icons';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';
  import TextField from './TextField.svelte';

  const EMOJI_CELL = 42;
  /** Space left of the first emoji of a row. */
  const EMOJI_PAD = 4;
  /** Size of the emojis in the picker. */
  const EMOJI_GLYPH = 26;

  const p = $derived(app.palette);
  const built = $derived(emojiRows(extras.emoji_query, app.settings.recent_emojis));
  const rows = $derived(built.rows);
  const searching = $derived(extras.emoji_query.trim() !== '');
  const hovered = $derived(extras.emoji_hover ? find(extras.emoji_hover) : undefined);
  const hasRecent = $derived(app.settings.recent_emojis.length > 0);
  const tabs = $derived([['Usados recentemente', 'clock'] as [string, string], ...CATEGORIES]);

  let scroller = $state<HTMLDivElement>();
  let field = $state<HTMLInputElement | null>(null);

  // `set_field(EmojiSearch)`: the search takes the keyboard when the picker opens.
  $effect(() => {
    // Not on a phone: the keyboard would cover the picker.
    if (!app.mobile) field?.focus();
  });

  async function goTo(start: number | undefined) {
    extras.emoji_query = '';
    await tick();
    if (start !== undefined && scroller) scroller.scrollTop = start * EMOJI_CELL;
  }
</script>

<div class="panel">
  <div style="padding:10px;border-bottom:1px solid {rgba(p.glass_border)}">
    <!-- Enter picks the first result (`chat_key`, `Field::EmojiSearch`). -->
    <TextField
      bind:value={extras.emoji_query}
      bind:input={field}
      glyph={SEARCH}
      placeholder="Encontre o emoji perfeito"
      onenter={() => {
        const first = search(extras.emoji_query, 1)[0];
        if (first) extras.pickEmoji(first.glyph);
      }}
    />
  </div>
  <div class="grow" style="display:flex">
    {#if !searching}
      <div class="tabs" style="background:{railBg(p)}">
        {#each tabs as [label, icon], i (i)}
          {#if !(i === 0 && !hasRecent)}
            <div
              class="tab"
              role="presentation"
              use:tip={label}
              onclick={() => goTo(built.starts[i])}
              style="border-radius:{rad(8)}px;--hover:{hover(p)}"
            >
              <LineIcon name={icon} size={18} color={rgb(p.muted)} />
            </div>
          {/if}
        {/each}
      </div>
    {/if}
    <div class="col grow" style="min-width:0;height:100%;{rows.length === 0 ? 'align-items:center;justify-content:center' : ''}">
      {#if rows.length === 0}
        <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">Nenhum emoji encontrado.</div>
      {:else}
        <div class="grow col rel">
          <div class="list scroll-y" bind:this={scroller}>
            {#each rows as row, i (i)}
              {#if 'title' in row}
                <div class="title" style="height:{EMOJI_CELL}px;font-size:{ts(11)}px;color:{rgb(p.muted)}">{row.title}</div>
              {:else}
                <div class="emojis" style="height:{EMOJI_CELL}px;padding:0 {EMOJI_PAD}px">
                  {#each row.glyphs as glyph (glyph)}
                    <div
                      class="cell"
                      role="presentation"
                      onpointermove={() => {
                        if (extras.emoji_hover !== glyph) extras.emoji_hover = glyph;
                      }}
                      onclick={() => extras.pickEmoji(glyph)}
                      style="width:{EMOJI_CELL}px;height:{EMOJI_CELL}px;font-size:{ts(EMOJI_GLYPH)}px;border-radius:{rad(6)}px;background:{extras.emoji_hover === glyph ? hover(p) : 'transparent'}"
                    >{glyph}</div>
                  {/each}
                </div>
              {/if}
            {/each}
          </div>
        </div>
      {/if}
    </div>
  </div>
  <div class="footer" style="background:{railBg(p)}">
    {#if hovered}
      <div style="font-size:{ts(28)}px">{hovered.glyph}</div>
      <div style="min-width:0">
        <div class="truncate" style="font-size:{ts(FONT + 1)}px;font-weight:600;color:{rgb(p.text)}">{code(hovered)}</div>
        <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{hovered.name}</div>
      </div>
    {:else}
      <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Dica: digite :nome: em qualquer texto, como :joy: ou :fogo:</div>
    {/if}
  </div>
</div>

<style>
  .panel {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .tabs {
    width: 48px;
    flex-shrink: 0;
    padding: 8px 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .tab {
    width: 34px;
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .tab:hover {
    background: var(--hover);
  }
  .list {
    flex: 1 1 0%;
    min-height: 0;
  }
  .title {
    padding: 0 8px 6px;
    display: flex;
    align-items: flex-end;
    font-weight: 700;
  }
  .emojis {
    display: flex;
    cursor: pointer;
  }
  .cell {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .footer {
    height: 52px;
    flex-shrink: 0;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
</style>
