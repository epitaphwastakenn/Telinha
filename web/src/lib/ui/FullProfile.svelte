<!-- Someone's full profile, like Discord's: opened from the avatar on their card, a large dialog with
     their banner, decorated avatar, roles, bio and what we share (`full_profile::full_profile_view`).
     Render it over the whole window (priority 1160) while `profile.full` is set. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../state.svelte';
  import { clock, easeOutCubic, smoothstep, useClockWhen } from '../anim.svelte';
  import { cardPalette, formatDate, profile, profileInfo, roleLabel, themeAt } from '../profile.svelte';
  import {
    FONT, FONT_SM, contentSolid, hover, rad, readableName, rgb, rgba, ts, withAlpha, type Palette,
  } from '../theme';
  import { elevationCss, gradient } from '../style';
  import { nameStyle } from '../fonts';
  import { findTheme } from '../art/profileThemes';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import AmbienceCanvas from './AmbienceCanvas.svelte';
  import Icon from './Icon.svelte';
  import LineIcon from './LineIcon.svelte';
  import GroupAvatar from './profile/GroupAvatar.svelte';
  import ProfileAvatar from './profile/ProfileAvatar.svelte';
  import ProfileBanner from './profile/ProfileBanner.svelte';
  import RoleDot from './profile/RoleDot.svelte';
  import ThemedBtn from './profile/ThemedBtn.svelte';

  /** Largest size of the dialog; smaller windows get a smaller one. */
  const MAX_W = 600;
  const MAX_H = 540;
  /** Tallest banner, in the largest dialog. */
  const BANNER_MAX = 180;
  const AVATAR = 120;
  /** Cutout around the avatar. */
  const RING = 7;
  /** Side margin of the content. */
  const EDGE = 24;
  const TITLEBAR_H = 40;
  /** How much a dialog's glass blurs. */
  const GLASS_BLUR = 30;

  useClockWhen(() => !!profile.full);
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const full = $derived(profile.full);
  const info = $derived(full ? profileInfo(full.user_id) : null);
</script>

