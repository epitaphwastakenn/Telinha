// The stage and the share dialog (crates/app/src/ui/stage.rs, share.rs, pip.rs and the
// watch/share methods of main.rs): what `SealScreenApp` keeps for them that `app` has no
// field for, and the methods that change it. The pieces that live in `app` (`streams`,
// `watching`, `watch_rooms`, `sharing`, `sharing_group`, `sharing_channel`, `share_open`,
// `share_modal_anim`, `chat.dm_hidden`, `chat.dm_hidden_anim`, `fullscreen`...) are changed
// there. The engine (capture, encoder, decoder, audio) runs in Rust: see `docs` at the end
// of `stage/install.svelte.ts` for the commands and events it is asked for.

export { stage } from './stage/stage.svelte';
export { installStage } from './stage/install.svelte';
export { annotationScaleOf, laserTrailConfigOf, pingDurationMsOf } from './stage/annotationMath';
export { avatarVersion, decorationOf, fontOf, keysShown, streamPlace, themeOf } from './stage/lookup';
export {
  annotationSizes,
  audioModeAllApps,
  audioModeDesktop,
  audioModeNone,
  audioModeSelected,
  drawAccessLabels,
  drawSwatches,
  drawWidths,
  focusSeconds,
  laserStyles,
  laserTrailLengths,
  pingDurations,
  pingStyles,
  quickReactions,
  rateLabels,
  resolutionLabels,
  stageLaserTrailMs,
  stageLaserTtlMs,
  stagePalette,
  stagePingMs,
  stageReactionMs,
  streamZoomMax,
  streamZoomMin,
  strokeFadeMs,
  strokeLifetimeMs,
} from './stage/constants';
export type {
  AudioApp,
  FocusMotion,
  Frame,
  MonitorInfo,
  Pip,
  PipState,
  Preview,
  ReactionCombo,
  ShareSourceEvent,
  StageGif,
  StageLaser,
  StagePing,
  StageReaction,
  StageStroke,
  StreamZoom,
} from './stage/types';
