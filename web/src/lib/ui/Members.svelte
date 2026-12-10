<!-- The group's people on the right (`members.rs`): live, online and offline, with their
     nameplates, roles and status; a thin rail of avatars when there is no room. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, useClockWhen } from '../anim.svelte';
  import { channelBg, dn, FONT, hover, rad, RAIL_W, readableName, rgb, rgba, ts, withAlpha } from '../theme';
  import { nameStyle } from '../fonts';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import Nameplate from './Nameplate.svelte';
  import ResizeHandle from './ResizeHandle.svelte';
  import StatusAvatar from './StatusAvatar.svelte';
  import type { Member } from '../types';
  import { groupAdmin } from '../groupAdmin.svelte';
  import { profile } from '../profile.svelte';
  import { stage } from '../stage.svelte';

  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const group = $derived(app.selected!);
  const compact = $derived(app.layout.right === 'Rail');

  interface Row {
    member: Member;
    streaming: boolean;
    color: number;
    status: string;
    rank: number;
  }

  const rows = $derived.by((): Row[] => {
    const online = new Set(app.room_online[group.id] ?? []);
    const streams = app.room_streams[group.id] ?? [];
    const viewers = app.room_viewers[group.id] ?? {};
    const me = app.me();
    const list = group.members.map((member) => {
      const isMe = me === member.id;
      const isOnline = isMe || online.has(member.id);
      const streaming = isOnline && streams.some((s) => s.user_id === member.id);
      let watching: string | null = null;
      if (isOnline) {
        if (isMe && app.watching.size > 0) watching = [...app.watching][0];
        else watching = viewers[member.id] ?? null;
      }
      if (streaming) {
        const audience = Object.values(viewers).filter((v) => v === member.id).length;
        const status = audience === 0 ? 'Ao vivo' : audience === 1 ? 'Ao vivo · 1 assistindo' : `Ao vivo · ${audience} assistindo`;
        return { member, streaming, color: p.danger, status, rank: 0 };
      }
      if (watching) {
        const name =
          group.members.find((m) => m.id === watching)?.display_name ??
          app.streams.find((s) => s.user_id === watching)?.display_name ??
          'transmissão';
        return { member, streaming, color: p.blue, status: `Assistindo ${name}`, rank: 1 };
      }
      if (isOnline) return { member, streaming, color: p.green, status: 'Online', rank: 1 };
      return { member, streaming, color: p.muted, status: 'Offline', rank: 2 };
    });
    // A stable sort, like Rust's `sort_by_key`.
    return list.map((r, i) => [r, i] as const).sort((a, b) => a[0].rank - b[0].rank || a[1] - b[1]).map(([r]) => r);
  });

  const rankCounts = $derived.by(() => {
    const counts = [0, 0, 0];
    for (const r of rows) counts[r.rank] += 1;
    return counts;
  });
  const online = $derived(rankCounts[0] + rankCounts[1]);
  const sortedRoles = $derived([...group.roles].sort((a, b) => a.position - b.position));
  const fade = $derived(app.members_anim);

  function roleLabel(role: string) {
    return role === 'owner' ? 'Dono' : role === 'admin' ? 'Admin' : '';
  }

  /** Without Dono/Admin, the first custom role shows in its color. */
  function roleTag(member: Member): [string, number | null] {
    const base = roleLabel(member.role);
    if (base) return [base, null];
    const first = member.roles.length > 0 ? sortedRoles.find((r) => member.roles.includes(r.id)) : undefined;
    return first ? [first.name, first.color] : ['', null];
  }

  let artHover = $state<string | null>(null);
  const artT = (key: string) => app.artT(artHover === key, t);
  const hasArt = $derived(rows.some((r) => !!r.member.decoration || !!r.member.nameplate));
  useClockWhen(() => app.settings.motion !== 0 && hasArt && (!app.settings.still_art || artHover != null));
</script>

