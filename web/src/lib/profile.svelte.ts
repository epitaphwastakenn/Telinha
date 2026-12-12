// Profiles: the card that opens when someone is clicked (`profile_card.rs`), the full
// profile dialog (`full_profile.rs`), the themes' colors (`profile_themes.rs`) and the
// profile editor (`profile.rs`). State and methods of `SealScreenApp` that live in those
// files, in their own module (`app.dialogs.profileOpen` / `app.dialogs.profileAnim` stay on `app`).

import { bytesOf, pickFiles } from './filePick';
import { avatarUrl, bannerUrl, invoke } from './api';
import { animating, approach, onFrame, spring } from './anim.svelte';
import * as icons from './icons';
import { app, friendly } from './state.svelte';
import { findTheme, type ProfileTheme } from './art/profileThemes';
import { joinFont, splitFont } from './fonts';
import { mix, motionSpeed, type Palette } from './theme';
import type { Member, RoomEvent, User } from './types';

// ---- things other ports provide ---------------------------------------------------------

/** Hooks for the parts of the app that belong to other ports; set them from there. */
export interface ProfileHooks {
  /** `SealScreenApp::toast`. */
  toast?: (kind: 'success' | 'error' | 'info', text: string) => void;
  /** `watch_stream(user_id)`, after `select_group(room)` (`watch_friend`). */
  watchStream?: (userId: string) => void;
  /**
   * `open_picker(PickerTarget::ProfileName | ProfileBanner)`: opens the color wheel starting
   * at `start`; `live` is called with every color it passes through (the field takes it at
   * once), `cancel` when it is dismissed without applying.
   */
  openColorPicker?: (request: {
    title: string;
    description: string;
    start: number;
    live: (color: number) => void;
    cancel: () => void;
  }) => void;
  /** `open_profile_gif_picker(GifFor::Avatar | Banner)`: the Klipy search; calls `useGif` with the chosen link. */
  openGifPicker?: (target: 'Avatar' | 'Banner') => void;
  /** The emoji button of a text field (`open_chat_picker(Picker::Into(field))`): `insert` types the chosen emoji. */
  openEmojiPicker?: (field: 'ProfileName' | 'ProfileBio', at: { x: number; y: number }, insert: (text: string) => void) => void;
  /** `self.recovery_code = Some(code)`: shows the recovery code dialog. */
  recoveryCode?: (code: string) => void;
  /** Whether something drawn over the dialogs (color wheel, pickers, menus, image viewer) owns Escape. */
  overlayOpen?: () => boolean;
}
export const hooks: ProfileHooks = {};

const toast = (kind: 'success' | 'error' | 'info', text: string) => {
  if (hooks.toast) hooks.toast(kind, text);
  else console.info(`[toast ${kind}]`, text);
};

// ---- small helpers ----------------------------------------------------------------------

export const CARD_W = 320;
export const BANNER_H = 96;
/** Avatar on the card, overlapping the banner from 16 px off the left edge. */
export const AVATAR = 84;
/** The cutout around the card's avatar. */
export const AVATAR_RING = 5;

/** `#RRGGBB`. */
export const hex = (color: number) => `#${(color & 0xffffff).toString(16).toUpperCase().padStart(6, '0')}`;

/** `settings::parse_color`: `#RRGGBB` (the `#` is optional) or null. */
export function parseColor(value: string): number | null {
  const text = value.trim();
  const digits = text.startsWith('#') ? text.slice(1) : text;
  return /^[0-9a-fA-F]{6}$/.test(digits) ? parseInt(digits, 16) : null;
}

/** "28 de set. de 2026" for a Unix time in milliseconds (UTC), `format_date`. */
export function formatDate(ms: number): string {
  const months = ['jan.', 'fev.', 'mar.', 'abr.', 'mai.', 'jun.', 'jul.', 'ago.', 'set.', 'out.', 'nov.', 'dez.'];
  const date = new Date(ms);
  return `${date.getUTCDate()} de ${months[date.getUTCMonth()]} de ${date.getUTCFullYear()}`;
}

/** `role_label`: the owner and admin tags (label, color). */
export function roleLabel(role: string | null | undefined): [string, number] | null {
  if (role === 'owner') return ['Dono do grupo', 0xf5b942];
  if (role === 'admin') return ['Admin', 0x60a5fa];
  return null;
}

// ---- themes -----------------------------------------------------------------------------

