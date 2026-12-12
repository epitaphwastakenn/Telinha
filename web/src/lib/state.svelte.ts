// The app's state and logic: a port of `SealScreenApp` (crates/app/src/main.rs and the
// `impl SealScreenApp` blocks across crates/app/src/ui). Views read it; methods change
// it the way the GPUI app's methods do.

export { seconds } from './anim.svelte';
export { app, App } from './app/app.svelte';
export { hooks } from './app/hooks';
export { flashMs, friendsAlert, homeRoom, maxMessage, messageLimit } from './app/constants';
export { friendly } from './app/friendly';
export { channelsOf, inGroup, isDm, streamChannelOf } from './app/groups';
export { computeLayout, mobileLayout, mobilePeek } from './app/layoutMath';
export { playPingSound, playSound } from './app/sounds';
export type { ChatPicker, Features, FriendsTab, Layout, LayoutLimits, Pending, Presence, RailPill, RailTarget, RightPanel, RoomChat, UpdateInstall, UpdateOffer, UpdateStatus } from './app/types';
