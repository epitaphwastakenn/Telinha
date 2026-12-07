<!-- Configurações (`appearance_view`): the big dialog over the window under the title bar, with
     its scrim, a categorized column of pages on the left and the page on the right. It is drawn
     while `app.settings_anim` is above 0.01 and neither the profile editor nor the share dialog is
     over it (priority 1200). The color picker and the dropdown lists are `ColorPicker` and
     `DropdownMenu`, drawn from the root. -->
<script lang="ts">
  import ShellNavBack from './ShellNavBack.svelte';
  import { tick } from 'svelte';
  import { app } from '../state.svelte';
  import { easeOutCubic, easeOutQuint } from '../anim.svelte';
  import { hooks, settingsUi } from '../settings.svelte';
  import { NAV, PAGE_INFO, type Page } from '../settingsModel';
  import { SCRIM_BLUR, scrimColor } from '../shell';
  import * as icons from '../icons';
  import { tip } from '../tooltip.svelte';
  import { FONT_SM, hover, rad, rgb, ts } from '../theme';
  import Avatar from './Avatar.svelte';
  import Frost from './Frost.svelte';
  import Icon from './Icon.svelte';
  import ShellFrame from './ShellFrame.svelte';
  import ShellNav from './ShellNav.svelte';
  import ShellNavDivider from './ShellNavDivider.svelte';
  import ShellNavHeader from './ShellNavHeader.svelte';
  import ShellNavItem from './ShellNavItem.svelte';
  import ShellNavLabel from './ShellNavLabel.svelte';
  import ShellPageHeader from './ShellPageHeader.svelte';
  import AccountPage from './settings/AccountPage.svelte';
  import AppearancePage from './settings/AppearancePage.svelte';
  import BackgroundPage from './settings/BackgroundPage.svelte';
  import BackgroundPreview from './settings/BackgroundPreview.svelte';
  import InterfacePage from './settings/InterfacePage.svelte';
  import NotificationsPage from './settings/NotificationsPage.svelte';
  import ShortcutsPage from './settings/ShortcutsPage.svelte';
  import SoundsPage from './settings/SoundsPage.svelte';
  import StreamingPage from './settings/StreamingPage.svelte';
  import ThemeEditor from './settings/ThemeEditor.svelte';

  /** Height of the title bar the dialog's backdrop starts under. */
  const TITLEBAR_H = 40;

  /** Pages a phone has no use for: sharing (it cannot share its screen yet) and the keyboard. */
  const PHONE_HIDDEN: Page[] = ['Streaming', 'Shortcuts'];
  const p = $derived(app.palette);
  const user = $derived(app.user);
  const visible = $derived(app.configured && user != null && app.settings_anim > 0.01 && !app.profile_open && !app.share_open);
  const editing = $derived(settingsUi.editor.editing);
  const page = $derived(settingsUi.page);
  const pageAnim = $derived(easeOutQuint(settingsUi.page_anim));
  // Held out of the way while "Segure para ver no app" is pressed.
  const peek = $derived(easeOutCubic(app.settings_peek_anim));
  const anim = $derived(app.settings_anim * (1 - peek));
  const heading = $derived(
    editing ? ['Editor de tema', 'Ajuste cada cor e veja o resultado no app inteiro.'] : [PAGE_INFO[page][1], PAGE_INFO[page][2]],
  );

  // The photo behind the glass, for the thumbnail and the miniature of the Fundo page.
  $effect(() => {
    if (app.settings_open && page === 'Background' && !editing) settingsUi.syncPhoto();
  });

  // Each page keeps its own scroll, as GPUI's per-id scroll states do.
  let scroller = $state<HTMLElement>();
  const offsets: Partial<Record<Page, number>> = {};
  let shown: Page = settingsUi.page;
  $effect(() => {
    const next = settingsUi.page;
    if (next === shown || !scroller) return;
    offsets[shown] = scroller.scrollTop;
    shown = next;
    void tick().then(() => {
      if (scroller) scroller.scrollTop = offsets[next] ?? 0;
    });
  });
