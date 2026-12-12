// Glyphs of the Windows icon font (crates/app/src/ui/icons.rs) and the Lucide line icons.

export const ADD = '\u{E710}';
export const BACK = '\u{E76B}';
export const FORWARD = '\u{E76C}';
export const CHECK = '\u{E73E}';
export const CLOSE = '\u{E711}';
export const COPY = '\u{E8C8}';
export const DELETE = '\u{E74D}';
export const EDIT = '\u{E70F}';
export const ERROR = '\u{E783}';
export const EYE = '\u{E890}';
export const FULLSCREEN = '\u{E740}';
export const EXIT_FULLSCREEN = '\u{E73F}';
export const INFO = '\u{E946}';
export const KEYBOARD = '\u{E765}';
export const LINK = '\u{E71B}';
export const LOCK = '\u{E72E}';
export const STAR = '\u{E734}';
export const STAR_FILL = '\u{E735}';
export const BOLT = '\u{E945}';
export const BELL = '\u{EA8F}';
export const REPAIR = '\u{E90F}';
export const KEY = '\u{E8D7}';
export const MUTE = '\u{E74F}';
export const PALETTE = '\u{E790}';
export const PHOTO = '\u{E91B}';
export const PEOPLE = '\u{E716}';
export const PERSON = '\u{E77B}';
export const PIN = '\u{E718}';
export const UNPIN = '\u{E77A}';
export const REFRESH = '\u{E72C}';
export const SEARCH = '\u{E721}';
export const SETTINGS = '\u{E713}';
export const SIGN_OUT = '\u{F3B1}';
export const SCREEN = '\u{E7F4}';
export const STOP = '\u{E71A}';
export const SUCCESS = '\u{E930}';
export const VOLUME = '\u{E767}';
export const VIDEO = '\u{E714}';
export const SLIDERS = '\u{E9E9}';
export const DOWNLOAD = '\u{E896}';
export const UPLOAD = '\u{E898}';
export const CLOUD = '\u{E753}';
export const CHROME_MIN = '\u{E921}';
export const CHROME_MAX = '\u{E922}';
export const CHROME_RESTORE = '\u{E923}';
export const CHROME_CLOSE = '\u{E8BB}';

export const line = {
  USERS: 'users',
  USER_PLUS: 'user-plus',
  USER_MINUS: 'user-minus',
  USER_CHECK: 'user-check',
  MESSAGE: 'message-circle',
  MESSAGE_OFF: 'message-circle-off',
  AT: 'at-sign',
  SHARE: 'monitor-up',
  VIDEO: 'video',
  VIDEO_OFF: 'video-off',
  SWITCH_CAMERA: 'switch-camera',
  MINUS: 'minus',
  CHECK: 'check',
  X: 'x',
  MORE: 'ellipsis-vertical',
  PLUS: 'plus',
  SEARCH: 'search',
  LOCK: 'lock',
  LIVE: 'radio',
  EYE: 'eye',
  INBOX: 'inbox',
  STAGE: 'tv-minimal',
  CROWN: 'crown',
  SMILE: 'smile',
  SMILE_PLUS: 'smile-plus',
  PENCIL: 'pencil',
  ERASER: 'eraser',
  UNDO: 'undo-2',
  SPARKLES: 'sparkles',
  CINEMA: 'clapperboard',
  SUN_DIM: 'sun-dim',
  SLIDERS: 'sliders-horizontal',
  HEART: 'heart',
  TRASH: 'trash-2',
  HASH: 'hash',
  CLOCK: 'clock',
  ARROW_DOWN: 'arrow-down',
  PIP: 'picture-in-picture-2',
  VOLUME: 'volume-2',
  VOLUME_OFF: 'volume-x',
  GEAR: 'settings',
  SHIELD: 'shield',
  COPY: 'copy',
  LINK: 'link',
  OPEN: 'external-link',
  PLAY: 'play',
  PAUSE: 'pause',
  DOWNLOAD: 'download',
  REPLY: 'reply',
  CHEVRON_DOWN: 'chevron-down',
  /** The phone layout's button for the groups and channels panel. */
  MENU: 'menu',
  bell: 'bell',
  bellOff: 'bell-off',
  moon: 'moon',
  enter: 'corner-down-left',
  image: 'image',
  bookmark: 'bookmark',
  camera: 'camera',
  stats: 'activity',
  markUnread: 'mail-open',
  pin: 'pin',
  pinOff: 'pin-off',
  chevronLeft: 'chevron-left',
  chevronRight: 'chevron-right',
  /** The phone's send button in the composer. */
  SEND: 'send-horizontal',
} as const;

/** The Windows icon font's glyphs as Lucide icons, for where that font is missing (the
 * phone): drawn by `Icon` with the same size and color. */
export const GLYPH_LUCIDE: Record<string, string> = {
  [ADD]: 'plus', [BACK]: 'chevron-left', [FORWARD]: 'chevron-right', [CHECK]: 'check', [CLOSE]: 'x',
  [COPY]: 'copy', [DELETE]: 'trash-2', [EDIT]: 'pencil', [ERROR]: 'circle-alert', [EYE]: 'eye',
  [FULLSCREEN]: 'maximize', [EXIT_FULLSCREEN]: 'minimize', [INFO]: 'info', [KEYBOARD]: 'keyboard',
  [LINK]: 'link', [LOCK]: 'lock', [STAR]: 'star', [STAR_FILL]: 'star-fill', [BOLT]: 'zap', [BELL]: 'bell',
  [REPAIR]: 'wrench', [KEY]: 'key-round', [MUTE]: 'volume-x', [PALETTE]: 'palette', [PHOTO]: 'image',
  [PEOPLE]: 'users', [PERSON]: 'user', [PIN]: 'pin', [UNPIN]: 'pin-off', [REFRESH]: 'refresh-cw',
  [SEARCH]: 'search', [SETTINGS]: 'settings', [SIGN_OUT]: 'log-out', [SCREEN]: 'monitor', [STOP]: 'square',
  [SUCCESS]: 'circle-check', [VOLUME]: 'volume-2', [VIDEO]: 'video', [SLIDERS]: 'sliders-horizontal',
  [DOWNLOAD]: 'download', [UPLOAD]: 'upload', [CLOUD]: 'cloud',
};
