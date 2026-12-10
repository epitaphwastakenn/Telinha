<!-- Profile card at the bottom-left, spanning the rail and the column like Discord's
     (`sidebar::user_card`): your stream (while live) on top, then avatar, name and the
     settings button. -->
<script lang="ts">
  import { app, isDm } from '../state.svelte';
  import { clock, pulseValue, useClockWhen } from '../anim.svelte';
  import { FONT, FONT_SM, hover, mix, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss, gradient } from '../style';
  import { nameStyle } from '../fonts';
  import { findTheme } from '../art/profileThemes';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import Nameplate from './Nameplate.svelte';
  import StatusAvatar from './StatusAvatar.svelte';
  import { profile } from '../profile.svelte';
  import { keysShown, stage, streamPlace } from '../stage.svelte';
  import { settingsUi } from '../settings.svelte';
  import { roomMenus } from '../roomMenu.svelte';

  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const user = $derived(app.user!);
  const dnd = $derived(app.dndOn());
  let hovered = $state(false);
  const artT = $derived(app.artT(hovered, t));
  // Your profile theme (or banner color) tints the card.
  const tint = $derived(findTheme(user.profile_theme)?.accent ?? user.banner_color ?? p.accent);
  let width = $state(0);
  let height = $state(0);

  /** Where a stream is: "Grupo · canal", or just the group. */
  function groupPlace(room: string, userId: string): string {
    const channel = streamPlace(room, userId);
    return channel ? `${app.groupName(room)} · ${channel}` : app.groupName(room);
  }

  const livePlace = $derived.by(() => {
    const room = app.sharing ? app.sharing_group : null;
    if (!room) return null;
    const friend = app.friendByDm(room);
    const me = app.me();
    return { room, place: friend ? `Só para ${friend.user.display_name}` : me ? groupPlace(room, me) : app.groupName(room) };
  });

  /** Streams still watched from another room (sound on, video paused unless it is in
   *  picture-in-picture): where they are, and quick controls. */
  const away = $derived.by(() => {
    const open = app.selected?.id ?? null;
    const onStage = !!app.selected && (isDm(app.selected) || app.chat.stage_view);
    const rows: { user: string; name: string; place: string }[] = [];
    for (const user of app.watching) {
      if (app.me() === user) continue;
      const room = app.watch_rooms[user];
      if (!room) continue;
      if (open === room && onStage && app.streams.some((s) => s.user_id === user)) continue;
      const name = app.room_streams[room]?.find((s) => s.user_id === user)?.display_name ?? '';
      rows.push({ user, name, place: app.friendByDm(room) ? 'Conversa privada' : groupPlace(room, user) });
    }
    return rows;
  });
  useClockWhen(() => app.settings.motion !== 0 && (!!livePlace || ((!!user.decoration || !!user.nameplate) && (!app.settings.still_art || hovered))));
</script>

<div
  class="card rel col noshrink"
  role="presentation"
  bind:clientWidth={width}
  bind:clientHeight={height}
  onpointerenter={() => (hovered = true)}
  onpointerleave={() => (hovered = false)}
  style="margin:8px;padding:8px;border-radius:{rad(12)}px;background:{gradient(90, rgb(p.panel), 0.35, rgb(mix(p.panel, tint, 0.28)), 1, width, height)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(0.5)}"
