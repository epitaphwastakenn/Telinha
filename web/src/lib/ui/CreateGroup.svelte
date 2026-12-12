<!-- Modal behind the rail's "+" (`friends::create_group_view`): create a group or join one
     with a code. Drawn over everything (priority 1250) while it is open or fading out. -->
<script lang="ts">
  import { snap } from '../snap';
  let snapShift = $state('0px 0px');
  import { untrack } from 'svelte';
  import { app } from '../state.svelte';
  import { easeOutCubic } from '../anim.svelte';
  import { FONT, hover, rad, rgb, rgba, ts, withAlpha } from '../theme';
  import { elevationCss } from '../style';
  import * as icons from '../icons';
  import { line } from '../icons';
  import { friends } from '../friends.svelte';
  import Btn from './Btn.svelte';
  import FriendField from './FriendField.svelte';
  import GroupGlyph from './GroupGlyph.svelte';
  import LineIcon from './LineIcon.svelte';

  const p = $derived(app.palette);
  const open = $derived(app.dialogs.createGroupOpen);
  const anim = $derived(app.dialogs.createGroupAnim);
  const shown = $derived(open ? easeOutCubic(anim) : anim);
  const canCreate = $derived(friends.group_name.trim() !== '' && !app.account.loading);
  const canJoin = $derived(friends.join_code.trim() !== '');
  const preview = $derived(friends.group_name.trim() === '' ? 'Novo grupo' : friends.group_name.trim());

  // The rail's "+" opens it: the keyboard goes to the name.
  $effect(() => {
    if (app.dialogs.createGroupOpen) untrack(() => friends.focusField('group_name'));
  });

  const close = () => (app.dialogs.createGroupOpen = false);
</script>

{#if anim > 0.01}
  <div
    class="backdrop"
    role="presentation"
    onpointerdown={(e) => open && e.button === 0 && close()}
    style="background:{withAlpha(0x000000, 0.55 * anim)};pointer-events:{open ? 'auto' : 'none'}"
  >
    <div
      class="dialog"
      use:snap={{ moves: anim, set: (t) => (snapShift = t) }}
      role="presentation"
      onpointerdown={(e) => e.button === 0 && e.stopPropagation()}
      style="translate:{snapShift};transform:translate3d(0, {(1 - shown) * 18}px, 0) scale({0.96 + 0.04 * shown});border-radius:{rad(18)}px;background:{rgb(p.panel)};border:1px solid {rgba(p.glass_border)};box-shadow:{elevationCss(1.4)};opacity:{anim};color:{rgb(p.text)};will-change:transform,opacity"
    >
      <div
        class="close center"
        role="presentation"
        onclick={close}
        style="--hover:{hover(p)}"
      >
        <LineIcon name={line.X} size={16} color={rgb(p.muted)} />
      </div>
      <div style="display:flex;flex-direction:column;align-items:center;gap:8px;text-align:center">
        <div style="font-size:{ts(22)}px;font-weight:600">Crie seu grupo</div>
        <div style="max-width:340px;font-size:{ts(FONT + 0.5)}px;color:{rgb(p.muted)}">
          Um grupo é onde você e seus amigos assistem juntos. Dê um nome agora e convide as pessoas depois.
        </div>
        <div style="margin-top:8px"><GroupGlyph name={preview} size={72} /></div>
      </div>
      <FriendField
        field="group_name"
        bind:value={friends.group_name}
        label="Nome do grupo"
        placeholder="Nome do grupo"
        maxlength={50}
        onenter={() => friends.createGroup()}
      />
      <Btn
        tone="primary"
        glyph={icons.ADD}
        text="Criar grupo"
        style="width:100%;opacity:{canCreate ? 1 : 0.5}"
        onclick={canCreate ? () => void friends.createGroup() : undefined}
      />
      <div style="margin:4px 0;display:flex;align-items:center;gap:12px">
        <div class="grow" style="height:1px;background:{rgba(p.glass_border)}"></div>
        <div style="font-size:{ts(11)}px;font-weight:600;color:{rgb(p.muted)}">Ou entre com um convite</div>
        <div class="grow" style="height:1px;background:{rgba(p.glass_border)}"></div>
      </div>
      <div style="display:flex;align-items:flex-end;gap:8px">
        <div class="grow" style="min-width:0">
          <FriendField
            field="join_code"
            bind:value={friends.join_code}
            placeholder="Cole o link do convite"
            glyph={icons.KEY}
            onenter={() => friends.joinWithCode()}
          />
        </div>
        <Btn
          tone="secondary"
          text="Entrar"
          style="height:38px;opacity:{canJoin ? 1 : 0.5}"
          onclick={canJoin ? () => friends.joinWithCode() : undefined}
        />
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 1250;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .dialog {
    position: relative;
    width: 440px;
    max-width: 94%;
    max-height: 94%;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .close {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 30px;
    height: 30px;
    border-radius: var(--ctl);
    cursor: pointer;
  }
  .close:hover {
    background: var(--hover);
  }
</style>
