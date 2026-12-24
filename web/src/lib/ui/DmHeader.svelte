<!-- Header of a private conversation (`friends::dm_header`): who it is with, where they are,
     the "Privado" chip and the share button. -->
<script lang="ts">
  import MobilePanelButton from './MobilePanelButton.svelte';
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { clock, useClockWhen } from '../anim.svelte';
  import { contentSolid, FONT_SM, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import { nameStyle } from '../fonts';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { shown } from '../shortcuts';
  import { tip } from '../tooltip.svelte';
  import { friends, hooks } from '../friends.svelte';
  import type { Friend } from '../types';
  import Badge from './Badge.svelte';
  import Btn from './Btn.svelte';
  import ChatTools from './ChatTools.svelte';
  import LineIcon from './LineIcon.svelte';
  import StatusAvatar from './StatusAvatar.svelte';

  // `share` replaces the default share button (`room::share_button`) when the room's own is ported.
  let { friend, share }: { friend: Friend; share?: Snippet } = $props();

  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const user = $derived(friend.user);
  useClockWhen(() => app.settings.motion !== 0 && (!!user.decoration || !!user.profile_theme || !!user.nameplate));
  const presence = $derived(app.friends.presence(friend));
  const status = $derived(app.friends.presenceLabel(presence, p));
  const tight = $derived(app.layout.columns.content < 700);
  const compact = $derived(app.layout.columns.content < 540);
  let hovered = $state(false);
  const artT = $derived(app.motion.artT(hovered, t));
  const chatHidden = $derived(app.chat.dmChatHidden());
  const unread = $derived(app.rooms.selected ? app.chat.dmUnread(app.rooms.selected.id) : 0);

  // The default share button.
  const sharing = $derived(app.rooms.sharing);
  const otherRoom = $derived(app.rooms.sharingGroup !== (app.rooms.selected?.id ?? null));
  const shareLabel = $derived(
    compact ? '' : sharing ? (otherRoom ? 'Parar (em outra sala)' : 'Parar transmissão') : 'Compartilhar tela',
  );
  const shareTip = $derived({
    text: sharing ? 'Encerrar sua transmissão' : 'Só este amigo vai poder assistir',
    keys: shown(app.settings, 'compartilhar'),
  });
</script>

<div class="header" style="border-bottom:1px solid {rgba(p.glass_border)}">
  <MobilePanelButton side="left" />
  <div
    class="who pointer"
    role="presentation"
    onpointerenter={() => (hovered = true)}
    onpointerleave={() => (hovered = false)}
    onclick={(e) => hooks.openProfileCard(user.id, e.clientX, e.clientY)}
  >
    <StatusAvatar user={user.id} version={user.avatar_version} size={26} decoration={user.decoration} t={artT} status={status[1]} panel={contentSolid(p)} />
    <div class="truncate" style="min-width:0;{nameStyle(user.name_font, 15)}font-weight:600;color:{rgb(app.account.nameColorFor(user.id, contentSolid(p), p.text))}">
      {user.display_name}
    </div>
  </div>
  {#if !tight}
    <div class="noshrink" style="width:1px;height:16px;background:{rgba(p.glass_border)}"></div>
    <div class="truncate" style="min-width:0;font-size:{ts(FONT_SM)}px;color:{rgb(presence.kind === 'live' ? p.danger : p.muted)}">
      {status[0]}
    </div>
  {/if}
  <div
    class="chip"
    use:tip={`Só você e ${user.display_name} podem entrar nesta conversa e assistir ao que é compartilhado aqui.`}
    style="background:{withAlpha(p.accent, 0.12)};font-size:{ts(11)}px;color:{rgb(p.accent)}"
  >
    <LineIcon name={line.LOCK} size={11} color={rgb(p.accent)} />
    {#if !compact}Privado{/if}
  </div>
  <div class="grow" style="min-width:0"></div>
  <ChatTools />
  <!-- The stage covers the chat: a way back that does not need the hover controls, with
       what arrived meanwhile. -->
  {#if chatHidden}
    <Btn
      tone="secondary"
      tip="Devolver o chat para baixo da tela"
      onclick={() => friends.toggleDmChat()}
      style="position:relative;height:30px;{compact ? 'width:32px;padding:0;' : ''}"
    >
      <LineIcon name={line.MESSAGE} size={15} color={rgb(p.text)} />
      {#if !compact}<span>Mostrar chat</span>{/if}
      {#if unread > 0}
        <div style="position:absolute;top:-6px;right:-6px"><Badge count={unread} /></div>
      {/if}
    </Btn>
  {/if}
  {#if app.layout.mobile}
    {#if share}{@render share()}{/if}
    <MobilePanelButton side="right" />
  {:else if share}
    {@render share()}
  {:else if sharing}
    <Btn
      tone="danger"
      glyph={icons.STOP}
      text={shareLabel}
      tip={shareTip}
      onclick={() => hooks.toggleShare()}
      style="height:30px;{compact ? 'width:32px;padding:0;' : ''}"
    />
  {:else}
    <Btn tone="primary" tip={shareTip} onclick={() => hooks.toggleShare()} style="height:30px;{compact ? 'width:32px;padding:0;' : ''}">
      <LineIcon name={line.SHARE} size={15} color={rgb(readableName(0xffffff, p.accent))} />
      {#if !compact}<span>{shareLabel}</span>{/if}
    </Btn>
  {/if}
</div>

<style>
  .header {
    height: 44px;
    flex-shrink: 0;
    padding: 0 16px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .who {
    display: flex;
    flex-shrink: 1;
    align-items: center;
    gap: 10px;
    min-width: 0;
    overflow: hidden;
  }
  /* On a phone the avatar's decoration shows whole (the name still truncates on its own). */
  :global(.root.mobile) .who {
    overflow: visible;
  }
  .chip {
    flex-shrink: 0;
    height: 20px;
    padding: 0 6px;
    border-radius: var(--ctl-sm);
    display: flex;
    align-items: center;
    gap: 5px;
    font-weight: 600;
  }
</style>
