<!-- The window (`SealScreenApp::render`): the backdrop behind the glass, the title bar,
     the signed-in layout (or the sign-in screen), and what floats over them. -->
<script module lang="ts">
  import { lazy } from './lib/lazy.svelte';

  const authView = lazy(() => import('./lib/ui/Auth.svelte'));
  const inviteView = lazy(() => import('./lib/ui/InviteDialog.svelte'));
  const createGroupView = lazy(() => import('./lib/ui/CreateGroup.svelte'));
  const groupSettingsView = lazy(() => import('./lib/ui/GroupSettings.svelte'));
  const channelEditorView = lazy(() => import('./lib/ui/ChannelEditor.svelte'));
  const fullProfileView = lazy(() => import('./lib/ui/FullProfile.svelte'));
  const inboxView = lazy(() => import('./lib/ui/Inbox.svelte'));
  const quickSwitcherView = lazy(() => import('./lib/ui/QuickSwitcher.svelte'));
  const chatPickerView = lazy(() => import('./lib/ui/ChatPicker.svelte'));
  const imageViewerView = lazy(() => import('./lib/ui/ImageViewer.svelte'));
  const settingsView = lazy(() => import('./lib/ui/Settings.svelte'));
  const colorPickerView = lazy(() => import('./lib/ui/ColorPicker.svelte'));
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { app, hooks } from './lib/state.svelte';
  import { appFont } from './lib/fonts';
  import { ambilight } from './lib/ambilight.svelte';
  import { contentSolid, isLight, motionSpeed, rad, rgb, rgba, ts, FONT } from './lib/theme';
  import AppLight from './lib/ui/AppLight.svelte';
  import Backdrop from './lib/ui/Backdrop.svelte';
  import WeatherCanvas from './lib/ui/WeatherCanvas.svelte';
  import Room from './lib/ui/Room.svelte';
  import MobileRoom from './lib/ui/MobileRoom.svelte';
  import Splash from './lib/ui/Splash.svelte';
  import Titlebar from './lib/ui/Titlebar.svelte';
  import Tooltip from './lib/ui/Tooltip.svelte';
  import RecoveryModal from './lib/ui/RecoveryModal.svelte';
  import UpdatePrompt from './lib/ui/UpdatePrompt.svelte';
  import Toasts from './lib/ui/Toasts.svelte';
  import WhatsNew from './lib/ui/WhatsNew.svelte';
  import FriendMenu from './lib/ui/FriendMenu.svelte';
  import MemberMenu from './lib/ui/MemberMenu.svelte';
  import { auth } from './lib/auth.svelte';
  import { markRead, messageAlert, startAlerts, streamAlert, windowActivated } from './lib/alerts.svelte';
  import { startBackground } from './lib/background.svelte';
  import { announceFriends } from './lib/friends.svelte';
  import { onLoggedOut } from './lib/auth.svelte';
  import { watchWindowsTheme } from './lib/reveal';
  import { groupAdmin, setToastHandler } from './lib/groupAdmin.svelte';
  import { toast } from './lib/toasts.svelte';
  import { installStage, stage } from './lib/stage.svelte';
  import { installKeys, setSettingsToggle } from './lib/keys';
  import { installBack } from './lib/back';
  import { settingsUi } from './lib/settings.svelte';
  import Lazy from './lib/ui/Lazy.svelte';
  import DropdownMenu from './lib/ui/DropdownMenu.svelte';
  import { extras } from './lib/chatExtras.svelte';
  import { profile, hooks as profileHooks } from './lib/profile.svelte';
  import VolumeMenu from './lib/ui/VolumeMenu.svelte';
  import VideoFilterMenu from './lib/ui/stage/VideoFilterMenu.svelte';
  import StreamMoreMenu from './lib/ui/stage/StreamMoreMenu.svelte';
  import MessageMenu from './lib/ui/MessageMenu.svelte';
  import ProfileCard from './lib/ui/ProfileCard.svelte';
  import RoomMenu from './lib/ui/RoomMenu.svelte';
  import { inbox } from './lib/inbox.svelte';
  import { quickSwitcher } from './lib/quickSwitcher.svelte';

  setToastHandler(toast);
  Object.assign(hooks, { messageAlert, markRead, streamAlert, windowActivated, announceFriends, onLoggedOut });
  hooks.sendPictures = (room, text) => extras.sendPictures(room, text);
  profileHooks.toast = toast;
  hooks.toast = toast;
  setSettingsToggle(() => settingsUi.toggle());
  profileHooks.openGifPicker = (target) =>
    extras.openProfileGifPicker({ target: target === 'Avatar' ? 'avatar' : 'banner', pick: (url: string) => profile.useGif(url, target) } as never);
  profileHooks.openEmojiPicker = (field, at, insert) =>
    extras.openChatPicker({ kind: 'into', id: field } as never, at.x, at.y, { id: field, insert, restore: () => {} });
  profileHooks.recoveryCode = (code) => (auth.recoveryCode = code);
  profileHooks.overlayOpen = () => !!app.chat.picker || app.chat.menuAnim > 0.01;

  const p = $derived(app.palette);
  const authed = $derived(app.info.configured && app.account.user != null);
  const font = $derived(appFont(app.settings.app_font));
  const speed = $derived(motionSpeed(app.settings));

  /** How dark the title bar gets under the dialogs that darken the window below it. */
  const scrim = $derived.by(() => {
    const settings = app.dialogs.profileOpen || app.dialogs.shareOpen ? 0 : 0.6 * app.dialogs.settingsAnim * (1 - app.dialogs.settingsPeekAnim);
    const group = app.dialogs.groupSettingsOpen && app.rooms.selected ? 0.6 * app.dialogs.groupSettingsAnim : 0;
    const profileDim = app.dialogs.profileAnim > 0.01 ? 0.6 * app.dialogs.profileAnim : 0;
    const share = app.dialogs.shareModalAnim > 0.01 ? 0.5 * app.dialogs.shareModalAnim : 0;
    const invite = app.rooms.selected ? 0.5 * app.dialogs.inviteAnim : 0;
    const full = profile.full ? 0.6 * profile.full.anim : 0;
    const editor = groupAdmin.channel_editor ? 0.45 * groupAdmin.channel_editor.anim : 0;
    const light = [settings, group, editor, profileDim, share, full, invite].reduce((l, d) => l * (1 - Math.min(Math.max(d, 0), 1)), 1);
    return authed ? 1 - light : 0;
  });

  onMount(() => {
    const resize = () => {
      app.layout.viewportW = innerWidth;
      app.layout.viewportH = innerHeight;
    };
    resize();
    addEventListener('resize', resize);
    void app.boot.start();
    const stopStage = installStage();
    const stopAmbilight = ambilight.start();
    const stopKeys = installKeys();
    const stopBack = installBack();
    const stopAlerts = startAlerts();
    const stopBackground = startBackground();
    const stopTheme = watchWindowsTheme();
    return () => {
      removeEventListener('resize', resize);
      stopAlerts();
      stopBackground();
      stopAmbilight();
      stopStage();
      stopKeys();
      stopBack();
      stopTheme();
    };
  });
