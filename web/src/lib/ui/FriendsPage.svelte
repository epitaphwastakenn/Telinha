<!-- The friends page (`friends::friends_page`): a header with the Online / Todos / Pendentes /
     Adicionar tabs (the selected one's background springs from tab to tab) and, below it,
     the friends list, the pending requests and invites, or the add-friend form. The content
     follows the tabs with a slide (`friends_slide`). -->
<script lang="ts">
  import FirstSteps from './FirstSteps.svelte';
  import MobilePanelButton from './MobilePanelButton.svelte';
  import { onDestroy, onMount, untrack } from 'svelte';
  import { app } from '../state.svelte';
  import { animating, clock, easeOutCubic, onFrame, progress, smoothstep, useClockWhen } from '../anim.svelte';
  import { active, contentSolid, dn, FONT, FONT_SM, hover, motionSpeed, rad, rgb, rgba, ts, withAlpha, onAccent } from '../theme';
  import { nameStyle } from '../fonts';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import { toast } from '../toasts.svelte';
  import {
    friends, hooks, presenceIn, presenceRank, TAB_ORDER, whereabouts,
  } from '../friends.svelte';
  import type { Friend, User } from '../types';
  import type { Presence } from '../state.svelte';
  import Badge from './Badge.svelte';
  import Btn from './Btn.svelte';
  import DecoratedAvatar from './DecoratedAvatar.svelte';
  import FriendField from './FriendField.svelte';
  import GroupGlyph from './GroupGlyph.svelte';
  import LineIcon from './LineIcon.svelte';
  import Nameplate from './Nameplate.svelte';
  import StatusAvatar from './StatusAvatar.svelte';

  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const motion = $derived(motionSpeed(app.settings));
  const tab = $derived(app.friends.tab);
  const pending = $derived(app.friends.list.incoming.length + app.account.pendingInvites.length);
  const adding = $derived(tab === 'Add');
  const tight = $derived(app.layout.columns.content < 700);
  const compact = $derived(app.layout.columns.content < 470);

  let artHover = $state<string | null>(null);
  const artT = (key: string) => app.motion.artT(artHover === key, t);

  // ---- the tabs' springy highlight (`friends_tabs`) and the content slide (`friends_slide`)
  let header = $state<HTMLElement>();
  let bodyWidth = $state(0);
  let cachedTabRect: [number, number, number, number] | null = null;

  function remeasure() {
    cachedTabRect = measure();
    animating();
  }

  /** Where the selected tab is, against the header (`Probe`s of the GPUI app). */
  function measure(): [number, number, number, number] | null {
    const item = header?.querySelector<HTMLElement>('[data-selected]');
    if (!header || !item) return null;
    const [h, i] = [header.getBoundingClientRect(), item.getBoundingClientRect()];
    if (i.width === 0) return null;
    const [left, top] = [i.left - h.left - header.clientLeft, i.top - h.top - header.clientTop];
    return [left, left + i.width, top, top + i.height];
  }

  onMount(() => {
    const stop = onFrame((dt) => {
      friends.tabs.step(dt, motionSpeed(app.settings), 1100, 420, cachedTabRect);
      friends.slide.finish(motionSpeed(app.settings));
    });
    // Where things are is known once they are laid out: a change follows next frame.
    const resize = new ResizeObserver(remeasure);
    if (header) resize.observe(header);
    remeasure();
    return () => {
      stop();
      resize.disconnect();
    };
  });
  $effect(() => {
    void [tab, pending, compact, tight, header];
    untrack(remeasure);
  });
  // Home's keyboard goes to the search while the page is open.
  // Not on a phone: its keyboard would cover the page as it opens.
  onMount(() => {
    if (!app.layout.mobile) friends.focusField(untrack(() => app.friends.tab) === 'Add' ? 'add_friend' : 'search');
  });

  // Before the area is built: a changed tab starts a slide.
  $effect.pre(() => {
    const index = TAB_ORDER.indexOf(tab);
    const on = motionSpeed(app.settings) != null;
    untrack(() => friends.slide.begin(index, on));
    animating();
  });
  onDestroy(() => {
    friends.slide.begin(null, false);
    friends.slide.moving = null;
  });

  /** The new content's place and the old one's look while the slide runs. */
  const swap = $derived.by(() => {
    const m = friends.slide.moving;
    if (!m) return null;
    void clock.frame;
    const [x, alpha] = friends.slide.incoming(motion, bodyWidth);
    const tt = progress(m.start, 0.3, motion);
    const e = easeOutCubic(tt);
    return {
      x,
      alpha,
      old: m.old,
      oldStyle: `transform:translateX(${-m.dir * bodyWidth * 0.08 * e}px) scale(${1 - 0.05 * e});opacity:${1 - smoothstep(0, 0.75, tt)};${app.layout.mobile ? '' : `filter:blur(${12 * e}px);`}`,
    };
  });

  // ---- the lists
  const query = $derived(friends.search.trim().replace(/^@+/, '').toLowerCase());
  const matches = (user: User) =>
    !query || user.display_name.toLowerCase().includes(query) || user.username.toLowerCase().includes(query);

  const incoming = $derived(app.friends.list.incoming.filter((r) => matches(r.user)));
  const outgoing = $derived(app.friends.list.outgoing.filter((r) => matches(r.user)));

  const rows = $derived.by(() => {
    const onlineOnly = tab === 'Online';
    const groups = whereabouts();
    const list = app.friends.list.friends
      .filter((f) => matches(f.user))
      .map((f) => ({ friend: f, presence: presenceIn(f, groups) }))
      .filter((r) => !onlineOnly || r.presence.kind !== 'offline')
      .map((r) => ({ ...r, key: r.friend.user.display_name.toLowerCase() }));
    list.sort((a, b) => presenceRank(a.presence) - presenceRank(b.presence) || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
    return list;
  });

  useClockWhen(() => (!app.settings.still_art && app.settings.motion !== 0 && (rows.length > 0 || incoming.length > 0 || outgoing.length > 0)) || artHover != null);

  const ready = $derived(friends.add_friend.trim().replace(/^@+/, '') !== '');
  const status = $derived(friends.add_friend_status);

  function emptyText(): [string, string, string] {
    if (query) return [line.SEARCH, 'Ninguém encontrado', `Nenhum amigo corresponde a "${friends.search.trim()}".`];
    if (app.friends.list.friends.length === 0) {
      return [
        line.USER_PLUS,
        'Você ainda não tem amigos',
        'Adicione alguém pelo nome de usuário para conversar e transmitir só entre vocês.',
      ];
    }
    return [
      line.USERS,
      'Ninguém online por aqui',
      'Nenhum amigo está online agora. Quando alguém abrir o Telinha, aparece aqui.',
    ];
  }

  function copyUsername() {
    void navigator.clipboard?.writeText(`@${app.account.user?.username ?? ''}`);
    toast('success', 'Nome de usuário copiado.');
  }
</script>

<!-- Round icon button used on friend rows (message, accept, decline…). -->
{#snippet round(glyph: string, hoverColor: number, tipText: string, onclick: (e: MouseEvent) => void)}
  <div
    class="round"
    role="presentation"
    use:tip={tipText}
    {onclick}
    style="--bg:{withAlpha(p.base, 0.5)};--bg-hover:{withAlpha(p.base, 0.8)};--hc:{rgb(hoverColor)}"
  >
    <LineIcon name={glyph} size={18} color={rgb(p.muted)} />
  </div>
{/snippet}

{#snippet sectionLabel(text: string, count?: number)}
  <div style="padding-top:16px;padding-bottom:8px;font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">{text}{#if count !== undefined}<span style="margin-left:6px;opacity:0.7">{count}</span>{/if}</div>
{/snippet}

{#snippet emptyState(glyph: string, title: string, text: string, action?: boolean)}
  <div class="empty">
    <div
      class="center noshrink"
      style="width:112px;height:112px;border-radius:9999px;background:{withAlpha(p.accent, 0.08)};border:1px solid {withAlpha(p.accent, 0.2)}"
    >
      <LineIcon name={glyph} size={48} color={rgb(p.accent)} />
    </div>
    <div style="margin-top:8px;font-size:{ts(17)}px;font-weight:600;color:{rgb(p.text)}">{title}</div>
    <div style="max-width:380px;font-size:{ts(FONT)}px;color:{rgb(p.muted)}">{text}</div>
    {#if action}
      <Btn tone="primary" text="Adicionar amigo" style="margin-top:8px" onclick={() => friends.setTab('Add')} />
    {/if}
  </div>
{/snippet}

{#snippet nameLine(user: User)}
  <div style="display:flex;align-items:center;gap:6px">
    <div
      class="truncate"
      style="min-width:0;{nameStyle(user.name_font, FONT + 1)}font-weight:600;color:{rgb(app.account.nameColorFor(user.id, contentSolid(p), p.text))}"
    >
      {user.display_name}
    </div>
    <div class="noshrink" style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">@{user.username}</div>
  </div>
{/snippet}

{#snippet friendRow(friend: Friend, presence: Presence)}
  {@const user = friend.user}
  {@const key = `friend-${user.id}`}
  {@const [label, color] = app.friends.presenceLabel(presence, p)}
  {@const live = presence.kind === 'live'}
  <div
    class="row rel"
    role="presentation"
    onclick={() => friends.openDm(user.id)}
    onpointerenter={() => (artHover = key)}
    onpointerleave={() => artHover === key && (artHover = null)}
    style="height:{dn(62)}px;border-radius:{rad(8)}px;border-top:1px solid {rgba(p.glass_border)};--hover:{hover(p)}"
  >
    <Nameplate id={user.nameplate} radius={8} t={artT(key)} />
    <div class="rel">
      <StatusAvatar user={user.id} version={user.avatar_version} size={32} decoration={user.decoration} t={artT(key)} status={color} panel={contentSolid(p)} />
    </div>
    <div class="grow rel" style="min-width:0">
      {@render nameLine(user)}
      <div style="display:flex;align-items:center;gap:5px;font-size:{ts(FONT_SM)}px;color:{rgb(live ? p.danger : p.muted)}">
        {#if live}<LineIcon name={line.LIVE} size={12} color={rgb(p.danger)} />{/if}
        {label}
      </div>
    </div>
    <div class="rel" style="display:flex;align-items:center;gap:8px">
      {#if presence.kind === 'live'}
        {@const room = presence.room}
        {@render round(line.EYE, p.danger, 'Assistir', (e) => {
          e.stopPropagation();
          friends.watchFriend(user.id, room);
        })}
      {/if}
      {@render round(line.MESSAGE, p.text, 'Abrir conversa privada', (e) => {
        e.stopPropagation();
        friends.openDm(user.id);
      })}
      {@render round(line.MORE, p.text, 'Mais', (e) => {
        e.stopPropagation();
        friends.openFriendMenu(user.id, e.clientX, e.clientY);
      })}
    </div>
  </div>
{/snippet}

{#snippet requestRow(user: User, incoming: boolean)}
  {@const key = `request-${user.id}`}
  <div
    class="row rel"
    role="presentation"
    onclick={(e) => hooks.openProfileCard(user.id, e.clientX, e.clientY)}
    onpointerenter={() => (artHover = key)}
    onpointerleave={() => artHover === key && (artHover = null)}
    style="height:{dn(62)}px;border-radius:{rad(8)}px;border-top:1px solid {rgba(p.glass_border)};--hover:{hover(p)}"
  >
    <DecoratedAvatar user={user.id} version={user.avatar_version} size={32} decoration={user.decoration} t={artT(key)} />
    <div class="grow" style="min-width:0">
      {@render nameLine(user)}
      <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">
        {incoming ? 'Pedido de amizade recebido' : 'Pedido de amizade enviado'}
      </div>
    </div>
    <div style="display:flex;gap:8px">
      {#if incoming}
        {@render round(line.CHECK, p.green, 'Aceitar', (e) => {
          e.stopPropagation();
          friends.acceptFriend(user.id, user.display_name);
        })}
      {/if}
      {@render round(line.X, p.danger, incoming ? 'Recusar' : 'Cancelar pedido', (e) => {
        e.stopPropagation();
        friends.removeFriend(
          user.id,
          incoming ? `Pedido de ${user.display_name} recusado.` : `Pedido para ${user.display_name} cancelado.`,
        );
      })}
    </div>
  </div>
{/snippet}

<!-- The Online / Todos / Pendentes lists. -->
{#snippet friendsList(which: string)}
  <div class="list scroll-y">
    <FirstSteps />
    <FriendField field="search" bind:value={friends.search} placeholder="Buscar" glyph={icons.SEARCH} clearable />
    {#if which === 'Pending'}
      {#if incoming.length === 0 && outgoing.length === 0 && app.account.pendingInvites.length === 0}
        {@render emptyState(line.INBOX, 'Nada pendente', 'Não há pedidos de amizade nem convites esperando por você.')}
      {:else}
        {#if incoming.length > 0}
          {@render sectionLabel('Recebidos', incoming.length)}
          {#each incoming as request (request.user.id)}
            {@render requestRow(request.user, true)}
          {/each}
        {/if}
        {#if outgoing.length > 0}
          {@render sectionLabel('Enviados', outgoing.length)}
          {#each outgoing as request (request.user.id)}
            {@render requestRow(request.user, false)}
          {/each}
        {/if}
        {#if app.account.pendingInvites.length > 0}
          {@render sectionLabel('Convites para grupos', app.account.pendingInvites.length)}
          {#each app.account.pendingInvites as invite (invite.id)}
            <div class="invite" style="height:{dn(62)}px;border-top:1px solid {rgba(p.glass_border)}">
              <GroupGlyph name={invite.name} size={32} />
              <div class="grow" style="min-width:0">
                <div class="truncate" style="font-size:{ts(FONT + 1)}px;font-weight:600;color:{rgb(p.text)}">{invite.name}</div>
                <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Convite para entrar no grupo</div>
              </div>
              {@render round(line.CHECK, p.green, 'Entrar no grupo', () => void friends.acceptInvite(invite.id))}
            </div>
          {/each}
        {/if}
      {/if}
    {:else if rows.length === 0}
      {@const [glyph, title, text] = emptyText()}
      {@render emptyState(glyph, title, text, app.friends.list.friends.length === 0 && !query)}
    {:else}
      {@render sectionLabel(which === 'Online' ? 'Online' : 'Todos os amigos', rows.length)}
      {#each rows as row (row.friend.user.id)}
        {@render friendRow(row.friend, row.presence)}
      {/each}
    {/if}
  </div>
{/snippet}

<!-- The add-friend tab. -->
{#snippet addFriend()}
  <div class="add scroll-y">
    <div style="font-size:{ts(16)}px;font-weight:600;color:{rgb(p.text)}">Adicionar amigo</div>
    <div style="min-width:0;font-size:{ts(FONT + 0.5)}px;color:{rgb(p.muted)}">
      Você pode adicionar amigos pelo nome de usuário deles no Telinha.
    </div>
    <div
      class="form"
      style="flex-direction:{app.layout.columns.content < 600 ? 'column' : 'row'};align-items:{app.layout.columns.content >= 600 ? 'center' : 'stretch'};border-radius:{rad(12)}px;background:{withAlpha(p.base, 0.45)};border:1px solid {status ? withAlpha(status.ok ? p.green : p.danger, 0.7) : rgba(p.glass_border)}"
    >
      <div class="grow" style="min-width:0">
        <FriendField
          field="add_friend"
          bind:value={friends.add_friend}
          placeholder="Digite um nome de usuário, ex.: @ana"
          glyph={icons.PERSON}
          maxlength={25}
          onenter={() => friends.sendFriendRequest()}
        />
      </div>
      <Btn
        tone="primary"
        text="Enviar pedido de amizade"
        style="opacity:{ready ? 1 : 0.5}"
        onclick={ready ? () => friends.sendFriendRequest() : undefined}
      />
    </div>
    {#if status}
      <div style="display:flex;align-items:center;gap:8px;font-size:{ts(FONT)}px;color:{rgb(status.ok ? p.green : p.danger)}">
        <LineIcon name={status.ok ? line.CHECK : line.X} size={14} color={rgb(status.ok ? p.green : p.danger)} />
        {status.text}
      </div>
    {/if}
    <div style="margin:12px 0;height:1px;background:{rgba(p.glass_border)}"></div>
    <div style="font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">Seu nome de usuário</div>
    <div style="display:flex;align-items:center;gap:12px">
      <div
        style="height:40px;padding:0 12px;border-radius:{rad(10)}px;display:flex;align-items:center;gap:8px;background:{withAlpha(p.base, 0.45)};border:1px solid {rgba(p.glass_border)}"
      >
        <LineIcon name={line.AT} size={16} color={rgb(p.accent)} />
        <div style="font-size:{ts(FONT + 2)}px;font-weight:600;color:{rgb(p.text)}">{app.account.user?.username ?? ''}</div>
      </div>
      <Btn tone="secondary" glyph={icons.COPY} text="Copiar" onclick={copyUsername} />
    </div>
    <div style="font-size:{ts(FONT_SM)}px;color:{rgb(p.muted)}">Envie para seus amigos para eles adicionarem você.</div>
    <div
      style="margin-top:20px;padding:16px;border-radius:{rad(14)}px;display:flex;align-items:center;gap:16px;background:{withAlpha(p.accent, 0.07)};border:1px solid {withAlpha(p.accent, 0.22)}"
    >
      <div class="center noshrink" style="width:52px;height:52px;border-radius:9999px;background:{withAlpha(p.accent, 0.14)}">
        <LineIcon name={line.LOCK} size={24} color={rgb(p.accent)} />
      </div>
      <div class="grow" style="min-width:0">
        <div style="font-size:{ts(FONT + 1)}px;font-weight:600;color:{rgb(p.text)}">Transmissões só entre vocês</div>
        <div style="margin-top:4px;font-size:{ts(FONT_SM + 0.5)}px;color:{rgb(p.muted)}">
          Cada amigo tem uma conversa privada. O que você compartilha nela só essa pessoa pode assistir.
        </div>
      </div>
    </div>
  </div>
{/snippet}

{#snippet content(which: string)}
  {#if which === 'Add'}
    {@render addFriend()}
  {:else}
    {@render friendsList(which)}
  {/if}
{/snippet}

{#snippet tabItem(label: string, which: 'Online' | 'All' | 'Pending')}
  {@const on = tab === which}
  <div
    class="tab"
    class:off={!on}
    role="presentation"
    data-selected={on ? '' : undefined}
    onclick={() => friends.setTab(which)}
    style="border-radius:{rad(6)}px;font-size:{ts(FONT + 1)}px;color:{rgb(on ? p.text : p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
  >
    {label}
    {#if which === 'Pending' && pending > 0}<Badge count={pending} />{/if}
  </div>
{/snippet}

<div class="page">
  <div
    class="header"
    bind:this={header}
    style="border-bottom:1px solid {rgba(p.glass_border)}"
  >
    {#if friends.tabs.css}
      <div style="{friends.tabs.css}border-radius:{rad(6)}px;background:{active(p)}"></div>
    {/if}
    <MobilePanelButton side="left" />
    <LineIcon name={line.USERS} size={20} color={rgb(p.muted)} />
    {#if !tight}
      <div class="noshrink" style="font-size:{ts(15)}px;font-weight:600;color:{rgb(p.text)}">Amigos</div>
      <div class="noshrink" style="width:1px;height:24px;background:{rgba(p.glass_border)}"></div>
    {/if}
    {@render tabItem('Online', 'Online')}
    {@render tabItem('Todos', 'All')}
    {@render tabItem('Pendentes', 'Pending')}
    <div
      class="tab add-tab"
      class:picked={adding}
      role="presentation"
      data-selected={adding ? '' : undefined}
      use:tip={compact ? 'Adicionar amigo' : null}
      onclick={() => friends.setTab('Add')}
      style="border-radius:{rad(6)}px;font-size:{ts(FONT + 1)}px;{adding ? `color:${rgb(p.text)};` : `background:${rgb(p.accent)};color:${rgb(onAccent(p))};`}"
    >
      <LineIcon name={line.USER_PLUS} size={15} color={rgb(adding ? p.text : onAccent(p))} />
      {#if !compact}{tight ? 'Adicionar' : 'Adicionar amigo'}{/if}
    </div>
  </div>
  <!-- It comes in from the side of the tab picked, over the old one sliding away. Clipped,
       so nothing slides over the header. -->
  <div class="body" bind:clientWidth={bodyWidth}>
    <div class="slid" style="left:{swap?.x ?? 0}px;opacity:{swap?.alpha ?? 1}">
      {@render content(tab)}
    </div>
    {#if swap}
      <div class="old" inert style={swap.oldStyle}>
        {@render content(swap.old === 0 ? 'Online' : swap.old === 1 ? 'All' : swap.old === 2 ? 'Pending' : 'Add')}
      </div>
    {/if}
  </div>
</div>

<style>
  .page {
    flex: 1 1 0%;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .header {
    position: relative;
    height: 48px;
    flex-shrink: 0;
    padding: 0 16px;
    display: flex;
    align-items: center;
    gap: 12px;
    overflow: hidden;
  }
  .tab {
    position: relative;
    height: 28px;
    padding: 0 10px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    font-weight: 500;
  }
  .tab.off:not(.add-tab):hover {
    background: var(--hover);
    color: var(--text) !important;
  }
  .add-tab:not(.picked):hover {
    opacity: 0.88;
  }
  .body {
    position: relative;
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .slid {
    position: relative;
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .old {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    pointer-events: none;
  }
  .list {
    flex: 1 1 0%;
    min-height: 0;
    padding: 16px 20px 20px;
    display: flex;
    flex-direction: column;
  }
  .add {
    flex: 1 1 0%;
    min-height: 0;
    padding: 22px 30px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .form {
    padding: 6px;
    display: flex;
    gap: 8px;
  }
  .row {
    flex-shrink: 0;
    padding: 0 10px;
    margin: 0 -10px;
    display: flex;
    align-items: center;
    gap: 12px;
    cursor: pointer;
  }
  .row:hover {
    background: var(--hover);
  }
  .invite {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .empty {
    flex: 1 1 0%;
    padding: 48px 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
  }
  .round {
    width: 36px;
    height: 36px;
    flex-shrink: 0;
    border-radius: var(--ctl);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    background: var(--bg);
  }
  .round:hover {
    background: var(--bg-hover);
  }
  .round:hover :global(.line-icon) {
    background: var(--hc) !important;
  }
</style>
