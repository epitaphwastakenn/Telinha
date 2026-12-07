#![windows_subsystem = "windows"]

mod assets;
mod changelog;
mod notify;
mod screen_ping;
mod sfx;
mod ui;
mod updater;

use anyhow::Context as _;
use crossbeam_channel::{Receiver, Sender, bounded};
use gpui::{
    App, Application, Bounds, Context, FocusHandle, Focusable, IntoElement, ParentElement, Render,
    Styled, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, div,
    prelude::*, px, rgb, size,
};
use sealscreen_cloud::{
    Api, FriendList, Group, GroupList, PendingInvite, RoomEvent, Session, StreamInfo, Usage, User,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use ui::anim::approach;
use ui::settings::{Page, SLIDER_COUNT, SliderKind};
use ui::theme::{MEMBERS_MAX, MEMBERS_MIN, Palette, RAIL_W, SIDEBAR_MAX, SIDEBAR_MIN, Settings};
use ui::toast::{Toast, ToastKind};
use ui::widgets::{TitleInfo, titlebar};

#[derive(Clone, Copy, PartialEq)]
enum AuthMode {
    Login,
    Recover,
    Register,
    Bootstrap,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    Username,
    Password,
    PasswordConfirm,
    RecoveryCode,
    DisplayName,
    Invite,
    GroupName,
    Search,
    ProfileName,
    ThemeName,
    ProfileBio,
    GifLink,
    BannerLink,
    GroupRename,
    AddFriend,
    JoinCode,
    Chat,
    EmojiSearch,
    GifSearch,
    ChannelName,
    RoleName,
    StyleName,
}

#[derive(Clone, Copy, PartialEq)]
enum AudioShareMode {
    None = 0,
    Desktop = 1,
    Selected = 2,
    AllApps = 3,
}

impl AudioShareMode {
    fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::None,
            2 => Self::Selected,
            3 => Self::AllApps,
            _ => Self::Desktop,
        }
    }
}

enum Message {
    Auth(Result<Session, String>),
    Recovery(Result<String, String>),
    /// Friends are optional so an older Worker without them still signs in.
    Loaded(Result<(User, GroupList, Usage, Option<FriendList>), String>),
    Friends(Result<FriendList, String>),
    /// Result of sending a friend request; true when sent from a profile card.
    FriendAdded(bool, Result<sealscreen_cloud::FriendAdded, String>),
    /// Accept/decline/remove finished: the toast to show, then a refresh.
    FriendAction(Result<String, String>),
    /// A page of chat history (room, older page?).
    ChatPage(String, bool, Result<sealscreen_cloud::MessagePage, String>),
    /// Our message reached the server (room, nonce).
    ChatSent(String, String, Result<sealscreen_cloud::ChatMessage, String>),
    /// An edit, deletion, reaction or typing call failed.
    ChatFailed(String),
    GifResults(String, Result<Vec<sealscreen_cloud::GifResult>, String>),
    /// A chat GIF (or picker preview) downloaded and decoded.
    ChatImage(String, Result<Arc<gpui::RenderImage>, String>),
    Group(Result<Group, String>),
    Created(Result<sealscreen_cloud::GroupSummary, String>),
    Invite(Result<String, String>),
    MemberRole(String, String, String, Result<(), String>),
    Accepted(Result<String, String>),
    LoggedOut(Result<(), String>),
    Stream(Result<StreamInfo, String>),
    StreamStopped(Result<(), String>),
    Room(String, Result<RoomEvent, String>),
    Watching(String, Result<(), String>),
    Frame(String, Arc<gpui::RenderImage>),
    Profile(Result<User, String>),
    /// Avatars and group icons, decoded where they were fetched.
    Avatar(String, i64, Result<Arc<gpui::RenderImage>, String>),
    GroupIcon(String, i64, Result<Arc<gpui::RenderImage>, String>),
    /// A channel we created (group, channel), to open it.
    ChannelCreated(String, Result<sealscreen_cloud::Channel, String>),
    /// Result of a group management action, with the toast to show on success.
    GroupAction(Result<String, String>),
    /// Picture (still or animated) decoded for the profile editor.
    AvatarLoaded(Result<ui::profile::AvatarSource, String>),
    /// The preview of a link in the chat (`None`: nothing to show), or why not.
    Embed(String, Result<Option<sealscreen_cloud::embed::Embed>, String>),
    /// A picture opened in the viewer, at full size, or why not.
    ViewerImage(String, Result<assets::Picture, String>),
    /// A message toast was clicked: its chat.
    AlertClicked(String),
    /// Files picked to send in the chat.
    AttachFiles(Vec<std::path::PathBuf>),
    /// Emojis drawn ahead in the background, for the window's atlas.
    Glyphs(Vec<gpui::PrerenderedGlyph>),
    /// A picture attached in the composer, compressed (or why not).
    Attached(u64, Result<ui::attach::Prepared, String>),
    /// Where a picture from the viewer was saved, or why not.
    ImageSaved(Result<String, String>),
    /// News from a video playing in a preview, by video address.
    Video(String, ui::video::VideoEvent),
    /// A photo backdrop copied beside the settings (its name), or why not.
    PhotoChosen(Result<String, String>),
    /// The photo backdrop `file`, decoded with `look`.
    PhotoLoaded {
        file: String,
        look: ui::backdrop::PhotoLook,
        result: Result<ui::backdrop::Decoded, String>,
    },
    BannerLoaded(Result<ui::profile::AvatarSource, String>),
    Banner(String, i64, Result<assets::Banner, String>),
    /// An animated banner decoded in full, to play while it shows.
    BannerPlaying(String, i64, Result<Arc<gpui::RenderImage>, String>),
}

/// Sends a `Message` to the UI and wakes it. The window has no redraw clock: it sleeps
/// until a message, an input event or an animation needs it.
#[derive(Clone)]
struct MessageTx {
    queue: Sender<Message>,
    wake: async_channel::Sender<()>,
}

impl MessageTx {
    fn send(&self, message: Message) -> Result<(), crossbeam_channel::SendError<Message>> {
        let sent = self.queue.send(message);
        // Full means a wake-up is already pending, and it drains every queued message.
        let _ = self.wake.try_send(());
        sent
    }

    fn try_send(&self, message: Message) -> Result<(), crossbeam_channel::TrySendError<Message>> {
        let sent = self.queue.try_send(message);
        let _ = self.wake.try_send(());
        sent
    }

    /// Wakes the UI for news left on a channel of its own (updates, the appearance
    /// sync, the screens to share), which `poll` reads.
    fn wake(&self) {
        let _ = self.wake.try_send(());
    }
}

struct SealScreenApp {
    api: Api,
    user: Option<User>,
    groups: Vec<sealscreen_cloud::GroupSummary>,
    pending_invites: Vec<PendingInvite>,
    selected: Option<Group>,
    group_cache: HashMap<String, Group>,
    usage: Option<Usage>,
    auth_mode: AuthMode,
    active_field: Field,
    username: String,
    password: String,
    password_confirm: String,
    recovery_input: String,
    recovery_pending: bool,
    display_name: String,
    invite: String,
    group_name: String,
    search_query: String,
    profile_name: String,
    profile_color: String,
    appearance_editor: ui::settings::AppearanceEditor,
    caret: usize,
    sel_anchor: Option<usize>,
    /// Where each text field's text was laid out last, with what was drawn (the caret's
    /// bar, bullets for a password), to find the letter under the mouse.
    field_layouts: std::cell::RefCell<HashMap<Field, ui::input::FieldLayout>>,
    /// A text field's text is being selected with the mouse.
    field_selecting: Option<Field>,
    recovery_code: Option<String>,
    invite_code: Option<String>,
    invite_menu_open: bool,
    invite_uses: u8,
    /// The invite dialog's code being made, copied, and its limit changing.
    invite_state: ui::invite::InviteState,
    profile_open: bool,
    profile_tab: ui::profile::ProfileTab,
    /// Window width at the last render, for dialogs that adapt to it.
    viewport_w: f32,
    /// The window's height, for previews drawn in its proportions.
    viewport_h: f32,
    /// The size and scale the picker's emojis were drawn ahead for (see
    /// `ui::emoji::prerender`), and the switch that stops that work when they change.
    emoji_prerender: Option<(f32, f32)>,
    emoji_prerender_stop: Arc<std::sync::atomic::AtomicBool>,
    /// The settings are held out of the way to look at the app behind them (the
    /// background preview's "Segure para ver no app"), and how far they have faded.
    settings_peek: bool,
    /// The dropdown whose list is open, and since when; the one closed last by a press
    /// outside it (see `dropdown`).
    dropdown_open: Option<(&'static str, Instant)>,
    dropdown_closed: Option<(&'static str, Instant)>,
    dropdown_menu: Option<ui::dropdown::DropdownMenu>,
    /// The shortcut waiting for its new keys (Configurações → Atalhos).
    recording_shortcut: Option<&'static str>,
    /// The photo's look is being saved under a name (Configurações → Fundo).
    style_naming: bool,
    style_name: String,
    settings_peek_anim: f32,
    profile_anim: f32,
    profile_source: Option<ui::profile::AvatarSource>,
    profile_preview: Option<Arc<gpui::RenderImage>>,
    /// True when `profile_preview` was built by the editor (safe to free on replace).
    profile_preview_owned: bool,
    profile_avatar_changed: bool,
    profile_crop_zoom: f32,
    profile_crop_x: f32,
    profile_crop_y: f32,
    profile_dragging: bool,
    profile_drag_x: f32,
    profile_drag_y: f32,
    profile_error: Option<String>,
    settings: Settings,
    settings_open: bool,
    settings_anim: f32,
    members_width: f32,
    members_open: bool,
    members_anim: f32,
    resizing_members: bool,
    loading: bool,
    error: Option<String>,
    focus: FocusHandle,
    tx: MessageTx,
    rx: Receiver<Message>,
    share_open: bool,
    share_modal_anim: f32,
    share_source_rx: Option<Receiver<ui::share::ShareSourceEvent>>,
    share_sources_loading: bool,
    share_error: Option<String>,
    share_previews: HashMap<isize, Result<Arc<gpui::RenderImage>, String>>,
    /// The page right of the rail (a room or Home), changing with a flourish.
    page: ui::motion::Page,
    /// The Friends page's tabs: their highlight, and the content following them.
    friends_tabs: ui::motion::Slider,
    friends_slide: ui::motion::TabSlide,
    /// The mouse button is down: each frame is captured, so a click that changes the page
    /// finds a picture of the old one (see `page`).
    pressing: bool,
    /// The last frame was captured for `pressing`.
    snapshot_fresh: bool,
    /// The rail tile that just got picked, bouncing: "home" or a room, and since when.
    rail_pop: Option<(String, Instant)>,
    /// Theme change being revealed from where it was picked.
    theme_reveal: Option<ui::reveal::ThemeReveal>,
    /// The rail's tall pill, sliding to the open room.
    rail_slider: ui::motion::Slider,
    /// Highlights of the settings, profile and group settings menus.
    settings_nav: ui::motion::Slider,
    profile_nav: ui::motion::Slider,
    group_nav: ui::motion::Slider,
    /// A group's chat and stage, swapped with a slide.
    room_swap: ui::motion::Swap,
    /// Where the opened room slides in from: 1 below (it is lower on the rail), -1 above.
    group_dir: f32,
    /// A stream growing out of the stage's grid as it is pinned, or shrinking back.
    focus_motion: Option<ui::stage::FocusMotion>,
    /// Where the stage is laid out, for `focus_motion`.
    stage_area: ui::motion::Probe,
    stream_menu_anim: f32,
    stream_hover_anim: f32,
    stream_hover_visual: Option<String>,
    last_frame_time: Instant,
    /// The last frame asked for the next one right away (a transition is running).
    animating: bool,
    start_time: Instant,
    share_monitor: isize,
    share_monitors: Vec<sealscreen_engine::capture::MonitorInfo>,
    share_audio_mode: AudioShareMode,
    share_audio_apps: Vec<sealscreen_engine::audio::AudioApplication>,
    share_audio_selected: HashSet<String>,
    resolution: usize,
    fps: usize,
    sharing: bool,
    stream_stop: Option<Sender<()>>,
    room_streams: HashMap<String, Vec<StreamInfo>>,
    room_online: HashMap<String, HashSet<String>>,
    room_viewers: HashMap<String, HashMap<String, String>>,
    streams: Vec<StreamInfo>,
    watching: HashSet<String>,
    watch_stops: HashMap<String, Sender<()>>,
    frames: HashMap<String, Arc<gpui::RenderImage>>,
    avatars: HashMap<String, (i64, Arc<gpui::RenderImage>)>,
    avatar_loading: HashSet<(String, i64)>,
    /// Avatars and banners (person, version) that failed to download or decode: asked
    /// again (and reported) only for a new version, not on every friends refresh.
    avatar_failed: HashSet<(String, i64)>,
    banner_failed: HashSet<(String, i64)>,
    focused: Option<String>,
    hovered_stream: Option<String>,
    /// Area whose borders and nameplates animate while `settings.still_art` holds the rest still.
    art_hover: Option<String>,
    rooms: HashSet<String>,
    stream_volumes: HashMap<String, Arc<std::sync::atomic::AtomicU32>>,
    stream_volume_levels: HashMap<String, u32>,
    stream_muted: HashMap<String, bool>,
    stream_menu: Option<String>,
    stream_menu_x: f32,
    stream_menu_y: f32,
    volume_dragging: Option<String>,
    member_menu: Option<String>,
    member_menu_x: f32,
    member_menu_y: f32,
    sidebar_width: f32,
    resizing_sidebar: bool,
    toasts: Vec<Toast>,
    toast_seq: u64,
    settings_page: Page,
    settings_page_anim: f32,
    slider_drag: Option<SliderKind>,
    slider_focus: Option<SliderKind>,
    slider_bounds: [Rc<Cell<gpui::Bounds<gpui::Pixels>>>; SLIDER_COUNT],
    invite_anim: f32,
    member_menu_anim: f32,
    auth_anim: f32,
    picker: Option<ui::picker::ColorPicker>,
    stale_images: Vec<Arc<gpui::RenderImage>>,
    /// The photo backdrop as decoded, the one being decoded (file and blur), and how far
    /// a new one has faded in.
    photo: Option<ui::backdrop::LoadedPhoto>,
    photo_loading: Option<(String, ui::backdrop::PhotoLook)>,
    photo_fade: f32,
    /// The fade and vignette laid over the photo.
    overlays: ui::backdrop::Overlays,
    /// The photo's drift against the mouse, and where it is heading (-1 to 1).
    parallax: (f32, f32),
    parallax_target: (f32, f32),
    /// A picture from the chat opened over everything, and how far it has opened.
    image_viewer: Option<ui::image_viewer::ImageViewer>,
    image_viewer_anim: f32,
    booting: bool,
    boot_done: bool,
    boot_seed: u32,
    splash_anim: f32,
    sharing_monitor: isize,
    update_rx: Option<Receiver<updater::UpdateEvent>>,
    update_status: updater::Status,
    updated_from: Option<String>,
    changelog: Option<Vec<changelog::Release>>,
    changelog_anim: f32,
    changelog_checked: bool,
    /// Per watched room, whether its live connection is still wanted: cleared when we
    /// leave the room (kicked or group deleted), and its thread exits on the next event.
    room_live: HashMap<String, Arc<std::sync::atomic::AtomicBool>>,
    group_icons: HashMap<String, (i64, Arc<gpui::RenderImage>)>,
    group_icon_loading: HashSet<(String, i64)>,
    profile_card: Option<ui::profile_card::ProfileCard>,
    /// Someone's full profile, opened from the avatar on their card.
    full_profile: Option<ui::full_profile::FullProfile>,
    group_settings_open: bool,
    group_settings_anim: f32,
    group_rename: String,
    group_delete_confirm: bool,
    member_kick_confirm: bool,
    profile_bio: String,
    profile_decoration: Option<String>,
    profile_nameplate: Option<String>,
    profile_theme: Option<String>,
    profile_font: Option<String>,
    profile_gif_link: String,
    profile_gif_loading: bool,
    banners: HashMap<String, (i64, Arc<gpui::RenderImage>)>,
    banner_loading: HashSet<(String, i64)>,
    /// Animated banners' files: one shows its first frame until it is shown, and plays
    /// in full only while it is, or was a moment ago (see `banner_for`).
    banner_files: HashMap<String, (i64, Arc<[u8]>)>,
    /// When each banner was last shown, and the animated ones being decoded in full.
    banner_seen: std::cell::RefCell<HashMap<String, Instant>>,
    banner_waking: std::cell::RefCell<HashSet<String>>,
    profile_banner_color: String,
    profile_banner_source: Option<ui::profile::AvatarSource>,
    profile_banner_preview: Option<Arc<gpui::RenderImage>>,
    profile_banner_changed: bool,
    profile_banner_link: String,
    profile_banner_loading: bool,
    /// Home (friends and private conversations) is open instead of a group.
    home: bool,
    friends_tab: ui::friends::FriendsTab,
    friends: FriendList,
    friends_loading: bool,
    /// First list arrived; later ones announce new requests and acceptances.
    friends_loaded: bool,
    friends_polled: Instant,
    /// When the timer waiting for the next friends refresh is due (see
    /// `arm_friends_poll`).
    friends_poll_at: Option<Instant>,
    /// Private rooms (one per friend) whose live connection is open.
    dm_rooms: HashSet<String>,
    add_friend: String,
    add_friend_status: Option<Result<String, String>>,
    join_code: String,
    friend_menu: Option<String>,
    friend_menu_x: f32,
    friend_menu_y: f32,
    friend_menu_anim: f32,
    friend_remove_confirm: bool,
    create_group_open: bool,
    create_group_anim: f32,
    /// Room our own stream goes to (a group or a private conversation).
    sharing_group: Option<String>,
    chat: ui::chat::ChatState,
    /// Widths for this frame's window size (see `ui::room::compute_layout`).
    layout: ui::room::Layout,
    /// Per watched stream: where it is shown (`ON_STAGE` / `IN_PIP` bits); video
    /// shown nowhere gets paused.
    watch_visible: HashMap<String, Arc<std::sync::atomic::AtomicU8>>,
    /// Picture-in-picture window, if open.
    pip: Option<ui::pip::Pip>,
    main_window: Option<gpui::AnyWindowHandle>,
    /// Main window, to notice when it is minimized.
    hwnd: isize,
    /// Room each watched stream belongs to (you can watch while in another room).
    watch_rooms: HashMap<String, String>,
    /// Stream channel our own stream is live in (groups only).
    sharing_channel: Option<String>,
    channel_editor: Option<ui::channels::ChannelEditor>,
    channel_name: String,
    role_name: String,
    role_editor: ui::channels::RoleEditor,
    group_settings_tab: ui::channels::SettingsTab,
    /// The window is in the front: messages in the open chat are seen, not alerted.
    window_active: bool,
    /// Windows toasts for messages, and the badge over the taskbar button.
    notifier: notify::Notifier,
    taskbar: notify::Taskbar,
    /// The window title, "(3) Telinha" while messages wait.
    window_title: String,
    /// Outbound WebSocket sender and fast-poll flag per room.
    room_senders: HashMap<String, (Sender<String>, Arc<std::sync::atomic::AtomicBool>)>,
    /// Active pings per streamed user_id (multiple concurrent pings allowed).
    stage_pings: HashMap<String, Vec<ui::stage::StagePing>>,
    /// Active/fading laser pointers keyed by (target_stream_user_id, pointer_user_id).
    stage_lasers: HashMap<(String, String), ui::stage::StageLaser>,
    /// Stream user_id where hands-free laser pointer mode is toggled on.
    laser_mode: Option<String>,
    /// Active mouse press on a watched stream tile.
    stage_press: Option<ui::stage::StagePress>,
    /// Last time a "stage.laser" packet was sent over the room socket.
    last_laser_sent: Option<Instant>,
    /// Last laid-out bounds of each watched stream tile on the stage.
    tile_bounds: Rc<std::cell::RefCell<HashMap<String, gpui::Bounds<gpui::Pixels>>>>,
    /// Click-through topmost overlay on the screensharer's physical monitor.
    screen_ping: screen_ping::ScreenPingOverlay,
}

/// Hidden this long, a stream's video is paused (its audio keeps playing).
const HIDDEN_PAUSE: Duration = Duration::from_secs(4);
/// `watch_visible` bits: the tile is on the open stage / in picture-in-picture.
const ON_STAGE: u8 = 1;
const IN_PIP: u8 = 2;

fn window_minimized(hwnd: isize) -> bool {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsIconic};
    hwnd != 0 && unsafe { IsIconic(HWND(hwnd as *mut _)) }.as_bool()
}

impl Focusable for SealScreenApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SealScreenApp {
    fn palette(&self) -> Palette {
        // A theme change keeps the old colours until their snapshot is taken.
        if let Some((held, _)) = self.theme_reveal.as_ref().and_then(|r| r.held()) {
            return held;
        }
        self.chosen_palette()
    }
    /// How dark the title bar gets under the dialogs that darken the rest of the window
    /// from below it (settings, profile, group settings, the channel editor, sharing):
    /// their dimming stacked, as it is right under the bar.
    fn titlebar_scrim(&self) -> f32 {
        // Settings hide while the profile or sharing dialog is over them.
        let settings = if self.profile_open || self.share_open {
            0.
        } else {
            0.6 * self.settings_anim * (1. - self.settings_peek_anim)
        };
        let group_settings = if self.group_settings_open && self.selected.is_some() {
            0.6 * self.group_settings_anim
        } else {
            0.
        };
        let channel_editor = self.channel_editor.as_ref().map_or(0., |editor| 0.45 * editor.anim);
        let profile = if self.profile_anim > 0.01 { 0.6 * self.profile_anim } else { 0. };
        let share = if self.share_modal_anim > 0.01 { 0.5 * self.share_modal_anim } else { 0. };
        let full_profile = self.full_profile.as_ref().map_or(0., |f| 0.6 * f.anim);
        let invite = if self.selected.is_some() { 0.5 * self.invite_anim } else { 0. };
        let light = [settings, group_settings, channel_editor, profile, share, full_profile, invite]
            .into_iter()
            .fold(1., |light, dim: f32| light * (1. - dim.clamp(0., 1.)));
        1. - light
    }
    /// A press on the title bar while a dialog dims it: closes the topmost one, as a
    /// press on the rest of its backdrop does.
    fn close_dialog_from_titlebar(&mut self) {
        if self.full_profile_open() {
            self.close_full_profile();
        } else if self.invite_menu_open {
            self.invite_menu_open = false;
        } else if self.share_open {
            self.share_open = false;
        } else if self.profile_open {
            self.close_profile();
        } else if self.channel_editor.is_some() {
            self.close_channel_editor();
        } else if self.group_settings_open {
            self.close_group_settings();
        } else if self.settings_open {
            self.appearance_editor.editing = false;
            self.close_appearance();
        }
    }
    /// The theme's gradient behind the glass, held like `palette` through a change.
    fn gradient(&self) -> Option<ui::backdrop::GradientPaint> {
        match self.theme_reveal.as_ref().and_then(|r| r.held()) {
            Some((_, held)) => held,
            None => self.chosen_gradient(),
        }
    }
    /// Reveals the colour change about to be made, as a circle growing from `origin`
    /// (where it was picked). Call it before changing them.
    /// With the automatic theme on, light or dark as Windows is now.
    pub(crate) fn follow_windows_theme(&mut self, window: &Window) {
        if !self.settings.auto_theme {
            return;
        }
        let light = matches!(window.appearance(), gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight);
        let mode = match (light, self.settings.theme) {
            (true, _) => ui::theme::Theme::Light,
            // A dark Windows keeps OLED black if that was the dark mode in use.
            (false, ui::theme::Theme::Oled) => ui::theme::Theme::Oled,
            (false, _) => ui::theme::Theme::Dark,
        };
        if mode != self.settings.theme {
            let center = window.viewport_size();
            self.reveal_theme(gpui::point(center.width / 2., center.height / 2.));
            self.settings.theme = mode;
            self.settings.save();
        }
    }