</script>

<div
  class="root"
  class:mobile={app.layout.mobile}
  style="font-size:{ts(FONT)}px;color:{rgb(p.text)};{font ? `font-family:'${font}', 'Segoe UI';` : ''}{!authed ? `background:${rgba(p.glass_base)};` : ''}--hover-time:{speed ? 0.16 / speed : 0}s;--sheen-time:{speed ? 0.55 / speed : 0}s;--ease:cubic-bezier(0.33, 1, 0.68, 1);--solid-content:{rgb(contentSolid(p))};--name-flow:{app.window.active ? 'running' : 'paused'};--ctl:{rad(8)}px;--ctl-sm:{rad(5)}px;--name-fx-shade:{isLight(p) ? 45 : 0}%"
>
  <Backdrop />
  {#if authed}<WeatherCanvas />{/if}
  {#if authed}<AppLight />{/if}
  {#if !app.window.fullscreen && !app.layout.mobile}
    <Titlebar subtitle={authed ? app.rooms.locationTitle() : null} live={app.rooms.sharing} {scrim} cinema={authed && stage.controls.cinemaActive()} />
  {/if}
  <div class="view" class:center={!authed}>
    {#if app.boot.booting}
      <div></div>
    {:else if app.account.user}
      {#if app.layout.mobile}<MobileRoom />{:else}<Room />{/if}
    {:else}
      <Lazy view={authView} />
    {/if}
  </div>
  {#if authed}
    <Lazy view={inviteView} when={app.dialogs.inviteMenuOpen || app.dialogs.inviteAnim > 0.01} />
    <MemberMenu />
    <FriendMenu />
    <Lazy view={createGroupView} when={app.dialogs.createGroupOpen || app.dialogs.createGroupAnim > 0.01} />
    <Lazy view={groupSettingsView} when={app.dialogs.groupSettingsOpen || app.dialogs.groupSettingsAnim > 0.01} />
    <Lazy view={channelEditorView} when={!!groupAdmin.channel_editor} />
    <ProfileCard />
    <Lazy view={fullProfileView} when={!!profile.full} />
    <VolumeMenu />
    <VideoFilterMenu />
    <StreamMoreMenu />
    <MessageMenu />
    <RoomMenu />
    <Lazy view={inboxView} when={inbox.open} />
    <Lazy view={quickSwitcherView} when={quickSwitcher.open} />
    <Lazy view={chatPickerView} when={!!extras.picker} />
    <Lazy view={imageViewerView} when={!!extras.viewer} />
    <Lazy view={settingsView} when={app.dialogs.settingsOpen || app.dialogs.settingsAnim > 0.01} />
    <WhatsNew />
    <Toasts />
  {/if}
  <Lazy view={colorPickerView} when={!!settingsUi.picker} />
  <DropdownMenu />
  {#if auth.recoveryCode}<RecoveryModal />{/if}
  {#if app.updates.offer && !app.boot.booting}<UpdatePrompt />{/if}
  {#if app.boot.splashAnim > 0.01 || app.updates.downloading()}<Splash />{/if}
  <Tooltip />
</div>

<style>
  .root {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  /* The phone's status and navigation bars draw over the page edge to edge. */
  .root.mobile {
    padding-top: env(safe-area-inset-top);
    padding-bottom: env(safe-area-inset-bottom);
  }
  .view {
    position: relative;
    flex: 1 1 0%;
    min-height: 0;
    display: flex;
  }
  .view.center {
    align-items: center;
    justify-content: center;
  }
</style>