</script>

{#if visible && user}
  <div
    class="backdrop"
    data-shell-backdrop
    role="presentation"
    onpointerdown={() => app.settings_open && settingsUi.dismiss()}
    style="top:{TITLEBAR_H}px;background:{scrimColor(anim)};pointer-events:{app.settings_open ? 'auto' : 'none'}"
  >
    <Frost blur={SCRIM_BLUR} opacity={easeOutQuint(anim)} />
    <ShellFrame {anim} opacity={easeOutQuint(app.settings_anim) * (1 - peek)}>
      <ShellNav nav={settingsUi.nav}>
        <ShellNavBack onclick={() => settingsUi.dismiss()} />
        <ShellNavHeader title={user.display_name} subtitle="Editar perfil" onclick={() => hooks.openProfile()}>
          {#snippet picture()}
            <Avatar user={user.id} version={user.avatar_version} size={40} />
          {/snippet}
        </ShellNavHeader>
        {#each NAV as [label, pages] (label)}
          <ShellNavLabel {label} />
          {#each pages.filter((id) => !app.mobile || !PHONE_HIDDEN.includes(id)) as id (id)}
            <ShellNavItem
              glyph={PAGE_INFO[id][0]}
              label={PAGE_INFO[id][1]}
              on={page === id && !(editing && id !== 'Appearance')}
              nav={settingsUi.nav}
              onclick={() => settingsUi.openPage(id)}
            />
          {/each}
        {/each}
        <ShellNavDivider />
        <ShellNavItem
          glyph={icons.STAR}
          label="Novidades"
          onclick={() => {
            settingsUi.editor.editing = false;
            settingsUi.close();
            hooks.openChangelog();
          }}
        />
        <ShellNavItem glyph={icons.SIGN_OUT} label="Sair" danger onclick={() => void hooks.logout()} />
        <div style="flex:1 1 0%"></div>
        <div style="flex-shrink:0;padding:12px 8px 0;font-size:{ts(FONT_SM - 1)}px;color:{rgb(p.muted)}">Telinha {app.version}</div>
      </ShellNav>
      <div class="content shell-page">
        <ShellPageHeader title={heading[0]} description={heading[1]} onclose={() => settingsUi.dismiss()}>
          {#snippet leading()}
            {#if editing}
              <div
                class="back"
                role="presentation"
                use:tip={'Voltar'}
                onclick={() => settingsUi.close()}
                style="border-radius:{rad(8)}px;color:{rgb(p.muted)};--hover:{hover(p)};--text:{rgb(p.text)}"
              >
                <Icon glyph={icons.BACK} size={12} />
              </div>
            {/if}
          {/snippet}
        </ShellPageHeader>
        <!-- The background stays in sight above its controls. -->
        {#if page === 'Background' && !editing}
          <BackgroundPreview opacity={pageAnim} />
        {/if}
        <div class="scroll scroll-y shell-body" bind:this={scroller}>
          <div style="opacity:{pageAnim};transform:translate3d(0, {(1 - pageAnim) * 10}px, 0);will-change:transform,opacity">
            {#if editing}
              <ThemeEditor />
            {:else if page === 'Appearance'}
              <AppearancePage />
            {:else if page === 'Background'}
              <BackgroundPage />
            {:else if page === 'Interface'}
              <InterfacePage />
            {:else if page === 'Streaming'}
              <StreamingPage />
            {:else if page === 'Notifications'}
              <NotificationsPage />
            {:else if page === 'Sounds'}
              <SoundsPage />
            {:else if page === 'Shortcuts'}
              <ShortcutsPage />
            {:else}
              <AccountPage />
            {/if}
          </div>
        </div>
      </div>
    </ShellFrame>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 1200;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .content {
    flex: 1 1 0%;
    min-width: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .scroll {
    flex: 1 1 0%;
    min-height: 0;
    padding: 8px 36px 36px;
  }
  .back {
    margin-top: 2px;
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .back:hover {
    background: var(--hover);
    color: var(--text) !important;
  }
</style>