    fn reveal_theme(&mut self, origin: gpui::Point<gpui::Pixels>) {
        self.theme_reveal = ui::reveal::ThemeReveal::new(
            (self.palette(), self.gradient()),
            origin,
            self.settings.motion_speed(),
            self.theme_reveal.take(),
        );
    }
    /// Colours of the settings, or of the theme being edited.
    fn chosen_palette(&self) -> Palette {
        if self.settings_open && self.appearance_editor.editing {
            return self
                .draft_theme()
                .map(|d| {
                    Palette::custom(d.colors(self.appearance_editor.mode))
                        .with_glass_opacity(self.settings.glass_opacity)
                })
                .unwrap_or_else(|_| self.settings.palette());
        }
        self.settings.palette()
    }
    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if self.booting {
            return;
        }
        // The next keys pressed become the shortcut being changed.
        if let Some(id) = self.recording_shortcut {
            let m = event.keystroke.modifiers;
            if key == "escape" {
                self.recording_shortcut = None;
            } else if let Some(keys) = ui::shortcuts::binding(key, m.control, m.shift, m.alt) {
                if let Some(other) = ui::shortcuts::assign(&mut self.settings, id, keys) {
                    self.toast(ToastKind::Info, format!("Essas teclas eram de “{other}”, que ficou sem atalho."));
                }
                self.recording_shortcut = None;
                self.settings.save();
            }
            cx.notify();
            return;
        }
        if self.changelog.is_some() {
            if matches!(key, "escape" | "enter") {
                self.close_changelog();
            }
            cx.notify();
            return;
        }
        if self.picker.is_some() {
            match key {
                "escape" => self.close_picker(false),
                "enter" => self.close_picker(true),
                _ => {}
            }
            cx.notify();
            return;
        }
        if self.recovery_code.is_some() {
            return;
        }
        if self.share_open {
            if key == "escape" {
                self.share_open = false;
            }
            cx.notify();
            return;
        }
        let ctrl = event.keystroke.modifiers.control;
        let shift = event.keystroke.modifiers.shift;
        if self.dropdown_open.is_some() && key == "escape" {
            self.dropdown_open = None;
            cx.notify();
            return;
        }
        if self.image_viewer.is_some() && key == "escape" {
            self.close_image_viewer();
            cx.notify();
            return;
        }
        if self.full_profile_open() && key == "escape" {
            self.close_full_profile();
            cx.notify();
            return;
        }
        if self.chat.menu.is_some() && key == "escape" {
            self.chat.menu = None;
            cx.notify();
            return;
        }
        // Text selected in a chat message (clicking a text field clears it).
        if ctrl && key == "c" && self.copy_text_selection(cx) {
            return;
        }
        if self.settings_open
            && let Some(kind) = self.slider_focus
        {
            let (min, max, step) = kind.range();
            let current = self.slider_value(kind);
            let value = match key {
                "left" | "down" => Some(current.saturating_sub(step).max(min)),
                "right" | "up" => Some((current + step).min(max)),
                "home" => Some(min),
                "end" => Some(max),
                _ => None,
            };
            if let Some(value) = value {
                self.set_slider_value(kind, value);
                self.settings.save();
                cx.notify();
                return;
            }
        }
        if self.user.is_some() && self.shortcut(key, ctrl, shift, event.keystroke.modifiers.alt, window) {
            cx.notify();
            return;
        }
        if self.style_naming && key == "escape" {
            self.style_naming = false;
            self.set_field(self.idle_field());
            cx.notify();
            return;
        }
        if self.settings_open && !self.appearance_editor.editing && !self.style_naming && key != "escape" {
            return;
        }
        // Keys only reach a text field that is on screen (e.g. not the friends search
        // while a group is open, nor the group name after its dialog closed).
        if self.user.is_some()
            && !self.field_visible(self.active_field)
            && !matches!(key, "escape" | "tab")
        {
            cx.notify();
            return;
        }
        if self.chat_key(key, shift) {
            cx.notify();
            return;
        }
        let edited_field = self.active_field;
        let before = self.field_value(edited_field).to_string();
        match key {
            "escape" if self.profile_card.is_some() => self.profile_card = None,
            "escape" if self.friend_menu.is_some() => self.friend_menu = None,
            "escape" if self.create_group_open => self.create_group_open = false,
            "escape" if self.channel_editor.is_some() => self.close_channel_editor(),
            "escape" if self.group_settings_open && self.role_editor.editing.is_some() => self.cancel_role_edit(),
            "escape" if self.group_settings_open => self.close_group_settings(),
            "escape" => {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                } else if self.profile_open {
                    self.profile_open = false;
                    self.profile_dragging = false;
                    self.set_field(self.idle_field());
                } else if self.settings_open {
                    self.close_appearance();
                } else if self.invite_menu_open {
                    self.invite_menu_open = false;
                } else if self.member_menu.is_some() {
                    self.member_menu = None;
                } else {
                    self.stream_menu = None;
                }
            }
            "tab" => self.cycle_field(!shift),
            "a" if ctrl => self.select_all(),
            "c" if ctrl => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.selected_text()));
            }
            "x" if ctrl => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.selected_text()));
                self.cut_selection();
            }
            "v" if ctrl => {
                let item = cx.read_from_clipboard();
                // In the chat, a copied picture (or picture files copied in the
                // Explorer) is attached instead of typed.
                let picture = item.as_ref().filter(|_| self.active_field == Field::Chat).and_then(|item| {
                    item.entries().iter().find_map(|entry| match entry {
                        gpui::ClipboardEntry::Image(image) => Some(image.bytes().to_vec()),
                        _ => None,
                    })
                });
                let text = item.and_then(|item| item.text());
                let files: Vec<std::path::PathBuf> = text
                    .as_deref()
                    .filter(|_| self.active_field == Field::Chat)
                    .map(|text| text.lines().map(|line| std::path::PathBuf::from(line.trim())).collect())
                    .unwrap_or_default();
                if let Some(bytes) = picture {
                    self.attach_bytes(bytes);
                } else if !files.is_empty() && files.iter().all(|f| f.is_file() && ui::attach::is_picture(f)) {
                    self.attach_files(files);
                } else if let Some(text) = text {
                    self.insert_text(&text);
                }
            }
            "backspace" => self.backspace(),
            "delete" => self.delete_forward(),
            "left" => self.move_caret(-1, shift),
            "right" => self.move_caret(1, shift),
            "home" => self.caret_home_end(false, shift),
            "end" => self.caret_home_end(true, shift),
            "enter" if self.user.is_none() => self.submit_auth(),
            "enter" if self.settings_open && self.style_naming => self.save_photo_style(),
            "enter" if self.settings_open && self.appearance_editor.editing => {
                self.save_custom_theme()
            }
            "enter" if self.profile_open && self.active_field == Field::Password => {
                self.renew_recovery_code()
            }
            "enter" if self.profile_open => self.save_profile(),
            "enter" if self.channel_editor.is_some() => self.save_channel(),
            "enter" if self.group_settings_open && self.group_settings_tab == ui::channels::SettingsTab::Roles => {
                self.save_role()
            }
            "enter" if self.group_settings_open => self.rename_selected_group(),
            "enter" if self.active_field == Field::GroupName => self.create_group(),
            "enter" if self.active_field == Field::JoinCode => self.join_with_code(),
            "enter" if self.active_field == Field::AddFriend => self.send_friend_request(),
            // GPUI on Windows may deliver space without a key_char; type it explicitly.
            "space" if !ctrl && !event.keystroke.modifiers.alt => self.insert_text(" "),
            _ if !ctrl && !event.keystroke.modifiers.alt => {
                if let Some(text) = &event.keystroke.key_char {
                    if text != "\t" {
                        self.insert_text(&ui::input::with_caps_lock(text));
                    }
                }
            }
            _ => {}
        }
        if self.field_value(edited_field) != before {
            match edited_field {
                Field::Chat => {
                    self.chat.suggest = 0;
                    self.note_typing();
                }
                Field::GifSearch => self.gif_query_changed(),
                _ => {}
            }
        }
        cx.notify();
    }
    /// Composer and picker keys. Returns true when the key was used.
    fn chat_key(&mut self, key: &str, shift: bool) -> bool {
        if self.chat.picker.is_some() && key == "escape" {
            self.close_chat_picker();
            return true;
        }
        match self.active_field {
            Field::Chat => {
                // `@name` suggestions come before `:emoji:` ones.
                let people = self.mention_suggestions();
                let suggestions = if people.is_empty() { self.suggestions() } else { Vec::new() };
                let count = people.len().max(suggestions.len());
                match key {
                    "enter" if shift => self.insert_text("\n"),
                    "enter" | "tab" if count > 0 => match people.get(self.chat.suggest.min(count - 1)) {
                        Some(person) => self.complete_mention(person),
                        None => {
                            let glyph = suggestions[self.chat.suggest.min(count - 1)].glyph;
                            self.complete_shortcode(glyph);
                        }
                    },
                    "up" if count > 0 => self.chat.suggest = (self.chat.suggest + count - 1) % count,
                    "down" if count > 0 => self.chat.suggest = (self.chat.suggest + 1) % count,
                    "enter" => self.send_chat(),
                    "up" if self.chat.draft.is_empty() => return self.edit_last_message(),
                    "escape" if self.chat.editing.is_some() => self.cancel_edit(),
                    "escape" if self.chat.replying.is_some() => self.cancel_reply(),
                    _ => return false,
                }
                true
            }
            Field::EmojiSearch if key == "enter" => {
                if let Some(first) = ui::emoji::search(&self.chat.emoji_query, 1).first() {
                    self.pick_emoji(first.glyph);
                }
                true
            }
            Field::GifSearch if key == "enter" => {
                self.gif_query_changed();
                true
            }
            _ => false,
        }
    }
    /// Draws the emoji picker's emojis ahead, on a thread of their own, a little after
    /// the app opens: drawing a color emoji takes milliseconds, and scrolling the picker
    /// fast through ones never drawn stuttered. Again if the text size or the screen's
    /// scale changes.
    fn prerender_emojis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.user.is_none() || self.start_time.elapsed() < Duration::from_secs(4) {
            return;
        }
        let key = (f32::from(ui::theme::ts(ui::chat::EMOJI_GLYPH)), window.scale_factor());
        if self.emoji_prerender == Some(key) {
            return;
        }
        self.emoji_prerender = Some(key);
        self.emoji_prerender_stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.emoji_prerender_stop = stop.clone();
        let (text_system, font, tx) = (cx.text_system().clone(), window.text_style().font(), self.tx.clone());
        // The recent ones first, then in the picker's order.
        let glyphs: Vec<&'static str> = self
            .settings
            .recent_emojis
            .iter()
            .filter_map(|glyph| ui::emoji::find(glyph).map(|e| e.glyph))
            .chain(ui::emoji::all().iter().map(|e| e.glyph))
            .collect();
        thread::spawn(move || {
            // Direct2D and WIC draw the color emojis; they need COM on this thread.
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
            for batch in glyphs.chunks(24) {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let drawn: Vec<_> = batch
                    .iter()
                    .flat_map(|glyph| text_system.prerender_emojis(glyph, &font, gpui::px(key.0), key.1))
                    .collect();
                if !drawn.is_empty() && tx.send(Message::Glyphs(drawn)).is_err() {
                    return;
                }
            }
        });
    }
    fn any_drag(&self) -> bool {
        self.resizing_members
            || self.resizing_sidebar
            || self.profile_dragging
            || self.slider_drag.is_some()
            || self.volume_dragging.is_some()
            || self.picker_dragging()
            || self.chat.selecting
            || self.settings_peek
            || self.chat.scrollbar_drag.is_some()
            || self.field_selecting.is_some()
    }

    fn drag_to(&mut self, x: f32, y: f32, viewport_width: f32) {
        if self.chat.scrollbar_drag.is_some() {
            self.drag_chat_scrollbar(y);
            return;
        }
        if let Some(field) = self.field_selecting {
            self.drag_field_selection(field, x, y);
            return;
        }
        if self.resizing_members {
            let width = viewport_width - x;
            self.members_open = width >= MEMBERS_MIN - 50.;
            if self.members_open {
                self.members_width = width.clamp(MEMBERS_MIN, MEMBERS_MAX);
            }
            self.settings.members_width = if self.members_open {
                self.members_width
            } else {
                RAIL_W
            };
        }
        if self.resizing_sidebar {
            // The channel column starts right after the group rail.
            // It resizes but never collapses, like Discord's.
            let x = x - ui::theme::SERVER_RAIL_W;
            self.sidebar_width = x.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
            self.settings.sidebar_width = self.sidebar_width;
        }
        if self.profile_dragging {
            self.pan_profile_avatar(x - self.profile_drag_x, y - self.profile_drag_y);
            self.profile_drag_x = x;
            self.profile_drag_y = y;
        }
        if let Some(kind) = self.slider_drag {
            self.set_slider_from_cursor(kind, x);
        }
        if let Some(user_id) = self.volume_dragging.clone() {
            self.set_volume_from_cursor(&user_id, x);
        }
        if self.chat.selecting {
            self.drag_text_selection(x, y);
        }
        if self.picker_dragging() {
            self.picker_pick(x, y, false);
        }
    }

    fn end_drags(&mut self) {
        if self.resizing_members || self.resizing_sidebar {
            self.resizing_members = false;
            self.resizing_sidebar = false;
            self.settings.save();
        }
        if std::mem::take(&mut self.profile_dragging) {
            // Dragging shows only the first GIF frame; bring the animation back.
            self.refresh_profile_preview(true);
        }
        if self.slider_drag.is_some() {
            self.finish_slider_drag();
        }
        self.volume_dragging = None;
        self.settings_peek = false;
        self.chat.scrollbar_drag = None;
        if self.field_selecting.take().is_some() {
            self.end_field_selection();
        }
        self.picker_end_drag();
        if self.chat.selecting {
            self.end_text_selection();
        }
        if let Some(press) = self.stage_press.take()
            && press.dragging_laser
            && self.laser_mode.as_ref() != Some(&press.target)
        {
            self.update_own_laser(&press.target, None);
        }
    }

    /// Global shortcuts for signed-in users. Returns true when the key was consumed.
    fn shortcut(&mut self, key: &str, ctrl: bool, shift: bool, alt: bool, window: &mut Window) -> bool {
        let modal = self.profile_open || self.share_open || self.create_group_open || self.channel_editor.is_some();
        match ui::shortcuts::action(key, ctrl, shift, alt) {
            Some("configuracoes") if !modal => self.toggle_settings(),
            Some("pessoas") if !modal && !self.settings_open => self.toggle_members(),
            Some("perfil") if !modal && !self.settings_open => self.open_profile(),
            Some("buscar") if !modal && !self.settings_open => {
                self.go_home();
                self.friends_tab = ui::friends::FriendsTab::All;
                self.set_field(self.idle_field());
                self.select_all();
            }
            Some("compartilhar") if !self.settings_open && !self.profile_open => {
                if self.selected.is_some() {
                    self.toggle_share();
                }
            }
            Some("tela-cheia") => {
                let target = self
                    .focused
                    .clone()
                    .or_else(|| self.frames.keys().next().cloned());
                if window.is_fullscreen() || target.is_some() {
                    if !window.is_fullscreen() {
                        self.focused = target;
                    }
                    window.toggle_fullscreen();
                }
            }
            _ if ctrl
                && !modal
                && !self.settings_open
                && key.len() == 1
                && key.as_bytes()[0].is_ascii_digit()
                && key != "0" =>
            {
                let index = usize::from(key.as_bytes()[0] - b'1');
                if let Some(id) = self.groups.get(index).map(|g| g.id.clone()) {
                    self.select_group(id);
                }
            }
            _ => return false,
        }
        true
    }
    fn submit_auth(&mut self) {
        if self.loading || self.recovery_pending || !Api::configured() {
            return;
        }
        if self.auth_mode == AuthMode::Recover {
            if self.password.len() < 8 || self.password != self.password_confirm {
                self.error = Some("Use pelo menos 8 caracteres e confirme a mesma senha.".into());
                return;
            }
            self.recovery_pending = true;
        }
        self.loading = true;
        self.error = None;
        let (tx, mut api, mode) = (self.tx.clone(), self.api.clone(), self.auth_mode);
        let (username, password, name, invite) = (
            self.username.clone(),
            self.password.clone(),
            self.display_name.clone(),
            self.invite.clone(),
        );
        let recovery = self.recovery_input.clone();
        thread::spawn(move || {
            let result = match mode {
                AuthMode::Recover => {
                    let result = api
                        .recover(&username, &recovery, &password)
                        .map_err(|e| e.to_string());
                    let _ = tx.send(Message::Recovery(result));
                    return;
                }
                AuthMode::Login => api.login(&username, &password),
                AuthMode::Bootstrap => api.bootstrap(&invite, &username, &name, &password),
                AuthMode::Register => api.register(&invite, &username, &name, &password),
            }
            .map_err(|e| e.to_string());
            let _ = tx.send(Message::Auth(result));
        });
    }
    fn load(&mut self) {
        self.loading = true;
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = (|| Ok((api.me()?, api.groups()?, api.usage()?, api.friends().ok())))()
                .map_err(|e: anyhow::Error| e.to_string());
            let _ = tx.send(Message::Loaded(result));
        });
    }
    fn update_animations(&mut self) {
        let now = Instant::now();
        // The window sleeps between changes: a transition starting after a pause steps
        // from one display frame ago, not from whenever the window last drew.
        let longest = if self.animating { 0.1 } else { 1. / 60. };
        let dt = (now - self.last_frame_time).as_secs_f32().min(longest);
        self.last_frame_time = now;
        let m = self.settings.motion_speed();
        let on = |b: bool| if b { 1.0f32 } else { 0.0 };
        approach(
            &mut self.share_modal_anim,
            on(self.share_open),
            if self.share_open { 16. } else { 20. },
            dt,
            m,
        );
        approach(&mut self.settings_anim, on(self.settings_open), 16., dt, m);
        approach(&mut self.settings_peek_anim, on(self.settings_peek && self.settings_open), 14., dt, m);
        approach(&mut self.settings_page_anim, 1., 14., dt, m);
        approach(&mut self.profile_anim, on(self.profile_open), 16., dt, m);
        // Resizing follows the cursor exactly; animation only applies to open/close.
        let members_rate = if self.resizing_members { 60. } else { 15. };
        approach(&mut self.members_anim, on(self.members_open), members_rate, dt, m);
        approach(
            &mut self.stream_menu_anim,
            on(self.stream_menu.is_some()),
            18.,
            dt,
            m,
        );
        approach(&mut self.invite_anim, on(self.invite_menu_open), 18., dt, m);
        approach(
            &mut self.member_menu_anim,
            on(self.member_menu.is_some()),
            20.,
            dt,
            m,
        );
        approach(&mut self.auth_anim, 1., 7., dt, m);
        if self.changelog.is_some() {
            approach(&mut self.changelog_anim, 1., 9., dt, m);
        }
        if self.group_settings_open {
            approach(&mut self.group_settings_anim, 1., 14., dt, m);
        }
        approach(&mut self.create_group_anim, on(self.create_group_open), 16., dt, m);
        if let Some(editor) = self.channel_editor.as_mut() {
            approach(&mut editor.anim, 1., 16., dt, m);
        }
        self.tick_chat(dt);
        approach(&mut self.friend_menu_anim, on(self.friend_menu.is_some()), 20., dt, m);
        self.update_profile_card(dt);
        self.update_full_profile(dt);
        approach(
            &mut self.stream_hover_anim,
            on(self.hovered_stream.is_some() || self.stream_menu.is_some()),
            22.,
            dt,
            m,
        );
        if self.stream_hover_anim < 0.01 && self.hovered_stream.is_none() {
            self.stream_hover_visual = None;
        }
        self.rail_slider.step(dt, m, 900., 300.);
        self.settings_nav.step(dt, m, 1100., 420.);
        self.profile_nav.step(dt, m, 1100., 420.);
        self.group_nav.step(dt, m, 1100., 420.);
        self.friends_tabs.step(dt, m, 1100., 420.);
        if self.focus_motion.as_ref().is_some_and(|f| f.done(m)) {
            self.focus_motion = None;
        }
        self.stage_pings.retain(|_, list| {
            list.retain(|p| p.start.elapsed().as_secs_f32() < ui::stage::PING_SECONDS);
            !list.is_empty()
        });
        self.stage_lasers
            .retain(|_, l| l.updated.elapsed().as_secs_f32() < ui::stage::LASER_STALE_SECONDS);
        if let Some(press) = self.stage_press.as_mut()
            && !press.dragging_laser
            && press.down_at.elapsed() >= Duration::from_millis(180)
        {
            press.dragging_laser = true;
            let (target, nx, ny) = (press.target.clone(), press.norm_x, press.norm_y);
            self.update_own_laser(&target, Some((nx, ny)));
        }
        self.update_toasts(dt);
        self.update_picker(dt);
        let elapsed = self.start_time.elapsed().as_secs_f32();
        let update_settled = self.update_status == updater::Status::Settled;
        let downloading = matches!(
            self.update_status,
            updater::Status::Downloading { .. } | updater::Status::Installing(_)
        );
        if self.booting
            && ((self.boot_done && update_settled && elapsed > 0.9) || (elapsed > 30. && !downloading))
        {
            self.booting = false;
        }
        approach(&mut self.splash_anim, on(self.booting), 8., dt, m);
        approach(&mut self.photo_fade, 1., 5., dt, m);
        approach(&mut self.parallax.0, self.parallax_target.0, 4., dt, m);
        approach(&mut self.parallax.1, self.parallax_target.1, 4., dt, m);
        approach(&mut self.image_viewer_anim, on(self.image_viewer.is_some()), 16., dt, m);
    }
    fn select_group(&mut self, id: String) {
        let is_same = self.selected.as_ref().map(|g| g.id.as_str()) == Some(&id);
        let from = self.rail_place(self.home, self.selected.as_ref().map(|g| g.id.as_str()));
        self.home = self.dm_rooms.contains(&id);
        self.friend_menu = None;
        if self.settings.last_room.as_deref() != Some(id.as_str()) {
            self.settings.last_room = Some(id.clone());
            self.settings.save();
        }
        if let Some(cached) = self.group_cache.get(&id) {
            self.selected = Some(cached.clone());
        } else if let Some(dm) = self.dm_placeholder(&id) {
            self.selected = Some(dm);
        } else if let Some(summary) = self.groups.iter().find(|g| g.id == id) {
            let me_member = self.user.as_ref().map(|u| sealscreen_cloud::Member {
                id: u.id.clone(),
                username: u.username.clone(),
                display_name: u.display_name.clone(),
                avatar_version: u.avatar_version,
                name_color: u.name_color,
                bio: u.bio.clone(),
                decoration: u.decoration.clone(),
                nameplate: u.nameplate.clone(),
                profile_theme: u.profile_theme.clone(),
                name_font: u.name_font.clone(),
                avatar_animated: u.avatar_animated,
                banner_version: u.banner_version,
                banner_color: u.banner_color,
                banner_animated: u.banner_animated,
                role: summary.role.clone(),
                roles: Vec::new(),
            });
            self.selected = Some(sealscreen_cloud::Group {
                id: summary.id.clone(),
                name: summary.name.clone(),
                owner_id: String::new(),
                icon_version: summary.icon_version,
                kind: "group".into(),
                members: me_member.into_iter().collect(),
                channels: Vec::new(),
                roles: Vec::new(),
            });
        }
        if !is_same {
            // The room comes in from the side of the rail it was picked on.
            self.group_dir = if self.rail_place(self.home, Some(&id)) < from { -1. } else { 1. };
            self.rail_pop = Some((if self.home { "home".into() } else { id.clone() }, Instant::now()));
            self.invite_code = None;
            self.invite_menu_open = false;
            self.member_menu = None;
            self.focused = None;
            self.stream_menu = None;
            self.volume_dragging = None;
            // Streams you watch keep playing in other rooms (their video pauses while
            // off screen, the sound goes on), like leaving a call running on Discord.

            // Groups open on a stage when someone is live (the one they are live on),
            // on their text channel otherwise.
            let live: Vec<Option<String>> = self
                .room_streams
                .get(&id)
                .map(|s| s.iter().map(|s| s.channel_id.clone()).collect())
                .unwrap_or_default();
            self.chat.stage_view = !self.home && !live.is_empty();
            let remembered = self.chat.stream_channel.get(&id);
            if !live.iter().any(|c| c.as_ref() == remembered)
                && let Some(Some(channel)) = live.first().cloned()
            {
                self.chat.stream_channel.insert(id.clone(), channel);
            }
            self.refresh_streams();
            self.watch_room(id.clone());
        }
        self.chat_room_changed();
        let (api, tx) = (self.api.clone(), self.tx.clone());
        let group_id = id;
        thread::spawn(move || {
            let _ = tx.send(Message::Group(
                api.group(&group_id).map_err(|e| e.to_string()),
            ));
        });
    }
    fn watch_room(&mut self, group_id: String) {
        if !self.rooms.insert(group_id.clone()) {
            return;
        }
        let tx = self.tx.clone();
        match self.api.live_room(&group_id) {
            Ok((events, outbound, fast_poll)) => {
                // A room joined again gets a new connection; one still open from before
                // (signed out and in again) is let go.
                let live = Arc::new(std::sync::atomic::AtomicBool::new(true));
                if let Some(old) = self.room_live.insert(group_id.clone(), live.clone()) {
                    old.store(false, std::sync::atomic::Ordering::Relaxed);
                }
                self.room_senders
                    .insert(group_id.clone(), (outbound, fast_poll));
                thread::spawn(move || {
                    while let Ok(event) = events.recv() {
                        // Leaving the loop drops the receiver, which ends the live connection.
                        if !live.load(std::sync::atomic::Ordering::Relaxed) {
                            break;
                        }
                        let _ = tx.send(Message::Room(group_id.clone(), event));
                    }
                });
            }
            Err(error) => {
                self.rooms.remove(&group_id);
                let _ = tx.send(Message::Room(group_id, Err(error.to_string())));
            }
        }
    }
    pub(crate) fn stream_room_id(&self, target: &str) -> Option<String> {
        self.watch_rooms
            .get(target)
            .cloned()
            .or_else(|| {
                self.room_streams
                    .iter()
                    .find(|(_, streams)| streams.iter().any(|s| s.user_id == target))
                    .map(|(room, _)| room.clone())
            })
            .or_else(|| self.selected.as_ref().map(|g| g.id.clone()))
    }
    pub(crate) fn send_room_signal(&self, room_id: &str, payload: String) {
        if let Some((tx, fast)) = self.room_senders.get(room_id) {
            fast.store(true, std::sync::atomic::Ordering::Relaxed);
            let _ = tx.try_send(payload);
        }
    }
    pub(crate) fn trigger_stage_ping(&mut self, target: &str, x: f32, y: f32) {
        let Some(me) = self.me().map(str::to_owned) else {
            return;
        };
        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        let list = self.stage_pings.entry(target.to_string()).or_default();
        list.retain(|p| p.start.elapsed().as_secs_f32() < ui::stage::PING_SECONDS);
        if list.len() >= 16 {
            list.remove(0);
        }
        list.push(ui::stage::StagePing {
            user_id: me.clone(),
            x,
            y,
            start: Instant::now(),
        });
        sfx::play_ping();
        if self.sharing && self.me() == Some(target) && self.settings.show_screen_annotations {
            let color = self.settings.annotation_color.unwrap_or_else(|| self.stage_color_for(&me, self.palette()));
            let name = self.user_display_name(&me);
            let av = self.user.as_ref().map(|u| u.avatar_version).unwrap_or(0);
            let scale = [0.8, 1.0, 1.28].get(self.settings.annotation_size as usize).copied().unwrap_or(1.0);
            let duration = [1.6, 2.6, 4.0].get(self.settings.ping_duration as usize).copied().unwrap_or(2.6);
            self.screen_ping.trigger_full(screen_ping::PingRequest {
                monitor: self.sharing_monitor,
                user_id: me.clone(),
                display_name: name,
                avatar_version: av,
                avatar_bytes: None,
                x,
                y,
                color,
                style: self.settings.ping_style,
                scale,
                duration,
                show_label: self.settings.show_annotation_labels,
            });
        }
        if let Some(room_id) = self.stream_room_id(target) {
            let msg = serde_json::json!({
                "type": "stage.ping",
                "target": target,
                "x": x,
                "y": y,
            })
            .to_string();
            self.send_room_signal(&room_id, msg);
        }
    }
    pub(crate) fn update_own_laser(&mut self, target: &str, pos: Option<(f32, f32)>) {
        let Some(me) = self.me().map(str::to_owned) else {
            return;
        };
        let now = Instant::now();
        let key = (target.to_string(), me.clone());
        match pos {
            Some((x, y)) => {
                let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
                let entry = self
                    .stage_lasers
                    .entry(key)
                    .or_insert_with(|| ui::stage::StageLaser {
                        user_id: me,
                        x,
                        y,
                        trail: Vec::new(),
                        updated: now,
                        active: true,
                    });
                entry.x = x;
                entry.y = y;
                entry.updated = now;
                entry.active = true;
                entry.trail.retain(|(_, _, at)| {
                    now.duration_since(*at).as_secs_f32() < ui::stage::LASER_FADE_SECONDS
                });
                entry.trail.push((x, y, now));
                if entry.trail.len() > 32 {
                    entry.trail.remove(0);
                }
                if self
                    .last_laser_sent
                    .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(32))
                {
                    self.last_laser_sent = Some(now);
                    if let Some(room_id) = self.stream_room_id(target) {
                        let msg = serde_json::json!({
                            "type": "stage.laser",
                            "target": target,
                            "x": x,
                            "y": y,
                        })
                        .to_string();
                        self.send_room_signal(&room_id, msg);
                    }
                }
            }
            None => {
                let was_active = self
                    .stage_lasers
                    .get_mut(&key)
                    .map(|entry| {
                        let prev = entry.active;
                        entry.active = false;
                        entry.updated = now;
                        prev
                    })
                    .unwrap_or(false);
                self.last_laser_sent = None;
                if was_active && let Some(room_id) = self.stream_room_id(target) {
                    let msg = serde_json::json!({
                        "type": "stage.laser",
                        "target": target,
                        "x": null,
                        "y": null,
                    })
                    .to_string();
                    self.send_room_signal(&room_id, msg);
                }
            }
        }
    }
    fn get_volume_atomic(&mut self, user_id: &str) -> Arc<std::sync::atomic::AtomicU32> {
        self.stream_volumes
            .entry(user_id.to_string())
            .or_insert_with(|| {
                let muted = *self.stream_muted.get(user_id).unwrap_or(&false);
                let level = *self.stream_volume_levels.get(user_id).unwrap_or(&100);
                let vol = if muted { 0.0f32 } else { level as f32 / 100.0 };
                Arc::new(std::sync::atomic::AtomicU32::new(vol.to_bits()))
            })
            .clone()
    }
    fn set_stream_volume(&mut self, user_id: &str, level: u32) {
        let level = level.clamp(0, 200);
        self.stream_volume_levels.insert(user_id.to_string(), level);
        let muted = *self.stream_muted.get(user_id).unwrap_or(&false);
        let vol = if muted { 0.0f32 } else { level as f32 / 100.0 };
        if let Some(atomic) = self.stream_volumes.get(user_id) {
            atomic.store(vol.to_bits(), std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn set_volume_from_cursor(&mut self, user_id: &str, cursor_x: f32) {
        let level = ((cursor_x - self.stream_menu_x - 16.0) / 264.0 * 200.0)
            .round()
            .clamp(0.0, 200.0) as u32;
        self.set_stream_volume(user_id, level);
    }
    fn toggle_stream_mute(&mut self, user_id: &str) {
        let muted = !*self.stream_muted.get(user_id).unwrap_or(&false);
        self.stream_muted.insert(user_id.to_string(), muted);
        let level = *self.stream_volume_levels.get(user_id).unwrap_or(&100);
        let vol = if muted { 0.0f32 } else { level as f32 / 100.0 };
        if let Some(atomic) = self.stream_volumes.get(user_id) {
            atomic.store(vol.to_bits(), std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn watch_stream(&mut self, user_id: String) {
        if self.watching.contains(&user_id) {
            return;
        }
        self.show_stream_channel(&user_id);
        if self.sharing && self.me() == Some(user_id.as_str()) {
            self.watch_self(user_id);
            return;
        }
        // The stream'"'"'s own room: watching goes on when you open another one.
        let Some(group_id) = self
            .room_streams
            .iter()
            .find(|(_, streams)| streams.iter().any(|s| s.user_id == user_id))
            .map(|(room, _)| room.clone())
            .or_else(|| self.selected.as_ref().map(|g| g.id.clone()))
        else {
            return;
        };
        self.watch_rooms.insert(user_id.clone(), group_id.clone());
        let vol_atomic = self.get_volume_atomic(&user_id);
        let (stop_tx, stop_rx) = crossbeam_channel::bounded(1);
        self.watch_stops.insert(user_id.clone(), stop_tx);
        self.watching.insert(user_id.clone());
        let visible = self
            .watch_visible
            .entry(user_id.clone())
            .or_insert_with(|| Arc::new(std::sync::atomic::AtomicU8::new(ON_STAGE)))
            .clone();
        let hwnd = self.hwnd;
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                let mut failures = 0;
                let mut had_frames = false;
                let mut total_packets = 0;
                let mut total_access_units = 0;
                let mut saw_parameter_sets = false;
                let mut decoder_error = None;
                loop {
                    let mut subscriber = None;
                    let connect_until = Instant::now() + Duration::from_secs(60);
                    let mut attempt = 0u32;
                    while subscriber.is_none() {
                        let attempt_started = Instant::now();
                        match sealscreen_engine::realtime::Subscriber::connect(
                            api.clone(),
                            &group_id,
                            &user_id,
                        ) {
                            Ok(s) => subscriber = Some(s),
                            Err(e) => {
                                if had_frames {
                                    return Ok(());
                                }
                                if stop_rx.try_recv().is_ok() {
                                    return Ok(());
                                }
                                if attempt_started.elapsed() > Duration::from_secs(5)
                                    || Instant::now() >= connect_until
                                {
                                    return Err(e);
                                }
                                thread::sleep(Duration::from_millis(
                                    1500 + 1000 * u64::from(attempt.min(4)),
                                ));
                                attempt += 1;
                            }
                        }
                    }
                    let subscriber = subscriber.expect("assinatura ausente");
                    let audio = subscriber.audio.clone();
                    let vol = vol_atomic.clone();
                    thread::spawn(move || {
                        let _ = sealscreen_engine::playback::play_opus(audio, vol);
                    });
                    let mut decoder = sealscreen_engine::codec::SoftwareH264Decoder::new()?;
                    let started = Instant::now();
                    let mut received_frame = false;
                    let mut last_pli = Instant::now();
                    let mut hidden_since: Option<Instant> = None;
                    let mut last_resume: Option<Instant> = None;
                    let playback = (|| -> anyhow::Result<bool> {
                        loop {
                            // Video nobody can see (chat open instead of the stage, another
                            // stream pinned, window minimized) costs the most data: pause it
                            // after a moment, keep the audio, and pull it again on return.
                            let where_ = visible.load(std::sync::atomic::Ordering::Relaxed);
                            let shown = where_ & IN_PIP != 0
                                || (where_ & ON_STAGE != 0 && !window_minimized(hwnd));
                            if shown {
                                hidden_since = None;
                                if subscriber.video_paused()
                                    && last_resume.is_none_or(|at| at.elapsed() >= Duration::from_secs(3))
                                {
                                    last_resume = Some(Instant::now());
                                    match subscriber.resume_video() {
                                        Ok(()) => last_pli = Instant::now(),
                                        Err(error) => eprintln!("[Transmissão] retomar vídeo: {error:#}"),
                                    }
                                }
                            } else if received_frame && !subscriber.video_paused() {
                                if hidden_since.get_or_insert_with(Instant::now).elapsed() >= HIDDEN_PAUSE {
                                    if let Err(error) = subscriber.pause_video() {
                                        eprintln!("[Transmissão] pausar vídeo: {error:#}");
                                    }
                                }
                            }
                            let data = crossbeam_channel::select! {
                                recv(stop_rx) -> _ => return Ok(true),
                                recv(subscriber.video) -> data => match data { Ok(data) => data, Err(_) => return Ok(false) },
                                default(Duration::from_millis(250)) => {
                                    if !received_frame && started.elapsed() >= Duration::from_secs(6) { return Ok(false); }
                                    continue;
                                }
                            };
                            total_access_units += 1;
                            match decoder.decode(&data) {
                                Ok(Some(frame)) => {
                                    if !received_frame && !had_frames {
                                        sfx::play("SomeoneStartedWatchingYourStream.mp3");
                                        let (api, group_id, user_id) =
                                            (api.clone(), group_id.clone(), user_id.clone());
                                        thread::spawn(move || {
                                            let _ = api.stream_ready(&group_id, &user_id);
                                        });
                                    }
                                    received_frame = true;
                                    if let Some(buffer) = image::RgbaImage::from_raw(
                                        frame.width,
                                        frame.height,
                                        frame.bgra,
                                    ) {
                                        let render_img = Arc::new(gpui::RenderImage::new(vec![
                                            image::Frame::new(buffer),
                                        ]));
                                        let _ = tx
                                            .try_send(Message::Frame(user_id.clone(), render_img));
                                    }
                                }
                                Ok(None) => {
                                    if !subscriber.video_paused() && last_pli.elapsed() >= Duration::from_millis(500) {
                                        subscriber.request_keyframe();
                                        last_pli = Instant::now();
                                    }
                                }
                                Err(error) => {
                                    saw_parameter_sets |= decoder.has_parameter_sets();
                                    decoder_error = Some(format!("{error:#}"));
                                    decoder.reset()?;
                                    subscriber.request_keyframe();
                                    last_pli = Instant::now();
                                }
                            }
                            saw_parameter_sets |= decoder.has_parameter_sets();
                            if !received_frame && started.elapsed() >= Duration::from_secs(6) {
                                return Ok(false);
                            }
                        }
                    })();
                    total_packets += subscriber.video_packets_received();
                    let stopped = subscriber.stop();
                    had_frames |= received_frame;
                    match playback? {
                        true => {
                            stopped?;
                            return Ok(());
                        }
                        false => {
                            failures = if received_frame { 0 } else { failures + 1 };
                            if failures >= 3 {
                                if had_frames {
                                    return Ok(());
                                }
                                let detail = if total_packets == 0 {
                                    "a conexão WebRTC abriu, mas a trilha de vídeo não iniciou no Cloudflare Realtime. Pare e inicie novamente a transmissão".into()
                                } else if total_access_units == 0 {
                                    "pacotes de vídeo chegaram incompletos. A rede está perdendo ou filtrando UDP; teste sem VPN/filtro do antivírus ou em outra rede".into()
                                } else if let Some(error) = decoder_error {
                                    format!(
                                        "o vídeo chegou, mas o OpenH264 não conseguiu decodificá-lo ({error}). Reinicie a transmissão em 720p30; a GPU não é usada na decodificação"
                                    )
                                } else if !saw_parameter_sets {
                                    "o vídeo chegou sem um quadro-chave H.264 completo. Reinicie a transmissão; se persistir, teste sem VPN/filtro do antivírus".into()
                                } else {
                                    "o vídeo H.264 chegou, mas este computador não produziu um quadro a tempo. Tente transmitir em 720p30".into()
                                };
                                anyhow::bail!(detail);
                            }
                        }
                    }
                }
            })();
            let _ = tx.send(Message::Watching(
                user_id,
                result.map_err(|error| format!("{error:#}")),
            ));
        });
    }
    /// Mirrors the monitor being shared straight from a local capture: no network,
    /// no audio and practically no delay, so you see what the group sees.
    fn watch_self(&mut self, user_id: String) {
        let monitor = self.sharing_monitor;
        let fps = self
            .streams
            .iter()
            .find(|s| s.user_id == user_id)
            .map_or(30, |s| s.fps.clamp(15, 60));
        let (stop_tx, stop_rx) = crossbeam_channel::bounded(1);
        self.watch_stops.insert(user_id.clone(), stop_tx);
        self.watching.insert(user_id.clone());
        if let Some(room) = self
            .sharing_group
            .clone()
            .or_else(|| self.selected.as_ref().map(|g| g.id.clone()))
        {
            self.watch_rooms.insert(user_id.clone(), room);
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                let (frame_tx, frames) = crossbeam_channel::bounded(1);
                let session = sealscreen_engine::capture::start(monitor, fps, frame_tx, None)
                    .context("falha ao iniciar a prévia local")?;
                loop {
                    crossbeam_channel::select! {
                        recv(stop_rx) -> _ => break,
                        recv(frames) -> frame => {
                            let Ok(frame) = frame else { break };
                            let Some(image) = image::RgbaImage::from_raw(frame.width, frame.height, frame.data) else { continue };
                            // Capture and GPUI both use BGRA; large monitors are halved to keep uploads cheap.
                            let image = if frame.width > 1920 {
                                image::imageops::thumbnail(&image, frame.width / 2, frame.height / 2)
                            } else {
                                image
                            };
                            let render = Arc::new(gpui::RenderImage::new(vec![image::Frame::new(image)]));
                            let _ = tx.try_send(Message::Frame(user_id.clone(), render));
                        }
                    }
                }
                session.stop()
            })();
            let _ = tx.send(Message::Watching(user_id, result.map_err(|e| format!("{e:#}"))));
        });
    }
    /// Tells each watching thread whether its stream is on screen right now.
    pub(crate) fn update_watch_visibility(&mut self) {
        let watching = &self.watching;
        self.watch_visible.retain(|id, _| watching.contains(id));
        let open = self.selected.as_ref().map(|g| g.id.as_str());
        let stage = self
            .selected
            .as_ref()
            .is_some_and(|g| g.is_dm() || self.chat.stage_view);
        let pinned = self
            .focused
            .as_ref()
            .filter(|id| self.streams.iter().any(|s| &s.user_id == *id));
        let pip = self.pip.as_ref().map(|pip| pip.user_id.as_str());
        for (id, flag) in &self.watch_visible {
            let here = self.watch_rooms.get(id).map(String::as_str) == open;
            let on_stage = here
                && stage
                && self.streams.iter().any(|s| &s.user_id == id)
                && pinned.is_none_or(|p| p == id);
            let bits = if on_stage { ON_STAGE } else { 0 } | if pip == Some(id.as_str()) { IN_PIP } else { 0 };
            flag.store(bits, std::sync::atomic::Ordering::Relaxed);
        }
        for (room_id, (_, fast)) in &self.room_senders {
            let active = (self.sharing && self.sharing_group.as_deref() == Some(room_id.as_str()))
                || self.watch_rooms.values().any(|r| r == room_id);
            fast.store(active, std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn stop_watching(&mut self, user_id: &str, window: &mut Window) {
        if self.laser_mode.as_deref() == Some(user_id) {
            self.laser_mode = None;
            self.update_own_laser(user_id, None);
        }
        if self.stage_press.as_ref().is_some_and(|p| p.target == user_id) {
            self.stage_press = None;
        }
        self.stage_pings.remove(user_id);
        self.stage_lasers.retain(|(target, _), _| target != user_id);
        self.tile_bounds.borrow_mut().remove(user_id);
        if let Some(stop) = self.watch_stops.remove(user_id) {
            let _ = stop.send(());
        }
        self.watching.remove(user_id);
        self.watch_rooms.remove(user_id);
        self.remove_frame(user_id, window);
        self.update_watch_visibility();
        if self.focused.as_deref() == Some(user_id) {
            self.focused = None;
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            }
        }
        if self.stream_menu.as_deref() == Some(user_id) {
            self.stream_menu = None;
            self.volume_dragging = None;
        }
    }
    fn create_group(&mut self) {
        if self.group_name.trim().is_empty() || self.loading {
            return;
        }
        self.loading = true;
        let (api, tx, name) = (self.api.clone(), self.tx.clone(), self.group_name.clone());
        thread::spawn(move || {
            let _ = tx.send(Message::Created(
                api.create_group(&name).map_err(|e| e.to_string()),
            ));
        });
    }
    fn create_invite(&mut self) {
        let Some(group) = &self.selected else { return };
        let (api, tx, id, max_uses) = (
            self.api.clone(),
            self.tx.clone(),
            group.id.clone(),
            self.invite_uses,
        );
        // The invite dialog stays open, to show the code once it arrives.
        self.invite_state.asked = Some((id.clone(), max_uses));
        thread::spawn(move || {
            let _ = tx.send(Message::Invite(
                api.invite_code(&id, max_uses).map_err(|e| e.to_string()),
            ));
        });
    }
    fn set_member_role(&mut self, user_id: String, role: &'static str) {
        let Some(group) = &self.selected else { return };
        let (api, tx, group_id) = (self.api.clone(), self.tx.clone(), group.id.clone());
        let requested_role = role.to_string();
        self.member_menu = None;
        thread::spawn(move || {
            let result = api
                .update_member(&group_id, &user_id, &requested_role)
                .map_err(|e| e.to_string());
            let _ = tx.send(Message::MemberRole(
                group_id,
                user_id,
                requested_role,
                result,
            ));
        });
    }
    fn apply_member_role(&mut self, group_id: &str, user_id: &str, role: &str) {
        if let Some(group) = self.group_cache.get_mut(group_id) {
            if let Some(member) = group.members.iter_mut().find(|member| member.id == user_id) {
                member.role = role.into();
            }
        }
        if let Some(group) = self.selected.as_mut().filter(|group| group.id == group_id) {
            if let Some(member) = group.members.iter_mut().find(|member| member.id == user_id) {
                member.role = role.into();
            }
        }
        if self.me() == Some(user_id) {
            if let Some(group) = self.groups.iter_mut().find(|group| group.id == group_id) {
                group.role = role.into();
            }
        }
    }
    fn accept_invite(&mut self, value: String) {
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let _ = tx.send(Message::Accepted(
                api.accept_invite(&value)
                    .map(|v| v.group_id)
                    .map_err(|e| e.to_string()),
            ));
        });
    }
    fn logout(&mut self) {
        let (mut api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = api.logout().map_err(|e| e.to_string());
            let _ = tx.send(Message::LoggedOut(result));
        });
    }
    fn toggle_share(&mut self) {
        if self.loading {
            return;
        }
        if self.sharing {
            if let Some(stop) = self.stream_stop.as_ref() {
                let _ = stop.send(());
                self.loading = true;
                self.toast(ToastKind::Info, "Encerrando transmissão…");
            }
            return;
        }
        if let Some(channel) = self.current_stream_channel().filter(|c| !self.can_talk(c)) {
            let text = format!("Só alguns cargos podem transmitir em {}.", channel.name);
            self.toast(ToastKind::Error, text);
            return;
        }
        self.share_open = !self.share_open;
        if self.share_open {
            self.settings_open = false;
            self.invite_menu_open = false;
            self.member_menu = None;
            self.stream_menu = None;
            self.refresh_share_sources();
        }
    }
    fn toggle_audio_app(&mut self, name: &str) {
        self.share_audio_mode = AudioShareMode::Selected;
        if !self.share_audio_selected.insert(name.to_string()) {
            self.share_audio_selected.remove(name);
        }
    }
    fn start_share(&mut self) {
        if self.loading || self.sharing {
            return;
        }
        if self.selected.is_none() {
            return;
        }
        let sizes = [
            (640, 360),
            (854, 480),
            (1280, 720),
            (1920, 1080),
            (2560, 1440),
        ];
        let rates = [15, 30, 60];
        let (width, height) = sizes[self.resolution];
        let fps = rates[self.fps];
        let audio_processes = match self.share_audio_mode {
            AudioShareMode::None => Some(Vec::new()),
            AudioShareMode::Desktop => None,
            AudioShareMode::AllApps => Some(
                self.share_audio_apps
                    .iter()
                    .filter(|app| app.playing)
                    .flat_map(|app| app.process_ids.iter().copied())
                    .collect(),
            ),
            AudioShareMode::Selected => Some(
                self.share_audio_apps
                    .iter()
                    .filter(|app| self.share_audio_selected.contains(&app.name))
                    .flat_map(|app| app.process_ids.iter().copied())
                    .collect(),
            ),
        };
        let monitor = if self
            .share_monitors
            .iter()
            .any(|m| m.handle == self.share_monitor)
        {
            self.share_monitor
        } else {
            self.share_monitors
                .iter()
                .find(|m| m.primary)
                .or(self.share_monitors.first())
                .map(|m| m.handle)
                .unwrap_or(0)
        };
        if monitor == 0 {
            self.toast(ToastKind::Error, "Nenhum monitor disponível.");
            return;
        }
        let (stop_tx, stop_rx) = crossbeam_channel::bounded(1);
        let channel_id = self.current_stream_channel().map(|c| c.id.clone());
        let group = self.selected.as_ref().unwrap();
        self.stream_stop = Some(stop_tx);
        self.sharing_group = Some(group.id.clone());
        self.sharing_channel = channel_id.clone();
        self.sharing_monitor = monitor;
        self.loading = true;
        self.share_open = false;
        self.settings.share_resolution = self.resolution;
        self.settings.share_fps = self.fps;
        self.settings.share_audio = self.share_audio_mode as u8;
        self.settings.save();
        match channel_id.clone() {
            Some(channel) => self.open_channel(&channel),
            None => {
                if !self.selected.as_ref().is_some_and(|g| g.is_dm()) {
                    self.show_stage(true);
                }
            }
        }
        let group = self.selected.as_ref().unwrap();
        let user = self.user.as_ref().unwrap();
        let (api, group_id, tx, monitor, user_id, display_name) = (
            self.api.clone(),
            group.id.clone(),
            self.tx.clone(),
            monitor,
            user.id.clone(),
            user.display_name.clone(),
        );
        thread::spawn(move || {
            let mut started = false;
            let result = (|| -> anyhow::Result<()> {
                let (audio_tx, audio_rx) = crossbeam_channel::bounded(32);
                let audio_capture =
                    sealscreen_engine::audio::start_screen_share_audio(audio_processes, audio_tx)
                        .context("falha ao iniciar captura de áudio")?;
                let with_audio = audio_capture.is_some();
                // Connect to the SFU while capture and the encoder warm up; each step
                // takes hundreds of milliseconds, so running them in parallel roughly
                // halves the time until the stream goes live.
                let connecting = {
                    let (api, group_id) = (api.clone(), group_id.clone());
                    thread::spawn(move || {
                        sealscreen_engine::realtime::Publisher::connect(
                            api,
                            &group_id,
                            width,
                            height,
                            fps,
                            bitrate(width, height, fps),
                            with_audio,
                        )
                        .context("falha ao conectar ao Cloudflare Realtime")
                    })
                };
                let warm = (|| -> anyhow::Result<_> {
                    let (capture, frames) =
                        sealscreen_engine::capture::start_pipeline(monitor, fps, (width, height))
                            .context("falha ao iniciar captura do monitor")?;
                    let encoder = match frames.recv_timeout(Duration::from_secs(3)) {
                        Ok(frame) => Some(
                            sealscreen_engine::codec::H264Encoder::new_with_device(
                                width,
                                height,
                                fps,
                                bitrate(width, height, fps),
                                frame.d3d_device().as_ref(),
                            )
                            .context("falha ao iniciar encoder H.264")?,
                        ),
                        Err(_) => None,
                    };
                    Ok((capture, frames, encoder))
                })();
                let connected = connecting
                    .join()
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("a conexão foi interrompida")));
                let (publisher, (mut capture, mut frames, mut encoder)) = match (connected, warm) {
                    (Ok(publisher), Ok(warm)) => (Arc::new(publisher), warm),
                    (Ok(publisher), Err(error)) => {
                        let _ = publisher.stop();
                        return Err(error);
                    }
                    (Err(error), Ok((capture, _, _))) => {
                        let _ = capture.stop();
                        return Err(error);
                    }
                    (Err(error), Err(_)) => return Err(error),
                };
                // The first packet a viewer gets must be a keyframe, and audio captured
                // before the connection existed is stale.
                if let Some(encoder) = encoder.as_mut() {
                    encoder.force_keyframe();
                }
                while audio_rx.try_recv().is_ok() {}
                let stream = StreamInfo {
                    user_id,
                    display_name,
                    session_id: publisher.session_id.clone(),
                    video_track: publisher.video_track.clone(),
                    audio_track: publisher.audio_track.clone(),
                    width,
                    height,
                    fps,
                    bitrate_kbps: bitrate(width, height, fps),
                    channel_id,
                };
                let (audio_stop_tx, audio_stop_rx) = crossbeam_channel::bounded::<()>(1);
                let audio_handle = if audio_capture.is_some() {
                    let pub_audio = publisher.clone();
                    Some(thread::spawn(move || -> anyhow::Result<()> {
                        let mut opus = sealscreen_engine::codec::OpusEncoder::new()?;
                        loop {
                            crossbeam_channel::select! {
                                recv(audio_stop_rx) -> _ => break,
                                recv(audio_rx) -> chunk => {
                                    let Ok(chunk) = chunk else { break };
                                    for packet in opus.push_f32le(&chunk)? {
                                        let _ = pub_audio.send_opus(packet);
                                    }
                                }
                            }
                        }
                        Ok(())
                    }))
                } else {
                    None
                };
                let run_result = (|| -> anyhow::Result<()> {
                    let frame_dur = Duration::from_secs_f64(1.0 / fps as f64);
                    let mut send_failing: Option<Instant> = None;
                    let mut activated = false;
                    let debug = sealscreen_engine::debug_capture();
                    let mut dbg_frames = 0u32;
                    let mut dbg_encode = 0u128;
                    let mut dbg_send = 0u128;
                    let mut dbg_last = Instant::now();
                    loop {
                        crossbeam_channel::select! {
                            recv(stop_rx) -> _ => break,
                            recv(frames) -> frame => {
                                let frame = match frame {
                                    Ok(frame) => frame,
                                    Err(_) => {
                                        encoder = None;
                                        (capture,frames)=sealscreen_engine::capture::start_pipeline(monitor,fps,(width,height)).context("captura de tela interrompida")?;
                                        continue;
                                    }
                                };
                                if publisher.connection_dead() {
                                    anyhow::bail!("a conexão com o Cloudflare Realtime caiu; a transmissão foi interrompida");
                                }
                                if encoder.is_none() {
                                    let device = frame.d3d_device();
                                    let enc = sealscreen_engine::codec::H264Encoder::new_with_device(
                                        width,
                                        height,
                                        fps,
                                        bitrate(width, height, fps),
                                        device.as_ref(),
                                    )
                                    .context("falha ao iniciar encoder H.264")?;
                                    encoder = Some(enc);
                                }
                                let encoder = encoder.as_mut().unwrap();
                                if publisher.wants_keyframe() { encoder.force_keyframe(); }
                                let t_enc = Instant::now();
                                let encoded = encoder.encode_frame(&frame)?;
                                let encode_us = t_enc.elapsed().as_micros();
                                if encoded.is_empty() { continue; }
                                let t_send = Instant::now();
                                match publisher.send_h264(encoded, frame_dur) {
                                    Ok(()) => {
                                        send_failing = None;
                                        if debug {
                                            dbg_frames += 1;
                                            dbg_encode += encode_us;
                                            dbg_send += t_send.elapsed().as_micros();
                                            if dbg_last.elapsed() >= Duration::from_secs(2) {
                                                let n = dbg_frames.max(1) as f64;
                                                eprintln!(
                                                    "[Sender] {} {}x{} native={}x{} gpu={} nv12={} encode={:.2}ms send={:.2}ms fps={:.1}",
                                                    encoder.describe(),
                                                    frame.width,
                                                    frame.height,
                                                    frame.native_width,
                                                    frame.native_height,
                                                    frame.gpu,
                                                    frame.nv12,
                                                    dbg_encode as f64 / n / 1000.0,
                                                    dbg_send as f64 / n / 1000.0,
                                                    dbg_frames as f64 / dbg_last.elapsed().as_secs_f64(),
                                                );
                                                dbg_frames = 0;
                                                dbg_encode = 0;
                                                dbg_send = 0;
                                                dbg_last = Instant::now();
                                            }
                                        }
                                        if !activated && publisher.ready_to_activate() {
                                            api.activate_publisher(&group_id, &stream)?;
                                            let _=tx.send(Message::Stream(Ok(stream.clone())));
                                            started=true;
                                            activated=true;
                                        }
                                    },
                                    Err(e) => if send_failing.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(10) {
                                        return Err(e.context("conexão WebRTC perdida"));
                                    },
                                }
                            }
                        }
                    }
                    Ok(())
                })();
                let _ = audio_stop_tx.send(());
                if let Some(handle) = audio_handle {
                    let _ = handle.join();
                }
                if let Some(handle) = audio_capture {
                    let _ = handle.join();
                }
                let capture_result = capture.stop();
                let publisher_result = publisher.stop();
                run_result.and(capture_result).and(publisher_result)
            })();
            match result {
                Ok(()) => {
                    let _ = tx.send(Message::StreamStopped(Ok(())));
                }
                Err(e) if started => {
                    let _ = tx.send(Message::StreamStopped(Err(format!("{e:#}"))));
                }
                Err(e) => {
                    let _ = tx.send(Message::Stream(Err(format!("{e:#}"))));
                }
            }
        });
    }
    fn toggle_members(&mut self) {
        self.members_open = !self.members_open;
        self.settings.members_width = if self.members_open {
            self.members_width
        } else {
            RAIL_W
        };
        self.settings.save();
    }
    fn toggle_settings(&mut self) {
        if self.settings_open {
            self.close_appearance();
        } else {
            self.settings_open = true;
            self.settings_page_anim = 0.;
            self.appearance_editor.editing = false;
            self.profile_open = false;
            self.share_open = false;
            self.member_menu = None;
            self.invite_menu_open = false;
            self.stream_menu = None;
            self.load_theme_editor();
        }
    }
    fn me(&self) -> Option<&str> {
        self.user.as_ref().map(|u| u.id.as_str())
    }
    pub(crate) fn avatar_for(&self, user_id: &str) -> Option<Arc<gpui::RenderImage>> {
        self.avatars.get(user_id).map(|(_, image)| image.clone())
    }
    fn request_avatar(&mut self, user_id: String, version: i64) {
        if version <= 0
            || self.avatars.get(&user_id).map(|(v, _)| *v) == Some(version)
            || self.avatar_failed.contains(&(user_id.clone(), version))
            || !self.avatar_loading.insert((user_id.clone(), version))
        {
            return;
        }
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = api
                .avatar(&user_id, version)
                .and_then(|bytes| assets::limited(|| assets::decode_profile_image(&bytes, assets::AVATAR_SIDE)))
                .map_err(|error| error.to_string());
            let _ = tx.send(Message::Avatar(user_id, version, result));
        });
    }
    /// Time for the borders and nameplates of an area: the clock, or `anim::STILL`
    /// when the user keeps them still until hovered and the area is not.
    pub(crate) fn art_t(&self, hovered: bool) -> f32 {
        if hovered || !self.settings.still_art {
            self.start_time.elapsed().as_secs_f32()
        } else {
            ui::anim::STILL
        }
    }
    /// `art_t` of an area that reports its hover with `track_art_hover`.
    pub(crate) fn art_t_of(&self, key: &str) -> f32 {
        self.art_t(self.art_hover.as_deref() == Some(key))
    }
    /// Hover listener for the area `key`, so its art animates while hovered.
    pub(crate) fn track_art_hover(
        &self,
        key: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        let key = key.into();
        cx.listener(move |this, hovered: &bool, _, cx| {
            if *hovered {
                this.art_hover = Some(key.clone());
            } else if this.art_hover.as_deref() == Some(key.as_str()) {
                this.art_hover = None;
            }
            if this.settings.still_art {
                cx.notify();
            }
        })
    }
    pub(crate) fn name_color_for(&self, user_id: &str, background: u32, default: u32) -> u32 {
        let color = if self.me() == Some(user_id) {
            self.user.as_ref().and_then(|u| u.name_color)
        } else {
            self.selected
                .as_ref()
                .and_then(|g| g.members.iter().find(|m| m.id == user_id))
                .map(|m| m.name_color)
                .or_else(|| self.friend(user_id).map(|f| f.user.name_color))
                .flatten()
        };
        color
            .map(|c| ui::theme::readable_name(c, background))
            .unwrap_or(default)
    }
    fn group_name(&self, id: &str) -> String {
        self.groups
            .iter()
            .find(|g| g.id == id)
            .map(|g| g.name.clone())
            .unwrap_or_else(|| "grupo".into())
    }

    /// Drops a group we no longer belong to (kicked or deleted) and its live connection.
    fn forget_group(&mut self, id: &str, window: &mut Window) {
        if self.sharing_group.as_deref() == Some(id)
            && let Some(stop) = self.stream_stop.as_ref()
        {
            // try_send: a stop may already be queued, and blocking here would freeze the UI.
            let _ = stop.try_send(());
        }
        let was_dm = self.dm_rooms.remove(id);
        if self.channel_editor.as_ref().is_some_and(|e| e.group_id == id) {
            self.channel_editor = None;
        }
        let gone: Vec<String> = self
            .watch_rooms
            .iter()
            .filter(|(_, room)| room.as_str() == id)
            .map(|(user, _)| user.clone())
            .collect();
        for user in gone {
            self.stop_watching(&user, window);
        }
        if let Some(live) = self.room_live.remove(id) {
            live.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        self.room_senders.remove(id);
        self.rooms.remove(id);
        self.groups.retain(|g| g.id != id);
        self.group_cache.remove(id);
        let prefix = format!("{id}/");
        self.chat.rooms.retain(|key, _| key != id && !key.starts_with(&prefix));
        self.chat.unread.retain(|key, _| key != id && !key.starts_with(&prefix));
        self.chat.text_channel.remove(id);
        self.chat.stream_channel.remove(id);
        self.room_streams.remove(id);
        self.room_online.remove(id);
        self.room_viewers.remove(id);
        if let Some((_, icon)) = self.group_icons.remove(id) {
            let _ = window.drop_image(icon);
        }
        if self.selected.as_ref().is_some_and(|g| g.id == id) {
            self.selected = None;
            self.group_settings_open = false;
            self.streams.clear();
            if was_dm {
                self.home = true;
                self.chat_room_changed();
            } else if let Some(next) = self.groups.first().map(|g| g.id.clone()) {
                self.select_group(next);
            } else {
                self.home = true;
                self.chat_room_changed();
            }
        }
    }

    fn remove_member_locally(&mut self, group_id: &str, user_id: &str) {
        if let Some(group) = self.group_cache.get_mut(group_id) {
            group.members.retain(|m| m.id != user_id);
        }
        if let Some(group) = self.selected.as_mut().filter(|g| g.id == group_id) {
            group.members.retain(|m| m.id != user_id);
        }
        if self.profile_card.as_ref().is_some_and(|card| card.user_id == user_id) {
            self.profile_card = None;
        }
    }

    fn apply_group_update(&mut self, id: &str, name: String, icon_version: i64) {
        if let Some(summary) = self.groups.iter_mut().find(|g| g.id == id) {
            summary.name = name.clone();
            summary.icon_version = icon_version;
        }
        if let Some(group) = self.group_cache.get_mut(id) {
            group.name = name.clone();
            group.icon_version = icon_version;
        }
        if let Some(group) = self.selected.as_mut().filter(|g| g.id == id) {
            group.name = name;
            group.icon_version = icon_version;
        }
        self.request_group_icon(id.to_string(), icon_version);
    }

    fn request_group_icon(&mut self, group_id: String, version: i64) {
        if version <= 0
            || self.group_icons.get(&group_id).map(|(v, _)| *v) == Some(version)
            || !self.group_icon_loading.insert((group_id.clone(), version))
        {
            return;
        }
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            // Icons are drawn still: the first frame is all that is kept.
            let result = api
                .group_icon(&group_id, version)
                .and_then(|bytes| assets::limited(|| assets::decode_still(&bytes, assets::ICON_SIDE)))
                .map(assets::render_image)
                .map_err(|e| e.to_string());
            let _ = tx.send(Message::GroupIcon(group_id, version, result));
        });
    }

    pub(crate) fn group_icon_for(&self, group_id: &str) -> Option<Arc<gpui::RenderImage>> {
        self.group_icons.get(group_id).map(|(_, icon)| icon.clone())
    }

    pub(crate) fn kick_member(&mut self, user_id: String, name: String) {
        let Some(group_id) = self.selected.as_ref().map(|g| g.id.clone()) else {
            return;
        };
        self.member_menu = None;
        self.member_kick_confirm = false;
        // The room also broadcasts member.removed; removing now keeps the list snappy.
        self.remove_member_locally(&group_id, &user_id);
        self.group_action(format!("{name} foi removido do grupo."), move |api| {
            api.remove_member(&group_id, &user_id)
        });
    }

    pub(crate) fn rename_selected_group(&mut self) {
        let name = self.group_rename.split_whitespace().collect::<Vec<_>>().join(" ");
        let Some(group) = self.selected.as_ref() else { return };
        if name.is_empty() || name == group.name {
            return;
        }
        let (group_id, icon_version) = (group.id.clone(), group.icon_version);
        self.apply_group_update(&group_id, name.clone(), icon_version);
        self.group_action("Nome do grupo atualizado.".into(), move |api| {
            api.rename_group(&group_id, &name)
        });
    }

    pub(crate) fn delete_selected_group(&mut self, window: &mut Window) {
        let Some(group) = self.selected.as_ref() else { return };
        let (group_id, name) = (group.id.clone(), group.name.clone());
        self.group_settings_open = false;
        self.group_delete_confirm = false;
        self.forget_group(&group_id, window);
        self.group_action(format!("Grupo \"{name}\" excluído."), move |api| {
            api.delete_group(&group_id)
        });
    }

    /// Picks an image, center-crops it to a square icon and uploads it.
    pub(crate) fn choose_group_icon(&mut self, cx: &mut Context<Self>) {
        let Some(group_id) = self.selected.as_ref().map(|g| g.id.clone()) else {
            return;
        };
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolher ícone do grupo".into()),
        });
        let (api, tx) = (self.api.clone(), self.tx.clone());
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(paths))) = picker.await {
                let path = paths[0].clone();
                thread::spawn(move || {
                    let result = (|| -> anyhow::Result<()> {
                        let image = image::open(&path)?.into_rgba8();
                        let side = image.width().min(image.height());
                        let square = image::imageops::crop_imm(
                            &image,
                            (image.width() - side) / 2,
                            (image.height() - side) / 2,
                            side,
                            side,
                        )
                        .to_image();
                        let icon = image::imageops::resize(
                            &square,
                            128,
                            128,
                            image::imageops::FilterType::Lanczos3,
                        );
                        let mut png = Vec::new();
                        image::DynamicImage::ImageRgba8(icon)
                            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)?;
                        api.update_group_icon(&group_id, &png)
                    })()
                    .map(|()| "Ícone do grupo atualizado.".to_string())
                    .map_err(|e| format!("Não foi possível trocar o ícone: {e:#}"));
                    let _ = tx.send(Message::GroupAction(result));
                });
            }
        })
        .detach();
    }

    /// Runs a group management call in the background and reports it as a toast.
    fn group_action(
        &mut self,
        done: String,
        job: impl FnOnce(&Api) -> anyhow::Result<()> + Send + 'static,
    ) {
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = job(&api).map(|()| done).map_err(|e| e.to_string());
            let _ = tx.send(Message::GroupAction(result));
        });
    }

    /// Applies a profile change (from our own save or a room event) everywhere it shows.
    fn apply_profile_update(&mut self, profile: &User) {
        let copy = |member: &mut sealscreen_cloud::Member| {
            member.display_name = profile.display_name.clone();
            member.avatar_version = profile.avatar_version;
            member.name_color = profile.name_color;
            member.bio = profile.bio.clone();
            member.decoration = profile.decoration.clone();
            member.nameplate = profile.nameplate.clone();
            member.profile_theme = profile.profile_theme.clone();
            member.name_font = profile.name_font.clone();
            member.avatar_animated = profile.avatar_animated;
            member.banner_version = profile.banner_version;
            member.banner_color = profile.banner_color;
            member.banner_animated = profile.banner_animated;
        };
        if let Some(user) = &mut self.user
            && user.id == profile.id
        {
            let username = user.username.clone();
            *user = User {
                username,
                ..profile.clone()
            };
        }
        for group in self.group_cache.values_mut() {
            group
                .members
                .iter_mut()
                .filter(|member| member.id == profile.id)
                .for_each(copy);
        }
        if let Some(group) = &mut self.selected {
            group
                .members
                .iter_mut()
                .filter(|member| member.id == profile.id)
                .for_each(copy);
        }
        for streams in self.room_streams.values_mut() {
            for stream in streams.iter_mut().filter(|s| s.user_id == profile.id) {
                stream.display_name = profile.display_name.clone();
            }
        }
        for stream in self.streams.iter_mut().filter(|s| s.user_id == profile.id) {
            stream.display_name = profile.display_name.clone();
        }
        for friend in self.friends.friends.iter_mut().filter(|f| f.user.id == profile.id) {
            friend.user = User {
                username: friend.user.username.clone(),
                ..profile.clone()
            };
        }
        self.request_avatar(profile.id.clone(), profile.avatar_version);
        self.request_banner(profile.id.clone(), profile.banner_version);
    }

    fn request_banner(&mut self, user_id: String, version: i64) {
        if version <= 0
            || self.banners.get(&user_id).map(|(v, _)| *v) == Some(version)
            || self.banner_failed.contains(&(user_id.clone(), version))
            || !self.banner_loading.insert((user_id.clone(), version))
        {
            return;
        }
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = api
                .banner(&user_id, version)
                .and_then(|bytes| assets::limited(|| assets::decode_banner(bytes)))
                .map_err(|e| e.to_string());
            let _ = tx.send(Message::Banner(user_id, version, result));
        });
    }

    /// A banner, as it shows: an animated one that was not shown for a while starts on
    /// its first frame and plays a moment later, once decoded in full again.
    pub(crate) fn banner_for(&self, user_id: &str, version: i64) -> Option<Arc<gpui::RenderImage>> {
        let (_, image) = self.banners.get(user_id).filter(|(v, _)| version > 0 && *v == version)?;
        self.banner_seen.borrow_mut().insert(user_id.to_string(), Instant::now());
        if image.frame_count() == 1
            && let Some((_, file)) = self.banner_files.get(user_id).filter(|(v, _)| *v == version)
            && self.banner_waking.borrow_mut().insert(user_id.to_string())
        {
            let (file, tx, user_id) = (file.clone(), self.tx.clone(), user_id.to_string());
            thread::spawn(move || {
                let result = assets::limited(|| assets::decode_profile_image(&file, assets::BANNER_SIDE));
                let _ = tx.send(Message::BannerPlaying(user_id, version, result.map_err(|e| e.to_string())));
            });
        }
        Some(image.clone())
    }

    fn banner_playing(&mut self, user_id: String, version: i64, result: Result<Arc<gpui::RenderImage>, String>) {
        self.banner_waking.borrow_mut().remove(&user_id);
        let image = match result {
            Ok(image) => image,
            Err(error) => {
                eprintln!("[Perfil] banner indisponível: {error}");
                return;
            }
        };
        let Some((_, shown)) = self.banners.get_mut(&user_id).filter(|(v, _)| *v == version) else {
            self.stale_images.push(image);
            return;
        };
        let first_frame = std::mem::replace(shown, image.clone());
        self.stale_images.push(first_frame);
        // The profile editor shows our own banner from its draft.
        if self.me() == Some(user_id.as_str()) && self.profile_open && !self.profile_banner_changed {
            self.profile_banner_preview = Some(image);
        }
    }

    /// Animated banners not shown for a moment, past the few shown last, go back to
    /// their first frame.
    fn rest_banners(&mut self) {
        const PLAYING: usize = 3;
        const KEEP: Duration = Duration::from_secs(2);
        if self.profile_open
            && !self.profile_banner_changed
            && let Some(me) = self.user.as_ref().map(|user| user.id.clone())
        {
            self.banner_seen.borrow_mut().insert(me, Instant::now());
        }
        let seen = self.banner_seen.borrow();
        let mut playing: Vec<(Instant, String)> = self
            .banners
            .iter()
            .filter(|(_, (_, image))| image.frame_count() > 1)
            .map(|(user, _)| (seen.get(user).copied().unwrap_or_else(Instant::now), user.clone()))
            .collect();
        drop(seen);
        if playing.len() <= PLAYING {
            return;
        }
        playing.sort();
        playing.truncate(playing.len() - PLAYING);
        for (at, user) in playing {
            if at.elapsed() >= KEEP
                && let Some((_, image)) = self.banners.get_mut(&user)
            {
                let still = assets::first_frame(image);
                self.stale_images.push(std::mem::replace(image, still));
            }
        }
    }
    fn remove_frame(&mut self, id: &str, window: &mut Window) {
        if let Some(frame) = self.frames.remove(id) {
            let _ = window.drop_image(frame);
        }
    }
    fn clear_frames(&mut self, window: &mut Window) {
        for (_, frame) in self.frames.drain() {
            let _ = window.drop_image(frame);
        }
    }
    /// Applies a live event of room `id`. Returns whether it changed what is drawn.
    fn room_event(&mut self, id: String, event: RoomEvent, window: &mut Window) -> bool {
        if let Some(shows) = self.chat_event(&id, &event) {
            return shows;
        }
        let me = self.me().map(str::to_owned);
        match event.kind.as_str() {
            "room.snapshot" => {
                let online_set: HashSet<String> = event.online.into_iter().collect();
                self.room_streams.insert(id.clone(), event.streams);
                self.room_online.insert(id.clone(), online_set);
                self.room_viewers.insert(id.clone(), event.viewers);
            }
            "member.online" => {
                if let Some(uid) = event.user_id {
                    self.room_online.entry(id.clone()).or_default().insert(uid);
                }
            }
            "member.offline" => {
                if let Some(uid) = event.user_id {
                    if let Some(set) = self.room_online.get_mut(&id) {
                        set.remove(&uid);
                    }
                    self.stage_pings.retain(|target, list| {
                        if target == &uid {
                            return false;
                        }
                        list.retain(|p| p.user_id != uid);
                        !list.is_empty()
                    });
                    self.stage_lasers.retain(|(target, ptr), _| target != &uid && ptr != &uid);
                }
            }
            "stream.started" => {
                if let Some(stream) = event.stream {
                    if me.as_deref() != Some(stream.user_id.as_str()) {
                        sfx::play("ScreenShareStarted.mp3");
                        let viewing = self.selected.as_ref().is_some_and(|g| g.id == id);
                        if self.dm_rooms.contains(&id) && !viewing {
                            self.toast(
                                ToastKind::Info,
                                format!("{} está transmitindo a tela só para você.", stream.display_name),
                            );
                        }
                    }
                    self.room_online
                        .entry(id.clone())
                        .or_default()
                        .insert(stream.user_id.clone());
                    let group_streams = self.room_streams.entry(id.clone()).or_default();
                    group_streams.retain(|v| v.user_id != stream.user_id);
                    group_streams.push(stream);
                }
            }
            "stream.stopped" => {
                if let Some(uid) = event.user_id {
                    if let Some(group_streams) = self.room_streams.get_mut(&id) {
                        group_streams.retain(|v| v.user_id != uid);
                    }
                    if let Some(viewers) = self.room_viewers.get_mut(&id) {
                        viewers.retain(|_, target| target != &uid);
                    }
                    self.stage_pings.remove(&uid);
                    self.stage_lasers.retain(|(target, _), _| target != &uid);
                    if self.laser_mode.as_deref() == Some(uid.as_str()) {
                        self.laser_mode = None;
                    }
                }
            }
            "stream.ready" => {
                // The viewer plays its own sound when its first frame decodes.
                if event.target.as_deref() == me.as_deref() && event.user_id.as_deref() != me.as_deref() {
                    sfx::play("SomeoneStartedWatchingYourStream.mp3");
                }
            }
            "stream.watched" => {
                if let (Some(uid), Some(target)) = (event.user_id, event.target) {
                    self.room_online
                        .entry(id.clone())
                        .or_default()
                        .insert(uid.clone());
                    self.room_viewers
                        .entry(id.clone())
                        .or_default()
                        .insert(uid, target);
                }
            }
            "stream.unwatched" => {
                let viewer = event.user_id.as_deref();
                let target = event.target.as_deref().or_else(|| {
                    viewer.and_then(|uid| {
                        self.room_viewers
                            .get(&id)
                            .and_then(|v| v.get(uid).map(|s| s.as_str()))
                    })
                });
                let is_involved = (viewer == me.as_deref()) || (target == me.as_deref());
                if is_involved {
                    sfx::play("SomeoneStoppedWatchingYourStream.mp3");
                }
                if let Some(uid) = event.user_id {
                    if let Some(viewers) = self.room_viewers.get_mut(&id) {
                        viewers.remove(&uid);
                    }
                }
            }
            "live.reconnecting" => {
                if let Some(set) = self.room_online.get_mut(&id) {
                    set.clear();
                }
            }
            "profile.updated" => {
                if let (Some(user_id), Some(display_name)) = (event.user_id, event.display_name) {
                    self.apply_profile_update(&User {
                        id: user_id,
                        username: String::new(),
                        display_name,
                        avatar_version: event.avatar_version,
                        name_color: event.name_color,
                        bio: event.bio.unwrap_or_default(),
                        decoration: event.decoration,
                        nameplate: event.nameplate,
                        profile_theme: event.profile_theme,
                        name_font: event.name_font,
                        avatar_animated: event.avatar_animated,
                        banner_version: event.banner_version,
                        banner_color: event.banner_color,
                        banner_animated: event.banner_animated,
                    });
                }
            }
            "group.updated" => {
                if let Some(name) = event.name {
                    self.apply_group_update(&id, name, event.icon_version);
                }
            }
            "group.deleted" => {
                if let Some(friend) = self.friend_by_dm(&id) {
                    let name = friend.user.display_name.clone();
                    self.forget_group(&id, window);
                    self.toast(ToastKind::Info, format!("Você e {name} não são mais amigos."));
                    self.load_friends();
                    return true;
                }
                let name = self.group_name(&id);
                self.forget_group(&id, window);
                self.toast(ToastKind::Info, format!("O grupo \"{name}\" foi excluído pelo dono."));
                return true;
            }
            "member.removed" => {
                if let Some(user_id) = event.user_id {
                    if me.as_deref() == Some(user_id.as_str()) {
                        let name = self.group_name(&id);
                        self.forget_group(&id, window);
                        self.toast(ToastKind::Info, format!("Você foi removido do grupo \"{name}\"."));
                        return true;
                    }
                    self.remove_member_locally(&id, &user_id);
                }
            }
            "member.updated" => {
                if let (Some(user_id), Some(role)) = (event.user_id, event.role) {
                    self.apply_member_role(&id, &user_id, &role);
                }
            }
            "channels.updated" => {
                if let Some(channels) = event.channels {
                    self.apply_channels(&id, channels);
                }
            }
            "roles.updated" => self.apply_roles(&id, event.roles, event.member_roles, event.channels),
            "stage.ping" => {
                if let (Some(uid), Some(target), Some(x), Some(y)) =
                    (event.user_id, event.target, event.x, event.y)
                {
                    let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
                    let list = self.stage_pings.entry(target.clone()).or_default();
                    list.retain(|p| p.start.elapsed().as_secs_f32() < ui::stage::PING_SECONDS);
                    if list.len() >= 16 {
                        list.remove(0);
                    }
                    list.push(ui::stage::StagePing {
                        user_id: uid.clone(),
                        x,
                        y,
                        start: Instant::now(),
                    });
                    let is_my_stream = self.sharing
                        && me.as_deref() == Some(target.as_str())
                        && self.sharing_group.as_deref() == Some(id.as_str());
                    let is_watching_target = self.watching.contains(&target);
                    if is_my_stream || is_watching_target {
                        sfx::play_ping();
                    }
                    if is_my_stream && self.settings.show_screen_annotations {
                        let color = event.color.unwrap_or_else(|| self.stage_color_for(&uid, self.palette()));
                        let style = event.style.unwrap_or(self.settings.ping_style);
                        let name = self.user_display_name(&uid);
                        let av = self.selected.as_ref().and_then(|g| g.members.iter().find(|m| m.id == uid)).map(|m| m.avatar_version).unwrap_or(0);
                        let scale = [0.8, 1.0, 1.28].get(self.settings.annotation_size as usize).copied().unwrap_or(1.0);
                        let duration = [1.6, 2.6, 4.0].get(self.settings.ping_duration as usize).copied().unwrap_or(2.6);
                        self.screen_ping.trigger_full(screen_ping::PingRequest {
                            monitor: self.sharing_monitor,
                            user_id: uid.clone(),
                            display_name: name,
                            avatar_version: av,
                            avatar_bytes: None,
                            x,
                            y,
                            color,
                            style,
                            scale,
                            duration,
                            show_label: self.settings.show_annotation_labels,
                        });
                    }
                }
            }
            "stage.laser" => {
                if let (Some(uid), Some(target)) = (event.user_id, event.target) {
                    let now = Instant::now();
                    let key = (target, uid.clone());
                    if let (Some(x), Some(y)) = (event.x, event.y) {
                        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
                        if self.sharing
                            && me.as_deref() == Some(key.0.as_str())
                            && self.sharing_group.as_deref() == Some(id.as_str())
                            && self.settings.show_screen_annotations
                        {
                            let color = event.color.unwrap_or_else(|| self.stage_color_for(&uid, self.palette()));
                            let style = event.style.unwrap_or(self.settings.laser_style);
                            let name = self.user_display_name(&uid);
                            let av = self.selected.as_ref().and_then(|g| g.members.iter().find(|m| m.id == uid)).map(|m| m.avatar_version).unwrap_or(0);
                            let scale = [0.8, 1.0, 1.28].get(self.settings.annotation_size as usize).copied().unwrap_or(1.0);
                            self.screen_ping.update_laser_full(screen_ping::LaserRequest {
                                monitor: self.sharing_monitor,
                                user_id: uid.clone(),
                                display_name: name,
                                avatar_version: av,
                                avatar_bytes: None,
                                pos: Some((x, y)),
                                pts: event.pts.clone(),
                                color,
                                style,
                                scale,
                                max_trail_px: [220.0, 380.0, 540.0].get(self.settings.laser_trail_length as usize).copied().unwrap_or(380.0),
                                trail_duration: [0.24, 0.36, 0.48].get(self.settings.laser_trail_length as usize).copied().unwrap_or(0.36),
                                show_label: self.settings.show_annotation_labels,
                            });
                        }
                        let entry = self
                            .stage_lasers
                            .entry(key)
                            .or_insert_with(|| ui::stage::StageLaser {
                                user_id: uid,
                                x,
                                y,
                                trail: Vec::new(),
                                updated: now,
                                active: true,
                            });
                        entry.x = x;
                        entry.y = y;
                        entry.updated = now;
                        entry.active = true;
                        entry.trail.retain(|(_, _, at)| {
                            now.duration_since(*at).as_secs_f32() < ui::stage::LASER_FADE_SECONDS
                        });
                        entry.trail.push((x, y, now));
                        if entry.trail.len() > 32 {
                            entry.trail.remove(0);
                        }
                    } else {
                        if self.sharing
                            && me.as_deref() == Some(key.0.as_str())
                            && self.sharing_group.as_deref() == Some(id.as_str())
                        {
                            self.screen_ping.update_laser(self.sharing_monitor, &uid, None, 0);
                        }
                        if let Some(entry) = self.stage_lasers.get_mut(&key) {
                            entry.active = false;
                            entry.updated = now;
                        }
                    }
                }
            }
            _ => {}
        }
        self.refresh_streams();
        // A watched stream ends when it is gone from the room it was in, whatever room
        // is open now.
        let ended: Vec<String> = self
            .watching
            .iter()
            .filter(|user| {
                let room = self.watch_rooms.get(*user);
                !room
                    .and_then(|room| self.room_streams.get(room))
                    .is_some_and(|streams| streams.iter().any(|s| &s.user_id == *user))
            })
            .cloned()
            .collect();
        for user in ended {
            self.stop_watching(&user, window);
        }
        true
    }
    /// Takes the update check's news. Returns whether there was any.
    fn poll_update(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = &self.update_rx else { return false };
        let mut news = false;
        while let Ok(event) = rx.try_recv() {
            news = true;
            match event {
                updater::UpdateEvent::Downloading { version, fraction } => {
                    self.update_status = updater::Status::Downloading { version, fraction };
                }
                updater::UpdateEvent::Ready { manifest, path } => {
                    self.update_status = updater::Status::Installing(manifest.version.clone());
                    match updater::install_and_restart(&path) {
                        // The new build is already starting; leave before it opens its window.
                        Ok(()) => cx.quit(),
                        Err(error) => {
                            let _ = std::fs::remove_file(&path);
                            self.update_status = updater::Status::Settled;
                            self.error = Some(format!(
                                "Não foi possível instalar a versão {}: {error}",
                                manifest.version
                            ));
                        }
                    }
                    self.update_rx = None;
                    return true;
                }
                updater::UpdateEvent::Idle => {
                    self.update_status = updater::Status::Settled;
                    self.update_rx = None;
                    return true;
                }
                updater::UpdateEvent::Failed(error) => {
                    eprintln!("[Atualização] {error}");
                    self.update_status = updater::Status::Settled;
                    self.update_rx = None;
                    return true;
                }
            }
        }
        news
    }
    /// Sleeps until the friends list is due a refresh, then refreshes it: armed again
    /// whenever a refresh comes back (every refresh starts in `poll`).
    fn arm_friends_poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let due = self.friends_polled + ui::friends::FRIENDS_POLL;
        // While one is on its way, its answer arms the next.
        if self.user.is_none() || self.friends_loading || self.friends_poll_at == Some(due) {
            return;
        }
        self.friends_poll_at = Some(due);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(due.saturating_duration_since(Instant::now())).await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Unless another timer took over meanwhile.
                if this.friends_poll_at == Some(due) {
                    this.friends_poll_at = None;
                    if this.poll(window, cx) {
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
    /// Takes the news of background work and of the friends refresh, when due. Returns
    /// whether any of it changed what is drawn: the window wakes for every message, and
    /// most (emojis drawn ahead, video of streams out of sight, someone typing in another
    /// chat) need no redraw.
    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut changed = self.poll_update(cx);
        changed |= self.poll_appearance();
        changed |= self.poll_share_sources(window);
        if self.user.is_some()
            && !self.friends_loading
            && self.friends_polled.elapsed() >= ui::friends::FRIENDS_POLL
        {
            self.load_friends();
        }
        while let Ok(message) = self.rx.try_recv() {
            // Most news shows; these tell below whether they do.
            let mut shows = !matches!(
                message,
                Message::Glyphs(_) | Message::Frame(..) | Message::Friends(_) | Message::Room(_, Ok(_))
            );
            if !matches!(
                message,
                Message::Friends(_)
                    | Message::FriendAdded(..)
                    | Message::FriendAction(_)
                    | Message::ChatPage(..)
                    | Message::ChatSent(..)
                    | Message::ChatFailed(_)
                    | Message::GifResults(..)
                    | Message::ChatImage(..)
            ) {
                // What was loading came back: its spinner goes.
                shows |= std::mem::take(&mut self.loading);
            }
            if matches!(message, Message::Loaded(_)) {
                self.boot_done = true;
            }
            match message {
                Message::Auth(Ok(session)) => {
                    self.password.clear();
                    self.invite.clear();
                    self.recovery_code = session.recovery_code.clone();
                    self.api.adopt_session(&session);
                    self.user = Some(session.user);
                    self.load();
                }
                Message::Recovery(result) => {
                    self.recovery_pending = false;
                    match result {
                        Ok(code) => {
                            self.password.clear();
                            self.password_confirm.clear();
                            self.recovery_input.clear();
                            self.recovery_code = Some(code);
                            if self.user.is_none() {
                                self.api.clear_session();
                                self.auth_mode = AuthMode::Login;
                                self.error =
                                    Some("Senha redefinida. Entre com sua nova senha.".into());
                                self.set_field(Field::Password);
                            }
                        }
                        Err(error) if self.user.is_some() => self.profile_error = Some(error),
                        Err(error) => self.error = Some(error),
                    }
                }
                Message::Loaded(Ok((user, list, usage, friends))) => {
                    let avatar = (user.id.clone(), user.avatar_version);
                    self.request_banner(user.id.clone(), user.banner_version);
                    self.user = Some(user);
                    self.groups = list.groups;
                    self.pending_invites = list.invites;
                    self.usage = Some(usage);
                let icons: Vec<_> = self
                        .groups
                        .iter()
                        .map(|g| (g.id.clone(), g.icon_version))
                        .collect();
                    for (id, version) in icons {
                        self.request_group_icon(id, version);
                    }
                    let ids: Vec<_> = self.groups.iter().map(|g| g.id.clone()).collect();
                    for id in ids {
                        self.watch_room(id);
                    }
                    if let Some(friends) = friends {
                        self.apply_friends(friends, window);
                    }
                    self.request_avatar(avatar.0, avatar.1);
                    self.open_initial_room();
                }
                Message::Group(Ok(group)) => {
                    let id = group.id.clone();
                    let banners: Vec<_> = group
                        .members
                        .iter()
                        .map(|member| (member.id.clone(), member.banner_version))
                        .collect();
                    for (user_id, version) in banners {
                        self.request_banner(user_id, version);
                    }
                    let avatars: Vec<_> = group
                        .members
                        .iter()
                        .map(|member| (member.id.clone(), member.avatar_version))
                        .collect();
                    self.request_group_icon(id.clone(), group.icon_version);
                    self.group_cache.insert(id.clone(), group.clone());
                    if self.selected.as_ref().map(|g| &g.id) == Some(&id) {
                        self.selected = Some(group);
                        self.refresh_streams();
                        // The channel list arrived: open its chat.
                        if self.sync_chat_room() && !self.group_settings_open && self.channel_editor.is_none() {
                            self.set_field(self.idle_field());
                        }
                        self.update_watch_visibility();
                    }
                    for (user_id, version) in avatars {
                        self.request_avatar(user_id, version);
                    }
                }
                Message::Created(Ok(group)) => {
                    self.groups.push(group.clone());
                    self.group_name.clear();
                    self.create_group_open = false;
                    self.select_group(group.id);
                }
                Message::Invite(Ok(code)) => self.invite_made(code, cx),
                Message::Invite(Err(e)) => {
                    self.invite_state.asked = None;
                    self.error = Some(e)
                }
                Message::MemberRole(group_id, user_id, role, Ok(())) => {
                    self.apply_member_role(&group_id, &user_id, &role);
                }
                Message::Accepted(Ok(id)) => {
                    self.pending_invites.clear();
                    self.join_code.clear();
                    self.create_group_open = false;
                    self.load();
                    self.select_group(id);
                }
                Message::LoggedOut(Ok(())) => {
                    for (_, stop) in self.watch_stops.drain() {
                        let _ = stop.send(());
                    }
                    self.watching.clear();
                    self.watch_rooms.clear();
                    self.clear_frames(window);
                    self.api.clear_session();
                    self.user = None;
                    self.friends = FriendList::default();
                    self.friends_loaded = false;
                    for image in std::mem::take(&mut self.chat).into_images() {
                        let _ = window.drop_image(image);
                    }
                    self.dm_rooms.clear();
                    self.home = false;
                    self.friend_menu = None;
                    self.groups.clear();
                    self.group_cache.clear();
                    self.selected = None;
                    self.rooms.clear();
                    self.room_senders.clear();
                    self.stage_pings.clear();
                    self.stage_lasers.clear();
                    self.laser_mode = None;
                    self.stage_press = None;
                    self.tile_bounds.borrow_mut().clear();
                    self.screen_ping.clear();
                    self.room_streams.clear();
                    self.room_online.clear();
                    self.room_viewers.clear();
                    self.streams.clear();
                    for (_, (_, avatar)) in self.avatars.drain() {
                        let _ = window.drop_image(avatar);
                    }
                    self.avatar_loading.clear();
                    for (_, (_, image)) in self.banners.drain().chain(self.group_icons.drain()) {
                        let _ = window.drop_image(image);
                    }
                    self.banner_loading.clear();
                    self.banner_files.clear();
                    self.banner_seen.borrow_mut().clear();
                    self.group_icon_loading.clear();
                    self.profile_open = false;
                    self.settings_open = false;
                    self.appearance_editor = Default::default();
                    self.set_field(Field::Username);
                }
                Message::Stream(Ok(stream)) => {
                    // The room we started in, even if another one is open by now.
                    if let Some(room) = self.sharing_group.clone() {
                        let group_streams = self.room_streams.entry(room.clone()).or_default();
                        group_streams.retain(|v| v.user_id != stream.user_id);
                        group_streams.push(stream.clone());
                        self.refresh_streams();
                    }
                    self.sharing = true;
                    self.update_watch_visibility();
                    self.toast(ToastKind::Success, "Você está ao vivo! Sua tela está sendo compartilhada.");
                    sfx::play("ScreenShareStarted.mp3");
                }
                Message::StreamStopped(result) => {
                    let me = self.me().map(str::to_owned);
                    if let Some(stop) = me.as_ref().and_then(|id| self.watch_stops.remove(id)) {
                        let _ = stop.send(());
                    }
                    if let Some(id) = &me {
                        self.watching.remove(id);
                    }
                    self.sharing = false;
                    self.stream_stop = None;
                    self.sharing_group = None;
                    self.sharing_channel = None;
                    self.screen_ping.clear();
                    self.update_watch_visibility();
                    if let Some(me_id) = me.as_deref() {
                        for group_streams in self.room_streams.values_mut() {
                            group_streams.retain(|s| s.user_id != me_id);
                        }
                    }
                    self.streams
                        .retain(|stream| me.as_deref() != Some(stream.user_id.as_str()));
                    if let Some(id) = me {
                        self.remove_frame(&id, window);
                    }
                    match result {
                        Ok(()) => self.toast(ToastKind::Info, "Transmissão encerrada."),
                        Err(e) => self.toast(ToastKind::Error, format!("Transmissão encerrada: {e}")),
                    }
                }
                // Rooms we left: what their connection sent before it let go.
                Message::Room(id, Ok(_)) if !self.rooms.contains(&id) => {}
                Message::Room(id, Ok(event)) => shows |= self.room_event(id, event, window),
                Message::Watching(id, Ok(())) => {
                    self.watching.remove(&id);
                    self.watch_rooms.remove(&id);
                    self.watch_stops.remove(&id);
                    self.remove_frame(&id, window);
                }
                Message::Frame(id, render_img) => {
                    // Video redraws only where it is seen: the window when it is on the
                    // open stage (or the first one lights the app up), the
                    // picture-in-picture window when it is there. Our own stream's
                    // preview has no `watch_visible` and always draws.
                    let seen = self
                        .watch_visible
                        .get(&id)
                        .map_or(ON_STAGE, |seen| seen.load(std::sync::atomic::Ordering::Relaxed));
                    shows |= seen & ON_STAGE != 0 || self.frames.is_empty();
                    if seen & IN_PIP != 0 {
                        self.refresh_pip(cx);
                    }
                    if let Some(old) = self.frames.insert(id, render_img) {
                        let _ = window.drop_image(old);
                    }
                }
                Message::Profile(Ok(user)) => {
                    self.apply_profile_update(&user);
                    self.toast(ToastKind::Success, "Perfil atualizado.");
                    self.profile_avatar_changed = false;
                    self.profile_open = false;
                    self.set_field(self.idle_field());
                }
                Message::Avatar(user_id, version, Ok(image)) => {
                    self.avatar_loading.remove(&(user_id.clone(), version));
                    if let Some((_, old)) = self
                        .avatars
                        .insert(user_id.clone(), (version, image.clone()))
                    {
                        let _ = window.drop_image(old);
                    }
                    if self.me() == Some(user_id.as_str())
                        && self.profile_open
                        && !self.profile_avatar_changed
                    {
                        self.profile_preview = Some(image);
                    }
                }
                Message::Avatar(user_id, version, Err(error)) => {
                    self.avatar_loading.remove(&(user_id.clone(), version));
                    self.avatar_failed.insert((user_id, version));
                    self.error = Some(error);
                }
                Message::GroupIcon(group_id, version, result) => {
                    self.group_icon_loading.remove(&(group_id.clone(), version));
                    match result {
                        Ok(image) => {
                            if let Some((_, old)) = self.group_icons.insert(group_id, (version, image)) {
                                let _ = window.drop_image(old);
                            }
                        }
                        Err(error) => eprintln!("[Grupo] ícone indisponível: {error}"),
                    }
                }
                Message::Friends(result) => {
                    self.friends_loading = false;
                    self.friends_polled = Instant::now();
                    match result {
                        Ok(list) => shows |= self.apply_friends(list, window),
                        Err(error) => eprintln!("[Amigos] {error}"),
                    }
                }
                Message::FriendAdded(from_card, result) => self.friend_added(from_card, result),
                Message::FriendAction(result) => {
                    match result {
                        Ok(done) if !done.is_empty() => self.toast(ToastKind::Success, done),
                        Ok(_) => {}
                        Err(error) => self.toast(ToastKind::Error, error),
                    }
                    self.load_friends();
                }
                Message::ChatPage(room, older, result) => self.chat_page(room, older, result),
                Message::ChatSent(room, nonce, result) => self.chat_sent(room, nonce, result),
                Message::ChatFailed(error) => self.toast(ToastKind::Error, error),
                Message::GifResults(query, result) => self.gif_results(query, result),
                Message::ChatImage(url, result) => self.chat_image_loaded(url, result),
                Message::GroupAction(Ok(done)) => {
                    if !done.is_empty() {
                        self.toast(ToastKind::Success, done);
                    }
                }
                Message::ChannelCreated(group_id, result) => self.channel_created(group_id, result),
                Message::GroupAction(Err(error)) => self.toast(ToastKind::Error, error),
                Message::Banner(user_id, version, result) => {
                    self.banner_loading.remove(&(user_id.clone(), version));
                    match result {
                        Ok(banner) => {
                            match banner.animation {
                                Some(file) => self.banner_files.insert(user_id.clone(), (version, file)),
                                None => self.banner_files.remove(&user_id),
                            };
                            if let Some((_, old)) = self.banners.insert(user_id, (version, banner.image)) {
                                self.stale_images.push(old);
                            }
                        }
                        Err(error) => {
                            eprintln!("[Perfil] banner indisponível: {error}");
                            self.banner_failed.insert((user_id, version));
                        }
                    }
                }
                Message::BannerPlaying(user_id, version, result) => self.banner_playing(user_id, version, result),
                Message::BannerLoaded(result) => {
                    self.profile_banner_loading = false;
                    match result {
                        Ok(source) if self.profile_open => {
                            self.profile_banner_link.clear();
                            self.set_banner_source(source);
                        }
                        Ok(_) => {}
                        Err(error) => self.profile_error = Some(error),
                    }
                }
                Message::PhotoChosen(result) => self.photo_chosen(result),
                Message::Embed(url, result) => self.embed_loaded(url, result),
                Message::ViewerImage(url, result) => self.viewer_image_loaded(url, result),
                Message::AlertClicked(room) => self.alert_clicked(room, window),
                Message::AttachFiles(paths) => self.attach_files(paths),
                Message::Glyphs(glyphs) => window.insert_prerendered_glyphs(glyphs),
                Message::Attached(id, result) => self.attached(id, result),
                Message::ImageSaved(result) => self.image_saved(result),
                Message::Video(video, event) => self.video_event(video, event),
                Message::PhotoLoaded { file, look, result } => self.photo_loaded(file, look, result),
                Message::AvatarLoaded(result) => {
                    self.profile_gif_loading = false;
                    match result {
                        Ok(source) if self.profile_open => {
                            self.profile_gif_link.clear();
                            self.set_profile_source(source);
                        }
                        Ok(_) => {}
                        Err(error) => self.profile_error = Some(error),
                    }
                }
                Message::Watching(id, Err(e)) => {
                    self.watching.remove(&id);
                    self.watch_rooms.remove(&id);
                    self.watch_stops.remove(&id);
                    self.remove_frame(&id, window);
                    self.error = Some(e)
                }
                Message::Auth(Err(e))
                | Message::Loaded(Err(e))
                | Message::Group(Err(e))
                | Message::Created(Err(e))
                | Message::MemberRole(_, _, _, Err(e))
                | Message::Accepted(Err(e))
                | Message::LoggedOut(Err(e))
                | Message::Room(_, Err(e)) => self.error = Some(e),
                Message::Stream(Err(e)) => {
                    self.sharing = false;
                    self.stream_stop = None;
                    self.sharing_group = None;
                    self.sharing_channel = None;
                    self.error = Some(e)
                }
                Message::Profile(Err(error)) => self.profile_error = Some(error),
            }
            changed |= shows;
        }
        // Also while minimized: the badge and title follow the messages that arrive.
        self.sync_taskbar(window);
        // A minimized window does not render, and a playing video keeps replacing its
        // picture: what was replaced is freed here too.
        self.free_images(window);
        // The picture-in-picture window draws from this app too. (A notify redraws it
        // as well, but news taken while drawing notifies nothing.)
        if changed {
            self.refresh_pip(cx);
        }
        self.arm_friends_poll(window, cx);
        changed
    }

    /// Redraws the picture-in-picture window, if open.
    fn refresh_pip(&self, cx: &mut Context<Self>) {
        if let Some(pip) = &self.pip {
            let _ = pip.window.update(cx, |_, window, _| window.refresh());
        }
    }
}