/** Colors used inside a themed card: the theme's dark surfaces with light text (`ProfileTheme::palette`). */
export function themePalette(theme: ProfileTheme, p: Palette): Palette {
  const text = 0xf8fafc;
  const elevated = mix(theme.top, theme.accent, 0.16);
  return {
    ...p,
    base: mix(theme.bottom, 0x000000, 0.35),
    panel: theme.top,
    elevated,
    text,
    muted: mix(mix(text, theme.accent, 0.3), theme.top, 0.3),
    accent: theme.accent,
    border: mix(theme.top, theme.accent, 0.4),
    glass_elevated: (elevated * 256 + 0xb8) >>> 0,
    glass_border: (theme.accent * 256 + 0x50) >>> 0,
  };
}

/** Card color at `f` (0..1) of its height (`ProfileTheme::at`). */
export const themeAt = (theme: ProfileTheme, f: number) => mix(theme.top, theme.bottom, f);

// ---- what a card shows ------------------------------------------------------------------

/** Everything a card shows, from a member, the signed-in user or the unsaved editor draft. */
export interface ProfileInfo {
  /** Banner picture URL (an uploaded one, or the editor's draft). */
  banner: string | null;
  banner_color: number | null;
  display_name: string;
  username: string;
  name_color: number | null;
  font: string | null;
  decoration: string | null;
  /** Profile theme id. */
  theme: string | null;
  bio: string;
  /** Avatar picture URL. */
  avatar: string;
  role: string | null;
  /** The group's custom roles this person has (name, color). */
  roles: [string, number | null][];
  status: [string, number] | null;
}

/** Colors for content drawn on `info`'s card: its theme's, or the viewer's own (`card_palette`). */
export function cardPalette(info: ProfileInfo, p: Palette): Palette {
  const theme = findTheme(info.theme);
  return theme ? themePalette(theme, p) : p;
}

const bannerOf = (user: { id: string; banner_version: number }) =>
  user.banner_version > 0 ? bannerUrl(user.id, user.banner_version) : null;
const avatarOf = (user: { id: string; avatar_version: number }) => avatarUrl(user.id, user.avatar_version);

function infoOf(user: User, extra: Pick<ProfileInfo, 'role' | 'roles' | 'status'>): ProfileInfo {
  return {
    banner: bannerOf(user),
    banner_color: user.banner_color,
    display_name: user.display_name,
    username: user.username,
    name_color: user.name_color,
    font: user.name_font,
    decoration: user.decoration,
    theme: user.profile_theme,
    bio: user.bio,
    avatar: avatarOf(user),
    ...extra,
  };
}

/** Custom roles of a member, as (name, color) in role order (`member_role_tags`). */
function cardRoles(member: Member | undefined): [string, number | null][] {
  const group = app.rooms.selected;
  if (!group || group.kind === 'dm' || !member) return [];
  return [...group.roles]
    .sort((a, b) => a.position - b.position)
    .filter((r) => member.roles.includes(r.id))
    .map((r): [string, number | null] => [r.name, r.color]);
}

/** Anyone we know from the friends list or a pending request (`known_user`). */
function knownUser(userId: string): User | undefined {
  return (
    app.friends.friend(userId)?.user ??
    [...app.friends.list.incoming, ...app.friends.list.outgoing].find((r) => r.user.id === userId)?.user
  );
}

/** What the card shows for `userId`, from the selected group, our own profile or the friends list (`profile_info`). */
export function profileInfo(userId: string): ProfileInfo | null {
  const p = app.palette;
  const group = app.rooms.selected;
  const member = group?.members.find((m) => m.id === userId);
  const isMe = app.account.me() === userId;
  const online = isMe || (!!group && !!app.rooms.online[group.id]?.includes(userId));
  const streaming = app.rooms.selectedStreams.some((s) => s.user_id === userId);
  const friend = app.friends.friend(userId);
  if (friend) {
    // Friends: where they are across every room, not just the open one.
    const status = app.friends.presenceLabel(app.friends.presence(friend), p);
    return infoOf(friend.user, {
      role: member && !(group && group.kind === 'dm') ? member.role : null,
      roles: cardRoles(member),
      status,
    });
  }
  const status: [string, number] = streaming ? ['Ao vivo', p.danger] : online ? ['Online', p.green] : ['Offline', p.muted];
  if (member) return infoOf(member, { role: member.role, roles: cardRoles(member), status });
  const known = knownUser(userId);
  if (known && !isMe) {
    // Someone from a pending friend request.
    return infoOf(known, { role: null, roles: [], status: null });
  }
  const user = app.account.user?.id === userId ? app.account.user : null;
  if (!user) return null;
  return infoOf(user, { role: null, roles: [], status });
}

