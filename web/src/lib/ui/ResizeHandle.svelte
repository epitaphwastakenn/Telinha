<!-- Draggable edge shared by the channel column and the people panel
     (`sidebar::resize_handle`); a double click gives back the default width. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { rgb, withAlpha } from '../theme';
  import { SIDEBAR_MAX, SIDEBAR_MIN, MEMBERS_MAX, MEMBERS_MIN } from '../theme';
  let { right, active, kind }: { right: boolean; active: boolean; kind: 'sidebar' | 'members' } = $props();
  const p = $derived(app.palette);

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    if (kind === 'sidebar') app.layout.resizingSidebar = true;
    else app.layout.resizingMembers = true;
    const move = (ev: PointerEvent) => {
      if (kind === 'sidebar') {
        app.layout.sidebarWidth = Math.min(Math.max(ev.clientX - 72, SIDEBAR_MIN), SIDEBAR_MAX);
      } else {
        const width = app.layout.viewportW - ev.clientX;
        app.layout.membersOpen = width >= MEMBERS_MIN - 50;
        if (app.layout.membersOpen) app.layout.membersWidth = Math.min(Math.max(width, MEMBERS_MIN), MEMBERS_MAX);
      }
    };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      app.layout.resizingSidebar = false;
      app.layout.resizingMembers = false;
      app.settings.sidebar_width = app.layout.sidebarWidth;
      app.settings.members_width = app.layout.membersOpen ? app.layout.membersWidth : 64;
      app.saveSettings();
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }

  function reset() {
    if (kind === 'sidebar') {
      app.layout.sidebarWidth = 260;
      app.settings.sidebar_width = 260;
    } else {
      app.layout.membersOpen = true;
      app.layout.membersWidth = 280;
      app.settings.members_width = 280;
    }
    app.saveSettings();
  }
</script>

<!-- A phone's panels are the screen's width: nothing to drag there. -->
{#if !app.layout.mobile}
<div
  class="handle"
  role="presentation"
  onpointerdown={down}
  ondblclick={reset}
  style="{right ? 'right:-4px' : 'left:-4px'};--hover:{withAlpha(p.accent, 0.7)}"
>
  <div class="line" style={active ? `background:${rgb(p.accent)}` : ''}></div>
</div>
{/if}

<style>
  .handle {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 8px;
    cursor: col-resize;
    display: flex;
    justify-content: center;
    z-index: 10;
  }
  .line {
    width: 2px;
    height: 100%;
    border-radius: 9999px;
  }
  .handle:hover .line {
    background: var(--hover);
  }
</style>
