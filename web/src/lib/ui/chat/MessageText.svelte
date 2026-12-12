<script lang="ts">
  import { contentSolid, FONT, hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { line } from '../../icons';
  import { openUrl } from '../../open';
  import { profile } from '../../profile.svelte';
  import type { Span } from '../../markup';
  import { cutSpan, type Look } from '../../chat/look';
  import LineIcon from '../LineIcon.svelte';
  import { chatScope, mentionGold } from './scope.svelte';

  let { look, id }: { look: Look; id: string } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const me = $derived(scope.me);
  const revealed = $derived(scope.revealed);
  const copiedCode = $derived(scope.copiedCode);
</script>

{#snippet inline(spans: Span[], look: Look, id: string)}
  {#each spans as span, s (s)}
    {@const key = `${id}:${span.spoiler}`}
    {@const hidden = span.spoiler != null && !revealed.has(key)}
    <span
      class:b={span.bold}
      class:it={span.italic}
      class:u={span.underline}
      class:st={span.strike}
      class:code={span.code}
      class:spoiler={span.spoiler != null}
      class:hidden
      role="presentation"
      onclick={hidden ? (e) => { e.stopPropagation(); scope.reveal(key); } : undefined}
    >{#each cutSpan(span, look) as piece, i (i)}{#if piece.link}<span class="link" data-url={piece.link.url} style="color:{rgb(p.blue)}" role="presentation" onclick={() => openUrl(piece.link!.url)}>{piece.text}</span>{:else if piece.mention}{@const tint = piece.mention.user === me ? mentionGold : p.accent}<span
          class="mention"
          role="presentation"
          onclick={(e) => profile.openCard(piece.mention!.user, e.clientX, e.clientY)}
          style="color:{rgb(scope.readableCached(tint, contentSolid(p)))};--bg:{withAlpha(tint, 0.22)};--bg-lit:{withAlpha(tint, 0.42)};font-weight:500"
        >{piece.text}</span>{:else}{piece.text}{/if}{/each}</span>
  {/each}
{/snippet}

<div class="message-text" style="--code-bg:{withAlpha(p.base, 0.55)};--code-border:{rgba(p.glass_border)};--spoiler:{rgb(p.muted)};--spoiler-open:{withAlpha(p.text, 0.1)}">
  {#each look.blocks as block, b (b)}
    {#if block.kind === 'text'}
      {@render inline(block.spans, look, id)}
    {:else if block.kind === 'code'}
      {@const key = `${id}/${b}`}
      <div class="code-block" style="border-radius:{rad(8)}px">
        <div class="code-head" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">
          <div class="grow">{block.lang}</div>
          <div class="copy" role="presentation" onclick={() => scope.copyCode(key, block.text)} style="--hover:{hover(p)}">
            <LineIcon name={copiedCode === key ? line.CHECK : line.COPY} size={13} color={rgb(copiedCode === key ? p.green : p.muted)} />
            {copiedCode === key ? 'Copiado' : 'Copiar'}
          </div>
        </div>
        <pre style="font-size:{ts(FONT)}px;line-height:{ts(20)}px">{block.text}</pre>
      </div>
    {:else if block.kind === 'quote'}
      <div class="quote" style="border-left:3px solid {withAlpha(p.muted, 0.6)}">{@render inline(block.spans, look, id)}</div>
    {:else if block.kind === 'heading'}
      <div style="font-size:{ts([0, 22, 18, 16][block.level])}px;line-height:1.35;font-weight:600;margin:4px 0 2px">{@render inline(block.spans, look, id)}</div>
    {:else}
      <div class="bullet"><span style="color:{rgb(p.muted)}">•</span><div>{@render inline(block.spans, look, id)}</div></div>
    {/if}
  {/each}
</div>

<style>
  :global(.mobile) .message-text {
    user-select: none;
    -webkit-user-select: none;
  }
  .message-text {
    white-space: pre-wrap;
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
  .b {
    font-weight: 700;
  }
  .it {
    font-style: italic;
  }
  .u {
    text-decoration: underline;
  }
  .st {
    text-decoration: line-through;
  }
  .u.st {
    text-decoration: underline line-through;
  }
  .code {
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--code-bg);
    font-family: 'Cascadia Code', Consolas, monospace;
    font-size: 0.88em;
  }
  .spoiler {
    border-radius: 4px;
    background: var(--spoiler-open);
    transition: background 0.15s, color 0.15s;
  }
  .spoiler.hidden {
    background: var(--spoiler);
    color: transparent;
    cursor: pointer;
    user-select: none;
    -webkit-user-select: none;
  }
  .spoiler.hidden * {
    color: transparent !important;
    background: transparent !important;
    pointer-events: none;
  }
  .quote {
    margin: 2px 0;
    padding-left: 10px;
  }
  .bullet {
    display: flex;
    gap: 8px;
  }
  .code-block {
    white-space: normal;
    margin: 4px 0;
    max-width: 720px;
    background: var(--code-bg);
    border: 1px solid var(--code-border);
    overflow: hidden;
  }
  .code-head {
    height: 26px;
    padding: 0 4px 0 10px;
    display: flex;
    align-items: center;
    font-family: 'Cascadia Code', Consolas, monospace;
    user-select: none;
    -webkit-user-select: none;
  }
  .copy {
    height: 22px;
    padding: 0 6px;
    border-radius: 5px;
    display: flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    font-family: inherit;
  }
  .copy:hover {
    background: var(--hover);
  }
  pre {
    max-height: 420px;
    margin: 0;
    padding: 2px 10px 10px;
    overflow: auto;
    font-family: 'Cascadia Code', Consolas, monospace;
    white-space: pre;
    tab-size: 4;
  }
  .link {
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
    text-decoration-thickness: 1px;
  }
  .mention {
    background: var(--bg);
    cursor: pointer;
  }
  .mention:hover {
    background: var(--bg-lit);
  }
</style>