// ---- the editor's tabs ------------------------------------------------------------------

export type ProfileTab = 'Identity' | 'Theme' | 'Avatar' | 'Banner' | 'Nameplate' | 'Security';
export const PROFILE_TABS: ProfileTab[] = ['Identity', 'Theme', 'Avatar', 'Banner', 'Nameplate', 'Security'];
export type ProfileField = 'ProfileName' | 'ProfileBio' | 'GifLink' | 'BannerLink' | 'Password';

/** (icon, name, description) */
export const tabInfo = (tab: ProfileTab): [string, string, string] => {
  switch (tab) {
    case 'Identity':
      return [icons.PERSON, 'Identidade', 'Nome, fonte, cor e a sua descrição.'];
    case 'Theme':
      return [icons.PALETTE, 'Tema do perfil', 'Cores e animação do seu cartão, com a placa e a borda que combinam.'];
    case 'Avatar':
      return [icons.EYE, 'Foto e borda', 'A foto do perfil e a borda em volta dela.'];
    case 'Banner':
      return [icons.PHOTO, 'Banner', 'A faixa no topo do seu cartão de perfil.'];
    case 'Nameplate':
      return [icons.STAR, 'Placa de nome', 'O fundo animado atrás do seu nome nas listas e no seu cartão.'];
    case 'Security':
      return [icons.KEY, 'Senha e recuperação', 'O código que recupera a conta se você esquecer a senha.'];
  }
};

/** Text field that takes the keyboard when the page opens. */
const tabField = (tab: ProfileTab): ProfileField =>
  ({ Identity: 'ProfileName', Avatar: 'GifLink', Banner: 'BannerLink', Nameplate: 'ProfileName', Theme: 'ProfileName', Security: 'Password' } as const)[tab];

/** Result of choosing or fetching a picture in the editor (see the Rust commands). */
export interface ImageSource {
  animated: boolean;
  frames: number;
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

// ---- the state --------------------------------------------------------------------------

/** A photo or GIF for the avatar or banner: the backend's file dialog on the PC, the
 * system's picker on the phone (`choose_profile_avatar`). */
async function pickImage(kind: 'avatar' | 'banner'): Promise<ImageSource | null> {
  if (!app.layout.mobile) return invoke<ImageSource | null>('profile_pick_image', { kind });
  const [file] = await pickFiles('image/*');
  if (!file) return null;
  return invoke<ImageSource>('profile_pick_image_bytes', await bytesOf(file), { headers: { 'x-kind': kind } });
}

class ProfileState {
  // ---- the card
  card = $state<{ user_id: string; x: number; y: number; anim: number; height: number } | null>(null);
  // ---- the full profile
  full = $state<{ user_id: string; anim: number; closing: boolean } | null>(null);

  // ---- the editor (`profile_*` fields of SealScreenApp)
  tab = $state<ProfileTab>('Identity');
  name = $state('');
  color = $state('');
  bio = $state('');
  decoration = $state<string | null>(null);
  nameplate = $state<string | null>(null);
  theme = $state<string | null>(null);
  font = $state<string | null>(null);
  gif_link = $state('');
  gif_loading = $state(false);
  banner_color = $state('');
  banner_link = $state('');
  banner_loading = $state(false);
  password = $state('');
  recovery_pending = $state(false);
  error = $state<string | null>(null);

  /** The picture being framed (decoded on the Rust side). */
  source = $state<ImageSource | null>(null);
  /** The framed preview (`profile_preview` when built here): a data URL. */
  avatar_draft = $state<string | null>(null);
  avatar_changed = $state(false);
  crop_zoom = $state(1);
  crop_x = $state(0);
  crop_y = $state(0);
  dragging = $state(false);
  private drag_x = 0;
  private drag_y = 0;

  /** The banner being chosen (data URL), whether it was changed, and whether a picture is behind it. */
  banner_draft = $state<string | null>(null);
  banner_changed = $state(false);
  banner_has_source = $state(false);

  /** Text field to focus (set when a page opens). */
  focus_field = $state<ProfileField | null>(null);
  focus_seq = $state(0);