impl Render for SealScreenApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settings.apply_metrics();
        ui::anim::set_calm(self.settings.calm_motion);
        ui::anim::set_motion(self.settings.motion_speed());
        ui::shortcuts::publish(&self.settings);
        self.update_animations();
        self.poll(window, cx);
        self.update_watch_visibility();
        self.sync_photo();
        self.prerender_emojis(window, cx);
        // A file dragged out of the window (or dropped elsewhere) is no longer coming.
        if self.chat.dropping && !cx.has_active_drag() {
            self.chat.dropping = false;
        }
        if self.user.is_some() {
            self.request_chat_images(window.scale_factor());
        }
        self.tend_images(window);
        if self.user.is_some()
            && let Some(error) = self.error.take()
        {
            self.toast(ToastKind::Error, error);
        }
        // Development: `TELINHA_PERFIL=1` opens the profile editor on the theme page,
        // without touching the "what's new" record.
        #[cfg(debug_assertions)]
        if self.user.is_some() && !self.booting && std::env::var_os("TELINHA_PERFIL").is_some() {
            static OPENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            self.changelog_checked = true;
            if !OPENED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                self.open_profile();
                self.open_profile_tab(ui::profile::ProfileTab::Theme);
            }
        }
        if self.user.is_some() && !self.booting && !self.changelog_checked {
            self.changelog_checked = true;
            // Show what changed since the version this user last ran. A fresh install
            // (nothing recorded, not started by the updater) just records the version.
            let previous = self
                .updated_from
                .take()
                .or_else(|| self.settings.last_seen_version.clone());
            if let Some(previous) = previous
                && sealscreen_cloud::update::is_newer(updater::VERSION, &previous)
            {
                self.open_changelog(changelog::since(Some(&previous)));
            }
            if self.settings.last_seen_version.as_deref() != Some(updater::VERSION) {
                self.settings.last_seen_version = Some(updater::VERSION.into());
                self.settings.save();
            }
        }
        let p = self.palette();
        let authed = Api::configured() && self.user.is_some();
        // One snapshot at a time: a theme change takes it over, and a new page takes it
        // from a chat/stage swap.
        let motion_on = self.settings.motion_speed().is_some();
        // The page, and its channel column: Home's for private conversations.
        let page_key = (authed && !window.is_fullscreen()).then(|| {
            let page = match &self.selected {
                Some(group) => group.id.clone(),
                None if self.home => "home".to_string(),
                None => String::new(),
            };
            let column = if self.home { "home".to_string() } else { page.clone() };
            (page, column)
        });
        self.page.begin(
            page_key.as_ref().map(|(page, column)| (page.as_str(), column.as_str())),
            self.group_dir,
            self.snapshot_fresh,
            self.theme_reveal.is_none() && motion_on,
        );
        let swap_key = self.swap_key(window.is_fullscreen());
        self.room_swap.begin(
            swap_key.as_ref().map(|(room, view)| (room.as_str(), *view)),
            self.theme_reveal.is_none() && !self.page.moving() && motion_on,
        );
        let friends_shown = authed && self.home && self.selected.is_none() && !window.is_fullscreen();
        self.friends_slide.begin(
            friends_shown.then_some(self.friends_tab as usize),
            self.snapshot_fresh,
            self.theme_reveal.is_none() && !self.page.moving() && !self.room_swap.busy() && motion_on,
        );
        self.viewport_w = f32::from(window.viewport_size().width);
        self.viewport_h = f32::from(window.viewport_size().height);
        self.layout = ui::room::compute_layout(
            self.viewport_w,
            self.sidebar_width,
            self.members_width,
            self.members_open,
            self.members_anim,
        );
        let view = if self.booting {
            // Starting up, only the splash shows (over the background): nothing of the
            // app is built under it yet.
            div()
        } else if !Api::configured() {
            div()
                .text_color(rgb(p.text))
                .child("Compile com SEALSCREEN_API_URL apontando para o Worker implantado.")
        } else if self.user.is_none() {
            self.auth_view(p, cx)
        } else {
            self.room_view(p, window.is_fullscreen(), cx)
        };
        window.focus(&self.focus);
        let title = TitleInfo {
            subtitle: authed.then(|| self.location_title()).flatten(),
            live: self.sharing,
            pulse: if self.sharing && !window.is_fullscreen() {
                ui::anim::pulse(self.start_time.elapsed().as_secs_f32(), 0.8)
            } else {
                0.
            },
            maximized: window.is_maximized(),
            scrim: if authed { self.titlebar_scrim() } else { 0. },
        };
        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .text_size(ui::theme::ts(ui::theme::FONT))
            .text_color(rgb(p.text))
            .when_some(ui::fonts::app_font(self.settings.app_font), |d, family| d.font_family(family))
            .when(!authed, |d| d.bg(gpui::rgba(p.glass_base)))
            .overflow_hidden()
            // Behind everything, showing through the glass: the theme's gradient or a photo.
            .children(self.backdrop_view(self.gradient(), window.viewport_size()))
            .when(authed, |d| d.children(self.app_light(p)))
            .when(!window.is_fullscreen(), |d| d.child(titlebar(p, title)))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(|this, event, window, cx| this.key(event, window, cx)))
                    .when(!authed, |d| d.items_center().justify_center())
                    .child(view),
            );
        if authed && self.settings_anim > 0.01 && !self.profile_open && !self.share_open {
            root = root.child(gpui::deferred(self.appearance_view(p, cx)).with_priority(1_200));
        }
        if let Some(code) = &self.recovery_code {
            root =
                root.child(gpui::deferred(self.recovery_modal(code, p, cx)).with_priority(2_000));
        }
        if let Some(user_id) = self
            .stream_menu
            .clone()
            .filter(|_| self.stream_menu_anim > 0.01)
        {
            root =
                root.child(gpui::deferred(self.volume_menu(&user_id, p, cx)).with_priority(1_000));
        }
        if self.invite_anim > 0.01 && self.selected.is_some() {
            root = root.child(gpui::deferred(self.invite_dialog(p, cx)).with_priority(1_100));
        }
        if let Some(user_id) = self.member_menu.clone() {
            let close_member_menu = div()
                .id("member-menu-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.member_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.member_menu = None;
                        cx.notify();
                    }),
                );
            root = root.child(gpui::deferred(close_member_menu).with_priority(1_099));
            root = root
                .child(gpui::deferred(self.member_role_menu(&user_id, p, cx)).with_priority(1_100));
        }
        if authed && self.friend_menu.is_some() {
            root = root.child(gpui::deferred(self.friend_menu_view(p, cx)).with_priority(1_100));
        }
        if authed && self.chat.menu.is_some() {
            root = root.child(gpui::deferred(self.message_menu_view(p, cx)).with_priority(1_100));
        }
        if authed && self.chat.picker.is_some() {
            // Over the profile editor too, when it picks a GIF there.
            let viewport = window.viewport_size();
            root = root.child(gpui::deferred(self.chat_picker_view(viewport, p, cx)).with_priority(1_300));
        }
        if authed && self.create_group_anim > 0.01 {
            root = root.child(gpui::deferred(self.create_group_view(p, cx)).with_priority(1_250));
        }
        if authed && self.group_settings_open && self.selected.is_some() {
            root = root.child(gpui::deferred(self.group_settings_view(p, cx)).with_priority(1_250));
        }
        if authed && self.channel_editor.is_some() {
            root = root.child(gpui::deferred(self.channel_editor_view(p, cx)).with_priority(1_260));
        }
        if authed && self.profile_card.is_some() {
            let viewport = window.viewport_size();
            root = root.child(
                gpui::deferred(self.profile_card_view(viewport, p, cx)).with_priority(1_150),
            );
        }
        if authed && self.full_profile.is_some() {
            root = root.child(gpui::deferred(self.full_profile_view(window, p, cx)).with_priority(1_160));
        }
        if authed && self.changelog.is_some() {
            root = root.child(gpui::deferred(self.changelog_view(p, cx)).with_priority(1_700));
        }
        if authed && self.picker.is_some() {
            root = root.child(gpui::deferred(self.picker_view(p, cx)).with_priority(1_800));
        }
        if authed && self.image_viewer.is_some() {
            let viewport = window.viewport_size();
            root = root.child(gpui::deferred(self.image_viewer_view(viewport, p, cx)).with_priority(1_450));
        }
        if authed && !self.toasts.is_empty() {
            root = root.child(gpui::deferred(self.toasts_view(p, cx)).with_priority(1_500));
        }
        if let Some(menu) = self.dropdown_menu_view(p, cx) {
            root = root.child(menu);
        }
        // The dialogs that dim the title bar from below it leave it uncovered (its window
        // buttons work as ever); a press on its dimmed part closes the dialog, like a press
        // on the rest of its backdrop, and the window still drags from it.
        if authed && self.titlebar_scrim() > 0.01 && !window.is_fullscreen() {
            root = root.child(
                gpui::deferred(
                    div()
                        .id("titlebar-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .right(px(ui::widgets::WINDOW_BUTTONS_W))
                        .h(px(ui::widgets::TITLEBAR_H))
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.close_dialog_from_titlebar();
                                cx.notify();
                            }),
                        ),
                )
                .with_priority(900),
            );
        }
        if self.splash_anim > 0.01 {
            root = root.child(gpui::deferred(self.splash_view(p)).with_priority(3_000));
        }
        if self.settings.backdrop.as_ref().is_some_and(|b| b.parallax) && self.photo.is_some() {
            // The photo drifts against the mouse anywhere in the window, dialogs too.
            let entity = cx.entity();
            root = root.child(
                gpui::canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, window, cx| {
                            if phase != gpui::DispatchPhase::Bubble {
                                return;
                            }
                            let viewport = window.viewport_size();
                            let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                            entity.update(cx, |this, cx| {
                                if this.track_parallax(x, y, viewport) {
                                    cx.notify();
                                }
                            });
                        });
                    },
                )
                .absolute()
                .size_full(),
            );
        }
        if self.any_drag() {
            // Window-level listeners: element listeners only fire while their hitbox is
            // hovered, which modal backdrops prevent.
            let entity = cx.entity();
            root = root.child(
                gpui::canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let moved = entity.clone();
                        window.on_mouse_event(
                            move |event: &gpui::MouseMoveEvent, phase, window, cx| {
                                if phase != gpui::DispatchPhase::Bubble {
                                    return;
                                }
                                let width = f32::from(window.viewport_size().width);
                                let (x, y) = (f32::from(event.position.x), f32::from(event.position.y));
                                let held = event.pressed_button == Some(gpui::MouseButton::Left);
                                moved.update(cx, |this, cx| {
                                    if held {
                                        this.drag_to(x, y, width);
                                    } else {
                                        this.end_drags();
                                    }
                                    cx.notify();
                                });
                            },
                        );
                        let released = entity.clone();
                        window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, _, cx| {
                            if phase == gpui::DispatchPhase::Bubble
                                && event.button == gpui::MouseButton::Left
                            {
                                released.update(cx, |this, cx| {
                                    this.end_drags();
                                    cx.notify();
                                });
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            );
        }
        // Whether the left button is held, for `pressing`. Before any element handles the
        // press, so the frame drawn for it is already captured.
        let entity = cx.entity();
        root = root.child(
            gpui::canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let down = entity.clone();
                    window.on_mouse_event(move |event: &gpui::MouseDownEvent, phase, _, cx| {
                        if phase == gpui::DispatchPhase::Capture && event.button == gpui::MouseButton::Left {
                            down.update(cx, |this, _| {
                                this.pressing = true;
                                // A press elsewhere lets go of the selected text; one in a
                                // message starts a new selection right after.
                                this.chat.selection = None;
                            });
                        }
                    });
                    let up = entity.clone();
                    window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, _, cx| {
                        if phase == gpui::DispatchPhase::Capture && event.button == gpui::MouseButton::Left {
                            up.update(cx, |this, _| this.pressing = false);
                        }
                    });
                },
            )
            .absolute()
            .size_full(),
        );
        // Clicks redraw the window, so a click handler that changes state without
        // calling `notify` still shows its change. (GPUI itself redraws for hover styles
        // and scrolling, `key` notifies when a key changes something, and nothing drawn
        // depends on key releases or modifiers.)
        root = root.child(
            gpui::canvas(
                |_, _, _| {},
                |_, _, window, _| {
                    fn redraw<E>(_: &E, phase: gpui::DispatchPhase, window: &mut Window, _: &mut App) {
                        if phase == gpui::DispatchPhase::Capture {
                            window.refresh();
                        }
                    }
                    window.on_mouse_event(redraw::<gpui::MouseDownEvent>);
                    window.on_mouse_event(redraw::<gpui::MouseUpEvent>);
                },
            )
            .absolute()
            .size_full(),
        );
        self.room_swap.finish(
            window,
            swap_key.as_ref().map(|(room, view)| (room.as_str(), *view)),
            self.settings.motion_speed(),
            self.theme_reveal.is_none() && !self.page.moving(),
        );
        self.page.finish(window, self.settings.motion_speed(), self.theme_reveal.is_none());
        self.friends_slide.finish(
            window,
            self.settings.motion_speed(),
            self.theme_reveal.is_none() && !self.page.moving(),
        );
        // Last, once nothing else asks for the colours this frame.
        if let Some(reveal) = self.theme_reveal.take() {
            let chosen = (self.chosen_palette(), self.chosen_gradient());
            self.theme_reveal = reveal.frame(window, chosen);
        }
        // While the mouse button is down, keep a picture of each frame: if the click
        // changes the page, the last one is the old page to animate away.
        let busy = self.theme_reveal.is_some()
            || self.room_swap.busy()
            || self.page.moving()
            || self.friends_slide.busy();
        self.snapshot_fresh = self.pressing && motion_on && !busy;
        if self.snapshot_fresh {
            window.capture_snapshot();
        }
        self.animating = ui::anim::flush(window, cx);
        root
    }
}

