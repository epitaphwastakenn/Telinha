<script lang="ts">
  import { app, type Pending } from '../../state.svelte';
  import { contentSolid, FONT, FONT_SM, rgb, ts } from '../../theme';
  import { nameStyle } from '../../fonts';
  import { nudgeCss } from '../../gpuiFonts';
  import { line } from '../../icons';
  import { extras } from '../../chatExtras.svelte';
  import ChatPicture from '../ChatPicture.svelte';
  import DecoratedAvatar from '../DecoratedAvatar.svelte';
  import GifView from '../GifView.svelte';
  import LineIcon from '../LineIcon.svelte';
  import { chatScope } from './scope.svelte';

  let { pending, head }: { pending: Pending; head: boolean } = $props();
  const scope = chatScope();
  const p = $derived(scope.palette);
  const bodyFont = $derived(scope.bodyFont);
  const user = $derived(app.account.user!);
  const repliedTo = $derived(scope.repliedName(pending.replyTo));

  /** "Descartar" on a message that failed to go out (`pending-drop`). */
  function discard(nonce: string) {
    for (const room of Object.values(app.chat.rooms)) room.pending = room.pending.filter((p) => p.nonce !== nonce);
    delete extras.pending_pictures[nonce];
  }
</script>

<div class="row rel fresh" style="padding:{head ? 12 : 1}px 20px 1px 60px">
  {#if head}
    <div class="abs" style="left:16px;top:12px;opacity:0.6">
      <DecoratedAvatar user={user.id} version={user.avatar_version} size={32} decoration={user.decoration} t={scope.artClock(false)} />
    </div>
  {/if}
  <div class="col" style="min-width:0">
    {#if head}
      <div style="{nameStyle(user.name_font, FONT + 2)}font-weight:600;color:{rgb(app.account.nameColorFor(user.id, contentSolid(p), p.text))};opacity:0.6">
        {user.display_name}
      </div>
    {/if}
    {#if repliedTo}
      <div style="display:flex;align-items:center;gap:4px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
        <LineIcon name={line.REPLY} size={13} color={rgb(p.muted)} />
        Respondendo a {repliedTo}
      </div>
    {/if}
    {#if pending.content}
      <div style="font-size:{ts(FONT + 2)}px;line-height:{ts(22)}px;color:{rgb(pending.failed ? p.danger : p.muted)};white-space:pre-wrap;{nudgeCss(bodyFont, ts(FONT + 2), ts(22))}">
        {scope.shown(pending.content).text}
      </div>
    {/if}
    {#if extras.pending_pictures[pending.nonce]}
      <ChatPicture pending={{ ...extras.pending_pictures[pending.nonce], failed: !!pending.failed }} />
    {/if}
    {#if pending.gif}<div style="opacity:0.6"><GifView gif={pending.gif} plain /></div>{/if}
    {#if pending.failed}
      <div style="display:flex;flex-wrap:wrap;gap:0 8px;font-size:{ts(11)}px;color:{rgb(p.danger)}" class="pointer" role="presentation" onclick={() => discard(pending.nonce)}>
        Não enviada: {pending.failed}
        {#if !extras.pending_pictures[pending.nonce] && !pending.gif}
          <div style="text-decoration:underline;font-weight:600" role="presentation" onclick={(e) => { e.stopPropagation(); app.chat.retrySend(scope.room, pending.nonce); }}>Tentar de novo</div>
        {/if}
        <div style="text-decoration:underline">Descartar</div>
      </div>
    {/if}
  </div>
</div>

<style>
  .row {
    position: relative;
    flex-shrink: 0;
  }
  .row.fresh {
    animation: message-in var(--message-ms, 180ms) cubic-bezier(0.22, 1, 0.36, 1) backwards;
  }
  @keyframes message-in {
    from {
      opacity: 0;
      transform: translate3d(0, 8px, 0) scale(0.99);
    }
  }
</style>