  /** The nav's highlight: where its edges (left, right, top, bottom) have got to. */
  nav_at = $state<number[] | null>(null);
  private nav_v = [0, 0, 0, 0];
  private nav_target: number[] | null = null;
  private previewBusy = false;
  private previewAgain: boolean | null = null;
  private owned = false;

  // ------------------------------------------------------------------ frames

  /** Per frame: the card and the full profile's animations, the nav's highlight, drafts freed. */
  step(dt: number) {
    const m = motionSpeed(app.settings);
    if (this.card) this.card.anim = approach(this.card.anim, 1, 16, dt, m);
    if (this.full) {
      const [target, rate] = this.full.closing ? [0, 22] : [1, 15];
      this.full.anim = approach(this.full.anim, target, rate, dt, m);
      if (this.full.closing && this.full.anim <= 0) this.full = null;
    }
    this.stepNav(dt, m);
    if (!app.dialogs.profileOpen && app.dialogs.profileAnim <= 0.01 && this.owned) this.dropDrafts();
  }

  /** `Slider::step` at 1100/420 (leading/trailing stiffness, damping 0.58). */
  private stepNav(dt: number, m: number | null) {
    const to = this.nav_target;
    if (!to) return;
    const at = this.nav_at;
    if (!at) {
      this.nav_at = [...to];
      return;
    }
    const next = [...at];
    const pair = (lo: number, hi: number) => {
      const forward = to[lo] + to[hi] > at[lo] + at[hi];
      const [lowK, highK] = forward ? [420, 1100] : [1100, 420];
      [next[lo], this.nav_v[lo]] = spring(at[lo], this.nav_v[lo], to[lo], lowK, 1, dt, m);
      [next[hi], this.nav_v[hi]] = spring(at[hi], this.nav_v[hi], to[hi], highK, 1, dt, m);
    };
    pair(0, 1);
    pair(2, 3);
    if (next.some((v, i) => v !== at[i])) this.nav_at = next;
  }

  /** The selected nav item's box relative to the nav (left, right, top, bottom). */
  setNavTarget(box: number[] | null) {
    const was = this.nav_target;
    if (was && box && was.every((v, i) => v === box[i])) return;
    this.nav_target = box;
    animating();
  }

  // ------------------------------------------------------------------ card

  openCard(userId: string, x: number, y: number) {
    if (this.card?.user_id === userId) {
      this.card = null;
      return;
    }
    app.dialogs.memberMenu = null;
    this.card = { user_id: userId, x, y, anim: 0, height: 0 };
    animating();
  }

  closeCard() {
    this.card = null;
  }

  // ------------------------------------------------------------------ full profile

  /** Opens `userId`'s full profile in place of their card. */
  openFull(userId: string) {
    this.card = null;
    app.dialogs.memberMenu = null;
    this.full = { user_id: userId, anim: 0, closing: false };
    animating();
  }

  /** Fades the full profile out. */
  closeFull() {
    if (this.full) this.full.closing = true;
    animating();
  }

  /** Whether a full profile is open (and not on its way out). */
  fullOpen(): boolean {
    return !!this.full && !this.full.closing;
  }

  // ------------------------------------------------------------------ friend buttons

  /** `open_dm`. */
  openDm(userId: string) {
    const room = app.friends.friend(userId)?.dm_id;
    if (room) app.rooms.selectGroup(room);
  }

  /** `accept_friend`. */
  acceptFriend(userId: string, name: string) {
    app.friends.touched();
    app.friends.list = { ...app.friends.list, incoming: app.friends.list.incoming.filter((r) => r.user.id !== userId) };
    invoke('api_accept_friend', { user: userId }).then(
      () => toast('success', `Você e ${name} agora são amigos`),
      (e) => toast('error', friendly(String(e))),
    ).finally(() => void app.friends.load());
  }

  /** `request_friendship(username, from_card = true)`. */
  requestFriendship(username: string) {
    invoke<{ status: string; user: User | null }>('api_add_friend', { username }).then(
      (added) => {
        if (added.status === 'pending' && added.user) app.friends.noteRequest(added.user);
        else app.friends.touched();
        const name = added.user ? `@${added.user.username}` : 'essa pessoa';
        toast('success', added.status === 'accepted' ? `Pronto! Agora você e ${name} são amigos.` : `Pedido de amizade enviado para ${name}.`);
      },
      (e) => toast('error', friendly(String(e))),
    ).finally(() => void app.friends.load());
  }

