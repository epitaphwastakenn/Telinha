<script lang="ts">
  import { app } from '../../state.svelte';
  import { FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../../theme';
  import { nameStyle } from '../../fonts';
  import { line } from '../../icons';
  import { tip } from '../../tooltip.svelte';
  import { extras } from '../../chatExtras.svelte';
  import LineIcon from '../LineIcon.svelte';
  import { chatScope } from './scope.svelte';

  const scope = chatScope();
  const p = $derived(scope.palette);
  const me = $derived(scope.me);

  const replyingTo = $derived.by(() => {
    const r = app.chat.replying;
    if (!r || r.room !== scope.room || app.chat.editing) return null;
    const message = scope.byId.get(r.message);
    return message ? { message, ping: r.ping } : null;
  });
</script>

{#if replyingTo}
  {@const look = scope.personLook(replyingTo.message.author_id, replyingTo.message.author)}
  {@const mine = me === replyingTo.message.author_id}
  <div
    class="reply-bar"
    style="border-radius:{rad(10)}px {rad(10)}px 0 0;background:{rgba(p.glass_elevated)};font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}"
  >
    <LineIcon name={line.REPLY} size={14} color={rgb(p.muted)} />
    <div class="noshrink">Respondendo a</div>
    <div class="truncate" style="{nameStyle(look.font, FONT_SM)}font-weight:600;color:{rgb(look.color)}">{look.name}</div>
    <div class="grow"></div>
    {#if !mine}
      <div
        class="ping"
        role="presentation"
        use:tip={replyingTo.ping ? 'Quem escreveu vai ser mencionado. Clique para não mencionar.' : 'Clique para mencionar quem escreveu.'}
        onclick={() => app.chat.replying && (app.chat.replying.ping = !app.chat.replying.ping)}
        style="border-radius:{rad(5)}px;font-size:{ts(11)}px;color:{rgb(replyingTo.ping ? p.accent : p.muted)};--hover:{hover(p)}"
      >
        <LineIcon name={line.AT} size={13} color={rgb(replyingTo.ping ? p.accent : p.muted)} />
        {replyingTo.ping ? 'Ativado' : 'Desativado'}
      </div>
    {/if}
    <div class="x center" role="presentation" use:tip={'Cancelar resposta (Esc)'} onclick={() => (app.chat.replying = null)} style="--hover:{hover(p)}">
      <LineIcon name={line.X} size={14} color={rgb(p.muted)} />
    </div>
  </div>
{/if}
{#if app.chat.editing}
  <div
    class="reply-bar"
    style="border-radius:{rad(10)}px {rad(10)}px 0 0;background:{withAlpha(p.accent, 0.12)};opacity:1;font-size:{ts(FONT_SM)}px;color:{rgb(p.text)}"
  >
    <LineIcon name={line.PENCIL} size={13} color={rgb(p.accent)} />
    <div class="grow">Editando mensagem{app.layout.mobile ? '' : ' · Esc cancela · Enter salva'}</div>
    <div class="pointer" role="presentation" onclick={() => extras.cancelEdit()}>
      <LineIcon name={line.X} size={14} color={rgb(p.muted)} />
    </div>
  </div>
{/if}

<style>
  .reply-bar {
    margin-bottom: -6px;
    padding: 6px 12px 12px;
    opacity: 0.95;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ping {
    flex-shrink: 0;
    padding: 0 6px;
    height: 20px;
    display: flex;
    align-items: center;
    gap: 3px;
    cursor: pointer;
    font-weight: 600;
  }
  .ping:hover,
  .x:hover {
    background: var(--hover);
  }
  .x {
    flex-shrink: 0;
    width: 22px;
    height: 22px;
    border-radius: var(--ctl-sm);
    cursor: pointer;
  }
</style>
