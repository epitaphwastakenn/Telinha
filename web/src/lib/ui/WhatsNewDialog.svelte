<!-- The "Novidades" dialog's body (`whatsnew.rs`'s `changelog_view`): the banner, the releases and the footer. -->
<script lang="ts">
  import { snap } from '../snap';
  let snapShift = $state('0px 0px');
  import { app } from '../state.svelte';
  import { changelog, closeChangelog, type Item, type Release, type Section } from '../changelog.svelte';
  import { easeOutCubic, useClock } from '../anim.svelte';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha, type Palette } from '../theme';
  import { elevationCss } from '../style';
  import * as icons from '../icons';
  import Btn from './Btn.svelte';
  import Icon from './Icon.svelte';

  useClock();
  const releases = $derived(changelog.open);
  let bannerW = $state(0);

  /** Label, glyph and colour of a section. */
  function sectionStyle(section: Section, p: Palette): [string, string, number] {
    switch (section) {
      case 'new':
        return ['Novidades', icons.STAR, p.accent];
      case 'improved':
        return ['Melhorias', icons.BOLT, p.blue];
      default:
        return ['Correções', icons.REPAIR, p.green];
    }
  }

  // Escape and Enter close it; the other keys do nothing while it is up.
  $effect(() => {
    if (!releases) return;
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape' || e.key === 'Enter') closeChangelog();
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    addEventListener('keydown', key, true);
    return () => removeEventListener('keydown', key, true);
  });
</script>

