<script lang="ts">
  import { tick } from 'svelte';
  import { app } from '../state.svelte';
  import { chatSearch, type SearchFilter } from '../chatSearch.svelte';
  import { FONT, FONT_SM, hover, active, motionMs, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Avatar from './Avatar.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';

  const p = $derived(app.palette);
  const hits = $derived(chatSearch.hits);
  const filters: [Exclude<SearchFilter, null>, string, string][] = [
    ['image', 'Imagens e GIFs', line.image],
    ['link', 'Links', line.LINK],
    ['mention', 'Com você', line.AT]
  ];
  let input = $state<HTMLInputElement>();
  let list = $state<HTMLDivElement>();

  $effect(() => {
    void chatSearch.focusCount;
    if (!app.layout.mobile) input?.focus();
    input?.select();
  });

  $effect(() => () => chatSearch.close());

  $effect(() => {
    const chosen = chatSearch.chosen;
    void tick().then(() => list?.querySelector(`[data-hit="${chosen}"]`)?.scrollIntoView({ block: 'nearest' }));
  });

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      chatSearch.close();
      document.querySelector<HTMLTextAreaElement>('.composer textarea')?.focus();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      chatSearch.move(1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      chatSearch.move(-1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      chatSearch.pick(chatSearch.chosen);
      chatSearch.move(e.shiftKey ? -1 : 1);
    }
  }

  function when(at: number): string {
    const d = new Date(at);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  const summary = $derived.by(() => {
    if (!chatSearch.active) return '';
    if (hits.total === 0) return chatSearch.loading ? 'Procurando…' : 'Nada encontrado';
    const count = hits.total === 1 ? '1 resultado' : `${hits.total} resultados`;
    return chatSearch.loading ? `${count} até agora` : count;
  });
</script>

<div
  class="panel pop"
  role="presentation"
  style="width:min(440px, calc(100% - 24px));max-height:min(70%, 560px);border-radius:{rad(12)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};animation-duration:{motionMs(app.settings, 180)}ms"
>
  <div class="bar" style="border-bottom:1px solid {rgba(p.glass_border)}">
    <LineIcon name={line.SEARCH} size={17} color={rgb(p.muted)} />
    <input
      bind:this={input}
      bind:value={chatSearch.query}
      oninput={() => chatSearch.changed()}
      onkeydown={keydown}
      placeholder="Buscar nesta conversa"
      spellcheck="false"
      style="font-size:{ts(FONT + 1)}px;color:{rgb(p.text)};caret-color:{rgb(p.accent)};--placeholder:{rgb(p.muted)}"
    />
    {#if chatSearch.loading}<LoadingDots color={p.muted} />{/if}
    <div class="x center" role="presentation" use:tip={'Fechar (Esc)'} onclick={() => chatSearch.close()} style="--hover:{hover(p)}">
      <LineIcon name={line.X} size={15} color={rgb(p.muted)} />
    </div>
  </div>
  <div class="chips">
    {#each filters as [id, label, icon] (id)}
      {@const on = chatSearch.filter === id}
      <div
        class="chip"
        role="presentation"
        onclick={() => {
          chatSearch.filter = on ? null : id;
          chatSearch.changed();
          input?.focus();
        }}
        style="border-radius:{rad(7)}px;font-size:{ts(FONT_SM)}px;color:{rgb(on ? p.accent : p.muted)};background:{on ? withAlpha(p.accent, 0.16) : rgba(p.glass_elevated)};--hover:{hover(p)}"
      >
        <LineIcon name={icon} size={13} color={rgb(on ? p.accent : p.muted)} />
        {label}
      </div>
    {/each}
    <div class="grow"></div>
    <div class="noshrink" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{summary}</div>
  </div>
  {#if hits.list.length}
    <div class="results scroll-y" bind:this={list}>
      {#each hits.list as hit, i (hit.message.id)}
        <div
          class="hit"
          data-hit={i}
          role="presentation"
          onclick={() => chatSearch.pick(i)}
          style="border-radius:{rad(8)}px;background:{i === chatSearch.chosen ? active(p) : ''};--hover:{hover(p)}"
        >
          <Avatar user={hit.message.author_id} version={hit.message.author?.avatar_version ?? 0} size={28} />
          <div class="grow" style="min-width:0">
            <div style="display:flex;align-items:baseline;gap:6px">
              <div class="truncate" style="font-size:{ts(FONT_SM + 0.5)}px;font-weight:600;color:{rgb(p.text)}">{hit.message.author?.display_name ?? app.account.displayName(hit.message.author_id)}</div>
              <div class="noshrink" style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">{when(hit.message.created_at)}</div>
            </div>
            <div class="snippet" style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
              {#each hit.pieces as piece, k (k)}{#if piece.lit}<mark style="background:{withAlpha(p.accent, 0.32)};color:{rgb(p.text)}">{piece.text}</mark>{:else}{piece.text}{/if}{/each}{#if hit.pieces.length === 0}<i>{hit.message.image ? 'Imagem' : hit.message.gif ? 'GIF' : 'Mensagem'}</i>{/if}
            </div>
          </div>
        </div>
      {/each}
      {#if hits.total > hits.list.length}
        <div style="padding:8px;text-align:center;font-size:{ts(11)}px;color:{rgb(p.muted)}">Mostrando os {hits.list.length} mais recentes. Refine a busca para ver o resto.</div>
      {/if}
    </div>
  {:else if !chatSearch.active}
    <div style="padding:2px 14px 14px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
      Procura em todo o histórico desta conversa, sem ligar para acentos. Use <span style="color:{rgb(p.text)}">de:nome</span> para ver só as mensagens de alguém.
    </div>
  {/if}
</div>

<style>
  .panel {
    position: absolute;
    top: 10px;
    right: 12px;
    z-index: 20;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .bar {
    height: 44px;
    flex-shrink: 0;
    padding: 0 8px 0 12px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  input {
    flex: 1 1 0%;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    font-family: inherit;
    user-select: text;
    -webkit-user-select: text;
  }
  input::placeholder {
    color: var(--placeholder);
    opacity: 1;
  }
  .x {
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    border-radius: var(--ctl-sm);
    cursor: pointer;
  }
  .x:hover,
  .chip:hover,
  .hit:hover {
    background: var(--hover);
  }
  .chips {
    flex-shrink: 0;
    padding: 8px 12px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .chip {
    height: 26px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
    white-space: nowrap;
  }
  .results {
    flex: 1 1 auto;
    min-height: 0;
    padding: 0 6px 6px;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .hit {
    flex-shrink: 0;
    padding: 7px 8px;
    display: flex;
    gap: 10px;
    cursor: pointer;
  }
  .snippet {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  mark {
    border-radius: 3px;
    padding: 0 1px;
  }
</style>
