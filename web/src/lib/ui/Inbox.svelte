<script lang="ts">
  import { app } from '../state.svelte';
  import { fadeTransition, popTransition } from '../anim.svelte';
  import { inbox, type InboxEntry } from '../inbox.svelte';
  import { active, FONT, FONT_SM, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Avatar from './Avatar.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const list = $derived<InboxEntry[]>(inbox.tab === 'mentions' ? inbox.mentions : inbox.tab === 'saved' ? inbox.saved : inbox.reminders);

  function when(at: number): string {
    const d = new Date(at);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${pad(d.getDate())}/${pad(d.getMonth() + 1)} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }
</script>

{#snippet tab(id: 'mentions' | 'saved' | 'reminders', label: string, count: number)}
  {@const on = inbox.tab === id}
  <div class="tab" role="presentation" onclick={() => (inbox.tab = id)} style="border-radius:{rad(7)}px;font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(on ? p.text : p.muted)};background:{on ? active(p) : ''};--hover:{hover(p)}">
    {label}
    {#if count > 0}<span style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">{count}</span>{/if}
  </div>
{/snippet}

{#snippet row(entry: InboxEntry)}
  {@const fresh = inbox.tab === 'mentions' && inbox.isNew(entry)}
  <div class="row" role="presentation" onclick={() => inbox.jump(entry)} style="border-radius:{rad(8)}px;background:{fresh ? withAlpha(0xf0b232, 0.1) : ''};--hover:{hover(p)}">
    <Avatar user={entry.author_id} version={entry.avatar_version} size={32} />
    <div class="grow" style="min-width:0">
      <div style="display:flex;align-items:baseline;gap:6px">
        <div class="truncate" style="font-size:{ts(FONT_SM + 0.5)}px;font-weight:600;color:{rgb(p.text)}">{entry.author_name}</div>
        <div class="truncate" style="font-size:{ts(10.5)}px;color:{rgb(p.muted)}">{inbox.title(entry)} · {'at' in entry ? `lembrete ${when(entry.at as number)}` : when(entry.created_at)}</div>
      </div>
      <div class="text" style="font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">{entry.text}</div>
    </div>
    {#if inbox.tab !== 'mentions'}
      <div
        class="drop center"
        role="presentation"
        use:tip={'Remover das salvas'}
        onclick={(e) => {
          e.stopPropagation();
          if (inbox.tab === 'saved') inbox.toggleSaved(entry.room, entry.id);
          else inbox.dropReminder(entry.id);
        }}
        style="--hover:{hover(p)}"
      >
        <LineIcon name={line.X} size={14} color={rgb(p.muted)} />
      </div>
    {/if}
  </div>
{/snippet}

{#if inbox.open}
  <div class="backdrop" transition:fadeTransition={{ duration: 140 }} role="presentation" onpointerdown={() => (inbox.open = false)}>
    <div
      class="panel"
      transition:popTransition={{ y: -8, scale: 0.968, duration: 170 }}
      role="presentation"
      onpointerdown={(e) => e.stopPropagation()}
      style="border-radius:{rad(14)}px;background:{withAlpha(p.panel, 0.985)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1)}"
    >
      <div class="head" style="border-bottom:1px solid {rgba(p.glass_border)}">
        <div style="font-size:{ts(FONT + 1)}px;font-weight:600;color:{rgb(p.text)}">Caixa de entrada</div>
        <div class="grow"></div>
        {#if inbox.tab === 'mentions' && inbox.unread > 0}
          <div class="tab" role="presentation" onclick={() => inbox.readAll()} style="border-radius:{rad(7)}px;font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)};--hover:{hover(p)}">
            <LineIcon name={line.CHECK} size={14} color={rgb(p.muted)} />
            Marcar como lidas
          </div>
        {/if}
      </div>
      <div class="tabs">
        {@render tab('mentions', 'Menções', inbox.unread)}
        {@render tab('saved', 'Salvas', inbox.saved.length)}
        {@render tab('reminders', 'Lembretes', inbox.reminders.length)}
      </div>
      <div class="rows scroll-y">
        {#each list as entry (`${entry.room}/${entry.id}`)}
          {@render row(entry)}
        {:else}
          <div style="padding:28px 24px;text-align:center;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">
            {inbox.tab === 'mentions' ? 'Nenhuma menção por aqui. Quando alguém marcar você ou responder uma mensagem sua, aparece aqui.' : inbox.tab === 'saved' ? `Nada salvo ainda. ${app.layout.mobile ? 'Segure o dedo' : 'Clique com o botão direito'} numa mensagem e escolha Salvar mensagem.` : `Nenhum lembrete. ${app.layout.mobile ? 'Segure o dedo' : 'Clique com o botão direito'} numa mensagem e escolha quando quer ser lembrado.`}
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 1040;
  }
  .panel {
    position: absolute;
    top: 44px;
    right: 12px;
    width: min(460px, calc(100% - 24px));
    max-height: min(72%, 620px);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    transform-origin: top right;
  }
  .head {
    height: 46px;
    flex-shrink: 0;
    padding: 0 10px 0 16px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .tabs {
    flex-shrink: 0;
    padding: 8px 10px 4px;
    display: flex;
    gap: 4px;
  }
  .tab {
    height: 28px;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    font-weight: 600;
  }
  .tab:hover,
  .row:hover,
  .drop:hover {
    background: var(--hover);
  }
  .rows {
    flex: 1 1 auto;
    min-height: 0;
    padding: 4px 6px 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row {
    flex-shrink: 0;
    padding: 8px;
    display: flex;
    gap: 10px;
    cursor: pointer;
  }
  .text {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .drop {
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    border-radius: var(--ctl-sm);
  }
</style>
