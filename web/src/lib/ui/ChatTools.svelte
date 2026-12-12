<script lang="ts">
  import { app } from '../state.svelte';
  import { roomMenus } from '../roomMenu.svelte';
  import { active, hover, rad, rgb } from '../theme';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const room = $derived(app.chat.activeRoom());
  const muted = $derived(room ? app.account.isMuted(room) : false);
  const label = $derived.by(() => {
    const friend = app.friends.dmPartner();
    if (friend) return friend.user.display_name;
    const channel = app.rooms.currentTextChannel();
    return channel ? `#${channel.name}` : 'Esta conversa';
  });
</script>

{#if app.rooms.stageView && !app.layout.mobile}
  <div
    class="tool center"
    role="presentation"
    use:tip={app.settings.stage_chat ? 'Esconder o chat ao lado' : 'Mostrar o chat ao lado do palco'}
    onclick={() => app.chat.toggleStageChat()}
    style="border-radius:{rad(7)}px;background:{app.settings.stage_chat ? active(p) : ''};--hover:{hover(p)}"
  >
    <LineIcon name={line.MESSAGE} size={17} color={rgb(app.settings.stage_chat ? p.text : p.muted)} />
  </div>
{/if}
{#if room}
  <div
    class="tool center"
    role="presentation"
    use:tip={muted ? 'Conversa silenciada' : 'Silenciar esta conversa'}
    onclick={(e) => roomMenus.openRoom(room, label, e.clientX - 200, e.clientY + 14)}
    style="border-radius:{rad(7)}px;--hover:{hover(p)}"
  >
    <LineIcon name={muted ? line.bellOff : line.bell} size={17} color={rgb(muted ? p.accent : p.muted)} />
  </div>
{/if}

<style>
  .tool {
    width: 30px;
    height: 30px;
    flex-shrink: 0;
    cursor: pointer;
  }
  .tool:hover {
    background: var(--hover) !important;
  }
</style>
