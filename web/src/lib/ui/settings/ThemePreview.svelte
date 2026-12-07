<!-- Miniature of the app drawn with a theme's colors: the group rail, the channel column and a
     chat (`settings::preview`). With a `gradient`, the columns are glass over it, as in the app. -->
<script lang="ts">
  import {
    channelSolid, contentSolid, mix, paletteCustom, rad, railSolid, rgb, withAlpha,
    type ThemeColors, type ThemeGradient, type ThemeMode,
  } from '../../theme';
  import GradientFill from './GradientFill.svelte';

  let {
    colors: c,
    gradient = null,
    mode,
    height,
  }: { colors: ThemeColors; gradient?: ThemeGradient | null; mode: ThemeMode; height: number } = $props();

  const surfaces = $derived(paletteCustom(c));
  const glass = (color: number) => (gradient ? withAlpha(color, 0.7) : rgb(color));
</script>

{#snippet line(width: number, color: number)}
  <div style="width:{width * 100}%;height:4px;flex-shrink:0;border-radius:9999px;background:{rgb(color)}"></div>
{/snippet}

{#snippet message(width: number, name: number)}
  <div style="display:flex;gap:5px">
    <div style="width:11px;height:11px;flex-shrink:0;border-radius:9999px;background:{rgb(mix(c.muted, c.elevated, 0.5))}"></div>
    <div style="flex:1 1 0%;padding-top:1px;display:flex;flex-direction:column;gap:3px">
      {@render line(0.3, name)}
      {@render line(width, c.muted)}
    </div>
  </div>
{/snippet}

{#snippet tile(color: number, radius: number)}
  <div style="width:9px;height:9px;flex-shrink:0;border-radius:{radius}px;background:{rgb(color)}"></div>
{/snippet}

<div
  style="height:{height}px;width:100%;border-radius:{rad(8)}px;overflow:hidden;border:1px solid {rgb(c.border)};background:{rgb(railSolid(surfaces))};position:relative;display:flex"
>
  {#if gradient}<GradientFill {gradient} {mode} />{/if}
  <div
    style="width:19px;position:relative;background:{glass(railSolid(surfaces))};flex-shrink:0;height:100%;padding-top:6px;display:flex;flex-direction:column;align-items:center;gap:4px"
  >
    {@render tile(c.accent, 3)}
    {@render tile(c.elevated, 5)}
    {@render tile(c.elevated, 5)}
  </div>
  <div
    style="width:26%;flex-shrink:0;height:100%;position:relative;background:{glass(channelSolid(surfaces))};padding:6px;display:flex;flex-direction:column;gap:5px"
  >
    {@render line(0.6, c.text)}
    <div style="height:9px;flex-shrink:0;border-radius:3px;background:{withAlpha(c.accent, 0.25)}"></div>
    {@render line(0.85, c.muted)}
    {@render line(0.55, c.muted)}
  </div>
  <div
    style="flex:1 1 0%;min-width:0;height:100%;position:relative;background:{glass(contentSolid(surfaces))};padding:7px;display:flex;flex-direction:column;gap:6px"
  >
    {@render message(0.8, c.text)}
    {@render message(0.5, c.accent)}
    <div style="flex:1 1 0%"></div>
    <div
      style="height:10px;flex-shrink:0;border-radius:4px;background:{rgb(c.elevated)};border:1px solid {rgb(c.border)}"
    ></div>
  </div>
</div>