  /** `watch_friend`: opens the room where they stream and starts watching. */
  watchFriend(userId: string, room: string) {
    if (app.rooms.selected?.id !== room) app.rooms.selectGroup(room);
    hooks.watchStream?.(userId);
  }

  // ------------------------------------------------------------------ editor: open and close

  openProfile() {
    const user = app.account.user;
    if (!user) return;
    this.dropDrafts();
    this.password = '';
    this.name = user.display_name;
    this.color = user.name_color != null ? hex(user.name_color) : '';
    this.bio = user.bio;
    this.decoration = user.decoration;
    this.nameplate = user.nameplate;
    this.theme = user.profile_theme;
    this.font = user.name_font;
    this.gif_link = '';
    this.gif_loading = false;
    this.banner_color = user.banner_color != null ? hex(user.banner_color) : '';
    this.banner_link = '';
    this.banner_loading = false;
    this.error = null;
    app.dialogs.profileOpen = true;
    this.card = null;
    app.dialogs.settingsOpen = false;
    app.dialogs.shareOpen = false;
    this.openTab('Identity');
  }

  openTab(tab: ProfileTab) {
    this.tab = tab;
    this.dragging = false;
    this.focus_field = tabField(tab);
    this.focus_seq++;
  }

  closeProfile() {
    app.dialogs.profileOpen = false;
    this.dragging = false;
    this.password = '';
    this.focus_field = null;
  }

  /** Frees what the editor built, once it has faded out and before it opens again (`drop_profile_drafts`). */
  dropDrafts() {
    if (this.owned) void invoke('profile_discard').catch(() => {});
    this.owned = false;
    this.source = null;
    this.avatar_draft = null;
    this.avatar_changed = false;
    this.crop_zoom = 1;
    this.crop_x = 0;
    this.crop_y = 0;
    this.banner_draft = null;
    this.banner_changed = false;
    this.banner_has_source = false;
  }

  // ------------------------------------------------------------------ editor: pictures

  /** The framed avatar as the editor shows it: the draft, else the saved one (`profile_preview`). */
  get avatarPreview(): string {
    if (this.avatar_changed && this.avatar_draft) return this.avatar_draft;
    const user = app.account.user;
    return user ? avatarOf(user) : '/avatar.png';
  }

  /** The banner as the editor shows it (`profile_banner_preview`). */
  get bannerPreview(): string | null {
    if (this.banner_changed) return this.banner_draft;
    const user = app.account.user;
    return user ? bannerOf(user) : null;
  }

  /** Picks a photo or GIF in the file dialog (`choose_profile_avatar`). */
  chooseAvatar() {
    pickImage('avatar').then(
      (source) => {
        if (source && app.dialogs.profileOpen) {
          this.gif_link = '';
          this.setSource(source);
        }
      },
      (e) => (this.error = String(e)),
    );
  }

  /** Resolves the Tenor/GIF link typed in the editor (`fetch_profile_gif`). */
  fetchGif() {
    const link = this.gif_link.trim();
    if (!link || this.gif_loading) return;
    this.gif_loading = true;
    this.error = null;
    invoke<ImageSource>('profile_fetch_gif', { kind: 'avatar', link }).then(
      (source) => {
        if (app.dialogs.profileOpen) {
          this.gif_link = '';
          this.setSource(source);
        }
      },
      (e) => (this.error = String(e)),
    ).finally(() => (this.gif_loading = false));
  }

  setSource(source: ImageSource) {
    this.owned = true;
    this.source = source;
    this.avatar_changed = true;
    this.crop_zoom = 1;
    this.crop_x = 0;
    this.crop_y = 0;
    this.error = null;
    this.refreshPreview(true);
  }

  /**
   * Rebuilds the framed preview. While dragging a GIF only its first frame is cropped;
   * `full` crops every frame so the preview animates. One request at a time: moves that
   * come while it works are folded into the next.
   */
  refreshPreview(full: boolean) {
    if (!this.source) return;
    if (this.previewBusy) {
      this.previewAgain = (this.previewAgain ?? false) || full;
      return;
    }
    this.previewBusy = true;
    invoke<string>('profile_preview', { kind: 'avatar', zoom: this.crop_zoom, x: this.crop_x, y: this.crop_y, full }).then(
      (url) => {
        if (this.source) this.avatar_draft = url;
      },
      (e) => console.error('profile_preview', e),
    ).finally(() => {
      this.previewBusy = false;
      const again = this.previewAgain;
      this.previewAgain = null;
      if (again !== null) this.refreshPreview(again);
    });
  }