{#if releases}
  {@render dialog(releases)}
{/if}

{#snippet dialog(list: Release[])}
  {@const p = app.palette}
  {@const latest = list[0]}
  {@const anim = changelog.anim}
  {@const shown = easeOutCubic(anim)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="backdrop" style="background:{withAlpha(0, 0.55 * anim)}" onmousedown={(e) => e.button === 0 && closeChangelog()}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="modal"
      use:snap={{ moves: anim, set: (t) => (snapShift = t) }}
      style="translate:{snapShift};border-radius:{rad(20)}px;background:{withAlpha(p.panel, 0.99)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.4)};opacity:{easeOutCubic(anim)};margin-top:{(1 - shown) * 30}px;color:{rgb(p.text)}"
      onmousedown={(e) => e.stopPropagation()}
    >
      {@render banner(latest)}
      <div class="scroll scroll-y">
        <div style="display:flex;flex-direction:column;gap:20px">
          {#each list as release, index (index)}
            {@render releaseView(release, index === 0)}
          {/each}
        </div>
      </div>
      <div class="foot" style="border-top:1px solid {rgba(p.glass_border)}">
        <div style="flex:1 1 0%;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Reveja quando quiser em Configurações → Conta.</div>
        <!-- The accent glow would spill past the modal onto the translucent backdrop. -->
        <Btn
          tone="primary"
          glyph={icons.CHECK}
          text="Entendi"
          onclick={closeChangelog}
          style="padding:0 20px;--shadow:{elevationCss(0.4)};--shadow-lit:{elevationCss(0.4)}"
        />
      </div>
    </div>
  </div>
{/snippet}

{#snippet banner(latest: Release)}
  {@const p = app.palette}
  <div class="banner" bind:clientWidth={bannerW} style="border-bottom:1px solid {rgba(p.glass_border)}">
    <div class="head">
      <img src="/brand.png" alt="" width="40" height="40" style="object-fit:contain;flex-shrink:0" />
      <div style="flex:1 1 0%;min-width:0;color:{rgb(p.text)}">
        <div style="display:flex;align-items:baseline;gap:8px">
          <div style="font-size:{ts(20)}px;font-weight:600">Novidades</div>
          <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">v{latest.version}{latest.date ? ` · ${latest.date}` : ''}</div>
        </div>
        <div style="margin-top:4px;font-size:{ts(FONT + 1)}px;color:{withAlpha(p.text, 0.8)}">{latest.headline}</div>
      </div>
    </div>
    <div class="close pointer" role="button" tabindex="-1" onclick={closeChangelog} onkeydown={() => {}} style="color:{rgb(p.muted)};--hover:{withAlpha(p.text, 0.08)};--text:{rgb(p.text)}">
      <Icon glyph={icons.CLOSE} size={10} />
    </div>
  </div>
{/snippet}

{#snippet releaseView(release: Release, first: boolean)}
  {@const p = app.palette}
  <div style="display:flex;flex-direction:column;gap:16px">
    {#if !first}
      <div style="padding-top:8px;display:flex;align-items:center;gap:12px">
        <div style="height:1px;flex:1 1 0%;background:{rgba(p.glass_border)}"></div>
        <div style="font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(p.muted)}">v{release.version} · {release.date}</div>
        <div style="height:1px;flex:1 1 0%;background:{rgba(p.glass_border)}"></div>
      </div>
    {/if}
    {#if !first && release.headline}
      <div style="font-size:{ts(15)}px;font-weight:600">{release.headline}</div>
    {/if}
    {#each release.sections as [section, items], s (s)}
      {@const [label, glyph, color] = sectionStyle(section, p)}
      <div style="display:flex;flex-direction:column;gap:8px">
        <div
          style="display:flex;align-items:center;gap:8px;font-size:{ts(FONT_SM)}px;font-weight:600;color:{rgb(p.muted)}"
        >
          {label}
          <div style="height:1px;flex:1 1 0%;background:{rgba(p.glass_border)}"></div>
        </div>
        <div style="display:flex;flex-direction:column;gap:8px">
          {#each items as item, i (i)}
            {@render itemView(section, item, glyph, color)}
          {/each}
        </div>
      </div>
    {/each}
  </div>
{/snippet}

{#snippet itemView(section: Section, item: Item, glyph: string, color: number)}
  {@const p = app.palette}
  {#if section === 'new' && item.title}
    <!-- New features get a card, like Discord's highlights. -->
    <div
      style="padding:12px;display:flex;gap:12px;border-radius:{rad(8)}px;background:{withAlpha(p.text, 0.04)};border:1px solid {rgba(p.glass_border)}"
    >
      <div class="center" style="width:20px;height:20px;flex-shrink:0;color:{rgb(color)}">
        <Icon {glyph} size={14} />
      </div>
      <div style="flex:1 1 0%;min-width:0">
        <div style="font-size:{ts(FONT + 0.5)}px;font-weight:600">{item.title}</div>
        <div style="margin-top:2px;font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">{item.text}</div>
      </div>
    </div>
  {:else}
    <div style="display:flex;align-items:flex-start;gap:8px">
      <div style="margin-top:6px;width:6px;height:6px;flex-shrink:0;border-radius:9999px;background:{rgb(color)}"></div>
      <div style="flex:1 1 0%;min-width:0;font-size:{ts(FONT)}px;color:{rgb(p.text)}">
        {#if item.title}<div style="font-weight:600">{item.title}</div>{/if}
        <div style="color:{rgb(item.title ? p.muted : p.text)}">{item.text}</div>
      </div>
    </div>
  {/if}
{/snippet}

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 1700;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .modal {
    width: 560px;
    max-width: 94%;
    max-height: 90%;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .banner {
    position: relative;
    flex-shrink: 0;
    min-height: 96px;
    display: flex;
  }
  .head {
    flex: 1 1 0%;
    min-width: 0;
    padding: 18px 52px 18px 24px;
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .close {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 30px;
    height: 30px;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .close:hover {
    background: var(--hover);
    color: var(--text);
  }
  .scroll {
    flex: 1 1 0%;
    min-height: 0;
    padding: 20px 24px;
  }
  .foot {
    flex-shrink: 0;
    padding: 16px 24px;
    display: flex;
    align-items: center;
    gap: 12px;
  }
</style>
