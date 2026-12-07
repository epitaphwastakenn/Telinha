<!-- The volume menu of a stream (`stage::volume_menu`): a level only you hear, from 0 to
     200%, drawn over everything (priority 1000) where the mouse opened it. Mount it in the
     window's root. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { easeOutBack } from '../anim.svelte';
  import { FONT, FONT_SM, rad, rgb, rgba, ts, withAlpha, active, hover } from '../theme';
  import { elevationCss, glowCss } from '../style';
  import * as icons from '../icons';
  import { avatarVersion, stage } from '../stage.svelte';
  import Avatar from './Avatar.svelte';
  import Icon from './Icon.svelte';
  import Switch from './stage/Switch.svelte';

  const p = $derived(app.palette);
  const uid = $derived(stage.stream_menu);
  const menuAnim = $derived(stage.stream_menu_anim);
  const shown = $derived(uid != null ? easeOutBack(menuAnim) : menuAnim);
  const vol = $derived(uid ? stage.volumeOf(uid) : 100);
  const muted = $derived(uid ? stage.isMuted(uid) : false);
  const fill = $derived(muted ? p.muted : p.accent);
  const name = $derived(app.streams.find((s) => s.user_id === uid)?.display_name ?? '');
  const position = $derived(vol / 200);
  const levels = [0, 50, 100, 150, 200];

  function pick(user: string, level: number) {
    if (stage.isMuted(user)) stage.toggleStreamMute(user);
    stage.setStreamVolume(user, level);
  }
</script>

{#if uid}
  <div
    class="backdrop"
    role="presentation"
    onmousedown={() => stage.closeStreamMenu()}
    oncontextmenu={(e) => e.preventDefault()}
  ></div>
{/if}
{#if uid && menuAnim > 0.01}
  <div style="position:fixed;left:{stage.stream_menu_x}px;top:{stage.stream_menu_y}px;z-index:1000;pointer-events:{uid ? 'auto' : 'none'}">
    <div
      class="menu"
      role="presentation"
      style="transform:translate3d(0, {(1 - shown) * 8}px, 0) scale({0.96 + 0.04 * shown});transform-origin:top left;border-radius:{rad(16)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)};opacity:{menuAnim};color:{rgb(p.text)};will-change:transform,opacity"
    >
      <div style="display:flex;align-items:center;gap:8px">
        <Avatar user={uid} version={avatarVersion(uid)} size={30} />
        <div style="flex:1 1 0%;min-width:0">
          <div class="truncate" style="font-size:{ts(FONT)}px;font-weight:600">{name}</div>
          <div style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">Volume só para você</div>
        </div>
        <div
          class="close pointer"
          role="button"
          tabindex="-1"
          onkeydown={() => {}}
          onclick={() => stage.closeStreamMenu()}
          style="border-radius:{rad(7)}px;color:{rgb(p.muted)};--fg:{rgb(p.text)};--bg:{hover(p)}"
        >
          <Icon glyph={icons.CLOSE} size={10} />
        </div>
      </div>

      <div
        class="mute pointer"
        role="button"
        tabindex="-1"
        onkeydown={() => {}}
        onclick={() => stage.toggleStreamMute(uid)}
        style="border-radius:{rad(10)}px;background:{rgba(p.glass_elevated)};--bg:{hover(p)}"
      >
        <div style="color:{rgb(muted ? p.danger : p.muted)}"><Icon glyph={muted ? icons.MUTE : icons.VOLUME} size={14} /></div>
        <div style="flex:1 1 0%;font-size:{ts(FONT_SM)}px">Silenciar</div>
        <Switch on={muted} />
      </div>

      <div style="display:flex;align-items:flex-end;justify-content:space-between">
        <div style="font-size:{ts(10)}px;font-weight:700;color:{rgb(p.muted)}">VOLUME</div>
        <div style="font-size:{ts(20)}px;font-weight:700;color:{rgb(fill)}">{vol}%</div>
      </div>

      <div
        class="slider pointer"
        role="slider"
        tabindex="-1"
        aria-valuemin="0"
        aria-valuemax="200"
        aria-valuenow={vol}
        onkeydown={() => {}}
        onpointerdown={(e) => {
          if (e.button === 0) stage.beginVolumeDrag(uid, e);
        }}
      >
        <div style="position:absolute;top:11px;left:0;right:0;height:6px;border-radius:9999px;background:{rgba(p.glass_border)}"></div>
        <div style="position:absolute;top:4px;left:50%;width:2px;height:20px;border-radius:9999px;background:{withAlpha(p.muted, 0.4)}"></div>
        <div
          style="position:absolute;top:11px;left:0;height:6px;width:{position * 100}%;border-radius:9999px;background:{vol > 100 && !muted
            ? `linear-gradient(90deg, ${rgb(p.accent)} 50%, ${rgb(0xf5b942)} 100%)`
            : rgb(fill)};{stage.volume_dragging == null ? 'transition:width 0.16s var(--ease);' : ''}"
        ></div>
        <div
          style="position:absolute;top:5px;left:{position * 100}%;margin-left:-9px;width:18px;height:18px;border-radius:9999px;background:#ffffff;border:2px solid {rgb(fill)};box-shadow:{stage.volume_dragging != null
            ? glowCss(fill, 0.7, 12)
            : elevationCss(0.5)};{stage.volume_dragging == null ? 'transition:left 0.16s var(--ease),box-shadow 0.16s var(--ease);' : ''}"
        ></div>
      </div>

      <div style="display:flex;gap:4px">
        {#each levels as level (level)}
          {@const on = vol === level && !muted}
          <div
            class="preset pointer"
            role="button"
            tabindex="-1"
            onkeydown={() => {}}
            onclick={() => pick(uid, level)}
            style="border-radius:{rad(6)}px;font-size:{ts(10.5)}px;font-weight:600;color:{rgb(on ? p.accent : p.muted)};{on
              ? `background:${active(p)};`
              : ''}--bg:{hover(p)};--fg:{rgb(p.text)}"
          >
            {level}%
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 999;
  }
  .menu {
    width: 296px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .close {
    width: 26px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .close:hover {
    color: var(--fg) !important;
    background: var(--bg);
  }
  .mute {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
  }
  .mute:hover {
    background: var(--bg) !important;
  }
  .slider {
    position: relative;
    height: 28px;
    touch-action: none;
  }
  .preset {
    flex: 1 1 0%;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .preset:hover {
    background: var(--bg) !important;
    color: var(--fg) !important;
  }
</style>