{#if compact}
  <div
    class="rail rel noshrink"
    style="width:{RAIL_W}px;background:{channelBg(p)};border-left:1px solid {rgba(p.glass_border)}"
  >
    <ResizeHandle right={false} active={app.resizing_members} kind="members" />
    <div
      class="icon-btn"
      role="presentation"
      use:tip={{ text: 'Mostrar pessoas', keys: 'Ctrl+U' }}
      onclick={() => app.toggleMembers()}
      style="width:36px;height:36px;border-radius:{rad(9)}px;color:{rgb(p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
    >
      <Icon glyph={icons.PEOPLE} size={14} />
    </div>
    <div style="font-size:{ts(10)}px;font-weight:600;color:{rgb(p.green)}">{online}/{rows.length}</div>
    <div class="rail-list scroll-y">
      {#each rows as row (row.member.id)}
        {@const key = `mrail-${row.member.id}`}
        <div
          class="pointer"
          role="presentation"
          onclick={(e) => profile.openCard(row.member.id, e.clientX, e.clientY)}
          use:tip={`${row.member.display_name} · ${row.status}`}
          onpointerenter={() => (artHover = key)}
          onpointerleave={() => artHover === key && (artHover = null)}
          style="opacity:{row.rank === 2 ? 0.45 : 1}"
        >
          <StatusAvatar user={row.member.id} version={row.member.avatar_version} size={32} decoration={row.member.decoration} t={artT(key)} status={row.color} panel={p.panel} />
        </div>
      {/each}
    </div>
  </div>
{:else}
  <div
    class="panel rel noshrink"
    style="width:{app.layout.right_w}px;background:{channelBg(p)};border-left:1px solid {rgba(p.glass_border)}"
  >
    <ResizeHandle right={false} active={app.resizing_members} kind="members" />
    <div style="height:32px;opacity:{fade};display:flex;align-items:center;gap:8px;padding-left:4px">
      <div style="font-size:{ts(FONT)}px;font-weight:700;color:{rgb(p.text)}">Pessoas</div>
      <div style="padding:0 6px;border-radius:9999px;background:{withAlpha(p.green, 0.14)};font-size:{ts(10)}px;font-weight:600;color:{rgb(p.green)}">
        {online} online
      </div>
      <div class="grow"></div>
      <div
        class="icon-btn"
        role="presentation"
        use:tip={{ text: 'Recolher', keys: 'Ctrl+U' }}
        onclick={() => app.toggleMembers()}
        style="width:32px;height:32px;border-radius:{rad(9)}px;color:{rgb(p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
      >
        <Icon glyph={icons.FORWARD} size={14} />
      </div>
    </div>
    <div class="list scroll-y" style="opacity:{fade}">
      {#each rows as row, i (row.member.id)}
        {#if i === 0 || rows[i - 1].rank !== row.rank}
          <div style="padding:10px 4px 4px;display:flex;gap:4px;font-size:{ts(9.5)}px;font-weight:700;color:{rgb(row.rank === 0 ? p.danger : p.muted)}">
            {row.rank === 0 ? 'AO VIVO' : row.rank === 1 ? 'ONLINE' : 'OFFLINE'}
            <div style="opacity:0.7">— {rankCounts[row.rank]}</div>
          </div>
        {/if}
        {@const isMe = app.me() === row.member.id}
        {@const canWatch = row.streaming && !isMe && !app.watching.has(row.member.id)}
        {@const [role, roleColor] = roleTag(row.member)}
        {@const key = `member-${row.member.id}`}
        <div
          class="row rel"
          role="presentation"
          onpointerenter={() => (artHover = key)}
          onpointerleave={() => artHover === key && (artHover = null)}
          onclick={(e) => profile.openCard(row.member.id, e.clientX, e.clientY)}
          oncontextmenu={(e) => groupAdmin.openMemberMenu(e, row.member.id)}
          style="height:{dn(46)}px;border-radius:{rad(10)}px;opacity:{row.rank === 2 ? 0.5 : 1};--hover:{hover(p)}"
        >
          <Nameplate id={row.member.nameplate} radius={10} t={artT(key)} />
          <div class="rel">
            <StatusAvatar user={row.member.id} version={row.member.avatar_version} size={30} decoration={row.member.decoration} t={artT(key)} status={row.color} panel={p.panel} />
          </div>
          <div class="grow rel">
            <div style="display:flex;align-items:center;gap:4px">
              <div class="truncate" style="{nameStyle(row.member.name_font, FONT)}font-weight:500;color:{rgb(app.nameColorFor(row.member.id, p.panel, p.text))}">
                {row.member.display_name}
              </div>
              {#if row.member.role === 'owner'}
                <LineIcon name={line.CROWN} size={13} color="#f5b942" />
              {/if}
              {#if isMe}
                <div class="noshrink" style="font-size:{ts(10)}px;color:{rgb(p.muted)}">(você)</div>
              {/if}
            </div>
            <div class="truncate" style="font-size:{ts(10.5)}px;color:{rgb(row.color)}">{row.status}</div>
          </div>
          {#if role}
            <div
              class="truncate noshrink rel"
              style="padding:0 5px;border-radius:{rad(4)}px;max-width:90px;font-size:{ts(9.5)}px;font-weight:600;background:{row.member.role === 'owner' ? withAlpha(0xf5b942, 0.16) : roleColor != null ? withAlpha(roleColor, 0.16) : rgba(p.glass_elevated)};color:{row.member.role === 'owner' ? '#f5b942' : roleColor != null ? rgb(readableName(roleColor, p.panel)) : rgb(p.muted)}"
            >
              {role}
            </div>
          {/if}
          {#if canWatch}
            <div
              class="watch center noshrink rel"
              role="presentation"
              use:tip={'Assistir'}
              onclick={(e) => {
                // Not the row's: the profile card stays closed.
                e.stopPropagation();
                stage.watchStream(row.member.id);
              }}
              style="width:26px;height:26px;border-radius:{rad(7)}px;color:{rgb(p.danger)};background:{withAlpha(p.danger, 0.12)};--hover:{withAlpha(p.danger, 0.25)}"
            >
              <Icon glyph={icons.EYE} size={12} />
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .rail {
    height: 100%;
    padding: 8px 0;
    gap: 8px;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .rail-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 4px;
    flex: 1 1 0%;
    width: 100%;
    align-items: center;
  }
  .panel {
    height: 100%;
    padding: 10px;
    gap: 8px;
    display: flex;
    flex-direction: column;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1 1 0%;
    min-height: 0;
  }
  .row {
    flex-shrink: 0;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }
  .row:hover {
    background: var(--hover);
  }
  .icon-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    cursor: pointer;
  }
  .icon-btn:hover {
    background: var(--hover);
    color: var(--text) !important;
  }
  .icon-btn:active {
    opacity: 0.72;
  }
  .watch {
    cursor: pointer;
  }
  .watch:hover {
    background: var(--hover) !important;
  }
</style>
