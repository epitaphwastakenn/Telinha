<!-- Zero-size SVG <filter> definition for GPU tone-mapping (Anti-HDR & Shadow Boost).
     Only mounts a <filter> node when curve/warmth transfer is active. -->
<script lang="ts">
  import {
    buildToneMapTable,
    buildWarmthMatrix,
    needsCurveFilter,
    svgFilterId,
    type StreamFilterConfig,
  } from '../../videoFilters';

  let {
    scope = 'main',
    streamId,
    config,
  }: {
    scope?: string;
    streamId: string;
    config: StreamFilterConfig;
  } = $props();

  const active = $derived(needsCurveFilter(config));
  const id = $derived(svgFilterId(scope, streamId));
  const hasCurve = $derived(config.antiHdr > 0 || config.shadows > 0);
  const table = $derived(hasCurve ? buildToneMapTable(config.antiHdr, config.shadows) : '');
  const warmth = $derived(buildWarmthMatrix(config.warmth));
</script>

{#if active}
  <svg width="0" height="0" aria-hidden="true" style="position:absolute;width:0;height:0;pointer-events:none;overflow:hidden">
    <defs>
      <filter {id} color-interpolation-filters="sRGB" x="0%" y="0%" width="100%" height="100%">
        {#if hasCurve && warmth}
          <feComponentTransfer result="tonemapped">
            <feFuncR type="table" tableValues={table} />
            <feFuncG type="table" tableValues={table} />
            <feFuncB type="table" tableValues={table} />
          </feComponentTransfer>
          <feColorMatrix in="tonemapped" type="matrix" values={warmth} />
        {:else if hasCurve}
          <feComponentTransfer>
            <feFuncR type="table" tableValues={table} />
            <feFuncG type="table" tableValues={table} />
            <feFuncB type="table" tableValues={table} />
          </feComponentTransfer>
        {:else if warmth}
          <feColorMatrix type="matrix" values={warmth} />
        {/if}
      </filter>
    </defs>
  </svg>
{/if}