>
  <Nameplate id={user.nameplate} radius={12} t={artT} />
  {#if livePlace}
    <div class="rel" style="display:flex;align-items:center;gap:8px;padding-bottom:8px;margin-bottom:4px;border-bottom:1px solid {rgba(p.glass_border)}">
      <div class="center noshrink" style="width:32px;height:32px;border-radius:{rad(8)}px;background:{withAlpha(p.green, 0.12)}">
        <div style="opacity:{0.6 + pulseValue(t, 0.8) * 0.4}"><LineIcon name={line.SHARE} size={18} color={rgb(p.green)} /></div>
      </div>
      <div class="grow pointer" use:tip={'Ir para a transmissão'} role="presentation" onclick={() => app.selectGroup(livePlace.room)}>
        <div style="font-size:{ts(FONT_SM + 0.5)}px;font-weight:700;color:{rgb(p.green)}">Tela compartilhada</div>
        <div class="truncate" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{livePlace.place}</div>
      </div>
      <div class="quick" role="presentation" onclick={() => stage.toggleShare()} use:tip={{ text: 'Parar transmissão', keys: keysShown('compartilhar') }} style="--hover:{hover(p)}">
        <LineIcon name={line.X} size={18} color={rgb(p.danger)} />
      </div>
    </div>
  {/if}
  {#each away as row (row.user)}
    {@const inPip = stage.pipUser() === row.user}
    <div class="rel" style="display:flex;align-items:center;gap:8px;padding-bottom:8px;margin-bottom:4px;border-bottom:1px solid {rgba(p.glass_border)}">
      <div class="center noshrink" style="width:32px;height:32px;border-radius:{rad(8)}px;background:{withAlpha(p.accent, 0.14)}">
        <LineIcon name={line.EYE} size={17} color={rgb(p.accent)} />
      </div>
      <div class="grow pointer" use:tip={'Ir para a transmissão'} role="presentation" onclick={() => stage.bringStreamBack(row.user)}>
        <div class="truncate" style="font-size:{ts(FONT_SM + 0.5)}px;font-weight:700;color:{rgb(p.accent)}">Assistindo {row.name}</div>
        <div class="truncate" style="font-size:{ts(11)}px;color:{rgb(p.muted)}">{row.place} · {inPip ? 'em janela destacada' : 'só o som'}</div>
      </div>
      <div
        class="quick"
        role="presentation"
        use:tip={inPip ? 'Voltar para o app' : 'Destacar tela'}
        onclick={() => void stage.togglePip(row.user)}
        style="--hover:{hover(p)};background:{inPip ? withAlpha(p.accent, 0.16) : ''}"
      >
        <LineIcon name={line.PIP} size={17} color={rgb(inPip ? p.accent : p.muted)} />
      </div>
      <div class="quick" role="presentation" use:tip={'Parar de assistir'} onclick={() => stage.stopWatching(row.user)} style="--hover:{hover(p)}">
        <LineIcon name={line.X} size={17} color={rgb(p.danger)} />
      </div>
    </div>
  {/each}
  <div class="rel" style="display:flex;align-items:center;gap:4px">
    <div
      class="profile grow"
      role="presentation"
      use:tip={{ text: 'Editar perfil', keys: 'Ctrl+P' }}
      onclick={() => profile.openProfile()}
      style="border-radius:{rad(8)}px;--hover:{hover(p)}"
    >
      <StatusAvatar
        user={user.id}
        version={user.avatar_version}
        size={34}
        decoration={user.decoration}
        t={artT}
        status={app.sharing ? p.danger : dnd ? 0xf0b232 : p.green}
        panel={p.panel}
      />
      <div class="grow">
        <div class="truncate" style="{nameStyle(user.name_font, FONT + 0.5)}font-weight:700;color:{rgb(app.nameColorFor(user.id, p.panel, p.text))}">
          {user.display_name}
        </div>
        <div class="truncate" style="font-size:{ts(11)}px;color:{rgb(app.sharing ? p.danger : p.muted)}">
          {app.sharing ? 'Transmitindo agora' : dnd ? 'Não perturbe' : `@${user.username}`}
        </div>
      </div>
    </div>
    <div
      class="quick"
      role="presentation"
      use:tip={dnd ? 'Não perturbe ligado' : 'Não perturbe'}
      onclick={(e) => roomMenus.openDnd(e.clientX - 24, e.clientY - 200)}
      style="--hover:{hover(p)};background:{dnd ? withAlpha(0xf0b232, 0.16) : ''}"
    >
      <LineIcon name={line.moon} size={16} color={rgb(dnd ? 0xf0b232 : p.muted)} />
    </div>
    <div
      class="quick"
      role="presentation"
      use:tip={{ text: 'Configurações', keys: 'Ctrl+,' }}
      onclick={() => settingsUi.toggle()}
      style="--hover:{hover(p)};background:{app.settings_open ? withAlpha(p.accent, 0.16) : ''}"
    >
      <Icon glyph={icons.SETTINGS} size={15} color={rgb(app.settings_open ? p.accent : p.muted)} />
    </div>
  </div>
</div>

<style>
  .profile {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px;
    cursor: pointer;
  }
  .profile:hover,
  .quick:hover {
    background: var(--hover) !important;
  }
  .quick {
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
</style>
