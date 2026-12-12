<!-- Discord-style profile card: the popover that opens beside the mouse when someone is clicked
     (`profile_card::profile_card_view`). Render it over the whole window (priority 1150) while
     `profile.card` is set. -->
<script lang="ts">
  import { app } from '../state.svelte';
  import { clock, easeOutCubic, useClockWhen } from '../anim.svelte';
  import { AVATAR, AVATAR_RING, BANNER_H, CARD_W, cardPalette, profile, profileInfo } from '../profile.svelte';
  import { readableName, rgb, withAlpha } from '../theme';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { tip } from '../tooltip.svelte';
  import { personalNotes } from '../personalNotes.svelte';
  import LineIcon from './LineIcon.svelte';
  import ProfileCardBody from './profile/ProfileCardBody.svelte';
  import ThemedBtn from './profile/ThemedBtn.svelte';

  useClockWhen(() => !!profile.card);
  const p = $derived(app.palette);
  const t = $derived(clock.t);
  const card = $derived(profile.card);
  const info = $derived(card ? profileInfo(card.user_id) : null);
  // Buttons sit on the card, so they take its (possibly themed) colors.
  const cp = $derived(info ? cardPalette(info, p) : p);
  const isMe = $derived(!!card && app.account.me() === card.user_id);
  let height = $state(0);

  /** The friendship button under someone else's card (`card_friend_actions`). */
  const friendAction = $derived.by((): null | { kind: 'message' | 'accept' | 'pending' | 'add'; name?: string; username?: string } => {
    if (!card || isMe) return null;
    const id = card.user_id;
    if (app.friends.friend(id)) return { kind: 'message' };
    const request = app.friends.list.incoming.find((r) => r.user.id === id);
    if (request) return { kind: 'accept', name: request.user.display_name };
    if (app.friends.list.outgoing.some((r) => r.user.id === id)) return { kind: 'pending' };
    const username = app.rooms.selected?.members.find((m) => m.id === id)?.username;
    return username ? { kind: 'add', username } : null;
  });

  // Open beside the mouse, flipped to the other side or pushed up to stay inside the window.
  // Its real height is known from the first frame on (it shows from transparent).
  const place = $derived.by(() => {
    if (!card) return { x: 0, y: 0 };
    const [width, edge] = [CARD_W, 10];
    const h = height > 0 ? height : 360;
    const [vw, vh] = [app.layout.viewportW, app.layout.viewportH];
    const left = card.x + 12 + width < vw - edge ? card.x + 12 : card.x - 12 - width;
    const x = Math.min(Math.max(left, edge), Math.max(vw - width - edge, edge));
    const y = Math.max(Math.min(card.y - 60, vh - h - edge), 50);
    return { x, y };
  });
  const shown = $derived(easeOutCubic(card?.anim ?? 0));

  /** A press on the backdrop closes the card, and the click it ends with goes nowhere (`occlude`). */
  function dismiss() {
    profile.closeCard();
    const swallow = (e: Event) => e.stopPropagation();
    addEventListener('click', swallow, { capture: true, once: true });
    setTimeout(() => removeEventListener('click', swallow, { capture: true }), 400);
  }

</script>

{#if card && info}
  <div class="inset0" style="z-index:1150" role="presentation" onpointerdown={dismiss}>
    <div
      class="abs"
      role="presentation"
      bind:clientHeight={height}
      onpointerdown={(e) => e.stopPropagation()}
      style="left:{place.x}px;top:{place.y}px;transform:translate3d(0, {(1 - shown) * 10}px, 0) scale({0.96 + 0.04 * shown});transform-origin:{place.x > card.x ? 'top left' : 'top right'};opacity:{card.anim};will-change:transform,opacity"
    >
      <ProfileCardBody {info} viewer={p} {t}>
        <!-- Over the card's avatar: opens the full profile, ringed while hovered. The ring hugs the
             avatar, inside its cutout. -->
        <div
          class="avatar-button abs"
          role="presentation"
          use:tip={'Ver perfil'}
          onclick={() => profile.openFull(card.user_id)}
          style="top:{BANNER_H - AVATAR / 2 + (AVATAR_RING - 2)}px;left:{16 + (AVATAR_RING - 2)}px;width:{AVATAR + 4}px;height:{AVATAR + 4}px;--ring:{withAlpha(cp.accent, 0.8)}"
        ></div>
        {#if friendAction}
          <div style="padding:0 16px 16px">
            <div>
              {#if friendAction.kind === 'message'}
                <ThemedBtn
                  tone="primary"
                  palette={cp}
                  style="width:100%"
                  onclick={() => {
                    profile.closeCard();
                    profile.openDm(card.user_id);
                  }}
                >
                  <LineIcon name={line.MESSAGE} size={15} color={rgb(readableName(0xffffff, cp.accent))} />
                  Abrir conversa privada
                </ThemedBtn>
              {:else if friendAction.kind === 'accept'}
                <ThemedBtn
                  glyph={icons.CHECK}
                  text="Aceitar pedido de amizade"
                  tone="primary"
                  palette={cp}
                  style="width:100%"
                  onclick={() => {
                    const id = card.user_id;
                    profile.closeCard();
                    profile.acceptFriend(id, friendAction.name ?? '');
                  }}
                />
              {:else if friendAction.kind === 'pending'}
                <ThemedBtn text="Pedido de amizade enviado" tone="secondary" palette={cp} style="width:100%;opacity:0.7" />
              {:else}
                <ThemedBtn
                  tone="secondary"
                  palette={cp}
                  style="width:100%"
                  onclick={() => {
                    profile.closeCard();
                    profile.requestFriendship(friendAction.username ?? '');
                  }}
                >
                  <LineIcon name={line.USER_PLUS} size={15} color={rgb(cp.text)} />
                  Adicionar amigo
                </ThemedBtn>
              {/if}
            </div>
          </div>
        {/if}
        {#if !isMe}
          <div style="padding:0 16px 16px">
            <textarea
              class="note"
              rows="2"
              maxlength="256"
              placeholder="Nota sobre esta pessoa. Só você vê."
              value={personalNotes.of(card.user_id)}
              oninput={(e) => personalNotes.set(card.user_id, e.currentTarget.value)}
              style="color:{rgb(cp.text)};background:{withAlpha(0x000000, 0.18)};caret-color:{rgb(cp.accent)};--placeholder:{rgb(cp.muted)}"
            ></textarea>
          </div>
        {/if}
        {#if isMe}
          <div style="padding:0 16px 16px">
            <ThemedBtn
              glyph={icons.EDIT}
              text="Editar perfil"
              tone="secondary"
              palette={cp}
              style="width:100%"
              onclick={() => {
                profile.closeCard();
                profile.openProfile();
              }}
            />
          </div>
        {/if}
      </ProfileCardBody>
    </div>
  </div>
{/if}

<style>
  .note {
    display: block;
    width: 100%;
    resize: none;
    border: none;
    outline: none;
    border-radius: 8px;
    padding: 6px 8px;
    font-family: inherit;
    font-size: 12px;
    line-height: 1.4;
    user-select: text;
    -webkit-user-select: text;
  }
  .note::placeholder {
    color: var(--placeholder);
    opacity: 1;
  }
  .avatar-button {
    border-radius: 9999px;
    cursor: pointer;
    border: 2px solid transparent;
  }
  .avatar-button:hover {
    border-color: var(--ring);
    background: #ffffff14;
  }
</style>