{#snippet label(text: string, cp: Palette, count?: number)}
  <div style="font-size:{ts(FONT_SM - 1)}px;font-weight:600;color:{rgb(cp.muted)}">{text}{#if count !== undefined}<span style="margin-left:6px;opacity:0.7">{count}</span>{/if}</div>
{/snippet}

{#snippet pill(cp: Palette, style: string, body: Snippet)}
  <div
    style="padding:0 9px;height:24px;display:flex;align-items:center;gap:6px;border-radius:var(--ctl-sm);font-size:{ts(FONT_SM - 0.5)}px;color:{rgb(cp.text)};{style}"
  >
    {@render body()}
  </div>
{/snippet}

{#if full && info}
  {@const anim = full.anim}
  {@const eased = easeOutCubic(anim)}
  {@const theme = findTheme(info.theme)}
  <!-- Content sits on the dialog, so it takes its (possibly themed) colors. -->
  {@const cp = cardPalette(info, p)}
  {@const surface = theme ? cp.panel : contentSolid(p)}
  <!-- Under the title bar, which dims along with the rest. -->
  {@const top = app.window.fullscreen ? 0 : TITLEBAR_H}
  {@const w = Math.max(Math.min(MAX_W, app.layout.viewportW - 32), 360)}
  {@const h = Math.max(Math.min(MAX_H, app.layout.viewportH - top - 32), 380)}
  {@const bannerH = Math.min(Math.max(h * 0.33, 120), BANNER_MAX)}
  {@const radius = rad(18)}
  <!-- The cutout around the avatar matches the dialog right under the banner. -->
  {@const cutout = theme ? themeAt(theme, bannerH / h) : surface}
  {@const nameColor = info.name_color != null ? readableName(info.name_color, surface) : cp.text}
  <!-- The avatar pops in, centered on the banner's lower edge. -->
  {@const size = AVATAR * (0.8 + 0.2 * easeOutCubic(anim))}
  {@const ring = size + RING * 2}
  {@const center = EDGE + RING + AVATAR / 2}
  {@const userId = full.user_id}
  {@const friend = app.friends.friend(userId)}
  {@const role = roleLabel(info.role)}
  <!-- Text and sections come in a beat after the dialog. -->
  {@const content = smoothstep(0.3, 1, anim)}

  <div
    class="abs"
    role="presentation"
    onpointerdown={(e) => {
      if (!full.closing) {
        profile.closeFull();
        e.stopPropagation();
      }
    }}
    style="z-index:1160;top:{top}px;left:0;right:0;bottom:0;background:{withAlpha(0, 0.36 * anim)};display:flex;align-items:center;justify-content:center"
  >
    <div
      class="rel noshrink col"
      role="presentation"
      onpointerdown={(e) => e.stopPropagation()}
      style="width:{w}px;height:{h}px;opacity:{eased};transform:translate3d(0, {(1 - eased) * 20}px, 0) scale({0.97 + 0.03 * eased});border-radius:{radius}px;overflow:hidden;border:1px solid {theme ? withAlpha(theme.accent, 0.45) : rgba(p.glass_border)};color:{rgb(cp.text)};will-change:transform,opacity;{theme
        ? `background:${gradient(180, rgb(theme.top), 0, rgb(theme.bottom), 1)};box-shadow:${elevationCss(1.4)}`
        : `background:${withAlpha(surface, 0.82)};box-shadow:${elevationCss(1.4)}`}"
    >
      {#if theme}
        <AmbienceCanvas id={theme.id} radius={radius} {t} />
      {:else}
        <div
          class="abs"
          style="inset:1px;border-radius:{Math.max(radius - 1, 0)}px;backdrop-filter:blur({GLASS_BLUR * 0.55}px);-webkit-backdrop-filter:blur({GLASS_BLUR * 0.55}px);pointer-events:none"
        ></div>
      {/if}
      <div class="rel noshrink">
        <ProfileBanner image={info.banner} color={info.banner_color} theme={info.theme} p={cp} height={bannerH} radius={18} {t} />
      </div>
      <!-- Beside the avatar, under the banner: the buttons, on the right. -->
      <div
        class="rel noshrink"
        style="height:{AVATAR / 2 + RING + 6}px;padding:14px {EDGE}px 0 {EDGE + AVATAR + RING * 2 + 16}px;display:flex;justify-content:flex-end;align-items:flex-start;gap:8px"
      >
        {#if app.account.me() === userId}
          <ThemedBtn
            glyph={icons.EDIT}
            text="Editar perfil"
            tone="secondary"
            palette={cp}
            onclick={() => {
              profile.full = null;
              profile.openProfile();
            }}
          />
        {:else if friend}
          {@const presence = app.friends.presence(friend)}
          {#if presence.kind === 'live'}
            <ThemedBtn
              tone="secondary"
              palette={cp}
              onclick={() => {
                profile.closeFull();
                profile.watchFriend(userId, presence.room);
              }}
            >
              <LineIcon name={line.LIVE} size={15} color={rgb(cp.danger)} />
              Assistir
            </ThemedBtn>
          {/if}
          <ThemedBtn
            tone="primary"
            palette={cp}
            onclick={() => {
              profile.closeFull();
              profile.openDm(userId);
            }}
          >
            <LineIcon name={line.MESSAGE} size={15} color={rgb(readableName(0xffffff, cp.accent))} />
            Mensagem
          </ThemedBtn>
        {:else if app.friends.list.incoming.find((r) => r.user.id === userId)}
          {@const request = app.friends.list.incoming.find((r) => r.user.id === userId)!}
          <ThemedBtn
            glyph={icons.CHECK}
            text="Aceitar pedido de amizade"
            tone="primary"
            palette={cp}
            onclick={() => profile.acceptFriend(userId, request.user.display_name)}
          />
        {:else if app.friends.list.outgoing.some((r) => r.user.id === userId)}
          <ThemedBtn text="Pedido enviado" tone="secondary" palette={cp} style="opacity:0.7" />
        {:else}
          <ThemedBtn tone="secondary" palette={cp} onclick={() => profile.requestFriendship(info.username)}>
            <LineIcon name={line.USER_PLUS} size={15} color={rgb(cp.text)} />
            Adicionar amigo
          </ThemedBtn>
        {/if}
      </div>
      <div class="rel noshrink" style="opacity:{content}">
        <div class="col" style="padding:8px {EDGE}px 16px;gap:12px">
          <div style="width:100%;min-width:0">
            <div style="{nameStyle(info.font, 26, app.settings.motion !== 0)}font-weight:600;color:{rgb(nameColor)};{theme ? '--name-fx-shade:0%' : ''}">{info.display_name}</div>
            <div style="font-size:{ts(FONT + 1)}px;color:{rgb(cp.muted)}">@{info.username}</div>
          </div>
          {#if info.status || role}
            <div style="display:flex;flex-wrap:wrap;gap:6px">
              {#if info.status}
                {@const status = info.status}
                {#snippet statusBody()}
                  <div style="width:8px;height:8px;border-radius:9999px;background:{rgb(status[1])}"></div>
                  {status[0]}
                {/snippet}
                {@render pill(cp, `background:${rgba(cp.glass_elevated)}`, statusBody)}
              {/if}
              {#if role}
                {#snippet roleBody()}
                  <Icon glyph={icons.STAR} size={9} />
                  {role[0]}
                {/snippet}
                {@render pill(cp, `background:${withAlpha(role[1], 0.14)};font-weight:600;color:${rgb(role[1])}`, roleBody)}
              {/if}
            </div>
          {/if}
        </div>
      </div>
      <div class="rel col" style="flex:1 1 0%;min-height:0;opacity:{content}">
        <!-- Per person, so one profile's scrolling doesn't carry over to the next. -->
        {#key userId}
          <div class="scroll-y" style="flex:1 1 0%;min-height:0;padding:0 {EDGE}px {EDGE}px">
            <!-- Bio, how long we are friends, the person's roles and the groups we share. -->
            <div class="col" style="gap:12px">
              <div class="col" style="padding:16px;border-radius:{rad(12)}px;background:{withAlpha(cp.base, 0.45)};gap:16px">
                <div class="col" style="gap:4px">
                  {@render label('Sobre mim', cp)}
                  <div style="font-size:{ts(FONT + 0.5)}px;color:{rgb(info.bio === '' ? cp.muted : cp.text)}">
                    {info.bio === '' ? 'Nenhuma descrição ainda.' : info.bio}
                  </div>
                </div>
                {#if friend && friend.since > 0}
                  <div class="col" style="gap:4px">
                    {@render label('Amigos desde', cp)}
                    <div style="font-size:{ts(FONT + 0.5)}px;color:{rgb(cp.text)}">{formatDate(friend.since)}</div>
                  </div>
                {/if}
                {#if info.roles.length > 0}
                  <div class="col" style="gap:6px">
                    {@render label('Cargos', cp)}
                    <div style="display:flex;flex-wrap:wrap;gap:6px">
                      {#each info.roles as [name, color]}
                        {#snippet roleName()}
                          <RoleDot {color} size={8} p={cp} />
                          {name}
                        {/snippet}
                        {@render pill(cp, `background:${rgba(cp.glass_elevated)};border:1px solid ${rgba(cp.glass_border)};font-weight:600`, roleName)}
                      {/each}
                    </div>
                  </div>
                {/if}
              </div>
              {#if friend && friend.mutual_groups.length > 0}
                <div class="col" style="padding:16px;border-radius:{rad(12)}px;background:{withAlpha(cp.base, 0.45)};gap:8px">
                  {@render label('Grupos em comum', cp, friend.mutual_groups.length)}
                  <div class="col" style="gap:2px">
                    {#each friend.mutual_groups as group (group.id)}
                      <div
                        class="group"
                        role="presentation"
                        onclick={() => {
                          if (app.account.groups.some((g) => g.id === group.id)) {
                            profile.closeFull();
                            app.rooms.selectGroup(group.id);
                          }
                        }}
                        style="height:40px;padding:0 8px;margin:0 -8px;border-radius:{rad(8)}px;--hover:{hover(cp)}"
                      >
                        <GroupAvatar name={group.name} group={group.id} version={app.account.groups.find((g) => g.id === group.id)?.icon_version ?? 0} size={28} />
                        <div class="truncate" style="flex:1 1 0%;min-width:0;font-size:{ts(FONT)}px">{group.name}</div>
                        <div style="color:{rgb(cp.muted)}"><Icon glyph={icons.FORWARD} size={10} /></div>
                      </div>
                    {/each}
                  </div>
                </div>
              {/if}
            </div>
          </div>
        {/key}
      </div>
      <!-- The avatar's cutout on the banner's lower edge, with its status dot. -->
      <div
        class="abs"
        style="top:{bannerH - ring / 2}px;left:{center - ring / 2}px;padding:{RING}px;border-radius:9999px;background:{rgb(cutout)}"
      >
        <ProfileAvatar src={info.avatar} {size} decoration={info.decoration} {t} />
        {#if info.status}
          {@const dot = size * 0.2}
          {@const outer = dot + 10}
          {@const offset = RING + (size / 2) * (1 - Math.SQRT1_2) - outer / 2}
          <div
            class="abs"
            style="right:{offset}px;bottom:{offset}px;padding:5px;border-radius:9999px;background:{rgb(cutout)}"
          >
            <div style="width:{dot}px;height:{dot}px;border-radius:9999px;background:{rgb(info.status[1])}"></div>
          </div>
        {/if}
      </div>
      {#if theme}
        <AmbienceCanvas id={theme.id} radius={radius} front enter {t} />
      {/if}
      <div
        class="close abs center"
        role="presentation"
        use:tip={{ text: 'Fechar', keys: 'Esc' }}
        onclick={() => profile.closeFull()}
        style="top:12px;right:12px;width:32px;height:32px;border-radius:var(--ctl);cursor:pointer"
      >
        <LineIcon name={line.X} size={16} color="#ffffff" />
      </div>
    </div>
  </div>
{/if}

<style>
  .group {
    display: flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
  }
  .group:hover {
    background: var(--hover);
  }
  .close {
    background: #00000072;
  }
  .close:hover {
    background: #000000b2;
  }
</style>
