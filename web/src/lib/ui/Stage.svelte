<!-- The stage (`stage::stage`): the streams being shown in a grid, or the one pinned, with
     the pin growing out of (or shrinking back into) its place (`stage_growing`). In full
     screen it is just the video. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, lerp } from '../anim.svelte';
  import { withAlpha } from '../theme';
  import { glowCss } from '../style';
  import { stage } from '../stage.svelte';
  import type { StreamInfo } from '../types';
  import StageEmpty from './stage/StageEmpty.svelte';
  import StreamTile from './stage/StreamTile.svelte';

  let { fullscreen = false }: { fullscreen?: boolean } = $props();
  const p = $derived(app.palette);
  const cinema = $derived(stage.cinemaActive());

  /** Where the stage is laid out, for the growth of a pin (`stage_area`). */
  let areaW = $state(0);
  let areaH = $state(0);

  // The grid as the stage lays it out (outside full screen): 8 of padding around it and
  // between rows and tiles, all rows and tiles the same size.
  const GAP = 8;
  /** How far the other streams are flung, in points. */
  const FLING = 110;

  const streams = $derived(app.streams);
  const pinned = $derived(stage.focused && streams.some((s) => s.user_id === stage.focused) ? stage.focused : null);
  const growth = $derived.by(() => {
    // Each display frame while it moves.
    void clock.frame;
    return stage.focusGrowth(fullscreen);
  });

  function chunks<T>(list: T[], size: number): T[][] {
    const rows: T[][] = [];
    for (let i = 0; i < list.length; i += size) rows.push(list.slice(i, i + size));
    return rows;
  }

  const visible = $derived(streams.filter((s) => pinned == null || pinned === s.user_id));
  const cols = $derived(Math.max(1, Math.ceil(Math.sqrt(visible.length))));
  const rows = $derived(chunks(visible, cols));

  type Cell = { kind: 'blank' } | { kind: 'tile'; stream: StreamInfo; extra: string };
  /** The whole grid with the moving stream's place left empty and the others flung
   *  outwards and fading as it grows; the moving stream is laid over it, glowing, between
   *  its place and the whole stage. */
  const moving = $derived.by(() => {
    if (!growth) return null;
    const [index, grow, along] = growth;
    const count = streams.length;
    const gcols = Math.max(1, Math.ceil(Math.sqrt(count)));
    const grows = Math.ceil(count / gcols);
    const known = areaW > 0 || areaH > 0;
    const [width, height] = known ? [areaW - 2 * GAP, areaH - 2 * GAP] : [0, 0];
    const tileW = (width - GAP * (gcols - 1)) / gcols;
    const tileH = (height - GAP * (grows - 1)) / grows;
    const place = (i: number): [number, number] => [GAP + (i % gcols) * (tileW + GAP), GAP + Math.floor(i / gcols) * (tileH + GAP)];
    const [x, y] = place(index);
    const away = Math.min(Math.max(grow, 0), 1);
    const gridRows: Cell[][] = chunks(streams, gcols).map((chunk, rowIndex) =>
      chunk.map((stream, col): Cell => {
        const i = rowIndex * gcols + col;
        if (i === index) return { kind: 'blank' };
        // Straight away from the moving stream on the GPU compositor.
        const [ox, oy] = place(i);
        const [dx, dy] = [ox - x, oy - y];
        const fling = (FLING * away) / Math.max(Math.hypot(dx, dy), 1);
        return { kind: 'tile', stream, extra: `opacity:${1 - away};transform:translate3d(${dx * fling}px,${dy * fling}px,0) scale(${1 - 0.05 * away});will-change:transform,opacity;` };
      }),
    );
    const light = Math.sin(Math.PI * along);
    return {
      rows: gridRows,
      gcols,
      known,
      stream: streams[index],
      style: `position:absolute;left:0;top:0;transform:translate3d(${lerp(x, GAP, grow)}px,${lerp(y, GAP, grow)}px,0);width:${lerp(tileW, width, grow)}px;height:${lerp(tileH, height, grow)}px;box-shadow:${glowCss(p.accent, 0.6 * light, 56)};will-change:transform,width,height;`,
    };
  });
</script>

<div
  class="stage"
  bind:clientWidth={areaW}
  bind:clientHeight={areaH}
  style={cinema
    ? 'gap:8px;'
    : !fullscreen
      ? 'padding:8px;gap:8px;'
      : ''}
>
  {#if !cinema && !fullscreen && streams.length > 0}
    {#each ['top:0;left:0;border-width:2px 0 0 2px', 'top:0;right:0;border-width:2px 2px 0 0', 'bottom:0;left:0;border-width:0 0 2px 2px', 'bottom:0;right:0;border-width:0 2px 2px 0'] as mark (mark)}
      <div class="abs" style="{mark};width:14px;height:14px;border-style:solid;border-color:{withAlpha(p.text, 0.38)};pointer-events:none"></div>
    {/each}
  {/if}
  {#if streams.length === 0}
    <div class="centered"><StageEmpty /></div>
  {:else if moving}
    {#each moving.rows as row, r (r)}
      <div class="row">
        {#each row as cell, c (c)}
          {#if cell.kind === 'blank'}
            <div class="filler"></div>
          {:else}
            <StreamTile stream={cell.stream} fullscreen={false} extra={cell.extra} />
          {/if}
        {/each}
        {#each { length: moving.gcols - row.length } as _, f (f)}<div class="filler"></div>{/each}
      </div>
    {/each}
    {#if moving.known}
      <StreamTile stream={moving.stream} fullscreen={false} extra={moving.style} />
    {/if}
  {:else}
    {#each rows as row, r (r)}
      <div class="row">
        {#each row as stream (stream.user_id)}
          <StreamTile {stream} {fullscreen} bare={cinema && visible.length === 1} />
        {/each}
        <!-- Keep tiles in a partial last row the same width as the rows above. -->
        {#each { length: cols - row.length } as _, f (f)}<div class="filler"></div>{/each}
      </div>
    {/each}
  {/if}
</div>

<style>
  .stage {
    flex: 1 1 0%;
    min-width: 0;
    min-height: 0;
    position: relative;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .centered {
    flex: 1 1 0%;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .row {
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    gap: 8px;
  }
  .filler {
    flex: 1 1 0%;
    min-width: 0;
  }
</style>
