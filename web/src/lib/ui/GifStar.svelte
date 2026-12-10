<!-- Discord's star on a GIF, shown while the GIF is hovered (always once starred, in the
     picker): stars or unstars it without sending (`chat::favorite_star`). The parent is
     `position:relative` and carries the class `gif-group`; this shows on `.gif-group:hover`. -->
<script lang="ts">
  import { extras, FAVORITE_GOLD } from '../chatExtras.svelte';
  import { rgb } from '../theme';
  import { STAR, STAR_FILL } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Icon from './Icon.svelte';
  import type { GifResult } from '../types';

  let { gif, always = false }: { gif: GifResult; always?: boolean } = $props();
  const starred = $derived(extras.isFavoriteGif(gif.url));
  const shown = $derived(always && starred);
</script>

<div
  class="star"
  class:shown
  role="presentation"
  use:tip={starred ? 'Remover dos favoritos' : 'Adicionar aos favoritos'}
  onclick={(e) => {
    e.stopPropagation();
    extras.toggleFavoriteGif(gif);
  }}
  style="color:{starred ? rgb(FAVORITE_GOLD) : '#ffffff'}"
>
  <Icon glyph={starred ? STAR_FILL : STAR} size={14} />
</div>

<style>
  .star {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 28px;
    height: 28px;
    border-radius: var(--ctl-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: rgba(0, 0, 0, 0.55);
    opacity: 0;
  }
  .star.shown,
  :global(.gif-group:hover) .star {
    opacity: 1;
  }
  .star:hover {
    background: rgba(0, 0, 0, 0.8);
  }
</style>