/// Release builds abort on panic and have no console, so a panic just closes the app.
/// Keep its message in %LOCALAPPDATA%\SealScreen\crash.log to find out why.
fn log_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(dir) = std::env::var("LOCALAPPDATA") {
            let dir = std::path::PathBuf::from(dir).join("SealScreen");
            let _ = std::fs::create_dir_all(&dir);
            let when = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let thread = thread::current().name().unwrap_or("?").to_string();
            let line = format!("[{when}] Telinha {} (thread {thread}): {info}\n", updater::VERSION);
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("crash.log"))
            {
                use std::io::Write;
                let _ = file.write_all(line.as_bytes());
            }
        }
        default(info);
    }));
}

fn main() {
    log_panics();
    #[cfg(debug_assertions)]
    if let Ok(page) = std::env::var("TELINHA_VITRINE") {
        ui::showcase::run(page);
        return;
    }
    updater::cleanup();
    thread::spawn(ui::attach::trim_cache);
    let updated_from = updater::updated_from();
    Application::new()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            // Start at a comfortable size, but never bigger than the screen: on small or
            // low-resolution displays a fixed 1180×720 window hid its own bottom edge.
            let screen = cx
                .primary_display()
                .map(|display| display.bounds().size)
                .unwrap_or(size(px(1280.), px(800.)));
            let width = px(1180.).min(screen.width * 0.94);
            let height = px(720.).min(screen.height * 0.88);
            let bounds = Bounds::centered(None, size(width, height), cx);
            let min_size = size(px(700.).min(width), px(480.).min(height));
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(min_size),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Telinha".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_background: WindowBackgroundAppearance::Blurred,
                    ..Default::default()
                },
                |window, cx| {
                    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                    use windows::Win32::{Foundation::HWND, Graphics::Dwm::*};
                    let RawWindowHandle::Win32(handle) =
                        HasWindowHandle::window_handle(window).unwrap().as_raw()
                    else {
                        unreachable!()
                    };
                    // DWM clips the acrylic backdrop and content together. Windows 10 ignores these Windows 11 attributes.
                    for (attribute, value) in [
                        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32),
                        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
                    ] {
                        if let Err(error) = unsafe {
                            DwmSetWindowAttribute(
                                HWND(handle.hwnd.get() as *mut _),
                                attribute,
                                (&value as *const u32).cast(),
                                4,
                            )
                        } {
                            eprintln!("Window decoration: {error}");
                        }
                    }
                    let main_window = gpui::Window::window_handle(window);
                    let (queue, rx) = bounded(8);
                    let (wake, woken) = async_channel::bounded(1);
                    let tx = MessageTx { queue, wake };
                    let tx_alerts = tx.clone();
                    let tx_update = tx.clone();
                    let settings = Settings::load();
                    sfx::configure(
                        settings.sounds,
                        settings.sound_volume,
                        settings.message_volume.unwrap_or(settings.sound_volume),
                        settings.sound_events,
                    );
                    let sidebar_width = settings.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
                    let (resolution, fps, audio_mode) = (
                        settings.share_resolution.min(4),
                        settings.share_fps.min(2),
                        AudioShareMode::from_u8(settings.share_audio),
                    );
                    let members_open = settings.members_width >= 100.;
                    let members_width = if members_open {
                        settings.members_width
                    } else {
                        280.
                    };
                    let app = cx.new(|cx| {
                        let mut app = SealScreenApp {
                            api: Api::load(),
                            user: None,
                            groups: vec![],
                            pending_invites: vec![],
                            selected: None,
                            group_cache: HashMap::new(),
                            usage: None,
                            auth_mode: AuthMode::Login,
                            active_field: Field::Username,
                            username: String::new(),
                            password: String::new(),
                            password_confirm: String::new(),
                            recovery_input: String::new(),
                            recovery_pending: false,
                            display_name: String::new(),
                            invite: String::new(),
                            group_name: String::new(),
                            search_query: String::new(),
                            profile_name: String::new(),
                            profile_color: String::new(),
                            appearance_editor: ui::settings::AppearanceEditor::default(),
                            caret: 0,
                            sel_anchor: None,
                            field_layouts: Default::default(),
                            field_selecting: None,
                            recovery_code: None,
                            invite_code: None,
                            invite_menu_open: false,
                            invite_uses: 1,
                            invite_state: Default::default(),
                            profile_open: false,
                            profile_tab: Default::default(),
                            viewport_w: 1280.,
                            viewport_h: 720.,
                            emoji_prerender: None,
                            emoji_prerender_stop: Default::default(),
                            settings_peek: false,
                            dropdown_open: None,
                            dropdown_closed: None,
                            dropdown_menu: None,
                            recording_shortcut: None,
                            style_naming: false,
                            style_name: String::new(),
                            settings_peek_anim: 0.,
                            profile_anim: 0.0,
                            profile_source: None,
                            profile_preview: None,
                            profile_preview_owned: false,
                            profile_avatar_changed: false,
                            profile_crop_zoom: 1.0,
                            profile_crop_x: 0.0,
                            profile_crop_y: 0.0,
                            profile_dragging: false,
                            profile_drag_x: 0.0,
                            profile_drag_y: 0.0,
                            profile_error: None,
                            settings,
                            settings_open: false,
                            settings_anim: 0.0,
                            members_width,
                            members_open,
                            members_anim: if members_open { 1.0 } else { 0.0 },
                            resizing_members: false,
                            loading: false,
                            error: None,
                            focus: cx.focus_handle(),
                            tx,
                            rx,
                            share_open: false,
                            share_modal_anim: 0.0,
                            share_source_rx: None,
                            share_sources_loading: false,
                            share_error: None,
                            share_previews: HashMap::new(),
                            page: Default::default(),
                            friends_tabs: Default::default(),
                            friends_slide: Default::default(),
                            pressing: false,
                            snapshot_fresh: false,
                            rail_pop: None,
                            theme_reveal: None,
                            rail_slider: Default::default(),
                            settings_nav: Default::default(),
                            profile_nav: Default::default(),
                            group_nav: Default::default(),
                            room_swap: Default::default(),
                            group_dir: 1.0,
                            focus_motion: None,
                            stage_area: Default::default(),
                            stream_menu_anim: 0.0,
                            stream_hover_anim: 0.0,
                            stream_hover_visual: None,
                            last_frame_time: Instant::now(),
                            animating: false,
                            start_time: Instant::now(),
                            share_monitor: 0,
                            share_monitors: vec![],
                            share_audio_mode: audio_mode,
                            share_audio_apps: vec![],
                            share_audio_selected: HashSet::new(),
                            resolution,
                            fps,
                            sharing: false,
                            stream_stop: None,
                            room_streams: HashMap::new(),
                            room_online: HashMap::new(),
                            room_viewers: HashMap::new(),
                            streams: vec![],
                            watching: HashSet::new(),
                            watch_stops: HashMap::new(),
                            frames: HashMap::new(),
                            avatars: HashMap::new(),
                            avatar_loading: HashSet::new(),
                            avatar_failed: HashSet::new(),
                            banner_failed: HashSet::new(),
                            focused: None,
                            hovered_stream: None,
                            art_hover: None,
                            rooms: HashSet::new(),
                            stream_volumes: HashMap::new(),
                            stream_volume_levels: HashMap::new(),
                            stream_muted: HashMap::new(),
                            stream_menu: None,
                            stream_menu_x: 0.0,
                            stream_menu_y: 0.0,
                            volume_dragging: None,
                            member_menu: None,
                            member_menu_x: 0.0,
                            member_menu_y: 0.0,
                            sidebar_width,
                            resizing_sidebar: false,
                            toasts: Vec::new(),
                            toast_seq: 0,
                            settings_page: Page::Account,
                            settings_page_anim: 1.0,
                            slider_drag: None,
                            slider_focus: None,
                            slider_bounds: Default::default(),
                            invite_anim: 0.0,
                            member_menu_anim: 0.0,
                            auth_anim: 0.0,
                            picker: None,
                            stale_images: Vec::new(),
                            photo: None,
                            photo_loading: None,
                            photo_fade: 1.0,
                            overlays: Default::default(),
                            parallax: (0., 0.),
                            parallax_target: (0., 0.),
                            image_viewer: None,
                            image_viewer_anim: 0.0,
                            booting: false,
                            boot_done: false,
                            boot_seed: std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map_or(0, |d| d.subsec_nanos()),
                            splash_anim: 0.0,
                            sharing_monitor: 0,
                            update_rx: Some(updater::start(move || tx_update.wake())),
                            update_status: updater::Status::Checking,
                            updated_from: updated_from.clone(),
                            changelog: None,
                            changelog_anim: 0.0,
                            changelog_checked: false,
                            room_live: HashMap::new(),
                            group_icons: HashMap::new(),
                            group_icon_loading: HashSet::new(),
                            profile_card: None,
                            full_profile: None,
                            group_settings_open: false,
                            group_settings_anim: 0.0,
                            group_rename: String::new(),
                            group_delete_confirm: false,
                            member_kick_confirm: false,
                            profile_bio: String::new(),
                            profile_decoration: None,
                            profile_nameplate: None,
                            profile_theme: None,
                            profile_font: None,
                            profile_gif_link: String::new(),
                            profile_gif_loading: false,
                            banners: HashMap::new(),
                            banner_loading: HashSet::new(),
                            banner_files: HashMap::new(),
                            banner_seen: Default::default(),
                            banner_waking: Default::default(),
                            profile_banner_color: String::new(),
                            profile_banner_source: None,
                            profile_banner_preview: None,
                            profile_banner_changed: false,
                            profile_banner_link: String::new(),
                            profile_banner_loading: false,
                            home: false,
                            friends_tab: ui::friends::FriendsTab::Online,
                            friends: FriendList::default(),
                            friends_loading: false,
                            friends_loaded: false,
                            friends_polled: Instant::now(),
                            friends_poll_at: None,
                            dm_rooms: HashSet::new(),
                            add_friend: String::new(),
                            add_friend_status: None,
                            join_code: String::new(),
                            friend_menu: None,
                            friend_menu_x: 0.0,
                            friend_menu_y: 0.0,
                            friend_menu_anim: 0.0,
                            friend_remove_confirm: false,
                            create_group_open: false,
                            create_group_anim: 0.0,
                            sharing_group: None,
                            chat: ui::chat::ChatState::default(),
                            layout: ui::room::Layout::default(),
                            watch_visible: HashMap::new(),
                            hwnd: handle.hwnd.get() as isize,
                            watch_rooms: HashMap::new(),
                            pip: None,
                            main_window: Some(main_window),
                            sharing_channel: None,
                            channel_editor: None,
                            channel_name: String::new(),
                            role_name: String::new(),
                            role_editor: Default::default(),
                            group_settings_tab: Default::default(),
                            window_active: true,
                            notifier: notify::Notifier::start({
                                let tx = tx_alerts.clone();
                                move |room| {
                                    let _ = tx.send(Message::AlertClicked(room));
                                }
                            }),
                            taskbar: Default::default(),
                            window_title: "Telinha".into(),
                            room_senders: HashMap::new(),
                            stage_pings: HashMap::new(),
                            stage_lasers: HashMap::new(),
                            laser_mode: None,
                            stage_press: None,
                            last_laser_sent: None,
                            tile_bounds: Default::default(),
                            screen_ping: screen_ping::ScreenPingOverlay::new(),
                        };
                        // "Automático" follows Windows between light and dark.
                        app.follow_windows_theme(window);
                        cx.observe_window_appearance(window, |this: &mut SealScreenApp, window, cx| {
                            this.follow_windows_theme(window);
                            cx.notify();
                        })
                        .detach();
                        // Messages in the open chat alert only while the window is in the back.
                        cx.observe_window_activation(window, |this: &mut SealScreenApp, window, cx| {
                            this.window_activated(window.is_window_active());
                            this.sync_taskbar(window);
                            cx.notify();
                        })
                        .detach();
                        // The splash covers the update check and, with a saved session, the account load.
                        app.booting = true;
                        app.splash_anim = 1.0;
                        if app.api.has_session() {
                            app.load();
                        } else {
                            app.boot_done = true;
                        }
                        app
                    });
                    // Background work wakes the app with its messages. They are read here,
                    // not only while drawing: a minimized window does not draw, and sounds,
                    // chat and a picture-in-picture stream must stay live.
                    let weak = app.downgrade();
                    cx.spawn(async move |cx| {
                        while woken.recv().await.is_ok() {
                            let app = weak.clone();
                            let alive = main_window.update(cx, move |_, window, cx| {
                                app.update(cx, |app, cx| {
                                    if app.poll(window, cx) {
                                        cx.notify();
                                    }
                                })
                                .is_ok()
                            });
                            if !matches!(alive, Ok(true)) {
                                break;
                            }
                        }
                    })
                    .detach();
                    app
                },
            )
            .unwrap();
        });
}

fn bitrate(width: u32, height: u32, fps: u32) -> u32 {
    match (width, height, fps) {
        (_, h, _) if h <= 360 => 800,
        (_, h, _) if h <= 480 => 1_500,
        (_, h, _) if h <= 720 => {
            if fps >= 60 {
                3_500
            } else {
                2_500
            }
        }
        (_, h, _) if h <= 1080 => {
            if fps >= 60 {
                6_000
            } else {
                4_500
            }
        }
        _ => {
            if fps >= 60 {
                9_000
            } else {
                7_000
            }
        }
    }
}
