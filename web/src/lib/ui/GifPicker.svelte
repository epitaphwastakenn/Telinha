<!-- The GIF picker (`chat::gif_panel`): Klipy search, "Favoritos | Em alta" tabs while the
     search is empty, the grid of GIFs two to a row, and the favorites list. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { extras, FAVORITE_GOLD } from '../chatExtras.svelte';
  import { stage } from '../stage.svelte';
  import { FONT, FONT_SM, hover, rad, railBg, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss, gradient } from '../style';
  import { line, SEARCH, STAR_FILL } from '../icons';
  import { tip } from '../tooltip.svelte';
  import { gifSeconds, gifSpeed } from '../gifClip';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import LoadingDots from './LoadingDots.svelte';
  import Switch from './Switch.svelte';
  import GifStar from './GifStar.svelte';
  import TextField from './TextField.svelte';
  import type { GifResult } from '../types';

  /** GIF picker tiles: two per row. */
  const GIF_TILE: [number, number] = [212, 132];
  const GIF_GAP = 8;

  const p = $derived(app.palette);
  const searching = $derived(extras.gif_query.trim() !== '');
  const shown = $derived(extras.gif_shown);
  const title = $derived(shown ? `Resultados para "${shown}"` : 'Em alta');
  const favorites = $derived(app.settings.favorite_gifs as GifResult[]);
  const showingFavorites = $derived(extras.showingFavoriteGifs());
  const results = $derived(extras.gif_results);
  const pairs = $derived.by(() => {
    const rows: GifResult[][] = [];
    for (let i = 0; i < favorites.length; i += 2) rows.push(favorites.slice(i, i + 2));
    return rows;
  });

  const pairH = GIF_TILE[1] + GIF_GAP;
  const overscan = 3;
  let favScroller = $state<HTMLDivElement>();
  let favTop = $state(0);
  let favH = $state(0);
  const favClamped = $derived(Math.max(0, Math.min(favTop, pairs.length * pairH - favH)));
  const favFirst = $derived(Math.max(0, Math.floor(favClamped / pairH) - overscan));
  const favLast = $derived(Math.min(pairs.length, Math.ceil((favClamped + (favH || 600)) / pairH) + overscan));
  const favShown = $derived(pairs.slice(favFirst, favLast));

  $effect(() => {
    favTop = favScroller?.scrollTop ?? 0;
  });

  const forScreen = $derived(extras.gif_for?.target === 'screen');
  const style = $derived(stage.gifs.style());
  const coverPct = $derived(Math.round(style.cover * 100));
  const plain = (n: number) => n.toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 2 });

  let field = $state<HTMLInputElement | null>(null);

  function drag(e: PointerEvent, pick: (at: number, save: boolean) => void) {
    if (e.button !== 0) return;
    const track = e.currentTarget as HTMLElement;
    const set = (x: number, save: boolean) => {
      const box = track.getBoundingClientRect();
      pick(Math.min(1, Math.max(0, (x - box.left) / Math.max(box.width, 1))), save);
    };
    track.setPointerCapture(e.pointerId);
    set(e.clientX, false);
    const move = (m: PointerEvent) => set(m.clientX, false);
    const up = (u: PointerEvent) => {
      set(u.clientX, true);
      track.removeEventListener('pointermove', move);
      track.removeEventListener('pointerup', up);
      track.removeEventListener('pointercancel', up);
    };
    track.addEventListener('pointermove', move);
    track.addEventListener('pointerup', up);
    track.addEventListener('pointercancel', up);
  }

  // `set_field(GifSearch)` + `select_all`: the search takes the keyboard when the picker opens.
  $effect(() => {
    if (!field) return;
    // Not on a phone: the keyboard would cover the picker.
    if (!app.layout.mobile) field.focus();
    field.select();
  });
</script>

