<script lang="ts">
  import { tick } from 'svelte';
  import { app } from '../state.svelte';
  import { fadeTransition, popTransition } from '../anim.svelte';
  import { iconUrl } from '../api';
  import { quickSwitcher, type SwitchItem } from '../quickSwitcher.svelte';
  import { active, channelSolid, FONT, FONT_SM, hover, mix, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss, gradient, groupColor, railInitials } from '../style';
  import { line } from '../icons';
  import Badge from './Badge.svelte';
  import Kbd from './Kbd.svelte';
  import LineIcon from './LineIcon.svelte';
  import StatusAvatar from './StatusAvatar.svelte';

  const p = $derived(app.palette);
  const rows = $derived(quickSwitcher.rows);
  const chosen = $derived(Math.min(quickSwitcher.chosen, Math.max(rows.length - 1, 0)));
  let input = $state<HTMLInputElement>();
  let list = $state<HTMLDivElement>();

  $effect(() => {
    if (quickSwitcher.open) void tick().then(() => input?.focus());
  });

  $effect(() => {
    const index = chosen;
    void tick().then(() => list?.querySelector(`[data-row="${index}"]`)?.scrollIntoView({ block: 'nearest' }));
  });

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      quickSwitcher.close();
    } else if (e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey)) {
      e.preventDefault();
      quickSwitcher.move(1);
    } else if (e.key === 'ArrowUp' || (e.key === 'Tab' && e.shiftKey)) {
      e.preventDefault();
      quickSwitcher.move(-1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      quickSwitcher.pick(chosen);
    }
  }
</script>

{#snippet leading(item: SwitchItem)}
  {#if item.kind === 'dm' && item.friend}
    {@const user = item.friend.user}
    <StatusAvatar user={user.id} version={user.avatar_version} size={30} decoration={null} t={-1} status={app.presenceLabel(app.presence(item.friend), p)[1]} panel={channelSolid(p)} />
  {:else if item.kind === 'group' && item.group}
    {@const color = groupColor(item.group.name)}
    {#if item.group.icon_version > 0}
      <img src={iconUrl(item.group.id, item.group.icon_version)} alt="" class="tile" />
    {:else}
      <div class="tile center" style="background:{gradient(150, rgb(mix(color, 0xffffff, 0.18)), 0, rgb(mix(color, 0x000000, 0.12)), 1, 30, 30)};font-size:11px;font-weight:700;color:#ffffff">{railInitials(item.group.name)}</div>
    {/if}
  {:else}
    {@const icon = item.icon ?? (item.kind === 'stage' ? line.STAGE : line.HASH)}
    <div class="tile center" style="background:{rgba(p.glass_elevated)}">
      <LineIcon name={icon} size={16} color={rgb(item.kind === 'live' ? p.danger : p.muted)} />
    </div>
  {/if}
{/snippet}

{#if quickSwitcher.open}
  <div class="scrim" transition:fadeTransition={{ duration: 150 }} role="presentation" onpointerdown={() => quickSwitcher.close()} style="background:{withAlpha(0x000000, 0.45)}">
    <div
      class="box"
      transition:popTransition={{ y: -10, scale: 0.965, duration: 180 }}
      role="presentation"
      onpointerdown={(e) => e.stopPropagation()}
      style="border-radius:{rad(16)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)}"
    >
      <div class="search" style="border-bottom:1px solid {rgba(p.glass_border)}">
        <LineIcon name={line.SEARCH} size={20} color={rgb(p.accent)} />
        <input
          bind:this={input}
          bind:value={quickSwitcher.query}
          oninput={() => (quickSwitcher.chosen = 0)}
          onkeydown={keydown}
          placeholder="Para onde? Conversa, canal, grupo ou ação"
          spellcheck="false"
          style="font-size:{ts(FONT + 4)}px;color:{rgb(p.text)};caret-color:{rgb(p.accent)};--placeholder:{rgb(p.muted)}"
        />
      </div>
      <div class="rows scroll-y" bind:this={list}>
        {#each rows as { item, section }, i (item.key)}
          {#if section}
            <div class="section" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{section}</div>
          {/if}
          <div
            class="row"
            data-row={i}
            role="presentation"
            onpointermove={() => (quickSwitcher.chosen = i)}
            onclick={() => quickSwitcher.pick(i)}
            style="border-radius:{rad(9)}px;background:{i === chosen ? active(p) : ''}"
          >
            {@render leading(item)}
            <div class="grow" style="min-width:0;display:flex;align-items:baseline;gap:8px">
              <div class="truncate" style="flex-shrink:0;max-width:60%;font-size:{ts(FONT + 1)}px;font-weight:{item.unread > 0 ? 700 : 500};color:{rgb(p.text)}">
                {item.kind === 'channel' ? `#${item.title}` : item.title}
              </div>
              <div class="truncate" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">{item.subtitle}</div>
            </div>
            {#if item.muted}<LineIcon name={line.bellOff} size={14} color={rgb(p.muted)} />{/if}
            {#if item.unread > 0 && !item.muted}<Badge count={item.unread} />{/if}
            {#if i === chosen}<LineIcon name={line.enter} size={15} color={rgb(p.muted)} />{/if}
          </div>
        {:else}
          <div style="padding:28px 16px;text-align:center;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">Nada encontrado. Tente outro nome.</div>
        {/each}
      </div>
      <div class="foot" style="border-top:1px solid {rgba(p.glass_border)};font-size:{ts(11)}px;color:{rgb(p.muted)}">
        <Kbd text="↑↓" /> navegar
        <Kbd text="Enter" /> abrir
        <Kbd text="Esc" /> fechar
        <div class="grow"></div>
        <span><b style="color:{rgb(p.text)}">#</b> canais</span>
        <span><b style="color:{rgb(p.text)}">@</b> pessoas</span>
        <span><b style="color:{rgb(p.text)}">&gt;</b> ações</span>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: absolute;
    inset: 0;
    z-index: 1050;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 12vh 16px 16px;
  }
  .box {
    width: min(620px, 100%);
    max-height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .search {
    height: 58px;
    flex-shrink: 0;
    padding: 0 18px;
    display: flex;
    align-items: center;
    gap: 12px;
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
  .rows {
    flex: 1 1 auto;
    min-height: 0;
    max-height: 52vh;
    padding: 6px 8px 8px;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .section {
    flex-shrink: 0;
    padding: 10px 10px 4px;
    font-weight: 700;
  }
  .row {
    height: 44px;
    flex-shrink: 0;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }
  .tile {
    width: 30px;
    height: 30px;
    flex-shrink: 0;
    border-radius: 10px;
    object-fit: cover;
  }
  .foot {
    height: 36px;
    flex-shrink: 0;
    padding: 0 14px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .foot span {
    margin-left: 6px;
  }
  :global(.root.mobile) .foot {
    display: none;
  }
</style>