  zoomAvatar(amount: number) {
    this.crop_zoom = clamp(this.crop_zoom + amount, 1, 3);
    this.refreshPreview(true);
  }

  panAvatar(dx: number, dy: number) {
    this.crop_x = clamp(this.crop_x - dx / 64, -1, 1);
    this.crop_y = clamp(this.crop_y - dy / 64, -1, 1);
    this.refreshPreview(false);
  }

  /** A press on the crop box starts framing (`profile_dragging`). */
  startDrag(e: PointerEvent) {
    this.dragging = true;
    this.drag_x = e.clientX;
    this.drag_y = e.clientY;
  }

  /** Window-wide pointer moves while framing (`drag_to`) and its end (`end_drags`). */
  dragMove(e: PointerEvent) {
    if (!this.dragging) return;
    this.panAvatar(e.clientX - this.drag_x, e.clientY - this.drag_y);
    this.drag_x = e.clientX;
    this.drag_y = e.clientY;
  }

  dragEnd() {
    if (!this.dragging) return;
    this.dragging = false;
    // Dragging shows only the first GIF frame; bring the animation back.
    this.refreshPreview(true);
  }

  // ---- banner

  chooseBanner() {
    pickImage('banner').then(
      (source) => {
        if (source && app.dialogs.profileOpen) {
          this.banner_link = '';
          this.setBannerSource();
        }
      },
      (e) => (this.error = String(e)),
    );
  }

  fetchBannerGif() {
    const link = this.banner_link.trim();
    if (!link || this.banner_loading) return;
    this.banner_loading = true;
    this.error = null;
    invoke<ImageSource>('profile_fetch_gif', { kind: 'banner', link }).then(
      () => {
        if (app.dialogs.profileOpen) {
          this.banner_link = '';
          this.setBannerSource();
        }
      },
      (e) => (this.error = String(e)),
    ).finally(() => (this.banner_loading = false));
  }

  /** `use_profile_gif`: sets the avatar's or the banner's GIF from one picked in the Klipy search. */
  useGif(url: string, target: 'Avatar' | 'Banner') {
    const banner = target === 'Banner';
    if (banner ? this.banner_loading : this.gif_loading) return;
    if (banner) this.banner_loading = true;
    else this.gif_loading = true;
    this.error = null;
    invoke<ImageSource>('profile_fetch_gif', { kind: banner ? 'banner' : 'avatar', link: url }).then(
      (source) => {
        if (!app.dialogs.profileOpen) return;
        if (banner) {
          this.banner_link = '';
          this.setBannerSource();
        } else {
          this.gif_link = '';
          this.setSource(source);
        }
      },
      (e) => (this.error = String(e)),
    ).finally(() => {
      if (banner) this.banner_loading = false;
      else this.gif_loading = false;
    });
  }

  /** `set_banner_source`: the picture is held on the Rust side; this shows its preview. */
  private setBannerSource() {
    this.owned = true;
    invoke<string>('profile_preview', { kind: 'banner', zoom: 1, x: 0, y: 0, full: true }).then(
      (url) => {
        this.banner_draft = url;
        this.banner_changed = true;
        this.banner_has_source = true;
      },
      (e) => (this.error = String(e)),
    );
  }

  removeBannerDraft() {
    this.banner_draft = null;
    this.banner_changed = true;
    this.banner_has_source = false;
    this.banner_color = '';
  }

  // ------------------------------------------------------------------ editor: color pickers

  /** `open_picker(PickerTarget::ProfileName | ProfileBanner)`. */
  openColorPicker(target: 'ProfileName' | 'ProfileBanner') {
    const name = target === 'ProfileName';
    const original = parseColor(name ? this.color : this.banner_color);
    const set = (value: string) => (name ? (this.color = value) : (this.banner_color = value));
    hooks.openColorPicker?.({
      title: name ? 'Cor do nome' : 'Cor do banner',
      description: name ? 'Todos no grupo verão seu nome nesta cor.' : 'Aparece no topo do seu cartão de perfil.',
      start: original ?? 0xa78bfa,
      live: (color) => set(hex(color)),
      cancel: () => set(original != null ? hex(original) : ''),
    });
  }

