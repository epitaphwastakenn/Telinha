<script lang="ts">
  import { app } from '../state.svelte';
  import { chatSearch } from '../chatSearch.svelte';
  import { roomMenus } from '../roomMenu.svelte';
  import { active, hover, rad, rgb } from '../theme';
  import { line } from '../icons';
  import { shown } from '../shortcuts';
  import { tip } from '../tooltip.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const room = $derived(app.chatRoom());
  const muted = $derived(room ? app.isMuted(room) : false);
  const searching = $derived(chatSearch.open && chatSearch.room === room);
  const label = $derived.by(() => {
    const friend = app.dmPartner();
    if (friend) return friend.user.display_name.toUpperCase();
    const channel = app.currentTextChannel();
    return channel ? `#${channel.name}`.toUpperCase() : 'ESTA CONVERSA';
  });
</script>

{#if app.chat.stage_view && !app.mobile}
  <div
    class="tool center"
    role="presentation"
    use:tip={app.settings.stage_chat ? 'Esconder o chat ao lado' : 'Mostrar o chat ao lado do palco'}
    onclick={() => app.toggleStageChat()}
    style="border-radius:{rad(7)}px;background:{app.settings.stage_chat ? active(p) : ''};--hover:{hover(p)}"
  >
    <LineIcon name={line.MESSAGE} size={17} color={rgb(app.settings.stage_chat ? p.text : p.muted)} />
  </div>
{/if}
{#if room}
  <div
    class="tool center"
    role="presentation"
    use:tip={{ text: 'Buscar nesta conversa', keys: shown(app.settings, 'buscar-chat') }}
    onclick={() => (searching ? chatSearch.close() : chatSearch.show(room))}
    style="border-radius:{rad(7)}px;background:{searching ? active(p) : ''};--hover:{hover(p)}"
  >
    <LineIcon name={line.SEARCH} size={17} color={rgb(searching ? p.text : p.muted)} />
  </div>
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