{#snippet tile(gif: GifResult)}
  <div
    class="tile gif-group"
    role="presentation"
    use:tip={forScreen ? 'Escolher e posicionar na tela' : gif.title === '' ? 'Enviar GIF' : gif.title}
    onclick={() => extras.pickGif(gif)}
    style="width:{GIF_TILE[0]}px;height:{GIF_TILE[1]}px;border-radius:{rad(8)}px;background:{rgba(p.glass_elevated)};--accent:{rgb(p.accent)}"
  >
    <img src={gif.preview} alt="" data-animated="true" loading="lazy" draggable="false" />
    <GifStar {gif} always />
  </div>
{/snippet}

{#snippet slider(label: string, at: number, value: string, pick: (at: number, save: boolean) => void)}
  <div class="cover" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}">
    <div style="width:74px;flex-shrink:0;font-weight:600">{label}</div>
    <div class="cover-track" role="presentation" onpointerdown={(e) => drag(e, pick)}>
      <div class="cover-line" style="width:100%;background:{rgba(p.glass_border)}"></div>
      <div class="cover-line" style="width:{at * 100}%;background:{gradient(90, withAlpha(p.accent, 0.55), 0, rgb(p.accent), 1)}"></div>
      <div class="cover-knob" style="left:{at * 100}%;border:2px solid {rgb(p.accent)};box-shadow:{elevationCss(0.5)}"></div>
    </div>
    <div style="width:82px;flex-shrink:0;text-align:right;font-weight:600;color:{rgb(p.accent)}">{value}</div>
  </div>
{/snippet}

{#snippet tab(label: string, star: boolean, on: boolean, click: () => void)}
  <div
    class="tab"
    class:off={!on}
    role="presentation"
    onclick={click}
    style="font-size:{ts(FONT_SM)}px;color:{rgb(on ? p.text : p.muted)};background:{on ? withAlpha(p.accent, 0.2) : ''};--hover:{hover(p)}"
  >
    {#if star}
      <div style="color:{rgb(on ? FAVORITE_GOLD : p.muted)};display:flex"><Icon glyph={STAR_FILL} size={12} /></div>
    {/if}
    {label}
  </div>
{/snippet}

<div class="panel">
  <div style="padding:10px;display:flex;flex-direction:column;gap:8px">
    <TextField
      bind:value={extras.gif_query}
      bind:input={field}
      glyph={SEARCH}
      placeholder="Buscar no Klipy"
      oninput={() => extras.gifQueryChanged()}
    />
    {#if searching}
      <div class="header" style="gap:8px;font-size:{ts(11)}px;color:{rgb(p.muted)};font-weight:600">
        {title}
        {#if extras.gif_loading && !showingFavorites}<LoadingDots color={p.muted} />{/if}
      </div>
    {:else}
      <div class="header" style="gap:4px">
        {@render tab(`Favoritos (${favorites.length})`, true, extras.gif_favorites, () => (extras.gif_favorites = true))}
        {@render tab('Em alta', false, !extras.gif_favorites, () => (extras.gif_favorites = false))}
        {#if extras.gif_loading && !showingFavorites}<LoadingDots color={p.muted} />{/if}
      </div>
    {/if}
  </div>
  {#if showingFavorites}
    {#if favorites.length === 0}
      <div class="grow empty">
        <div style="color:{rgb(FAVORITE_GOLD)};display:flex"><Icon glyph={STAR_FILL} size={30} /></div>
        <div style="font-size:{ts(FONT + 1)}px;font-weight:600;color:{rgb(p.text)}">Nenhum GIF favorito ainda</div>
        <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
          Passe o mouse num GIF, aqui ou no chat, e clique na estrela para guardá-lo nesta aba.
        </div>
      </div>
    {:else}
      <div
        class="grow scroll-y"
        bind:this={favScroller}
        bind:clientHeight={favH}
        onscroll={(e) => (favTop = e.currentTarget.scrollTop)}
        style="padding:0 10px"
      >
        <div class="rel" style="height:{pairs.length * pairH}px">
          <div class="abs" style="left:0;right:0;top:{favFirst * pairH}px">
            {#each favShown as pair, k (favFirst + k)}
              <div style="height:{pairH}px;display:flex;gap:{GIF_GAP}px">
                {#each pair as gif (gif.url)}{@render tile(gif)}{/each}
              </div>
            {/each}
          </div>
        </div>
      </div>
    {/if}
  {:else}
    <div
      class="grid grow scroll-y"
      style={!results || 'error' in results || results.ok.length === 0 ? 'align-items:center;justify-content:center' : ''}
    >
      {#if !results}
        <LoadingDots color={p.accent} />
      {:else if 'error' in results}
        <div class="error">
          <LineIcon name={line.X} size={28} color={rgb(p.danger)} />
          <div style="font-size:{ts(FONT)}px;color:{rgb(p.text)}">{results.error}</div>
        </div>
      {:else if results.ok.length === 0}
        <div style="font-size:{ts(FONT)}px;color:{rgb(p.muted)}">Nenhum GIF encontrado.</div>
      {:else}
        {#each results.ok as gif (gif.url)}{@render tile(gif)}{/each}
      {/if}
    </div>
  {/if}
  {#if forScreen}
    <div style="padding:5px 0;flex-shrink:0;border-top:1px solid {rgba(p.glass_border)}">
      {@render slider('Tamanho', (coverPct - 10) / 90, coverPct >= 100 ? 'Tela inteira' : `${coverPct}%`, (at, save) => stage.gifs.setCover(0.1 + at * 0.9, save))}
      {@render slider('Duração', (style.seconds - gifSeconds.min) / (gifSeconds.max - gifSeconds.min), `até ${plain(style.seconds)} s`, (at, save) => stage.gifs.setSeconds(gifSeconds.min + at * (gifSeconds.max - gifSeconds.min), save))}
      {@render slider('Velocidade', (style.speed - gifSpeed.min) / (gifSpeed.max - gifSpeed.min), `${plain(style.speed)}×`, (at, save) => stage.gifs.setSpeed(gifSpeed.min + at * (gifSpeed.max - gifSpeed.min), save))}
      <div
        class="cover cutout"
        role="presentation"
        use:tip={'Se o GIF tiver fundo de uma cor só (preto, branco, verde...), ele aparece recortado, sem o fundo'}
        onclick={() => stage.gifs.toggleCutout()}
        style="font-size:{ts(FONT_SM)}px;color:{rgb(p.text)};--hover:{hover(p)}"
      >
        <div style="flex:1 1 0%;font-weight:600">Tirar fundo sólido</div>
        <Switch on={style.cutout} />
      </div>
    </div>
  {/if}
  <div class="footer" style="background:{railBg(p)};font-size:{ts(10)}px;color:{rgb(p.muted)}">Powered by KLIPY</div>
</div>

<style>
  .panel {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .header {
    display: flex;
    align-items: center;
  }
  .tab {
    height: 28px;
    padding: 0 10px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    font-weight: 600;
  }
  .tab.off:hover {
    background: var(--hover) !important;
  }
  .empty {
    padding: 0 32px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    text-align: center;
  }
  .grid {
    padding: 0 10px 10px;
    display: flex;
    flex-wrap: wrap;
    align-content: flex-start;
    gap: 8px;
  }
  .error {
    max-width: 320px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    text-align: center;
  }
  .tile {
    position: relative;
    flex-shrink: 0;
    overflow: hidden;
    cursor: pointer;
    border: 2px solid transparent;
  }
  .tile:hover {
    border-color: var(--accent);
  }
  .tile img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cover {
    height: 32px;
    padding: 0 14px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .cutout {
    cursor: pointer;
  }
  .cutout:hover {
    background: var(--hover);
  }
  .cover-track {
    position: relative;
    flex: 1 1 0%;
    height: 28px;
    cursor: pointer;
    touch-action: none;
  }
  .cover-line {
    position: absolute;
    top: 11px;
    left: 0;
    height: 6px;
    border-radius: 9999px;
  }
  .cover-knob {
    position: absolute;
    top: 5px;
    margin-left: -9px;
    width: 18px;
    height: 18px;
    border-radius: 9999px;
    background: #ffffff;
    box-sizing: border-box;
  }
  .footer {
    height: 28px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 600;
  }
</style>