  // ------------------------------------------------------------------ editor: save and recovery

  /** `draft_profile`: what the editor's card shows. */
  draft(): ProfileInfo {
    const user = app.account.user!;
    const p = app.palette;
    const name = this.name.trim();
    return {
      banner: this.bannerPreview,
      banner_color: parseColor(this.banner_color),
      display_name: name === '' ? user.display_name : name,
      username: user.username,
      name_color: parseColor(this.color),
      font: this.font,
      decoration: this.decoration,
      theme: this.theme,
      bio: this.bio.trim(),
      avatar: this.avatarPreview,
      role: null,
      roles: [],
      status: ['Online', p.green],
    };
  }

  /** `save_profile`. */
  save() {
    const name = this.name.trim();
    const length = [...name].length;
    if (length < 2 || length > 32) {
      this.error = 'Use entre 2 e 32 caracteres no nome.';
      return;
    }
    if (app.account.loading) return;
    const update = {
      display_name: name,
      name_color: parseColor(this.color),
      bio: this.bio.split(/\s+/).filter(Boolean).join(' '),
      decoration: this.decoration,
      profile_theme: this.theme,
      nameplate: this.nameplate,
      name_font: joinFont(...splitFont(this.font)),
      banner_color: parseColor(this.banner_color),
    };
    // "keep" leaves the banner, "remove" removes it, "upload" sends the chosen one.
    const banner = this.banner_changed ? (this.banner_has_source ? 'upload' : 'remove') : 'keep';
    const avatar = this.avatar_changed && this.source ? { zoom: this.crop_zoom, x: this.crop_x, y: this.crop_y } : null;
    app.account.loading = true;
    this.error = null;
    invoke<User>('profile_save', { update, avatar, banner }).then(
      (user) => {
        this.applyUpdate(user);
        toast('success', 'Perfil atualizado.');
        this.avatar_changed = false;
        app.dialogs.profileOpen = false;
      },
      (e) => (this.error = String(e)),
    ).finally(() => (app.account.loading = false));
  }

  /** `apply_profile_update` for our own save. */
  private applyUpdate(user: User) {
    app.account.applyProfileUpdate({
      user_id: user.id,
      display_name: user.display_name,
      avatar_version: user.avatar_version,
      name_color: user.name_color,
      bio: user.bio,
      decoration: user.decoration,
      nameplate: user.nameplate,
      profile_theme: user.profile_theme,
      name_font: user.name_font,
      avatar_animated: user.avatar_animated,
      banner_version: user.banner_version,
      banner_color: user.banner_color,
      banner_animated: user.banner_animated,
    } as unknown as RoomEvent);
  }

  /** `renew_recovery_code`. */
  renewRecoveryCode() {
    if (app.account.loading || this.recovery_pending) return;
    this.recovery_pending = true;
    this.error = null;
    invoke<string>('api_renew_recovery_code', { password: this.password }).then(
      (code) => {
        this.password = '';
        hooks.recoveryCode?.(code);
      },
      (e) => (this.error = String(e)),
    ).finally(() => (this.recovery_pending = false));
  }

  // ------------------------------------------------------------------ keys

  /** Escape and Enter as the GPUI app's `key` handles them for these dialogs. True when taken. */
  key(e: KeyboardEvent): boolean {
    if (!app.account.user) return false;
    if (e.key === 'Escape') {
      if (hooks.overlayOpen?.()) return false;
      if (this.fullOpen()) {
        this.closeFull();
        return true;
      }
      if (this.card) {
        this.card = null;
        return true;
      }
      if (app.dialogs.profileOpen) {
        this.closeProfile();
        return true;
      }
      return false;
    }
    if (e.key === 'Enter' && app.dialogs.profileOpen && !hooks.overlayOpen?.()) {
      const target = e.target as HTMLElement | null;
      if (target?.dataset.profileField === 'Password') this.renewRecoveryCode();
      else this.save();
      return true;
    }
    return false;
  }
}

export const profile = new ProfileState();

onFrame((dt) => profile.step(dt));
addEventListener('pointermove', (e) => profile.dragMove(e), { passive: true });
addEventListener('pointerup', () => profile.dragEnd(), { passive: true });
addEventListener('pointercancel', () => profile.dragEnd(), { passive: true });
addEventListener('keydown', (e) => {
  if (profile.key(e)) {
    e.preventDefault();
    e.stopImmediatePropagation();
  }
});
