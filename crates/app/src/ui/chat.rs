//! Text chat, like Discord's: messages grouped by author, dates, edits, reactions,
//! replies, `@mentions`, emojis (picker and `:shortcodes:`), GIFs from Klipy and
//! "digitando…". Each text channel of a group has its own chat; a private conversation
//! shows its chat under the stage. Chats are keyed `group/channel` (groups) or `group`
//! (conversations).

use crate::ui::anim::ease_out_back;
use crate::ui::decorations::decorated_avatar;
use crate::ui::emoji::{self, CATEGORIES};
use crate::ui::fonts::styled_name;
use crate::ui::icons::{self, icon, line, line_icon};
use crate::ui::links::Link;
use crate::ui::mentions::{self, Mention, Person};
use crate::ui::message_text::ShownText;
use crate::ui::theme::{FONT, FONT_SM, Palette, rad, ts, with_alpha};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::{elevation, loading_dots, picture, tip, tip_owned};
use crate::{Field, Message, SealScreenApp};
use gpui::{
    Bounds, Context, FontWeight, Pixels, RenderImage, ScrollHandle, SharedString,
    UniformListScrollHandle, div, point, prelude::*, px, rgb,
};
use sealscreen_cloud::{ChatGif, ChatMessage, GifResult, MessagePage, Reaction, RoomEvent};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

pub const MAX_MESSAGE: usize = 2000;
/// Messages a chat keeps; the server deletes the oldest past this.
pub const MESSAGE_LIMIT: u32 = 1000;
/// From here on the counter warns that old messages will disappear.
const LIMIT_WARNING: u32 = 900;
/// Consecutive messages from one person within this window share one header.
const GROUP_MS: i64 = 7 * 60_000;
const TYPING_SHOWN: Duration = Duration::from_secs(8);
const TYPING_EVERY: Duration = Duration::from_secs(6);
/// GIF search waits for this pause in typing.
const GIF_SEARCH_PAUSE: Duration = Duration::from_millis(350);
const EMOJIS_PER_ROW: usize = 9;
const EMOJI_CELL: f32 = 42.;
/// Space left of the first emoji of a row.
const EMOJI_PAD: f32 = 4.;
/// Size of the emojis in the picker (drawn ahead at it, see `prerender_emojis`).
pub const EMOJI_GLYPH: f32 = 26.;
/// Memory the decoded chat images (GIFs, pictures, link previews' pictures, GIF picker
/// previews) may take: past it, the ones neither on screen nor about to be go, least
/// recently seen first, an animation first shrinking to its first frame.
const IMAGE_BUDGET: usize = 64 << 20;
/// An image seen this recently may be scrolled back to: it stays.
const IMAGE_KEEP: Duration = Duration::from_secs(2);
/// (max bytes, frames, longest side) of GIF picker previews and of chat GIFs.
const PICKER_TIER: (u64, usize, u32) = (4_000_000, 30, 200);
const GIF_TIER: (u64, usize, u32) = (10_000_000, 60, 400);
const RECENT_EMOJIS: usize = 27;
/// Starred GIFs kept in the settings file.
const MAX_FAVORITE_GIFS: usize = 500;
/// GIF picker tiles: two per row.
const GIF_TILE: (f32, f32) = (212., 132.);
const GIF_GAP: f32 = 8.;
/// The filled star of a favorite GIF.
const FAVORITE_GOLD: u32 = 0xFACC15;
/// Messages that mention you (or reply to you) are lit in this, like on Discord.
pub const MENTION_GOLD: u32 = 0xF0B232;
/// How long the message jumped to (a reply's original) stays lit.
const FLASH: Duration = Duration::from_millis(1800);
/// People offered while typing `@`.
const MENTION_SUGGESTIONS: usize = 8;
/// The message list builds the rows on screen and this many screens of them above and
/// below (GIFs a screen away start loading, see `watch_image`), never under half of
/// `FIRST_SCREEN`; the rest are spacers.
const BUILT_AROUND: f32 = 1.;
/// Rows whose height is not known (or no longer right) built per frame anyway, nearest
/// the screen first, so the scrollbar soon knows the whole history.
const MEASURE_PER_FRAME: usize = 40;
/// The list's height assumed before it was ever laid out.
const FIRST_SCREEN: f32 = 1200.;

/// Where a GIF picked in the GIF picker goes, when it is not the chat.
#[derive(Clone, Copy, PartialEq)]
pub enum GifFor {
    Avatar,
    Banner,
}

#[derive(Clone, PartialEq)]
pub enum Picker {
    Emoji,
    /// Emojis for another text field (a name, the bio), opened from its button.
    Into(Field),
    /// Reacting to this message.
    Reaction(String),
    Gif,
}

/// A message on its way to the server.
pub struct Pending {
    pub nonce: String,
    pub content: String,
    pub gif: Option<ChatGif>,
    pub failed: Option<String>,
    /// The message it answers.
    pub reply_to: Option<String>,
    /// The preview of the picture going with it.
    pub picture: Option<Arc<RenderImage>>,
}

/// The message being answered from the composer, like Discord's "Respondendo a".
pub struct Replying {
    pub room: String,
    pub message: String,
    /// Mention its author (the "@ ATIVADO" switch).
    pub ping: bool,
}

#[derive(Default)]
pub struct RoomChat {
    pub messages: Vec<ChatMessage>,
    pub has_more: bool,
    pub loading: bool,
    pub loaded: bool,
    pub pending: Vec<Pending>,
    /// Messages stored on the server, and its limit.
    pub total: u32,
    pub limit: u32,
}

struct CachedImage {
    image: Arc<RenderImage>,
    /// Memory its frames take.
    bytes: usize,
    /// How it was fetched and decoded: (max bytes, frames, longest side).
    tier: (u64, usize, u32),
    /// Only an animation's first frame, shown while it is decoded again.
    poster: bool,
    loaded: Instant,
}

pub struct ChatState {
    pub rooms: HashMap<String, RoomChat>,
    /// Text in the composer, and the drafts of rooms not open right now.
    pub draft: String,
    drafts: HashMap<String, String>,
    draft_room: Option<String>,
    pub scroll: ScrollHandle,
    /// Follow new messages (you are at the bottom).
    pub stick: bool,
    /// Distance from the bottom to restore after older messages are added on top.
    keep_from_bottom: Option<(f32, f32, Instant)>,
    pub editing: Option<String>,
    /// Composer text set aside while a message is being edited.
    edit_backup: Option<String>,
    pub hovered: Option<String>,
    pub delete_armed: Option<String>,
    typing: HashMap<String, HashMap<String, Instant>>,
    typing_sent: Option<Instant>,
    pub unread: HashMap<String, u32>,
    pub picker: Option<Picker>,
    pub picker_anim: f32,
    picker_at: (f32, f32),
    /// The caret (and selection start) of the field an `Into` picker types into.
    emoji_return: (usize, Option<usize>),
    pub emoji_query: String,
    emoji_scroll: UniformListScrollHandle,
    pub emoji_hover: Option<&'static str>,
    /// Where the emoji grid is, to tell which emoji of a row the mouse is on.
    emoji_grid: Rc<Cell<Bounds<Pixels>>>,
    pub gif_query: String,
    gif_results: Option<Result<Vec<GifResult>, String>>,
    gif_loading: bool,
    gif_shown: Option<String>,
    gif_typed: Instant,
    /// With an empty search, the GIF picker shows the favorites instead of trending.
    pub gif_favorites: bool,
    gif_favorites_scroll: UniformListScrollHandle,
    /// Rows of favorites laid out in the last frame, so only those GIFs download.
    gif_favorite_rows: std::ops::Range<usize>,
    images: HashMap<String, CachedImage>,
    /// Images being fetched, with how they will be decoded.
    image_loading: HashMap<String, (u64, usize, u32)>,
    image_failed: HashSet<String>,
    /// Chat pictures freed from `images`: decoding them again takes no download, so
    /// they are asked for a screen ahead (see `watch_image`).
    image_dropped: HashSet<String>,
    /// When the frame being drawn began, to tell what the last one painted.
    frame_began: Instant,
    pub composer: Rc<Cell<Bounds<Pixels>>>,
    pub suggest: usize,
    /// In a group: a stream channel's stage is open instead of a text channel.
    pub stage_view: bool,
    /// In a private conversation with someone live: the viewer let the stage cover
    /// the chat. Only on this side; the other person keeps their own layout.
    pub dm_hidden: bool,
    /// 0 → 1 while the stage grows over the chat.
    pub dm_hidden_anim: f32,
    /// `dm_chat_hidden()` at the last frame, so the chat's unread and keyboard follow.
    dm_hidden_was: bool,
    /// Per group, the text and the stream channel opened last.
    pub text_channel: HashMap<String, String>,
    pub stream_channel: HashMap<String, String>,
    seq: u64,
    /// Text selected in a message, and whether the mouse is still selecting.
    pub selection: Option<crate::ui::message_text::TextSelection>,
    pub selecting: bool,
    /// Where each message's text was laid out last, to find the letter under the mouse.
    pub text_layouts: std::cell::RefCell<HashMap<String, gpui::TextLayout>>,
    looks: std::cell::RefCell<MessageLooks>,
    /// Row heights of the open chat and what the list built last, so only the rows on
    /// screen and around it are built (see `message_list`).
    list: std::cell::RefCell<ListMemory>,
    /// The link under the mouse: its message and its place among the message's links.
    pub hovered_link: Option<(String, usize)>,
    /// The menu of a right click on a message.
    pub menu: Option<crate::ui::message_text::MessageMenu>,
    pub menu_anim: f32,
    /// Link previews by link (`None`: nothing to show), the ones being fetched, and
    /// the videos playing in them, by video address.
    pub embeds: HashMap<String, Option<sealscreen_cloud::embed::Embed>>,
    pub embeds_loading: HashSet<String>,
    pub videos: HashMap<String, crate::ui::video::VideoPlayer>,
    /// The GIF picker was opened from the profile editor: the GIF goes there.
    pub gif_for: Option<GifFor>,
    /// Pictures attached in the composer.
    pub attachments: Vec<crate::ui::attach::Attachment>,
    /// Messages whose old picture (past the newest of their chat) someone asked to see.
    pub unlocked: HashSet<String>,
    /// Chat pictures on screen and GIFs near it in the last frame, by key: only those
    /// are downloaded, and they stay (see `watch_image`).
    pub on_screen: Rc<std::cell::RefCell<HashSet<String>>>,
    /// Pictures seen on screen waiting for a free download.
    waiting: HashSet<String>,
    /// Files are being dragged over the chat.
    pub dropping: bool,
    /// The chat's scrollbar is being dragged: where the mouse and the scroll were when
    /// it was pressed.
    pub scrollbar_drag: Option<(f32, f32)>,
    pub replying: Option<Replying>,
    /// Unread messages that mention you or reply to you with a ping, by chat.
    pub mentions: HashMap<String, u32>,
    /// A reply's original being looked for in older pages: (chat, message).
    jump: Option<(String, String)>,
    /// The message to scroll to in the next frame, where the list knows its place.
    scroll_to: std::cell::RefCell<Option<String>>,
    /// The message jumped to, lit for a moment.
    pub flash: Option<(String, Instant)>,
}

impl Default for ChatState {
    fn default() -> Self {
        Self {
            rooms: HashMap::new(),
            draft: String::new(),
            drafts: HashMap::new(),
            draft_room: None,
            scroll: ScrollHandle::new(),
            stick: true,
            keep_from_bottom: None,
            editing: None,
            edit_backup: None,
            hovered: None,
            delete_armed: None,
            typing: HashMap::new(),
            typing_sent: None,
            unread: HashMap::new(),
            picker: None,
            picker_anim: 0.,
            picker_at: (0., 0.),
            emoji_return: (0, None),
            emoji_query: String::new(),
            emoji_scroll: UniformListScrollHandle::new(),
            emoji_hover: None,
            emoji_grid: Rc::default(),
            gif_query: String::new(),
            gif_results: None,
            gif_loading: false,
            gif_shown: None,
            gif_typed: Instant::now(),
            gif_favorites: false,
            gif_favorites_scroll: UniformListScrollHandle::new(),
            gif_favorite_rows: 0..0,
            images: HashMap::new(),
            image_loading: HashMap::new(),
            image_failed: HashSet::new(),
            image_dropped: HashSet::new(),
            frame_began: Instant::now(),
            composer: Rc::default(),
            suggest: 0,
            stage_view: false,
            dm_hidden: false,
            dm_hidden_anim: 0.,
            dm_hidden_was: false,
            text_channel: HashMap::new(),
            stream_channel: HashMap::new(),
            seq: 0,
            selection: None,
            selecting: false,
            text_layouts: Default::default(),
            looks: Default::default(),
            list: Default::default(),
            hovered_link: None,
            menu: None,
            menu_anim: 0.,
            embeds: HashMap::new(),
            embeds_loading: HashSet::new(),
            videos: HashMap::new(),
            gif_for: None,
            attachments: Vec::new(),
            unlocked: HashSet::new(),
            on_screen: Default::default(),
            waiting: HashSet::new(),
            dropping: false,
            scrollbar_drag: None,
            replying: None,
            mentions: HashMap::new(),
            jump: None,
            scroll_to: Default::default(),
            flash: None,
        }
    }
}

impl ChatState {
    /// Downloaded GIFs, so they can be freed from the window.
    pub fn into_images(self) -> Vec<Arc<RenderImage>> {
        self.images.into_values().map(|cached| cached.image).collect()
    }

    /// (kind, bytes, count) of the decoded chat images and video frames, for
    /// `TELINHA_STATS`.
    pub fn image_memory(&self) -> [(&'static str, usize, usize); 5] {
        let mut kinds = [("chat_gifs", 0, 0), ("chat_pictures", 0, 0), ("embeds", 0, 0), ("picker", 0, 0), ("video", 0, 0)];
        for (url, cached) in &self.images {
            let kind = if cached.tier == PICKER_TIER {
                3
            } else if crate::ui::attach::is_key(url) {
                1
            } else if cached.tier == GIF_TIER {
                0
            } else {
                2
            };
            kinds[kind].1 += cached.bytes;
            kinds[kind].2 += 1;
        }
        for frame in self.videos.values().filter_map(|player| player.frame.as_ref()) {
            kinds[4].1 += crate::assets::image_bytes(frame);
            kinds[4].2 += 1;
        }
        kinds
    }
}

// ------------------------------------------------------------------ time

/// Local calendar time of a Unix time in milliseconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LocalTime {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

pub fn local_time(ms: i64) -> LocalTime {
    use windows::Win32::{Foundation::SYSTEMTIME, System::Time::SystemTimeToTzSpecificLocalTime};
    let (year, month, day) = civil(ms.div_euclid(86_400_000));
    let of_day = ms.rem_euclid(86_400_000);
    let utc = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDayOfWeek: 0,
        wDay: day as u16,
        wHour: (of_day / 3_600_000) as u16,
        wMinute: (of_day / 60_000 % 60) as u16,
        wSecond: (of_day / 1000 % 60) as u16,
        wMilliseconds: 0,
    };
    let mut local = utc;
    // Uses the Windows time zone (with its daylight saving rules for that date).
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut local) }.is_err() {
        local = utc;
    }
    LocalTime {
        year: i64::from(local.wYear),
        month: u32::from(local.wMonth),
        day: u32::from(local.wDay),
        hour: u32::from(local.wHour),
        minute: u32::from(local.wMinute),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn same_day(a: LocalTime, b: LocalTime) -> bool {
    (a.year, a.month, a.day) == (b.year, b.month, b.day)
}

/// "Hoje às 14:03", "Ontem às 22:10" or "28/09/2026 14:03".
fn stamp(t: LocalTime, today: LocalTime, yesterday: LocalTime) -> String {
    let clock = clock(t);
    if same_day(t, today) {
        format!("Hoje às {clock}")
    } else if same_day(t, yesterday) {
        format!("Ontem às {clock}")
    } else {
        format!("{:02}/{:02}/{} {clock}", t.day, t.month, t.year)
    }
}

fn clock(t: LocalTime) -> String {
    format!("{:02}:{:02}", t.hour, t.minute)
}

/// "28 de setembro de 2026", for the line between days.
fn long_date(t: LocalTime) -> String {
    const MONTHS: [&str; 12] = [
        "janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto",
        "setembro", "outubro", "novembro", "dezembro",
    ];
    format!("{} de {} de {}", t.day, MONTHS[(t.month - 1) as usize], t.year)
}

/// What a loaded message shows that takes work to find, made once for it (see
/// `message_look`): its text with the mentions spelled out, its links, its local
/// times and its element ids.
pub(crate) struct MessageLook {
    /// The content it was made from: an edit makes it anew.
    content: String,
    /// Tells this look from the ones before it: a row laid out with another look may
    /// have another height.
    serial: u64,
    pub text: SharedString,
    pub links: Vec<Link>,
    pub mentions: Vec<Mention>,
    /// The links that get previews (see `embeds_view`).
    previews: Vec<String>,
    jumbo: bool,
    /// Its local calendar day, for the lines between days.
    day: (i64, u32, u32),
    date: SharedString,
    stamp: SharedString,
    clock: SharedString,
    row_id: SharedString,
    name_id: SharedString,
    avatar_id: SharedString,
    reply_id: SharedString,
    pub text_id: SharedString,
    pub text_area_id: SharedString,
}

/// The looks of the open chat's messages, and what they were made with: another chat,
/// other names for its mentions or another day ("Hoje" becomes "Ontem" at midnight)
/// starts them anew.
#[derive(Default)]
struct MessageLooks {
    room: String,
    /// See `mention_names`.
    names: u64,
    /// Today and yesterday, local.
    days: Option<(LocalTime, LocalTime)>,
    looks: HashMap<String, Rc<MessageLook>>,
}

/// A row's height as laid out, and what for: its `row_key` and the list's width.
struct Measured {
    height: f32,
    key: u64,
    width: f32,
}

/// What the message list built in the last frame: its children, and its messages with
/// the keys and the heights it gave them.
struct LastList {
    children: Vec<virtual_list::Child>,
    ids: Vec<String>,
    keys: Vec<u64>,
    heights: Vec<f32>,
}

/// The open chat's row heights, by message, and what the list built last.
#[derive(Default)]
struct ListMemory {
    room: String,
    heights: HashMap<String, Measured>,
    last: Option<LastList>,
}

/// "Ana está digitando…" for up to three people.
pub fn typing_line(names: &[String]) -> Option<String> {
    Some(match names {
        [] => return None,
        [a] => format!("{a} está digitando…"),
        [a, b] => format!("{a} e {b} estão digitando…"),
        [a, b, c] => format!("{a}, {b} e {c} estão digitando…"),
        _ => "Várias pessoas estão digitando…".into(),
    })
}

fn reaction_line(names: &[String], emoji: &str) -> String {
    match names {
        [] => String::new(),
        [a] => format!("{a} reagiu com {emoji}"),
        [rest @ .., last] if rest.len() < 4 => format!("{} e {last} reagiram com {emoji}", rest.join(", ")),
        _ => format!("{} pessoas reagiram com {emoji}", names.len()),
    }
}

/// Stars `gif` (first in the list) or unstars it if it is there, matched by URL like
/// the same GIF from search and from a message. Returns whether it is now a favorite,
/// or None when the list is full.
fn toggle_favorite(favorites: &mut Vec<GifResult>, gif: GifResult) -> Option<bool> {
    if let Some(i) = favorites.iter().position(|g| g.url == gif.url) {
        favorites.remove(i);
        return Some(false);
    }
    if favorites.len() >= MAX_FAVORITE_GIFS {
        return None;
    }
    favorites.insert(0, gif);
    Some(true)
}

/// Emoji picker rows: a category title or up to `EMOJIS_PER_ROW` emojis.
enum Row {
    Title(String),
    Emojis(Vec<&'static str>),
}

fn emoji_rows(query: &str, recent: &[String]) -> (Vec<Row>, Vec<usize>) {
    let mut rows = Vec::new();
    let mut starts = Vec::new();
    let push = |rows: &mut Vec<Row>, starts: &mut Vec<usize>, title: String, glyphs: Vec<&'static str>| {
        if glyphs.is_empty() {
            return;
        }
        starts.push(rows.len());
        rows.push(Row::Title(title));
        for chunk in glyphs.chunks(EMOJIS_PER_ROW) {
            rows.push(Row::Emojis(chunk.to_vec()));
        }
    };
    if !query.trim().is_empty() {
        let found: Vec<_> = emoji::search(query, 270).iter().map(|e| e.glyph).collect();
        push(&mut rows, &mut starts, format!("RESULTADOS — {}", found.len()), found);
        return (rows, Vec::new());
    }
    let recent: Vec<&'static str> = recent
        .iter()
        .filter_map(|g| emoji::find(g).map(|e| e.glyph))
        .collect();
    let has_recent = !recent.is_empty();
    push(&mut rows, &mut starts, "USADOS RECENTEMENTE".into(), recent);
    if !has_recent {
        starts.push(0);
    }
    for (index, (label, _)) in CATEGORIES.iter().enumerate() {
        let glyphs = emoji::all()
            .iter()
            .filter(|e| usize::from(e.category) == index)
            .map(|e| e.glyph)
            .collect();
        push(&mut rows, &mut starts, label.to_uppercase(), glyphs);
    }
    (rows, starts)
}

impl SealScreenApp {
    // ------------------------------------------------------------ state

    /// The chat on screen, if any (see `chat_key`).
    pub(crate) fn chat_room(&self) -> Option<&str> {
        let group = self.selected.as_ref()?;
        if (!group.is_dm() && self.chat.stage_view) || self.dm_chat_hidden() {
            return None;
        }
        self.chat.draft_room.as_deref()
    }

    /// The open group's text channel chat, whether or not the stage is up.
    pub(crate) fn text_chat_room(&self) -> Option<&str> {
        self.chat.draft_room.as_deref()
    }

    /// The chat drawn under the stage: `chat_room`, or a private conversation's chat
    /// while the stage is still sliding over it.
    pub(crate) fn drawn_chat_room(&self) -> Option<&str> {
        self.chat_room()
            .or_else(|| self.dm_chat_hidden().then(|| self.chat.draft_room.as_deref()).flatten())
    }

    /// The open private conversation has its stage up: someone there is live.
    pub(crate) fn dm_live(&self) -> bool {
        self.selected.as_ref().is_some_and(|group| {
            group.is_dm()
                && (!self.streams.is_empty()
                    || (self.stream_stop.is_some() && self.sharing_group.as_deref() == Some(group.id.as_str())))
        })
    }

    /// The stage of the open private conversation covers its chat.
    pub(crate) fn dm_chat_hidden(&self) -> bool {
        self.chat.dm_hidden && self.dm_live()
    }

    /// Lets the stage of a private conversation cover its chat, or gives the chat
    /// back. The choice sticks for the next streams, until it is switched back.
    pub(crate) fn toggle_dm_chat(&mut self) {
        self.chat.dm_hidden = !self.chat.dm_hidden;
        self.chat.picker = None;
        self.chat.stick = true;
        self.follow_dm_chat();
    }

    /// The chat of a private conversation went under the stage or came back (also
    /// when a stream starts or ends): its unread count and the keyboard follow.
    fn follow_dm_chat(&mut self) {
        let hidden = self.dm_chat_hidden();
        if hidden == std::mem::replace(&mut self.chat.dm_hidden_was, hidden) {
            return;
        }
        if hidden {
            if self.active_field == Field::Chat {
                self.set_field(self.idle_field());
            }
        } else {
            self.sync_chat_room();
            if self.active_field == Field::Search || !self.field_visible(self.active_field) {
                self.set_field(self.idle_field());
            }
        }
    }

    /// Where typing should go when nothing else asked for the keyboard.
    pub(crate) fn idle_field(&self) -> Field {
        if self.chat_room().is_some() && self.chat_writable() {
            Field::Chat
        } else if self.home
            && self.selected.is_none()
            && self.friends_tab == crate::ui::friends::FriendsTab::Add
        {
            Field::AddFriend
        } else {
            Field::Search
        }
    }

    /// Called whenever the open room or channel changes: swaps drafts, loads history
    /// and gives the keyboard to the composer.
    pub(crate) fn chat_room_changed(&mut self) {
        self.sync_chat_room();
        self.set_field(self.idle_field());
    }

    /// Follows the open chat (drafts, history, unread); true when it changed.
    pub(crate) fn sync_chat_room(&mut self) -> bool {
        let room = self.open_chat_key();
        let changed = self.chat.draft_room != room;
        if changed {
            if let Some(old) = self.chat.draft_room.take() {
                let draft = std::mem::take(&mut self.chat.draft);
                if !draft.trim().is_empty() {
                    self.chat.drafts.insert(old, draft);
                }
            }
            self.chat.draft = room
                .as_ref()
                .and_then(|r| self.chat.drafts.remove(r))
                .unwrap_or_default();
            self.chat.draft_room = room.clone();
            self.chat.editing = None;
            self.chat.picker = None;
            self.chat.hovered = None;
            self.chat.delete_armed = None;
            self.chat.stick = true;
            self.chat.keep_from_bottom = None;
            self.chat.selection = None;
            self.chat.selecting = false;
            self.chat.hovered_link = None;
            self.chat.menu = None;
            self.chat.text_layouts.borrow_mut().clear();
            self.chat.replying = None;
            self.chat.jump = None;
            self.chat.flash = None;
            self.stop_videos();
        }
        if let Some(room) = self.chat_room().map(str::to_string) {
            // Seen only with the window in front (it is marked read when it comes back).
            if self.window_active {
                self.mark_read(&room);
            }
            if !self.chat.rooms.get(&room).is_some_and(|c| c.loaded || c.loading) {
                self.load_chat(room, false);
            }
        }
        changed
    }

    pub(crate) fn show_stage(&mut self, stage: bool) {
        if self.chat.stage_view != stage {
            self.chat.stage_view = stage;
            self.chat.picker = None;
            self.chat.stick = true;
            self.chat_room_changed();
        }
    }

    pub(crate) fn load_chat(&mut self, room: String, older: bool) {
        let chat = self.chat.rooms.entry(room.clone()).or_default();
        if chat.loading {
            return;
        }
        chat.loading = true;
        let before = older
            .then(|| chat.messages.first().map(|m| (m.created_at, m.id.clone())))
            .flatten();
        if older && before.is_none() {
            chat.loading = false;
            return;
        }
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = api
                .messages(&room, before.as_ref().map(|(t, id)| (*t, id.as_str())))
                .map_err(|e| e.to_string());
            let _ = tx.send(Message::ChatPage(room, older, result));
        });
    }

    pub(crate) fn chat_page(&mut self, room: String, older: bool, result: Result<MessagePage, String>) {
        let viewing = self.chat_room() == Some(room.as_str());
        if older && viewing {
            let (max, offset) = (self.chat.scroll.max_offset().height, self.chat.scroll.offset().y);
            self.chat.keep_from_bottom = Some((f32::from(max), f32::from(max + offset), Instant::now()));
        }
        let chat = self.chat.rooms.entry(room.clone()).or_default();
        chat.loading = false;
        match result {
            Ok(page) => {
                chat.has_more = page.has_more;
                chat.loaded = true;
                chat.total = page.total;
                chat.limit = if page.limit > 0 { page.limit } else { MESSAGE_LIMIT };
                if older {
                    let mut messages = page.messages;
                    messages.retain(|m| !chat.messages.iter().any(|o| o.id == m.id));
                    messages.append(&mut chat.messages);
                    chat.messages = messages;
                } else {
                    chat.messages = page.messages;
                }
                let authors: Vec<_> = chat
                    .messages
                    .iter()
                    .flat_map(|m| m.author.iter().chain(m.reply.as_ref().and_then(|r| r.author.as_ref())))
                    .map(|a| (a.id.clone(), a.avatar_version))
                    .collect();
                for (id, version) in authors {
                    self.request_avatar(id, version);
                }
                // Still looking for a reply's original: it came in this page, or the
                // next older one may have it.
                if let Some((jump_room, id)) = self.chat.jump.clone().filter(|(jump_room, _)| *jump_room == room) {
                    let chat = &self.chat.rooms[&jump_room];
                    if chat.messages.iter().any(|m| m.id == id) {
                        self.chat.jump = None;
                        self.chat.keep_from_bottom = None;
                        self.jump_to_message(id);
                    } else if chat.has_more {
                        self.load_chat(jump_room, true);
                    } else {
                        self.chat.jump = None;
                        self.toast(ToastKind::Info, "A mensagem original não está mais no histórico.");
                    }
                }
            }
            Err(error) => {
                self.chat.jump = None;
                self.chat.keep_from_bottom = None;
                if viewing {
                    self.toast(ToastKind::Error, format!("Não foi possível carregar as mensagens: {error}"));
                }
            }
        }
    }

    pub(crate) fn next_nonce(&mut self) -> String {
        self.chat.seq += 1;
        format!("{}-{}", now_ms(), self.chat.seq)
    }

    pub(crate) fn send_chat(&mut self) {
        let Some(room) = self.chat_room().map(str::to_string).filter(|_| self.chat_writable()) else { return };
        let text = mentions::encode(&emoji::replace_shortcodes(self.chat.draft.trim()), &self.chat_people());
        if text.chars().count() > MAX_MESSAGE {
            self.toast(ToastKind::Error, format!("A mensagem pode ter até {MAX_MESSAGE} caracteres."));
            return;
        }
        if let Some(id) = self.chat.editing.take() {
            let original = self
                .chat
                .rooms
                .get(&room)
                .and_then(|c| c.messages.iter().find(|m| m.id == id));
            let has_gif = original.is_some_and(|m| m.gif.is_some());
            if text.is_empty() && !has_gif {
                // Emptying a message deletes it, like on Discord.
                self.delete_chat_message(room, id);
            } else if original.is_some_and(|m| m.content != text) {
                if let Some(message) = self.chat.rooms.get_mut(&room).and_then(|c| c.messages.iter_mut().find(|m| m.id == id)) {
                    message.content = text.clone();
                    message.edited_at = Some(now_ms());
                }
                self.chat_job(move |api| api.edit_message(&room, &id, &text));
            }
            self.chat.draft = self.chat.edit_backup.take().unwrap_or_default();
            self.set_field(Field::Chat);
            return;
        }
        if !self.chat.attachments.is_empty() {
            self.send_pictures(room, text);
            return;
        }
        if text.is_empty() {
            return;
        }
        let reply = self.take_reply(&room);
        let nonce = self.next_nonce();
        self.chat.rooms.entry(room.clone()).or_default().pending.push(Pending {
            nonce: nonce.clone(),
            content: text.clone(),
            gif: None,
            failed: None,
            reply_to: reply.as_ref().map(|(id, _)| id.clone()),
            picture: None,
        });
        self.chat.draft.clear();
        self.chat.stick = true;
        self.chat.typing_sent = None;
        self.set_field(Field::Chat);
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let reply = reply.as_ref().map(|(id, ping)| (id.as_str(), *ping));
            let result = api.send_message(&room, &text, None, &nonce, reply).map_err(|e| e.to_string());
            let _ = tx.send(Message::ChatSent(room, nonce, result));
        });
    }

    pub(crate) fn send_gif(&mut self, gif: GifResult) {
        let Some(room) = self.chat_room().map(str::to_string).filter(|_| self.chat_writable()) else { return };
        let reply = self.take_reply(&room);
        let nonce = self.next_nonce();
        self.chat.rooms.entry(room.clone()).or_default().pending.push(Pending {
            nonce: nonce.clone(),
            content: String::new(),
            gif: Some(gif.chat_gif()),
            failed: None,
            reply_to: reply.as_ref().map(|(id, _)| id.clone()),
            picture: None,
        });
        self.chat.picker = None;
        self.chat.stick = true;
        self.set_field(Field::Chat);
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let reply = reply.as_ref().map(|(id, ping)| (id.as_str(), *ping));
            let result = api.send_message(&room, "", Some(&gif), &nonce, reply).map_err(|e| e.to_string());
            let _ = tx.send(Message::ChatSent(room, nonce, result));
        });
    }

    /// The reply being written in `room`, which the message about to go out takes.
    pub(crate) fn take_reply(&mut self, room: &str) -> Option<(String, bool)> {
        self.chat
            .replying
            .take()
            .filter(|reply| reply.room == room)
            .map(|reply| (reply.message, reply.ping))
    }

    /// Answers `id` from the composer (hover button, right-click menu).
    pub(crate) fn start_reply(&mut self, id: String) {
        let Some(room) = self.chat_room().map(str::to_string).filter(|_| self.chat_writable()) else { return };
        let Some(message) = self.chat_message(&room, &id) else { return };
        // Answering yourself pings no one, like on Discord.
        let ping = self.me() != Some(message.author_id.as_str());
        self.cancel_edit();
        self.chat.replying = Some(Replying { room, message: id, ping });
        self.chat.picker = None;
        self.set_field(Field::Chat);
    }

    pub(crate) fn cancel_reply(&mut self) {
        if self.chat.replying.take().is_some() {
            self.set_field(Field::Chat);
        }
    }

    /// Brings `id` into view and lights it up; older pages are loaded until it shows up.
    pub(crate) fn jump_to_message(&mut self, id: String) {
        let Some(room) = self.chat_room().map(str::to_string) else { return };
        let Some(chat) = self.chat.rooms.get(&room) else { return };
        if chat.messages.iter().any(|m| m.id == id) {
            self.chat.stick = false;
            self.chat.flash = Some((id.clone(), Instant::now()));
            *self.chat.scroll_to.borrow_mut() = Some(id);
        } else if chat.has_more {
            self.chat.jump = Some((room.clone(), id));
            self.load_chat(room, true);
        } else {
            self.toast(ToastKind::Info, "A mensagem original não está mais no histórico.");
        }
    }

    /// Who can be mentioned in the open chat: the group's members (or the friend of a
    /// private conversation), you aside.
    pub(crate) fn chat_people(&self) -> Vec<Person> {
        let me = self.me().unwrap_or_default();
        self.selected
            .iter()
            .flat_map(|group| &group.members)
            .filter(|member| member.id != me)
            .map(|member| Person {
                id: member.id.clone(),
                name: member.display_name.clone(),
                username: member.username.clone(),
            })
            .collect()
    }

    /// People for the `@name` being typed before the caret.
    pub(crate) fn mention_suggestions(&self) -> Vec<Person> {
        if self.active_field != Field::Chat || self.chat_room().is_none() {
            return Vec::new();
        }
        let before: String = self.chat.draft.chars().take(self.caret).collect();
        let Some(partial) = mentions::typed(&before) else { return Vec::new() };
        let people = self.chat_people();
        mentions::matching(&people, partial, MENTION_SUGGESTIONS).into_iter().cloned().collect()
    }

    /// Replaces the `@partial` before the caret with the chosen person's name.
    pub(crate) fn complete_mention(&mut self, person: &Person) {
        let before: String = self.chat.draft.chars().take(self.caret).collect();
        let Some(partial) = mentions::typed(&before) else { return };
        let remove = partial.chars().count() + 1;
        self.sel_anchor = Some(self.caret - remove);
        self.insert_text(&format!("@{} ", person.name));
        self.chat.suggest = 0;
    }

    pub(crate) fn chat_sent(&mut self, room: String, nonce: String, result: Result<ChatMessage, String>) {
        let chat = self.chat.rooms.entry(room).or_default();
        match result {
            Ok(message) => {
                chat.pending.retain(|p| p.nonce != nonce);
                if !chat.messages.iter().any(|m| m.id == message.id) {
                    chat.messages.push(message);
                }
            }
            Err(error) => {
                if let Some(pending) = chat.pending.iter_mut().find(|p| p.nonce == nonce) {
                    pending.failed = Some(crate::ui::friends::friendly(error));
                }
            }
        }
    }

    fn chat_job(&mut self, job: impl FnOnce(&sealscreen_cloud::Api) -> anyhow::Result<()> + Send + 'static) {
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            if let Err(error) = job(&api) {
                let _ = tx.send(Message::ChatFailed(crate::ui::friends::friendly(error.to_string())));
            }
        });
    }

    pub(crate) fn start_edit(&mut self, id: String) {
        let Some(room) = self.chat_room() else { return };
        let Some(message) = self.chat.rooms.get(room).and_then(|c| c.messages.iter().find(|m| m.id == id)) else {
            return;
        };
        // Mentions are edited as the "@Name" they show, and sent back as ids.
        let content = self.shown_text(&message.content).text;
        if self.chat.editing.is_none() {
            self.chat.edit_backup = Some(std::mem::take(&mut self.chat.draft));
        }
        self.chat.draft = content;
        self.chat.editing = Some(id);
        self.chat.replying = None;
        self.chat.picker = None;
        self.set_field(Field::Chat);
    }

    pub(crate) fn cancel_edit(&mut self) {
        if self.chat.editing.take().is_some() {
            self.chat.draft = self.chat.edit_backup.take().unwrap_or_default();
            self.set_field(Field::Chat);
        }
    }

    /// Up arrow in an empty composer edits your last message.
    pub(crate) fn edit_last_message(&mut self) -> bool {
        let Some(room) = self.chat_room() else { return false };
        let me = self.me().unwrap_or_default();
        let last = self
            .chat
            .rooms
            .get(room)
            .and_then(|c| c.messages.iter().rev().find(|m| m.author_id == me && !m.content.is_empty()))
            .map(|m| m.id.clone());
        match last {
            Some(id) => {
                self.start_edit(id);
                true
            }
            None => false,
        }
    }

    pub(crate) fn delete_chat_message(&mut self, room: String, id: String) {
        if let Some(chat) = self.chat.rooms.get_mut(&room) {
            chat.messages.retain(|m| m.id != id);
        }
        self.chat.delete_armed = None;
        self.chat_job(move |api| api.delete_message(&room, &id));
    }

    pub(crate) fn toggle_reaction(&mut self, id: String, glyph: String) {
        let Some(room) = self.chat_room().map(str::to_string) else { return };
        let me = self.me().unwrap_or_default().to_string();
        let Some(message) = self
            .chat
            .rooms
            .get_mut(&room)
            .and_then(|c| c.messages.iter_mut().find(|m| m.id == id))
        else {
            return;
        };
        let add = !message
            .reactions
            .iter()
            .any(|r| r.emoji == glyph && r.users.contains(&me));
        match message.reactions.iter_mut().find(|r| r.emoji == glyph) {
            Some(reaction) if add => reaction.users.push(me),
            Some(reaction) => reaction.users.retain(|u| *u != me),
            None if add => message.reactions.push(Reaction {
                emoji: glyph.clone(),
                users: vec![me],
            }),
            None => {}
        }
        message.reactions.retain(|r| !r.users.is_empty());
        self.chat_job(move |api| api.react(&room, &id, &glyph, add));
    }

    /// Lets the room know you are typing, at most every few seconds.
    pub(crate) fn note_typing(&mut self) {
        let Some(room) = self.chat_room().map(str::to_string).filter(|_| self.chat_writable()) else { return };
        if self.chat.draft.trim().is_empty() || self.chat.editing.is_some() {
            return;
        }
        if self.chat.typing_sent.is_some_and(|t| t.elapsed() < TYPING_EVERY) {
            return;
        }
        self.chat.typing_sent = Some(Instant::now());
        self.chat_job(move |api| api.typing(&room));
    }

    /// Chat part of a room event. Returns `None` when the event was not a chat one,
    /// otherwise whether it changed what is drawn.
    pub(crate) fn chat_event(&mut self, group_id: &str, event: &RoomEvent) -> Option<bool> {
        let me = self.me().unwrap_or_default().to_string();
        // Group chat events name their text channel.
        let key = match &event.channel_id {
            Some(channel) => format!("{group_id}/{channel}"),
            None => group_id.to_string(),
        };
        let room = key.as_str();
        match event.kind.as_str() {
            "message.created" => {
                let Some(message) = event.message.clone() else { return Some(true) };
                if let Some(typing) = self.chat.typing.get_mut(room) {
                    typing.remove(&message.author_id);
                }
                if let Some(author) = &message.author {
                    self.request_avatar(author.id.clone(), author.avatar_version);
                }
                if message.author_id != me {
                    self.message_alert(room, &message);
                }
                if let Some(chat) = self.chat.rooms.get_mut(room).filter(|c| c.loaded) {
                    if let Some(nonce) = &message.nonce {
                        chat.pending.retain(|p| &p.nonce != nonce);
                    }
                    // Past the limit the server deleted the oldest ones.
                    chat.messages.retain(|m| !event.trimmed.contains(&m.id));
                    chat.total = event.total.unwrap_or(chat.total + 1);
                    if !chat.messages.iter().any(|m| m.id == message.id) {
                        chat.messages.push(message);
                    }
                }
            }
            "message.updated" => {
                if let (Some(message), Some(chat)) = (event.message.clone(), self.chat.rooms.get_mut(room)) {
                    if let Some(old) = chat.messages.iter_mut().find(|m| m.id == message.id) {
                        *old = message;
                    }
                }
            }
            "message.deleted" => {
                if let (Some(id), Some(chat)) = (&event.message_id, self.chat.rooms.get_mut(room)) {
                    chat.messages.retain(|m| &m.id != id);
                    chat.total = event.total.unwrap_or(chat.total.saturating_sub(1));
                    // Replies to it now say the original is gone.
                    for reply in chat.messages.iter_mut().filter(|m| m.reply_to.as_ref() == Some(id)) {
                        reply.reply = None;
                    }
                }
                if self.chat.editing.as_ref() == event.message_id.as_ref() {
                    self.cancel_edit();
                }
                if self.chat.replying.as_ref().map(|r| &r.message) == event.message_id.as_ref() {
                    self.cancel_reply();
                }
            }
            "reactions.updated" => {
                if let (Some(id), Some(chat)) = (&event.message_id, self.chat.rooms.get_mut(room)) {
                    if let Some(message) = chat.messages.iter_mut().find(|m| &m.id == id) {
                        message.reactions = event.reactions.clone().unwrap_or_default();
                    }
                }
            }
            "typing" => {
                if let Some(user) = event.user_id.clone().filter(|u| *u != me) {
                    self.chat
                        .typing
                        .entry(room.to_string())
                        .or_default()
                        .insert(user, Instant::now());
                }
                // Only the chat on screen shows who is typing.
                return Some(self.drawn_chat_room() == Some(room));
            }
            _ => return None,
        }
        Some(true)
    }

    /// Unread messages in private conversations, for the Home badge.
    pub(crate) fn dm_unread(&self, room: &str) -> u32 {
        self.chat.unread.get(room).copied().unwrap_or(0)
    }

    /// Scroll following, older-page anchoring and GIF search debounce; once per frame.
    pub(crate) fn tick_chat(&mut self, dt: f32) {
        let target = if self.chat.picker.is_some() { 1. } else { 0. };
        crate::ui::anim::approach(&mut self.chat.picker_anim, target, 18., dt, self.settings.motion_speed());
        let menu = if self.chat.menu.is_some() { 1. } else { 0. };
        crate::ui::anim::approach(&mut self.chat.menu_anim, menu, 20., dt, self.settings.motion_speed());
        self.follow_dm_chat();
        // A stage that appears (a stream starting) is already where the viewer left it.
        let cover = if self.chat.dm_hidden { 1. } else { 0. };
        if self.dm_live() {
            crate::ui::anim::approach(&mut self.chat.dm_hidden_anim, cover, 14., dt, self.settings.motion_speed());
        } else {
            self.chat.dm_hidden_anim = cover;
        }
        let scroll = &self.chat.scroll;
        let (max, offset) = (f32::from(scroll.max_offset().height), -f32::from(scroll.offset().y));
        if let Some((old_max, from_bottom, since)) = self.chat.keep_from_bottom {
            if (max - old_max).abs() > 0.5 {
                scroll.set_offset(point(px(0.), px(-(max - from_bottom).max(0.))));
                self.chat.keep_from_bottom = None;
            } else if since.elapsed() < Duration::from_secs(1) {
                // The older page is laid out in the coming frame.
                crate::ui::anim::animating();
            } else {
                // It added nothing to lay out.
                self.chat.keep_from_bottom = None;
            }
        } else if offset < max - 1. && scroll.is_gliding() {
            // Scrolled up by the middle button or a glide: stop following new messages.
            self.chat.stick = false;
        } else if offset >= max - 1. && !scroll.is_gliding() {
            // Back at the very bottom (scrolling up by a pixel must not snap back, nor a
            // wheel scroll that has not glided away from it yet).
            self.chat.stick = true;
        }
        if self.chat.stick && self.chat.keep_from_bottom.is_none() {
            scroll.scroll_to_bottom();
        }
        match self.chat.flash {
            Some((_, at)) if at.elapsed() < FLASH => crate::ui::anim::animating(),
            Some(_) => self.chat.flash = None,
            None => {}
        }
        for typing in self.chat.typing.values_mut() {
            typing.retain(|_, at| at.elapsed() < TYPING_SHOWN);
        }
        // Only the chat on screen shows who is typing: a name there goes when it expires.
        let shown = self.drawn_chat_room().and_then(|room| self.chat.typing.get(room));
        if let Some(first) = shown.and_then(|typing| typing.values().min()) {
            crate::ui::anim::redraw_at(*first + TYPING_SHOWN);
        }
        if self.chat.picker == Some(Picker::Gif)
            && !self.chat.gif_loading
            && self.chat.gif_shown.as_deref() != Some(self.chat.gif_query.trim())
        {
            let due = self.chat.gif_typed + GIF_SEARCH_PAUSE;
            if Instant::now() >= due {
                self.search_gifs();
            } else {
                crate::ui::anim::redraw_at(due);
            }
        }
    }

    pub(crate) fn open_chat_picker(&mut self, picker: Picker, x: f32, y: f32) {
        if self.chat.picker.as_ref() == Some(&picker) {
            self.close_chat_picker();
            return;
        }
        self.chat.picker_at = (x, y);
        self.chat.picker_anim = 0.;
        self.chat.emoji_hover = None;
        match picker {
            Picker::Gif => {
                self.chat.picker = Some(picker);
                // Like Discord, the favorites come first once there are any.
                self.chat.gif_favorites = !self.settings.favorite_gifs.is_empty();
                self.set_field(Field::GifSearch);
                self.select_all();
                if !matches!(self.chat.gif_results, Some(Ok(_))) && !self.chat.gif_loading {
                    self.search_gifs();
                }
            }
            _ => {
                if let Picker::Into(field) = picker {
                    self.chat.emoji_return = if self.active_field == field {
                        (self.caret, self.sel_anchor)
                    } else {
                        (Self::char_len(self.field_value(field)), None)
                    };
                }
                self.chat.picker = Some(picker);
                self.chat.emoji_query.clear();
                self.set_field(Field::EmojiSearch);
            }
        }
    }

    /// Back to the field an `Into` picker types into, where its caret was.
    fn return_to_field(&mut self, field: Field) {
        if self.active_field != field {
            let (caret, anchor) = self.chat.emoji_return;
            let len = Self::char_len(self.field_value(field));
            self.active_field = field;
            self.caret = caret.min(len);
            self.sel_anchor = anchor.map(|a| a.min(len));
        }
    }

    pub(crate) fn close_chat_picker(&mut self) {
        if let Some(Picker::Into(field)) = self.chat.picker.take() {
            self.return_to_field(field);
            return;
        }
        self.chat.picker = None;
        if self.chat.gif_for.take().is_some() && self.profile_open {
            return;
        }
        self.set_field(self.idle_field());
    }

    /// Opens the GIF picker (Klipy) to choose the avatar's or the banner's GIF.
    pub(crate) fn open_profile_gif_picker(&mut self, target: GifFor) {
        self.chat.picker = None;
        self.open_chat_picker(Picker::Gif, 0., 0.);
        self.chat.gif_for = Some(target);
    }

    /// A GIF picked in the picker: sent in the chat, or set as the avatar or banner.
    fn pick_gif(&mut self, gif: GifResult) {
        match self.chat.gif_for {
            Some(target) => {
                self.close_chat_picker();
                self.use_profile_gif(gif.url, target);
            }
            None => self.send_gif(gif),
        }
    }

    pub(crate) fn gif_query_changed(&mut self) {
        self.chat.gif_typed = Instant::now();
    }

    fn search_gifs(&mut self) {
        let query = self.chat.gif_query.trim().to_string();
        self.chat.gif_loading = true;
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = api
                .gifs(&query, 1)
                .map(|page| page.gifs)
                .map_err(|e| crate::ui::friends::friendly(e.to_string()));
            let _ = tx.send(Message::GifResults(query, result));
        });
    }

    pub(crate) fn gif_results(&mut self, query: String, result: Result<Vec<GifResult>, String>) {
        self.chat.gif_loading = false;
        self.chat.gif_shown = Some(query);
        self.chat.gif_results = Some(result);
    }

    fn is_favorite_gif(&self, url: &str) -> bool {
        self.settings.favorite_gifs.iter().any(|g| g.url == url)
    }

    /// Stars or unstars a GIF, from the picker or from a message.
    pub(crate) fn toggle_favorite_gif(&mut self, gif: GifResult) {
        match toggle_favorite(&mut self.settings.favorite_gifs, gif) {
            Some(_) => self.settings.save(),
            None => self.toast(
                ToastKind::Error,
                format!("Você já tem {MAX_FAVORITE_GIFS} GIFs favoritos. Tire a estrela de algum para guardar outro."),
            ),
        }
    }

    /// The favorites shown in the GIF picker right now (empty search, favorites tab).
    fn showing_favorite_gifs(&self) -> bool {
        self.chat.gif_favorites && self.chat.gif_query.trim().is_empty()
    }

    /// Picks an emoji for the composer or as a reaction; remembers it as recent.
    pub(crate) fn pick_emoji(&mut self, glyph: &'static str) {
        self.settings.recent_emojis.retain(|g| g != glyph);
        self.settings.recent_emojis.insert(0, glyph.to_string());
        self.settings.recent_emojis.truncate(RECENT_EMOJIS);
        self.settings.save();
        match self.chat.picker.clone() {
            Some(Picker::Reaction(id)) => {
                self.toggle_reaction(id, glyph.to_string());
                self.close_chat_picker();
            }
            Some(Picker::Into(field)) => {
                self.return_to_field(field);
                self.insert_text(glyph);
                self.chat.emoji_return = (self.caret, None);
            }
            _ => {
                self.set_field(Field::Chat);
                self.insert_text(glyph);
            }
        }
    }

    /// `:shortcode` completions for what is being typed.
    pub(crate) fn suggestions(&self) -> Vec<&'static emoji::Emoji> {
        if self.active_field != Field::Chat || self.chat_room().is_none() {
            return Vec::new();
        }
        let before: String = self.chat.draft.chars().take(self.caret).collect();
        emoji::typed_shortcode(&before).map_or_else(Vec::new, |partial| emoji::search(partial, 8))
    }

    /// Replaces the `:partial` before the caret with the chosen emoji.
    pub(crate) fn complete_shortcode(&mut self, glyph: &'static str) {
        let before: String = self.chat.draft.chars().take(self.caret).collect();
        let Some(partial) = emoji::typed_shortcode(&before) else { return };
        let remove = partial.chars().count() + 1;
        self.sel_anchor = Some(self.caret - remove);
        self.insert_text(&format!("{glyph} "));
        self.chat.suggest = 0;
        self.settings.recent_emojis.retain(|g| g != glyph);
        self.settings.recent_emojis.insert(0, glyph.to_string());
        self.settings.recent_emojis.truncate(RECENT_EMOJIS);
    }

    // ------------------------------------------------------------ images

    /// Whether the picture `key` is downloading, waiting to, or failed: nothing to ask for.
    pub(crate) fn picture_pending(&self, key: &str) -> bool {
        self.chat.image_loading.contains_key(key) || self.chat.image_failed.contains(key) || self.chat.waiting.contains(key)
    }

    pub(crate) fn picture_failed(&self, key: &str) -> bool {
        self.chat.image_failed.contains(key)
    }

    /// A chat GIF (or picture, or picker preview) if decoded; maybe only its first frame
    /// for a moment, while it is decoded again.
    pub(crate) fn chat_image(&self, url: &str) -> Option<Arc<RenderImage>> {
        Some(self.chat.images.get(url)?.image.clone())
    }

    /// Puts the chat image `key` in `on_screen` in each frame it is on screen (`near`:
    /// or within a screen's height of it), so it is decoded, and kept; redraws to ask for
    /// it when it is not decoded in full yet.
    pub(crate) fn watch_image(&self, key: &str, near: bool) -> gpui::Canvas<()> {
        let ask = !self.picture_pending(key) && !self.chat.images.get(key).is_some_and(|cached| !cached.poster);
        // A picture decoded before is on disk: asked for a screen ahead, it is back in time.
        let near = near || self.chat.image_dropped.contains(key);
        let (on_screen, key) = (self.chat.on_screen.clone(), key.to_string());
        gpui::canvas(
            move |bounds, window, _| {
                let mask = window.content_mask().bounds;
                let screen = if near { mask.dilate(mask.size.height) } else { mask };
                if screen.intersects(&bounds) && on_screen.borrow_mut().insert(key.clone()) && ask {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// Queues downloads for the chat images on screen or about to be, and frees the ones
    /// long out of sight; call from mutable code each frame, with the window's scale.
    pub(crate) fn request_chat_images(&mut self, scale: f32) {
        let mut wanted: Vec<(String, bool)> = Vec::new();
        // A GIF on its way shows right away; the ones in messages ask for themselves once
        // near the screen (`watch_image`).
        if let Some(chat) = self.chat_room().and_then(|room| self.chat.rooms.get(room)) {
            for pending in &chat.pending {
                if let Some(gif) = &pending.gif {
                    wanted.push((gif.url.clone(), false));
                }
            }
        }
        if self.chat.picker == Some(Picker::Gif) {
            if self.showing_favorite_gifs() {
                // Only the rows on screen (and one around), so hundreds of favorites
                // never outgrow the image cache. Starred from a message, a favorite's
                // preview is the full GIF.
                let rows = &self.chat.gif_favorite_rows;
                wanted.extend(
                    self.settings
                        .favorite_gifs
                        .iter()
                        .skip(rows.start.saturating_sub(1) * 2)
                        .take((rows.len() + 2) * 2)
                        .map(|g| (g.preview.clone(), g.preview != g.url)),
                );
            } else if let Some(Ok(gifs)) = &self.chat.gif_results {
                wanted.extend(gifs.iter().map(|g| (g.preview.clone(), true)));
            }
        }
        let mut wanted: Vec<(String, (u64, usize, u32))> = wanted
            .into_iter()
            .map(|(url, preview)| (url, if preview { PICKER_TIER } else { GIF_TIER }))
            .collect();
        // Link previews' pictures show in at most 400×300 points: decoded for that on
        // this screen.
        let side = ((400. * scale).ceil() as u32).max(400);
        wanted.extend(self.request_embeds().into_iter().map(|url| (url, (12_000_000, 60, side))));
        // What is asked for stays, as does what is on screen or near it.
        let mut kept: HashSet<String> = wanted.iter().map(|(url, _)| url.clone()).collect();
        // Chat pictures only once on screen (previews small, animated ones in full), GIFs
        // once near it; past the free downloads they wait their turn.
        let seen: Vec<String> = self.chat.on_screen.borrow_mut().drain().collect();
        kept.extend(seen.iter().cloned());
        self.chat.waiting.extend(seen);
        wanted.extend(self.chat.waiting.iter().map(|key| {
            let tier = if !crate::ui::attach::is_key(key) {
                GIF_TIER
            } else if key.ends_with("|p") {
                (1_000_000, 1, 800)
            } else {
                (5_000_000, 60, 400)
            };
            (key.clone(), tier)
        }));
        // An animation showing its first frame plays again once painted.
        let last_frame = std::mem::replace(&mut self.chat.frame_began, Instant::now());
        wanted.extend(
            self.chat
                .images
                .iter()
                .filter(|(_, cached)| cached.poster && crate::assets::last_painted(&cached.image).is_some_and(|at| at >= last_frame))
                .map(|(url, cached)| (url.clone(), cached.tier)),
        );
        for (url, tier) in wanted {
            let decoded = self.chat.images.get(&url).is_some_and(|cached| !cached.poster && cached.tier.2 >= tier.2);
            if decoded || self.chat.image_failed.contains(&url) || self.chat.image_loading.contains_key(&url) {
                self.chat.waiting.remove(&url);
                continue;
            }
            if self.chat.image_loading.len() >= 6 {
                continue;
            }
            self.chat.image_loading.insert(url.clone(), tier);
            self.chat.waiting.remove(&url);
            let (api, tx) = (self.api.clone(), self.tx.clone());
            let (max_bytes, frames, side) = tier;
            thread::spawn(move || {
                let result = crate::ui::attach::fetch(&api, &url, max_bytes)
                    .and_then(|bytes| crate::assets::limited(|| crate::assets::decode_animation(&bytes, frames, side)))
                    .map_err(|e| e.to_string());
                let _ = tx.send(Message::ChatImage(url, result));
            });
        }
        self.free_chat_images(&kept, last_frame);
    }

    /// Frees decoded chat images that are not `kept`, not painted in the last frame
    /// (begun at `last_frame`) and not seen for `IMAGE_KEEP`: past `IMAGE_BUDGET`, least
    /// recently seen first, and GIF picker previews (the picker closed) whatever the
    /// budget. An animation keeps its first frame, to show while it is decoded again.
    fn free_chat_images(&mut self, kept: &HashSet<String>, last_frame: Instant) {
        let playing_preview = |cached: &CachedImage| cached.tier == PICKER_TIER && !cached.poster && cached.image.frame_count() > 1;
        let mut total: usize = self.chat.images.values().map(|cached| cached.bytes).sum();
        if total <= IMAGE_BUDGET && !self.chat.images.iter().any(|(url, cached)| playing_preview(cached) && !kept.contains(url)) {
            return;
        }
        let now = Instant::now();
        let mut unseen: Vec<(Instant, String)> = self
            .chat
            .images
            .iter()
            .filter(|(url, _)| !kept.contains(*url))
            .filter_map(|(url, cached)| {
                let painted = crate::assets::last_painted(&cached.image);
                if painted.is_some_and(|at| at >= last_frame) {
                    return None;
                }
                let seen = painted.map_or(cached.loaded, |at| at.max(cached.loaded));
                (now.duration_since(seen) >= IMAGE_KEEP).then(|| (seen, url.clone()))
            })
            .collect();
        unseen.sort();
        for (_, url) in unseen {
            let Some(cached) = self.chat.images.get_mut(&url) else { continue };
            if total <= IMAGE_BUDGET && !playing_preview(cached) {
                continue;
            }
            total -= cached.bytes;
            if cached.image.frame_count() > 1 {
                let poster = crate::assets::first_frame(&cached.image);
                cached.bytes = crate::assets::image_bytes(&poster);
                cached.poster = true;
                total += cached.bytes;
                self.stale_images.push(std::mem::replace(&mut cached.image, poster));
            } else if let Some(gone) = self.chat.images.remove(&url) {
                if crate::ui::attach::is_key(&url) {
                    self.chat.image_dropped.insert(url);
                }
                self.stale_images.push(gone.image);
            }
        }
    }

    pub(crate) fn chat_image_loaded(&mut self, url: String, result: Result<Arc<RenderImage>, String>) {
        let tier = self.chat.image_loading.remove(&url).unwrap_or(GIF_TIER);
        match result {
            Ok(image) => {
                let bytes = crate::assets::image_bytes(&image);
                let cached = CachedImage { image, bytes, tier, poster: false, loaded: Instant::now() };
                // A first frame or a smaller copy gives way.
                if let Some(old) = self.chat.images.insert(url, cached) {
                    self.stale_images.push(old.image);
                }
            }
            Err(error) => {
                eprintln!("[Chat] GIF indisponível: {error}");
                self.chat.image_failed.insert(url);
            }
        }
    }

    // ------------------------------------------------------------ views

    /// Name, font, color and avatar decoration of a message author, preferring the
    /// fresh profile from the room over the copy sent with the message.
    fn author_look(&self, message: &ChatMessage, p: Palette) -> (String, Option<String>, u32, Option<String>) {
        self.person_look(&message.author_id, message.author.as_ref(), p)
    }

    /// `author_look` of anyone: `profile` is the copy that came with a message.
    fn person_look(
        &self,
        user_id: &str,
        profile: Option<&sealscreen_cloud::User>,
        p: Palette,
    ) -> (String, Option<String>, u32, Option<String>) {
        let member = self
            .selected
            .as_ref()
            .and_then(|g| g.members.iter().find(|m| m.id == user_id));
        let (name, font, decoration) = match (member, profile) {
            (Some(m), _) => (m.display_name.clone(), m.name_font.clone(), m.decoration.clone()),
            (None, Some(a)) => (a.display_name.clone(), a.name_font.clone(), a.decoration.clone()),
            (None, None) => ("Alguém".into(), None, None),
        };
        let color = if member.is_some() || self.me() == Some(user_id) {
            self.name_color_for(user_id, p.content_solid(), p.text)
        } else {
            profile
                .and_then(|a| a.name_color)
                .map_or(p.text, |c| crate::ui::theme::readable_name(c, p.content_solid()))
        };
        (name, font, color, decoration)
    }

    /// The line above a reply, like Discord's: who it answers and the start of what
    /// they said. A click brings the original into view.
    fn reply_line(
        &self,
        message: &ChatMessage,
        look: &MessageLook,
        live: Option<&ChatMessage>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let target = message.reply_to.clone().unwrap_or_default();
        let group = look.reply_id.clone();
        let bar = div()
            .id(group.clone())
            .group(group.clone())
            .h(px(20.))
            .mb(px(2.))
            .min_w(px(0.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(ts(FONT_SM))
            .line_height(ts(20.))
            .text_color(rgb(p.muted));
        // The original as loaded here (`live`, with its edits), or as it was when this
        // was read.
        let (author, profile, text, gif, picture) = match (live, &message.reply) {
            (Some(m), _) => {
                let text = self.message_look(m).text.replace('\n', " ");
                (&m.author_id, m.author.as_ref(), text, m.gif.is_some(), m.image.is_some())
            }
            (None, Some(r)) => {
                let text = self.shown_text(&r.content).text.replace('\n', " ");
                (&r.author_id, r.author.as_ref(), text, r.gif, r.image)
            }
            (None, None) => {
                return bar.child(line_icon(line::MESSAGE_OFF, 13., p.muted)).child(
                    div()
                        .italic()
                        .child("A mensagem original foi apagada"),
                );
            }
        };
        let (name, font, color, _) = self.person_look(author, profile, p);
        let preview = if !text.trim().is_empty() {
            div().child(text)
        } else if picture {
            div().italic().child("Clique para ver a imagem")
        } else if gif {
            div().italic().child("Clique para ver o GIF")
        } else {
            div().italic().child("Clique para ver a mensagem")
        };
        bar.cursor_pointer()
            .child(decorated_avatar(self.avatar_for(author), 16., None, crate::ui::anim::STILL))
            .child(
                styled_name(format!("{}{name}", if message.reply_ping { "@" } else { "" }), font.as_deref(), FONT_SM)
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(color))
                    .opacity(0.9),
            )
            .child(
                preview
                    .min_w(px(0.))
                    .truncate()
                    .group_hover(group, move |s| s.text_color(rgb(p.text))),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.jump_to_message(target.clone());
            }))
    }

    fn display_name(&self, user_id: &str) -> String {
        if self.me() == Some(user_id) {
            return "Você".into();
        }
        self.selected
            .as_ref()
            .and_then(|g| g.members.iter().find(|m| m.id == user_id))
            .map(|m| m.display_name.clone())
            .or_else(|| self.known_user(user_id).map(|u| u.display_name.clone()))
            .unwrap_or_else(|| "Alguém".into())
    }

    /// The size a GIF shows at in the chat.
    fn gif_size(gif: &ChatGif) -> (f32, f32) {
        let scale = (400. / gif.width.max(1) as f32).min(300. / gif.height.max(1) as f32).min(1.);
        ((gif.width as f32 * scale).max(60.), (gif.height as f32 * scale).max(40.))
    }

    fn gif_view(&self, gif: &ChatGif, p: Palette) -> gpui::Div {
        let (w, h) = Self::gif_size(gif);
        let frame = div()
            .mt(px(4.))
            .w(px(w))
            .h(px(h))
            .rounded(rad(8.))
            .overflow_hidden()
            .bg(gpui::rgba(p.glass_elevated))
            .child(self.watch_image(&gif.url, true));
        match self.chat_image(&gif.url) {
            Some(image) => frame.child(picture(image, gpui::ObjectFit::Cover, gpui::Corners::all(rad(8.)))),
            None => frame.flex().items_center().justify_center().child(
                div()
                    .text_size(ts(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child("GIF"),
            ),
        }
    }

    /// Discord's star on a GIF, shown while `group` is hovered (always once starred
    /// in the picker): stars or unstars it without sending.
    fn favorite_star(
        &self,
        id: SharedString,
        group: SharedString,
        gif: GifResult,
        always: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let starred = self.is_favorite_gif(&gif.url);
        div()
            .id(id)
            .absolute()
            .top(px(6.))
            .right(px(6.))
            .size(px(28.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(with_alpha(0x000000, 0.55))
            .text_color(rgb(if starred { FAVORITE_GOLD } else { 0xFFFFFF }))
            .when(!(always && starred), |d| d.opacity(0.).group_hover(group, |s| s.opacity(1.)))
            .hover(|s| s.bg(with_alpha(0x000000, 0.8)))
            .tooltip(tip(if starred { "Remover dos favoritos" } else { "Adicionar aos favoritos" }, p))
            .child(icon(if starred { icons::STAR_FILL } else { icons::STAR }, 14.))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_favorite_gif(gif.clone());
                cx.notify();
            }))
    }

    fn reactions_view(&self, message: &ChatMessage, p: Palette, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if message.reactions.is_empty() {
            return None;
        }
        let me = self.me().unwrap_or_default().to_string();
        let mut row = div().mt(px(4.)).flex().flex_wrap().gap(px(4.));
        for reaction in &message.reactions {
            let mine = reaction.users.contains(&me);
            let names: Vec<String> = reaction.users.iter().map(|u| self.display_name(u)).collect();
            let (id, glyph) = (message.id.clone(), reaction.emoji.clone());
            row = row.child(
                div()
                    .id(SharedString::from(format!("react-{}-{}", message.id, reaction.emoji)))
                    .h(px(26.))
                    .px(px(7.))
                    .rounded(rad(8.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor_pointer()
                    .bg(if mine { with_alpha(p.accent, 0.18) } else { gpui::rgba(p.glass_elevated) })
                    .border_1()
                    .border_color(if mine { with_alpha(p.accent, 0.8) } else { gpui::rgba(0) })
                    .hover(move |s| s.border_color(with_alpha(p.accent, 0.5)))
                    .tooltip(tip_owned(reaction_line(&names, &reaction.emoji), p))
                    .child(div().text_size(ts(15.)).child(reaction.emoji.clone()))
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if mine { p.accent } else { p.muted }))
                            .child(reaction.users.len().to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_reaction(id.clone(), glyph.clone());
                    })),
            );
        }
        Some(row)
    }

    /// Hover toolbar of a message: react, reply, edit, delete.
    fn message_actions(&self, message: &ChatMessage, can_delete: bool, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let mine = self.me() == Some(message.author_id.as_str());
        let can_reply = self.chat_writable();
        let reply_id = message.id.clone();
        let armed = self.chat.delete_armed.as_deref() == Some(message.id.as_str());
        let button = |id: String, glyph: &'static str, color: u32| {
            let group = SharedString::from(format!("{id}-g"));
            div()
                .id(SharedString::from(id))
                .group(group.clone())
                .size(px(30.))
                .rounded(rad(6.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(p.hover()))
                .child(line_icon(glyph, 17., p.muted).group_hover(group, move |s| s.text_color(rgb(color))))
        };
        let (react_id, edit_id, delete_id, room) = (
            message.id.clone(),
            message.id.clone(),
            message.id.clone(),
            self.chat_room().unwrap_or_default().to_string(),
        );
        div()
            .absolute()
            .top(px(-16.))
            .right(px(16.))
            .p(px(2.))
            .flex()
            .gap(px(2.))
            .rounded(rad(8.))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(0.5))
            .child(
                button(format!("msg-react-{}", message.id), line::SMILE_PLUS, p.text)
                    .tooltip(tip("Adicionar reação", p))
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let at = event.position();
                        this.open_chat_picker(Picker::Reaction(react_id.clone()), f32::from(at.x), f32::from(at.y));
                    })),
            )
            .when(can_reply, |d| {
                d.child(
                    button(format!("msg-reply-{}", message.id), line::REPLY, p.text)
                        .tooltip(tip("Responder", p))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.start_reply(reply_id.clone());
                        })),
                )
            })
            .when(mine && !message.content.is_empty(), |d| {
                d.child(
                    button(format!("msg-edit-{}", message.id), line::PENCIL, p.text)
                        .tooltip(tip("Editar", p))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.start_edit(edit_id.clone());
                        })),
                )
            })
            .when(can_delete, |d| {
                d.child(
                    button(format!("msg-delete-{}", message.id), line::TRASH, p.danger)
                        .when(armed, |d| d.bg(with_alpha(p.danger, 0.2)))
                        .tooltip(tip(if armed { "Clique de novo para apagar" } else { "Apagar" }, p))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if this.chat.delete_armed.as_deref() == Some(delete_id.as_str()) {
                                this.delete_chat_message(room.clone(), delete_id.clone());
                            } else {
                                this.chat.delete_armed = Some(delete_id.clone());
                            }
                        })),
                )
            })
    }

    /// The row of `message`, with its `look`; `original` is the message it answers, when
    /// loaded.
    #[allow(clippy::too_many_arguments)]
    fn message_row(
        &self,
        message: &ChatMessage,
        look: &MessageLook,
        original: Option<&ChatMessage>,
        head: bool,
        can_moderate: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = message.id.clone();
        let hovered = self.chat.hovered.as_deref() == Some(id.as_str());
        let editing = self.chat.editing.as_deref() == Some(id.as_str());
        let mine = self.me() == Some(message.author_id.as_str());
        let jumbo = look.jumbo;
        // 0: grouped under a name and photo, 1: compact lines, 2: bubbles.
        let style = self.settings.chat_style.min(2);
        // Who wrote it, looked up once for the row: each style takes it where it shows.
        let mut author = (style == 1 || head && (style == 0 || !mine)).then(|| self.author_look(message, p));
        let decoration = author.as_mut().and_then(|(_, _, _, decoration)| decoration.take());
        let mut body = div().flex().flex_col().min_w(px(0.));
        let replying = message.reply_to.is_some();
        if replying {
            body = body.child(self.reply_line(message, look, original, p, cx));
        }
        if head && style == 2 && !mine {
            let (name, font, color, _) = author.take().unwrap_or_default();
            body = body.child(
                styled_name(name, font.as_deref(), FONT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(color)),
            );
        }
        if head && style == 0 {
            let (name, font, color, _) = author.take().unwrap_or_default();
            let card_id = message.author_id.clone();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id(look.name_id.clone())
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                                cx.stop_propagation();
                                let at = event.position();
                                this.open_profile_card(card_id.clone(), f32::from(at.x), f32::from(at.y));
                            }))
                            .child(
                                styled_name(name, font.as_deref(), FONT + 2.)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(color)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(ts(11.))
                            .text_color(rgb(p.muted))
                            .child(look.stamp.clone()),
                    ),
            );
        }
        if !message.content.is_empty() {
            body = body.child(
                div()
                    .text_size(ts(if jumbo { 40. } else { FONT + 2. }))
                    .line_height(ts(if jumbo { 50. } else { 22. }))
                    .text_color(rgb(p.text))
                    .child(self.message_text(message, look, p, cx))
                    .when(message.edited_at.is_some(), |d| {
                        d.child(
                            div()
                                .text_size(ts(10.5))
                                .text_color(rgb(p.muted))
                                .child("(editado)"),
                        )
                    }),
            );
        }
        if let Some(image) = &message.image {
            body = body.child(self.chat_picture(message, image, p, cx));
        }
        if let Some(gif) = &message.gif {
            let mut view = self.gif_view(gif, p);
            if let Some(favorite) = gif.gif_result() {
                let group = SharedString::from(format!("msg-gif-{id}"));
                let star = SharedString::from(format!("msg-gif-star-{id}"));
                view = view
                    .relative()
                    .group(group.clone())
                    .child(self.favorite_star(star, group, favorite, false, p, cx));
            }
            // Opens in the picture viewer (the star stops its own click).
            let url = gif.url.clone();
            body = body.child(
                view.id(SharedString::from(format!("msg-gif-open-{id}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, _| this.open_image(url.clone(), None))),
            );
        }
        if let Some(embeds) = self.embeds_view(message, &look.previews, p, cx) {
            body = body.child(embeds);
        }
        let reactions = self.reactions_view(message, p, cx);
        let reactions = if style == 2 {
            reactions
        } else {
            if let Some(reactions) = reactions {
                body = body.child(reactions);
            }
            None
        };
        let hover_id = id.clone();
        // Lit in gold when it mentions you or pings you with a reply, like on Discord
        // (`pings_me`, with the mentions already found); the message jumped to glows for
        // a moment.
        let pinged = !mine
            && self.me().is_some_and(|me| {
                look.mentions.iter().any(|mention| mention.user == me)
                    || (message.reply_ping && message.reply.as_ref().is_some_and(|reply| reply.author_id == me))
            });
        let flash = self.chat.flash.as_ref().filter(|(on, _)| *on == id).map(|(_, at)| {
            let t = at.elapsed().as_secs_f32() / FLASH.as_secs_f32();
            1. - ((t - 0.35) / 0.65).clamp(0., 1.)
        });
        let (left, right, top, bottom) = match style {
            1 => (12., 48., if head { 4. } else { 1. }, 1.),
            2 if mine => (96., 14., if head { 10. } else { 2. }, 2.),
            2 => (54., 96., if head { 10. } else { 2. }, 2.),
            _ => (72., 48., if head { 12. } else { 1. }, 1.),
        };
        let mut row = div()
            .id(look.row_id.clone())
            .relative()
            .flex_shrink_0()
            .pl(px(left))
            .pr(px(right))
            .pt(px(top))
            .pb(px(bottom))
            .when(style == 1, |d| d.flex().items_start().gap(px(8.)))
            .when(style == 2, |d| d.flex().flex_col().when(mine, |d| d.items_end()).when(!mine, |d| d.items_start()))
            .when(hovered || editing, |d| d.bg(with_alpha(p.base, 0.22)))
            .when(pinged, |d| {
                d.bg(with_alpha(MENTION_GOLD, if hovered { 0.14 } else { 0.09 }))
                    .child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(rgb(MENTION_GOLD)))
            })
            .when(editing, |d| d.bg(with_alpha(p.accent, 0.08)))
            .when_some(flash, |d, glow| d.bg(with_alpha(p.accent, 0.24 * glow)))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                cx.notify();
                if *hovered {
                    this.chat.hovered = Some(hover_id.clone());
                } else if this.chat.hovered.as_deref() == Some(hover_id.as_str()) {
                    this.chat.hovered = None;
                    this.chat.delete_armed = None;
                }
                if !*hovered && this.chat.hovered_link.as_ref().is_some_and(|(on, _)| *on == hover_id) {
                    this.chat.hovered_link = None;
                }
            }))
            .on_mouse_down(gpui::MouseButton::Right, {
                let (menu_id, can_edit, can_delete) =
                    (id.clone(), mine && !message.content.is_empty(), mine || can_moderate);
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_message_menu(&menu_id, event.position, can_edit, can_delete, window.viewport_size());
                    cx.notify();
                })
            });
        if replying && style == 0 {
            // Discord's curve from the avatar up to the line of the original.
            row = row.child(
                div()
                    .absolute()
                    .left(px(35.))
                    .top(px(22.))
                    .w(px(30.))
                    .h(px(11.))
                    .border_l_2()
                    .border_t_2()
                    .rounded_tl(px(6.))
                    .border_color(with_alpha(p.muted, 0.45)),
            );
        }
        if head && (style == 0 || style == 2 && !mine) {
            let card_id = message.author_id.clone();
            let (size, at_left, at_top) = if style == 2 { (32., 12., 12.) } else { (40., 16., if replying { 36. } else { 14. }) };
            row = row.child(
                div()
                    .id(look.avatar_id.clone())
                    .absolute()
                    .left(px(at_left))
                    .top(px(at_top))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let at = event.position();
                        this.open_profile_card(card_id.clone(), f32::from(at.x), f32::from(at.y));
                    }))
                    .child(decorated_avatar(self.avatar_for(&message.author_id), size, decoration.as_deref(), self.art_t(hovered))),
            );
        } else if hovered && style == 0 {
            row = row.child(
                div()
                    .absolute()
                    .left(px(8.))
                    .w(px(56.))
                    .top(px(4.))
                    .flex()
                    .justify_center()
                    .text_size(ts(10.))
                    .text_color(rgb(p.muted))
                    .child(look.clock.clone()),
            );
        }
        match style {
            1 => {
                // Time, name and message on one line, IRC style.
                let (name, font, color, _) = author.take().unwrap_or_default();
                let card_id = message.author_id.clone();
                row = row
                    .child(
                        div()
                            .w(px(38.))
                            .flex_shrink_0()
                            .pt(px(4.))
                            .text_size(ts(10.5))
                            .text_color(rgb(p.muted))
                            .child(look.clock.clone()),
                    )
                    .child(
                        div()
                            .id(look.name_id.clone())
                            .flex_shrink_0()
                            .max_w(px(180.))
                            .truncate()
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                                cx.stop_propagation();
                                let at = event.position();
                                this.open_profile_card(card_id.clone(), f32::from(at.x), f32::from(at.y));
                            }))
                            .child(
                                styled_name(name, font.as_deref(), FONT + 1.)
                                    .line_height(ts(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(color)),
                            ),
                    )
                    .child(body.flex_1());
            }
            2 => {
                // A bubble: yours on the right in the accent's tint, the others' on the left.
                let tail = if head { 4. } else { 14. };
                let bubble = div()
                    .max_w(px(560.))
                    .min_w(px(0.))
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(rad(16.))
                    .when(mine, |d| d.rounded_tr(px(tail)))
                    .when(!mine, |d| d.rounded_tl(px(tail)))
                    .bg(if mine { with_alpha(p.accent, 0.24) } else { gpui::rgba(p.glass_elevated).into() })
                    .border_1()
                    .border_color(if mine { with_alpha(p.accent, 0.4) } else { gpui::rgba(p.glass_border).into() })
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(body)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .text_size(ts(10.))
                            .text_color(rgb(p.muted))
                            .child(look.clock.clone()),
                    );
                row = row.child(bubble).children(reactions);
            }
            _ => row = row.child(body),
        }
        if hovered {
            let can_delete = mine || can_moderate;
            row = row.child(self.message_actions(message, can_delete, p, cx));
        }
        row
    }

    /// The name of who wrote message `id` of the open chat, for "Respondendo a".
    fn replied_name(&self, id: Option<&str>) -> Option<String> {
        let message = self.chat_room().and_then(|room| self.chat_message(room, id?))?;
        self.mention_name(&message.author_id)
            .or_else(|| message.author.as_ref().map(|a| a.display_name.clone()))
    }

    fn pending_row(&self, pending: &Pending, head: bool, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let user = self.user.as_ref().unwrap();
        let nonce = pending.nonce.clone();
        let style = self.settings.chat_style.min(2);
        let content = div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .when(head && style == 0, |d| {
                d.child(
                    styled_name(user.display_name.clone(), user.name_font.as_deref(), FONT + 2.)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(self.name_color_for(&user.id, p.content_solid(), p.text)))
                        .opacity(0.6),
                )
            })
            .when_some(self.replied_name(pending.reply_to.as_deref()), |d, name| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(ts(FONT_SM))
                        .text_color(rgb(p.muted))
                        .child(line_icon(line::REPLY, 13., p.muted))
                        .child(format!("Respondendo a {name}")),
                )
            })
            .when(!pending.content.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(ts(FONT + 2.))
                        .line_height(ts(22.))
                        .text_color(rgb(if pending.failed.is_some() { p.danger } else { p.muted }))
                        .child(self.shown_text(&pending.content).text),
                )
            })
            .when_some(pending.picture.clone(), |d, picture| d.child(self.pending_picture(picture, pending.failed.is_some(), p)))
            .when_some(pending.gif.as_ref(), |d, gif| {
                d.child(div().opacity(0.6).child(self.gif_view(gif, p)))
            })
            .when_some(pending.failed.clone(), |d, error| {
                d.child(
                    div()
                        .id(SharedString::from(format!("pending-drop-{nonce}")))
                        .flex()
                        .gap_1()
                        .text_size(ts(11.))
                        .text_color(rgb(p.danger))
                        .cursor_pointer()
                        .child(format!("Não enviada: {error}"))
                        .child(div().underline().child("Descartar"))
                        .on_click(cx.listener(move |this, _, _, _| {
                            for chat in this.chat.rooms.values_mut() {
                                chat.pending.retain(|p| p.nonce != nonce);
                            }
                        })),
                )
            });
        let row = div()
            .id(SharedString::from(format!("pending-{}", pending.nonce)))
            .relative()
            .flex_shrink_0();
        match style {
            1 => row
                .flex()
                .items_start()
                .gap(px(8.))
                .pl(px(12.))
                .pr(px(48.))
                .pt(px(if head { 4. } else { 1. }))
                .pb(px(1.))
                .child(div().w(px(38.)).flex_shrink_0())
                .child(
                    styled_name(user.display_name.clone(), user.name_font.as_deref(), FONT + 1.)
                        .line_height(ts(22.))
                        .flex_shrink_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(self.name_color_for(&user.id, p.content_solid(), p.text)))
                        .opacity(0.6),
                )
                .child(content.flex_1()),
            2 => row.flex().flex_col().items_end().pl(px(96.)).pr(px(14.)).pt(px(if head { 10. } else { 2. })).pb(px(2.)).child(
                div()
                    .max_w(px(560.))
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(rad(16.))
                    .when(head, |d| d.rounded_tr(px(4.)))
                    .bg(with_alpha(p.accent, 0.14))
                    .border_1()
                    .border_color(with_alpha(p.accent, 0.3))
                    .child(content),
            ),
            _ => row
                .pl(px(72.))
                .pr(px(48.))
                .pt(px(if head { 12. } else { 1. }))
                .pb(px(1.))
                .when(head, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left(px(16.))
                            .top(px(14.))
                            .opacity(0.6)
                            .child(decorated_avatar(self.avatar_for(&user.id), 40., user.decoration.as_deref(), self.art_t(false))),
                    )
                })
                .child(content),
        }
    }

    /// "Início da conversa" block at the very top of the history.
    fn chat_welcome(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let base = div().px(px(16.)).pt(px(24.)).pb(px(8.)).flex().flex_col().gap_2();
        match self.dm_partner() {
            Some(friend) => base
                .child(
                    div()
                        .id("chat-welcome-avatar")
                        .on_hover(self.track_art_hover("chat-welcome-avatar", cx))
                        .child(decorated_avatar(
                            self.avatar_for(&friend.user.id),
                            80.,
                            friend.user.decoration.as_deref(),
                            self.art_t_of("chat-welcome-avatar"),
                        )),
                )
                .child(
                    styled_name(friend.user.display_name.clone(), friend.user.name_font.as_deref(), 28.)
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text)),
                )
                .child(div().text_size(ts(17.)).text_color(rgb(p.text)).child(format!("@{}", friend.user.username)))
                .child(div().text_size(ts(FONT + 1.)).text_color(rgb(p.muted)).child(format!(
                    "Este é o começo do seu histórico de mensagens diretas com {}. Só vocês dois podem ver esta conversa.",
                    friend.user.display_name
                ))),
            None => {
                let name = self.selected.as_ref().map_or_else(String::new, |g| g.name.clone());
                let channel = self.current_text_channel().map_or_else(|| "chat".to_string(), |c| c.name.clone());
                base.child(
                    div()
                        .size(px(68.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(gpui::rgba(p.glass_elevated))
                        .child(line_icon(line::HASH, 38., p.text)),
                )
                .child(
                    div()
                        .text_size(ts(28.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text))
                        .child(format!("Boas-vindas a #{channel}!")),
                )
                .child(
                    div()
                        .text_size(ts(FONT + 1.))
                        .text_color(rgb(p.muted))
                        .child(format!("Este é o começo do canal #{channel} de {name}. Converse com o grupo, mande emojis e GIFs.")),
                )
            }
        }
    }

    /// A digest of every name a mention can show (see `mention_name`): looks made with
    /// other names are stale.
    fn mention_names(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut add = |id: &str, name: &str| (id, name).hash(&mut hasher);
        if let Some(me) = &self.user {
            add(&me.id, &me.display_name);
        }
        for member in self.selected.iter().chain(self.group_cache.values()).flat_map(|g| &g.members) {
            add(&member.id, &member.display_name);
        }
        let requests = self.friends.incoming.iter().chain(&self.friends.outgoing);
        for user in self.friends.friends.iter().map(|f| &f.user).chain(requests.map(|r| &r.user)) {
            add(&user.id, &user.display_name);
        }
        hasher.finish()
    }

    /// Starts the looks of `room`'s messages anew when what they were made with
    /// changed, and redraws at midnight, when "Hoje" becomes "Ontem".
    fn refresh_looks(&self, room: &str) {
        let now = now_ms();
        let today = local_time(now);
        let names = self.mention_names();
        let mut looks = self.chat.looks.borrow_mut();
        if looks.room != room || looks.names != names || !looks.days.is_some_and(|(day, _)| same_day(day, today)) {
            *looks = MessageLooks {
                room: room.to_string(),
                names,
                days: Some((today, local_time(now - 86_400_000))),
                looks: HashMap::new(),
            };
        }
        // Time zones are whole minutes off UTC: midnight is a whole minute away.
        let to_midnight = i64::from(24 * 60 - today.hour * 60 - today.minute) * 60_000 - now.rem_euclid(60_000);
        crate::ui::anim::redraw_in(Duration::from_millis(to_midnight.max(1) as u64));
    }

    /// The look of `message`, made the first time it is drawn and again after an edit
    /// (and with the rest, see `refresh_looks`).
    fn message_look(&self, message: &ChatMessage) -> Rc<MessageLook> {
        let looks = self.chat.looks.borrow();
        if let Some(look) = looks.looks.get(&message.id).filter(|look| look.content == message.content) {
            return look.clone();
        }
        let (today, yesterday) = looks.days.unwrap_or_else(|| {
            let now = now_ms();
            (local_time(now), local_time(now - 86_400_000))
        });
        drop(looks);
        let ShownText { text, links, mentions } = self.shown_text(&message.content);
        let at = local_time(message.created_at);
        let id = &message.id;
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let look = Rc::new(MessageLook {
            content: message.content.clone(),
            serial: SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            text: text.into(),
            links,
            mentions,
            previews: Self::message_links(message),
            jumbo: message.gif.is_none() && emoji::is_jumbo(&message.content),
            day: (at.year, at.month, at.day),
            date: long_date(at).into(),
            stamp: stamp(at, today, yesterday).into(),
            clock: clock(at).into(),
            row_id: format!("msg-{id}").into(),
            name_id: format!("msg-name-{id}").into(),
            avatar_id: format!("msg-avatar-{id}").into(),
            reply_id: format!("msg-reply-line-{id}").into(),
            text_id: format!("msg-text-{id}").into(),
            text_area_id: format!("msg-text-area-{id}").into(),
        });
        self.chat.looks.borrow_mut().looks.insert(id.clone(), look.clone());
        look
    }

    /// The line above the first message of a day.
    fn day_line(look: &MessageLook, p: Palette) -> gpui::Div {
        div()
            .mx(px(16.))
            .mt(px(16.))
            .mb(px(4.))
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().h(px(1.)).bg(gpui::rgba(p.glass_border)))
            .child(
                div()
                    .text_size(ts(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.muted))
                    .child(look.date.clone()),
            )
            .child(div().flex_1().h(px(1.)).bg(gpui::rgba(p.glass_border)))
    }

    /// What the height of `message`'s row hangs on, its width aside: the list's `global`
    /// key (style, text size, font), its look, header and day line, its edit mark,
    /// reactions and link previews (which grow as they load).
    fn row_key(&self, global: u64, message: &ChatMessage, look: &MessageLook, head: bool, day: bool) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (global, look.serial, head, day, message.edited_at.is_some()).hash(&mut hasher);
        for reaction in &message.reactions {
            (&reaction.emoji, reaction.users.len()).hash(&mut hasher);
        }
        for url in &look.previews {
            match self.chat.embeds.get(url) {
                None => 0u8.hash(&mut hasher),
                Some(None) => 1u8.hash(&mut hasher),
                Some(Some(embed)) => {
                    // A picture takes its own size once loaded, a video once it plays.
                    let picture = embed.image.as_ref().and_then(|image| self.chat_image(&image.url)).map(|image| {
                        let size = image.size(0);
                        (size.width.0, size.height.0)
                    });
                    let video = embed
                        .video
                        .as_ref()
                        .and_then(|video| self.chat.videos.get(&video.url))
                        .and_then(|player| player.size);
                    (2u8, picture, video).hash(&mut hasher);
                }
            }
        }
        hasher.finish()
    }

    /// A guess at the height of `message`'s row at `width`, until it is laid out: its
    /// lines of text, pictures, previews and reactions.
    fn row_estimate(&self, message: &ChatMessage, look: &MessageLook, head: bool, day: bool, width: f32) -> f32 {
        let line = f32::from(ts(22.));
        let mine = self.me() == Some(message.author_id.as_str());
        // Padding and name around the text, and the width the text wraps at.
        let (mut height, text_w) = match self.settings.chat_style.min(2) {
            1 => (if head { 5. } else { 2. }, width - 260.),
            2 => (
                if head { 12. } else { 4. } + 16. + f32::from(ts(16.)) + if head && !mine { f32::from(ts(20.)) } else { 0. },
                (width - 150.).min(560.) - 26.,
            ),
            _ => (if head { 13. + line } else { 2. }, width - 120.),
        };
        if day {
            height += 20. + f32::from(ts(18.));
        }
        if message.reply_to.is_some() {
            height += 22.;
        }
        if look.jumbo {
            height += f32::from(ts(50.));
        } else if !message.content.is_empty() {
            let per_line = (text_w / f32::from(ts(7.))).max(10.);
            let lines: f32 = look
                .text
                .split('\n')
                .map(|text| (text.chars().count() as f32 / per_line).ceil().max(1.))
                .sum();
            height += lines * line;
        }
        if message.edited_at.is_some() && !message.content.is_empty() {
            height += line;
        }
        if let Some(image) = &message.image {
            height += 4. + crate::ui::chat_pictures::shown_size(image.width, image.height).1;
        }
        if let Some(gif) = &message.gif {
            height += 4. + Self::gif_size(gif).1;
        }
        let previews = look.previews.iter().filter(|url| matches!(self.chat.embeds.get(*url), Some(Some(_))));
        height += previews.count() as f32 * 160.;
        if !message.reactions.is_empty() {
            height += 30.;
        }
        height
    }

    /// Which rows of the open chat to build this frame, as the list's children (rows
    /// left out make spacers), and where each row starts in the list (see
    /// `virtual_list::tops`). Measures the rows built last frame in its layout, and asks
    /// the scroll to keep the row at the top of the list where it is.
    fn plan_rows(
        &self,
        room: &str,
        chat: &RoomChat,
        looks: &[Rc<MessageLook>],
        days: &[bool],
        heads: &[bool],
    ) -> (Vec<virtual_list::Child>, Vec<f32>) {
        use virtual_list::Child;
        let messages = &chat.messages;
        let scroll = &self.chat.scroll;
        let bounds = scroll.bounds();
        let width = f32::from(bounds.size.width);
        let screen = if bounds.size.height > px(1.) { f32::from(bounds.size.height) } else { FIRST_SCREEN };
        let global = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (self.settings.chat_style.min(2), f32::from(ts(100.)).to_bits(), self.settings.app_font).hash(&mut hasher);
            hasher.finish()
        };
        let keys: Vec<u64> = messages
            .iter()
            .enumerate()
            .map(|(row, message)| self.row_key(global, message, &looks[row], heads[row], days[row]))
            .collect();
        let mut memory = self.chat.list.borrow_mut();
        if memory.room != room {
            *memory = ListMemory { room: room.to_string(), ..Default::default() };
        }
        // The last frame's layout gives the heights of the rows it built, and the row
        // now at the top of the list (scrolled since, maybe), to keep it there.
        let offset = f32::from(scroll.offset().y);
        let last = memory.last.take();
        let mut top = -offset;
        let mut anchor: Option<(usize, f32)> = None;
        // Measuring goes on only while what is built gets laid out.
        let mut laid_out = last.is_none();
        if let Some(last) = &last {
            let child_tops: Vec<f32> = (0..scroll.children_count())
                .filter_map(|ix| scroll.bounds_for_item(ix))
                .map(|child| f32::from(child.top()))
                .collect();
            if let Some(measure) = virtual_list::measure(&last.children, &child_tops, &last.heights) {
                laid_out = true;
                for &(row, height) in &measure.rows {
                    let measured = Measured { height, key: last.keys[row], width };
                    match memory.heights.get_mut(&last.ids[row]) {
                        Some(known) => *known = measured,
                        None => {
                            memory.heights.insert(last.ids[row].clone(), measured);
                        }
                    }
                }
                top = f32::from(bounds.top()) - offset - child_tops[0] - measure.first;
                let at = virtual_list::at(&measure.tops, top).or_else(|| {
                    // Older messages coming in above: the first one before stays put.
                    (self.chat.keep_from_bottom.is_some() && !last.ids.is_empty()).then_some((0, top))
                });
                // That row now, or the next one still here if it was deleted.
                let shift = messages.len() as isize - last.ids.len() as isize;
                anchor = at.and_then(|(row, _)| {
                    (row..last.ids.len()).find_map(|row| {
                        let id = &last.ids[row];
                        let guess = row.checked_add_signed(shift).filter(|&now| messages.get(now).is_some_and(|m| m.id == *id));
                        let now = guess
                            .or_else(|| messages.get(row).is_some_and(|m| m.id == *id).then_some(row))
                            .or_else(|| messages.iter().position(|m| m.id == *id))?;
                        Some((now, top - measure.tops[row]))
                    })
                });
            }
        }
        // Heights as last laid out (even if something changed since), or guessed (at a
        // likely width before the list was ever laid out).
        let guess_width = if width > 1. { width } else { 700. };
        let mut known = Vec::with_capacity(messages.len());
        let heights: Vec<f32> = messages
            .iter()
            .enumerate()
            .map(|(row, message)| {
                let measured = memory.heights.get(&message.id);
                known.push(measured.is_some_and(|m| m.key == keys[row] && (m.width - width).abs() < 0.5));
                measured.map_or_else(|| self.row_estimate(message, &looks[row], heads[row], days[row], guess_width), |m| m.height)
            })
            .collect();
        let tops = virtual_list::tops(&heights);
        let stick = self.chat.stick && self.chat.keep_from_bottom.is_none();
        if stick {
            top = tops[messages.len()] - screen;
        } else if let Some((row, within)) = anchor {
            top = tops[row] + within;
        }
        // At the bottom, twice as much above, in case the rows there were guessed taller
        // than they are. A short list keeps enough around to grow at once (a window
        // maximized, the stage giving the chat back its room).
        let around = screen.max(FIRST_SCREEN / 2.) * BUILT_AROUND;
        let window = virtual_list::meeting(&tops, top - if stick { 2. * around } else { around }, top + screen + around);
        let mut built = vec![false; messages.len()];
        built[window.clone()].fill(true);
        // Rows held by the mouse, a selection, a menu, an edit or a jump stay built
        // wherever they are; so do the ones around a message about to be jumped to.
        let jump = self.chat.scroll_to.borrow().clone();
        let held = [
            self.chat.hovered.as_deref(),
            self.chat.selection.as_ref().map(|s| s.message.as_str()),
            self.chat.menu.as_ref().map(|m| m.message.as_str()),
            self.chat.editing.as_deref(),
            self.chat.flash.as_ref().map(|(id, _)| id.as_str()),
        ];
        for (row, message) in messages.iter().enumerate() {
            if held.contains(&Some(message.id.as_str())) {
                built[row] = true;
            }
            if jump.as_deref() == Some(message.id.as_str()) {
                built[virtual_list::meeting(&tops, tops[row] - 2. * around, tops[row + 1] + 2. * around)].fill(true);
            }
        }
        for row in virtual_list::to_measure(&built, &known, window, MEASURE_PER_FRAME) {
            built[row] = true;
        }
        if laid_out && known.iter().zip(&built).any(|(known, built)| !known && !built) {
            // More to measure in the coming frames.
            crate::ui::anim::animating();
        }
        let mut children = virtual_list::children(&built, days);
        children.extend((0..=chat.pending.len()).map(|_| Child::Rest));
        // The row at the top of the list stays where it is on screen, whatever the rows
        // above it turn out to be (going to the bottom or to a message still wins).
        let keep = anchor.filter(|_| !stick).and_then(|(row, within)| {
            let (child, into) = virtual_list::child_of(&children, &tops, row)?;
            Some((child, px(into + within), px(0.)))
        });
        scroll.anchor_to_item(keep);
        let ids = match last {
            Some(last)
                if last.ids.len() == messages.len()
                    && last.ids.first() == messages.first().map(|m| &m.id)
                    && last.ids.last() == messages.last().map(|m| &m.id) =>
            {
                last.ids
            }
            _ => messages.iter().map(|m| m.id.clone()).collect(),
        };
        memory.last = Some(LastList { children: children.clone(), ids, keys, heights });
        (children, tops)
    }

    /// The open chat's messages. Only the rows on screen and around it are built (see
    /// `BUILT_AROUND`), plus the ones the mouse, a selection, a menu, an edit or a jump
    /// holds; the others are spacers as tall as they were laid out (see `plan_rows`).
    fn message_list(&self, room: &str, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let chat = self.chat.rooms.get(room);
        let can_moderate = self
            .selected
            .as_ref()
            .is_some_and(|g| !g.is_dm())
            && self.my_role().is_some_and(|role| role != "member");
        let mut list = div()
            .id("chat-scroll")
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.chat.scroll)
            .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _, _| {
                if event.delta.pixel_delta(px(20.)).y > px(0.) {
                    this.chat.stick = false;
                }
            }));
        let Some(chat) = chat.filter(|c| c.loaded) else {
            self.chat.list.borrow_mut().last = None;
            self.chat.scroll.anchor_to_item(None);
            let t =self.start_time.elapsed().as_secs_f32();
            return list.items_center().justify_center().child(loading_dots(t, p.accent));
        };
        if chat.has_more {
            let room = room.to_string();
            list = list.child(
                div().flex().justify_center().py_3().child(
                    div()
                        .id("chat-older")
                        .px_3()
                        .h(px(28.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .bg(gpui::rgba(p.glass_elevated))
                        .text_size(ts(FONT_SM))
                        .text_color(rgb(p.text))
                        .hover(move |s| s.bg(p.hover()))
                        .child(if chat.loading { "Carregando…" } else { "Carregar mensagens anteriores" })
                        .on_click(cx.listener(move |this, _, _, _| this.load_chat(room.clone(), true))),
                ),
            );
        } else {
            list = list.child(self.chat_welcome(p, cx));
        }
        self.refresh_looks(room);
        // Every message's look, and whether it starts a day and shows who wrote it.
        let count = chat.messages.len();
        let (mut looks, mut days, mut heads) = (Vec::with_capacity(count), Vec::with_capacity(count), Vec::with_capacity(count));
        let mut previous: Option<(&str, i64, (i64, u32, u32))> = None;
        for message in &chat.messages {
            let look = self.message_look(message);
            let day_changed = previous.is_none_or(|(_, _, day)| day != look.day);
            // Replies always show who wrote them, under the line of the original.
            let head = day_changed
                || message.reply_to.is_some()
                || previous.is_none_or(|(author, at, _)| author != message.author_id || message.created_at - at > GROUP_MS);
            previous = Some((&message.author_id, message.created_at, look.day));
            looks.push(look);
            days.push(day_changed);
            heads.push(head);
        }
        let (children, tops) = self.plan_rows(room, chat, &looks, &days, &heads);
        // Replies find the original they show here, not by searching the chat each.
        let by_id: HashMap<&str, &ChatMessage> = if chat.messages.iter().any(|m| m.reply_to.is_some()) {
            chat.messages.iter().map(|m| (m.id.as_str(), m)).collect()
        } else {
            HashMap::new()
        };
        let scroll_to = self.chat.scroll_to.borrow().clone();
        for (ix, child) in children.iter().enumerate() {
            match child {
                virtual_list::Child::Lead | virtual_list::Child::Rest => {}
                virtual_list::Child::Spacer(rows) => {
                    list = list.child(div().flex_shrink_0().h(px(tops[rows.end] - tops[rows.start])));
                }
                virtual_list::Child::Day(row) => list = list.child(Self::day_line(&looks[*row], p)),
                virtual_list::Child::Row(row) => {
                    let message = &chat.messages[*row];
                    if scroll_to.as_deref() == Some(message.id.as_str()) {
                        self.chat.scroll.scroll_to_item(ix);
                        self.chat.scroll_to.borrow_mut().take();
                    }
                    let original = message.reply_to.as_deref().and_then(|id| by_id.get(id).copied());
                    list = list.child(self.message_row(message, &looks[*row], original, heads[*row], can_moderate, p, cx));
                }
            }
        }
        // Messages gone (deleted, or trimmed past the limit) leave nothing behind for long.
        {
            let (mut layouts, mut looks) = (self.chat.text_layouts.borrow_mut(), self.chat.looks.borrow_mut());
            let mut memory = self.chat.list.borrow_mut();
            if layouts.len().max(looks.looks.len()).max(memory.heights.len()) > count + 100 {
                let ids: HashSet<&str> = chat.messages.iter().map(|m| m.id.as_str()).collect();
                layouts.retain(|id, _| ids.contains(id.as_str()));
                looks.looks.retain(|id, _| ids.contains(id.as_str()));
                memory.heights.retain(|id, _| ids.contains(id.as_str()));
            }
        }
        let me = self.me().unwrap_or_default();
        let mut first_pending = previous.is_none_or(|(author, _, _)| author != me);
        for pending in &chat.pending {
            list = list.child(self.pending_row(pending, first_pending, p, cx));
            first_pending = false;
        }
        list.child(div().h(px(18.)).flex_shrink_0())
    }

    fn composer(&self, room: &str, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        if let Some(channel) = self.current_text_channel().filter(|c| !self.can_talk(c)) {
            // A restricted channel you can read but not write in.
            return div().flex_shrink_0().px(px(16.)).pb(px(4.)).child(
                div()
                    .min_h(px(46.))
                    .px(px(14.))
                    .rounded(rad(10.))
                    .bg(gpui::rgba(p.glass_elevated))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(ts(FONT + 1.))
                    .text_color(rgb(p.muted))
                    .child(line_icon(line::LOCK, 16., p.muted))
                    .child(format!(
                        "Você não tem permissão para mandar mensagens em #{}. Só alguns cargos falam aqui.",
                        channel.name
                    )),
            )
            .child(div().h(px(20.)));
        }
        let placeholder = match (self.dm_partner(), self.current_text_channel()) {
            (Some(friend), _) => format!("Conversar com @{}", friend.user.username),
            (None, Some(channel)) => format!("Conversar em #{}", channel.name),
            (None, None) => "Conversar".to_string(),
        };
        let empty = self.chat.draft.is_empty();
        let active = self.active_field == Field::Chat;
        let count = self.chat.draft.chars().count();
        let typing: Vec<String> = self
            .chat
            .typing
            .get(room)
            .map(|users| users.keys().map(|u| self.display_name(u)).collect())
            .unwrap_or_default();
        let people = self.mention_suggestions();
        let suggestions = if people.is_empty() { self.suggestions() } else { Vec::new() };
        // Suggestions open above the "Editando" / "Respondendo a" bar when there is one.
        let raised = if self.chat.editing.is_some() || self.chat.replying.is_some() { 32. } else { 0. };
        let bounds = self.chat.composer.clone();
        let (stored, limit) = self
            .chat
            .rooms
            .get(room)
            .map_or((0, MESSAGE_LIMIT), |c| (c.total, if c.limit > 0 { c.limit } else { MESSAGE_LIMIT }));
        let gif_on = self.chat.picker == Some(Picker::Gif);
        let emoji_on = self.chat.picker == Some(Picker::Emoji);
        let icon_button = |id: &'static str, on: bool| {
            let group = SharedString::from(format!("{id}-g"));
            div()
                .id(id)
                .group(group.clone())
                .h(px(32.))
                .min_w(px(32.))
                .px(px(4.))
                .rounded(rad(6.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(on, |d| d.bg(p.active()))
                .hover(move |s| s.bg(p.hover()))
        };
        div()
            .relative()
            .flex_shrink_0()
            .px(px(16.))
            .pb(px(4.))
            .when(!suggestions.is_empty(), |d| {
                let mut list = div()
                    .absolute()
                    .bottom(px(58. + raised))
                    .left(px(16.))
                    .right(px(16.))
                    .p(px(6.))
                    .rounded(rad(10.))
                    .bg(rgb(p.panel))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .shadow(elevation(0.8))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .text_size(ts(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.muted))
                            .child("EMOJIS — Tab ou Enter para escolher"),
                    );
                let selected = self.chat.suggest.min(suggestions.len() - 1);
                for (i, emoji) in suggestions.iter().enumerate() {
                    let glyph = emoji.glyph;
                    list = list.child(
                        div()
                            .id(SharedString::from(format!("suggest-{i}")))
                            .h(px(34.))
                            .px_2()
                            .rounded(rad(6.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .when(i == selected, |d| d.bg(p.active()))
                            .hover(move |s| s.bg(p.hover()))
                            .child(div().text_size(ts(20.)).child(glyph))
                            .child(div().text_size(ts(FONT)).text_color(rgb(p.text)).child(emoji.code()))
                            .child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).truncate().child(emoji.name))
                            .on_click(cx.listener(move |this, _, _, _| this.complete_shortcode(glyph))),
                    );
                }
                d.child(list)
            })
            .when(!people.is_empty(), |d| d.child(self.mention_list(&people, raised, p, cx)))
            .when_some(self.reply_bar(p, cx), |d, bar| d.child(bar))
            .when_some(self.attachments_strip(p, cx), |d, strip| d.child(strip))
            .when(self.chat.editing.is_some(), |d| {
                d.child(
                    div()
                        .id("chat-editing")
                        .mb(px(-6.))
                        .pt(px(6.))
                        .pb(px(12.))
                        .px_3()
                        .rounded_t(rad(10.))
                        .bg(with_alpha(p.accent, 0.12))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(ts(FONT_SM))
                        .text_color(rgb(p.text))
                        .child(line_icon(line::PENCIL, 13., p.accent))
                        .child(div().flex_1().child("Editando mensagem · Esc cancela · Enter salva"))
                        .child(
                            div()
                                .id("chat-editing-cancel")
                                .cursor_pointer()
                                .child(line_icon(line::X, 14., p.muted))
                                .on_click(cx.listener(|this, _, _, _| this.cancel_edit())),
                        ),
                )
            })
            .child(
                div()
                    .id("chat-composer")
                    .relative()
                    .min_h(px(46.))
                    .pl(px(if self.chat.editing.is_none() { 6. } else { 14. }))
                    .pr(px(6.))
                    .py(px(7.))
                    .rounded(rad(10.))
                    .bg(gpui::rgba(p.glass_elevated))
                    .border_1()
                    .border_color(if active { with_alpha(p.accent, 0.5) } else { gpui::rgba(0) })
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_text()
                    .on_click(cx.listener(|this, _, window, _| {
                        this.set_field(Field::Chat);
                        this.focus.focus(window);
                    }))
                    .child(
                        gpui::canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .when(self.chat.editing.is_none(), |d| {
                        d.child(
                            icon_button("chat-attach", false)
                                .tooltip(tip("Mandar imagem (ou cole / arraste aqui)", p))
                                .child(
                                    div()
                                        .size(px(22.))
                                        .rounded_full()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .bg(rgb(p.muted))
                                        .group_hover("chat-attach-g", move |s| s.bg(rgb(p.text)))
                                        .child(line_icon(line::PLUS, 15., p.content_solid())),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.choose_pictures(cx);
                                })),
                        )
                    })
                    .child(
                        div()
                            .id("chat-text")
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.field_mouse_down(Field::Chat, event);
                                    this.focus.focus(window);
                                    cx.notify();
                                }),
                            )
                            .flex_1()
                            .min_w(px(0.))
                            .max_h(px(220.))
                            .overflow_y_scroll()
                            .text_size(ts(FONT + 2.))
                            .line_height(ts(22.))
                            .text_color(rgb(if empty { p.muted } else { p.text }))
                            .child(if empty && !active {
                                gpui::StyledText::new(placeholder)
                            } else if empty {
                                gpui::StyledText::new(format!("▏{placeholder}")).with_highlights([
                                    (
                                        0..'▏'.len_utf8(),
                                        gpui::HighlightStyle {
                                            // Blinking only with the window in front (see
                                            // `caret_text_shown`).
                                            color: Some(
                                                gpui::rgba(if !self.window_active || crate::ui::anim::blink(self.start_time.elapsed()) {
                                                    (p.accent << 8) | 0xFF
                                                } else {
                                                    0
                                                })
                                                .into(),
                                            ),
                                            ..Default::default()
                                        },
                                    ),
                                ])
                            } else {
                                self.caret_text(Field::Chat, p)
                            }),
                    )
                    .when(count > MAX_MESSAGE - 200, |d| {
                        d.child(
                            div()
                                .text_size(ts(11.))
                                .text_color(rgb(if count > MAX_MESSAGE { p.danger } else { p.muted }))
                                .child(format!("{}", MAX_MESSAGE as i64 - count as i64)),
                        )
                    })
                    .child(
                        icon_button("chat-gif", gif_on)
                            .tooltip(tip("GIFs do Klipy", p))
                            .child(
                                div()
                                    .px(px(4.))
                                    .h(px(18.))
                                    .rounded(rad(4.))
                                    .border_2()
                                    .border_color(rgb(if gif_on { p.text } else { p.muted }))
                                    .flex()
                                    .items_center()
                                    .text_size(ts(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(if gif_on { p.text } else { p.muted }))
                                    .group_hover("chat-gif-g", move |s| s.border_color(rgb(p.text)).text_color(rgb(p.text)))
                                    .child("GIF"),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_chat_picker(Picker::Gif, 0., 0.);
                            })),
                    )
                    .child(
                        icon_button("chat-emoji", emoji_on)
                            .tooltip(tip("Emojis", p))
                            .child(
                                line_icon(line::SMILE, 21., if emoji_on { p.text } else { p.muted })
                                    .group_hover("chat-emoji-g", move |s| s.text_color(rgb(0xF5B942))),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_chat_picker(Picker::Emoji, 0., 0.);
                            })),
                    ),
            )
            .child(
                div()
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(ts(11.))
                    .text_color(rgb(p.muted))
                    .when_some(typing_line(&typing), |d, text| {
                        d.child(loading_dots(t, p.muted).opacity(0.8))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(text))
                    })
                    .child(div().flex_1())
                    .child(self.limit_note(stored, limit, p)),
            )
    }

    /// People to mention for the `@` being typed, like Discord's list above the composer.
    fn mention_list(&self, people: &[Person], raised: f32, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let selected = self.chat.suggest.min(people.len() - 1);
        let mut list = div()
            .absolute()
            .bottom(px(58. + raised))
            .left(px(16.))
            .right(px(16.))
            .p(px(6.))
            .rounded(rad(10.))
            .bg(rgb(p.panel))
            .border_1()
            .border_color(gpui::rgba(p.glass_border))
            .shadow(elevation(0.8))
            .flex()
            .flex_col()
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_size(ts(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child("MEMBROS — Tab ou Enter para mencionar"),
            );
        for (i, person) in people.iter().enumerate() {
            let (name, font, color, decoration) = self.person_look(&person.id, None, p);
            let chosen = person.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("mention-{i}")))
                    .h(px(38.))
                    .px_2()
                    .rounded(rad(6.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .when(i == selected, |d| d.bg(p.active()))
                    .hover(move |s| s.bg(p.hover()))
                    .child(decorated_avatar(self.avatar_for(&person.id), 26., decoration.as_deref(), crate::ui::anim::STILL))
                    .child(
                        styled_name(name, font.as_deref(), FONT + 1.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(color)),
                    )
                    .child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child(format!("@{}", person.username)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.complete_mention(&chosen);
                    })),
            );
        }
        list
    }

    /// "Respondendo a Ana", with the switch for pinging her and a way out, above the
    /// composer.
    fn reply_bar(&self, p: Palette, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let reply = self.chat.replying.as_ref().filter(|_| self.chat.editing.is_none())?;
        let message = self.chat_message(&reply.room, &reply.message)?;
        let (name, font, color, _) = self.author_look(message, p);
        let mine = self.me() == Some(message.author_id.as_str());
        let ping = reply.ping;
        Some(
            div()
                .id("chat-replying")
                .mb(px(-6.))
                .pt(px(6.))
                .pb(px(12.))
                .px_3()
                .rounded_t(rad(10.))
                .bg(gpui::rgba(p.glass_elevated))
                .opacity(0.95)
                .flex()
                .items_center()
                .gap_2()
                .text_size(ts(FONT_SM))
                .text_color(rgb(p.muted))
                .child(line_icon(line::REPLY, 14., p.muted))
                .child(div().flex_shrink_0().child("Respondendo a"))
                .child(
                    styled_name(name, font.as_deref(), FONT_SM)
                        .min_w(px(0.))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color)),
                )
                .child(div().flex_1())
                .when(!mine, |d| {
                    d.child(
                        div()
                            .id("chat-reply-ping")
                            .flex_shrink_0()
                            .px(px(6.))
                            .h(px(20.))
                            .rounded(rad(5.))
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .cursor_pointer()
                            .font_weight(FontWeight::BOLD)
                            .text_size(ts(11.))
                            .text_color(rgb(if ping { p.accent } else { p.muted }))
                            .hover(move |s| s.bg(p.hover()))
                            .tooltip(tip(
                                if ping { "Quem escreveu vai ser mencionado. Clique para não mencionar." } else { "Clique para mencionar quem escreveu." },
                                p,
                            ))
                            .child(line_icon(line::AT, 13., if ping { p.accent } else { p.muted }))
                            .child(if ping { "ATIVADO" } else { "DESATIVADO" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(reply) = &mut this.chat.replying {
                                    reply.ping = !reply.ping;
                                }
                            })),
                    )
                })
                .child(
                    div()
                        .id("chat-reply-cancel")
                        .flex_shrink_0()
                        .size(px(22.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hover()))
                        .tooltip(tip("Cancelar resposta (Esc)", p))
                        .child(line_icon(line::X, 14., p.muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.cancel_reply();
                        })),
                ),
        )
    }

    /// The chat's thumb: its height and top in the list's `viewport`, for a scroll of
    /// `offset` out of `max`.
    fn scrollbar_thumb(viewport: f32, max: f32, offset: f32) -> (f32, f32) {
        let thumb = (viewport * viewport / (viewport + max)).max(36.).min(viewport);
        let top = (viewport - thumb) * (offset / max.max(1.)).clamp(0., 1.);
        (thumb, top)
    }

    /// The scrollbar on the right of the chat: drag its thumb, or press the track above
    /// or below it to move a screen at a time.
    fn chat_scrollbar(&self, p: Palette, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let scroll = &self.chat.scroll;
        let viewport = f32::from(scroll.bounds().size.height);
        let max = f32::from(scroll.max_offset().height);
        if max < 1. || viewport < 60. {
            return None;
        }
        let offset = (-f32::from(scroll.offset().y)).clamp(0., max);
        let (thumb, top) = Self::scrollbar_thumb(viewport, max, offset);
        let dragging = self.chat.scrollbar_drag.is_some();
        let track_top = f32::from(scroll.bounds().top());
        Some(
            div()
                .id("chat-scrollbar")
                .group("chat-scrollbar")
                .absolute()
                .top_0()
                .bottom_0()
                .right(px(3.))
                .w(px(10.))
                .cursor_default()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        // A screen up or down, toward the press.
                        let y = f32::from(event.position.y) - track_top;
                        let page = (viewport - 40.).max(40.);
                        let target = if y < top { offset - page } else { offset + page };
                        this.chat.scroll.set_offset(point(px(0.), px(-target.clamp(0., max))));
                        this.chat.stick = target >= max - 1.;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("chat-scrollbar-thumb")
                        .absolute()
                        .top(px(top))
                        .h(px(thumb))
                        .left(px(2.))
                        .right(px(2.))
                        .rounded_full()
                        .bg(with_alpha(p.text, if dragging { 0.42 } else { 0.18 }))
                        .group_hover("chat-scrollbar", move |s| s.bg(with_alpha(p.text, 0.32)))
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.chat.scrollbar_drag = Some((f32::from(event.position.y), offset));
                                this.chat.stick = false;
                                cx.notify();
                            }),
                        ),
                ),
        )
    }

    /// Follows the mouse while the scrollbar's thumb is dragged.
    pub(crate) fn drag_chat_scrollbar(&mut self, y: f32) {
        let Some((from_y, from_offset)) = self.chat.scrollbar_drag else { return };
        let scroll = &self.chat.scroll;
        let viewport = f32::from(scroll.bounds().size.height);
        let max = f32::from(scroll.max_offset().height);
        let (thumb, _) = Self::scrollbar_thumb(viewport, max, from_offset);
        let target = (from_offset + (y - from_y) * max / (viewport - thumb).max(1.)).clamp(0., max);
        scroll.set_offset(point(px(0.), px(-target)));
        self.chat.stick = target >= max - 1.;
    }

    /// "12/1000 mensagens enviadas", with a heads-up near the limit.
    fn limit_note(&self, stored: u32, limit: u32, p: Palette) -> gpui::Div {
        let short = self.layout.tight();
        let (warning, color) = if stored >= limit {
            (
                Some(if short { "Limite: as antigas se apagam" } else { "Limite atingido: cada mensagem nova apaga a mais antiga" }),
                p.danger,
            )
        } else if stored >= LIMIT_WARNING.min(limit) {
            (
                Some(if short { "Perto do limite" } else { "Perto do limite: as mensagens mais antigas vão se apagar sozinhas" }),
                0xF5B942,
            )
        } else {
            (None, p.muted)
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .min_w(px(0.))
            .when_some(warning, |d, text| {
                d.child(div().min_w(px(0.)).truncate().text_color(rgb(color)).child(text))
            })
            .child(
                div()
                    .text_color(rgb(if warning.is_some() { color } else { p.muted }))
                    .font_weight(if warning.is_some() { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                    .flex_shrink_0()
                    .child(if short {
                        format!("{}/{limit}", stored.min(limit))
                    } else {
                        format!("{}/{limit} mensagens enviadas", stored.min(limit))
                    }),
            )
    }

    /// Messages plus composer for the open room.
    pub(crate) fn chat_view(&self, room: &str, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let away = !self.chat.stick
            && f32::from(self.chat.scroll.max_offset().height) + f32::from(self.chat.scroll.offset().y) > 600.;
        let writable = self.chat_writable();
        div()
            .id("chat-view")
            .relative()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .flex()
            .flex_col()
            // Files dropped on the chat are attached, like on Discord.
            .when(writable, |d| {
                d.on_drop(cx.listener(|this, paths: &gpui::ExternalPaths, _, cx| {
                    this.chat.dropping = false;
                    this.attach_files(paths.paths().to_vec());
                    cx.notify();
                }))
                .on_drag_move(cx.listener(|this, drag: &gpui::DragMoveEvent<gpui::ExternalPaths>, _, cx| {
                    let over = drag.bounds.contains(&drag.event.position);
                    if this.chat.dropping != over {
                        this.chat.dropping = over;
                        cx.notify();
                    }
                }))
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .child(self.message_list(room, p, cx))
                    .children(self.chat_scrollbar(p, cx)),
            )
            .when(self.chat.dropping && writable, |d| d.child(self.drop_hint(p)))
            .when(away, |d| {
                d.child(
                    div().relative().h(px(0.)).child(
                        div()
                            .id("chat-jump")
                            .absolute()
                            .bottom(px(6.))
                            .left(px(16.))
                            .right(px(16.))
                            .h(px(30.))
                            .px_3()
                            .rounded(rad(8.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .bg(rgb(p.accent))
                            .text_size(ts(FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(crate::ui::theme::readable_name(0xFFFFFF, p.accent)))
                            .child("Você está vendo mensagens antigas")
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child("Ir para o presente")
                                    .child(line_icon(line::ARROW_DOWN, 14., crate::ui::theme::readable_name(0xFFFFFF, p.accent))),
                            )
                            .on_click(cx.listener(|this, _, _, _| this.chat.stick = true)),
                    ),
                )
            })
            .child(self.composer(room, p, cx))
    }

    // ------------------------------------------------------------ pickers

    /// Where a picker opens: above the composer, right-aligned, or next to a message.
    fn picker_origin(&self, width: f32, height: f32, viewport: gpui::Size<Pixels>) -> (f32, f32) {
        let (vw, vh) = (f32::from(viewport.width), f32::from(viewport.height));
        let (x, y) = match self.chat.picker {
            Some(Picker::Reaction(_)) => (self.chat.picker_at.0 - width, self.chat.picker_at.1 - height / 2.),
            // Under the field's button, ending at it.
            Some(Picker::Into(_)) => (self.chat.picker_at.0 - width + 16., self.chat.picker_at.1 + 18.),
            // From the profile editor: in the middle of the window.
            _ if self.chat.gif_for.is_some() => ((vw - width) / 2., (vh - height) / 2.),
            _ => {
                let b = self.chat.composer.get();
                (f32::from(b.right()) - width, f32::from(b.top()) - height - 8.)
            }
        };
        (x.clamp(8., (vw - width - 8.).max(8.)), y.clamp(48., (vh - height - 8.).max(48.)))
    }

    pub(crate) fn chat_picker_view(&self, viewport: gpui::Size<Pixels>, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let (width, height) = if self.chat.picker == Some(Picker::Gif) { (460., 500.) } else { (440., 460.) };
        let (x, y) = self.picker_origin(width, height, viewport);
        let shown = ease_out_back(self.chat.picker_anim);
        let panel = if self.chat.picker == Some(Picker::Gif) {
            self.gif_panel(p, cx)
        } else {
            self.emoji_panel(p, cx)
        };
        div()
            .id("picker-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, _| this.close_chat_picker()))
            .child(
                div()
                    .id("picker")
                    .absolute()
                    .left(px(x))
                    .top(px(y + (1. - shown) * 12.))
                    .w(px(width))
                    .h(px(height))
                    .opacity(self.chat.picker_anim)
                    .rounded(rad(14.))
                    .bg(rgb(p.panel))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .shadow(elevation(1.2))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(panel),
            )
    }

    fn emoji_panel(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let (rows, starts) = emoji_rows(&self.chat.emoji_query, &self.settings.recent_emojis);
        let count = rows.len();
        let searching = !self.chat.emoji_query.trim().is_empty();
        let hover = self.chat.emoji_hover.and_then(emoji::find);
        let has_recent = !self.settings.recent_emojis.is_empty();
        let mut tabs = div()
            .w(px(48.))
            .flex_shrink_0()
            .py_2()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .bg(p.rail_bg());
        let tab_icons = std::iter::once(("Usados recentemente", line::CLOCK)).chain(CATEGORIES.iter().copied());
        for (i, (label, glyph)) in tab_icons.enumerate() {
            if i == 0 && !has_recent {
                continue;
            }
            let start = starts.get(i).copied();
            let scroll = self.chat.emoji_scroll.clone();
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("emoji-tab-{i}")))
                    .size(px(34.))
                    .rounded(rad(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hover()))
                    .tooltip(tip(label, p))
                    .child(line_icon(glyph, 18., p.muted))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.chat.emoji_query.clear();
                        if let Some(start) = start {
                            scroll.scroll_to_item_strict(start, gpui::ScrollStrategy::Top);
                        }
                    })),
            );
        }
        let list = gpui::uniform_list(
            "emoji-grid",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                let p = this.palette();
                let (rows, _) = emoji_rows(&this.chat.emoji_query, &this.settings.recent_emojis);
                range
                    .filter_map(|i| rows.get(i).map(|row| (i, row)))
                    .map(|(i, row)| match row {
                        Row::Title(title) => div()
                            .h(px(EMOJI_CELL))
                            .px_2()
                            .flex()
                            .items_end()
                            .pb(px(6.))
                            .text_size(ts(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.muted))
                            .child(title.clone())
                            .into_any_element(),
                        // One listener per row (not per emoji): the column comes from
                        // where the mouse is, which keeps fast scrolling light.
                        Row::Emojis(glyphs) => {
                            let at = |grid: &Rc<Cell<Bounds<Pixels>>>, x: Pixels| {
                                let column = (f32::from(x - grid.get().left()) - EMOJI_PAD) / EMOJI_CELL;
                                (column >= 0.).then_some(column as usize)
                            };
                            let lit = this.chat.emoji_hover.and_then(|hover| glyphs.iter().position(|g| *g == hover));
                            let (hovered, picked) = (glyphs.clone(), glyphs.clone());
                            let (grid, grid_click) = (this.chat.emoji_grid.clone(), this.chat.emoji_grid.clone());
                            div()
                                .id(("emoji-row", i))
                                .relative()
                                .h(px(EMOJI_CELL))
                                .px(px(EMOJI_PAD))
                                .flex()
                                .cursor_pointer()
                                .when_some(lit, |d, column| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left(px(EMOJI_PAD + column as f32 * EMOJI_CELL))
                                            .size(px(EMOJI_CELL))
                                            .rounded(rad(6.))
                                            .bg(p.hover()),
                                    )
                                })
                                .children(glyphs.iter().map(|glyph| {
                                    div()
                                        .size(px(EMOJI_CELL))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(ts(EMOJI_GLYPH))
                                        .child(*glyph)
                                }))
                                .on_mouse_move(cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                                    let glyph = at(&grid, event.position.x).and_then(|column| hovered.get(column).copied());
                                    if glyph.is_some() && this.chat.emoji_hover != glyph {
                                        this.chat.emoji_hover = glyph;
                                        cx.notify();
                                    }
                                }))
                                .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                                    let column = at(&grid_click, event.position().x);
                                    if let Some(glyph) = column.and_then(|column| picked.get(column).copied()) {
                                        this.pick_emoji(glyph);
                                    }
                                }))
                                .into_any_element()
                        }
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.chat.emoji_scroll.clone())
        .flex_1()
        .min_h(px(0.));
        let grid = self.chat.emoji_grid.clone();
        let list = div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(gpui::canvas(move |bounds, _, _| grid.set(bounds), |_, _, _, _| {}).absolute().size_full())
            .child(list);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .p(px(10.))
                    .border_b_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .child(self.field_input("emoji-search", Field::EmojiSearch, "", false, p, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .when(!searching, |d| d.child(tabs))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .flex()
                            .flex_col()
                            .when(count == 0, |d| {
                                d.items_center().justify_center().child(
                                    div().text_size(ts(FONT)).text_color(rgb(p.muted)).child("Nenhum emoji encontrado."),
                                )
                            })
                            .when(count > 0, |d| d.child(list)),
                    ),
            )
            .child(
                div()
                    .h(px(52.))
                    .flex_shrink_0()
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_3()
                    .bg(p.rail_bg())
                    .when_some(hover, |d, emoji| {
                        d.child(div().text_size(ts(28.)).child(emoji.glyph)).child(
                            div()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_size(ts(FONT + 1.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text))
                                        .truncate()
                                        .child(emoji.code()),
                                )
                                .child(
                                    div()
                                        .text_size(ts(FONT_SM))
                                        .text_color(rgb(p.muted))
                                        .truncate()
                                        .child(emoji.name),
                                ),
                        )
                    })
                    .when(hover.is_none(), |d| {
                        d.child(
                            div()
                                .text_size(ts(FONT_SM))
                                .text_color(rgb(p.muted))
                                .child("Dica: digite :nome: em qualquer texto, como :joy: ou :fogo:"),
                        )
                    }),
            )
    }

    /// A GIF in the picker: sends it on click, with the favorite star in its corner.
    fn gif_tile(&self, gif: &GifResult, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let (pick, favorite) = (gif.clone(), gif.clone());
        let group = SharedString::from(format!("gif-g-{}", gif.url));
        let tile = div()
            .id(SharedString::from(format!("gif-{}", gif.url)))
            .group(group.clone())
            .relative()
            .flex_shrink_0()
            .w(px(GIF_TILE.0))
            .h(px(GIF_TILE.1))
            .rounded(rad(8.))
            .overflow_hidden()
            .cursor_pointer()
            .bg(gpui::rgba(p.glass_elevated))
            .border_2()
            .border_color(gpui::rgba(0))
            .hover(move |s| s.border_color(rgb(p.accent)))
            .tooltip(tip_owned(if gif.title.is_empty() { "Enviar GIF".into() } else { gif.title.clone() }, p))
            .on_click(cx.listener(move |this, _, _, _| this.pick_gif(pick.clone())));
        let star_id = SharedString::from(format!("gif-star-{}", gif.url));
        tile.when_some(self.chat_image(&gif.preview), |d, image| {
            d.child(picture(image, gpui::ObjectFit::Cover, gpui::Corners::default()))
        })
        .child(self.favorite_star(star_id, group, favorite, true, p, cx))
    }

    /// Discord-like "Favoritos | Em alta" switch shown while the search is empty.
    fn gif_tabs(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let count = self.settings.favorite_gifs.len();
        let tab = |id: &'static str, label: String, star: bool, on: bool| {
            div()
                .id(id)
                .h(px(28.))
                .px(px(10.))
                .rounded_full()
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .text_size(ts(FONT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if on { p.text } else { p.muted }))
                .when(on, |d| d.bg(with_alpha(p.accent, 0.2)))
                .when(!on, move |d| d.hover(move |s| s.bg(p.hover())))
                .when(star, |d| {
                    d.child(
                        div()
                            .text_color(rgb(if on { FAVORITE_GOLD } else { p.muted }))
                            .child(icon(icons::STAR_FILL, 12.)),
                    )
                })
                .child(label)
        };
        let favorites = self.chat.gif_favorites;
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                tab("gif-tab-favorites", format!("Favoritos ({count})"), true, favorites)
                    .on_click(cx.listener(|this, _, _, _| this.chat.gif_favorites = true)),
            )
            .child(
                tab("gif-tab-trending", "Em alta".into(), false, !favorites)
                    .on_click(cx.listener(|this, _, _, _| this.chat.gif_favorites = false)),
            )
    }

    /// Favorites, newest first; a virtual list so hundreds of them stay light.
    fn gif_favorites_view(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        let count = self.settings.favorite_gifs.len();
        if count == 0 {
            return div()
                .flex_1()
                .min_h(px(0.))
                .px(px(32.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .text_center()
                .child(div().text_color(rgb(FAVORITE_GOLD)).child(icon(icons::STAR_FILL, 30.)))
                .child(
                    div()
                        .text_size(ts(FONT + 1.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text))
                        .child("Nenhum GIF favorito ainda"),
                )
                .child(div().text_size(ts(FONT_SM)).text_color(rgb(p.muted)).child(
                    "Passe o mouse num GIF, aqui ou no chat, e clique na estrela para guardá-lo nesta aba.",
                ))
                .into_any_element();
        }
        gpui::uniform_list(
            "gif-favorites",
            count.div_ceil(2),
            cx.processor(move |this, rows: std::ops::Range<usize>, _window, cx| {
                this.chat.gif_favorite_rows = rows.clone();
                let p = this.palette();
                rows.map(|row| {
                    let mut line = div().h(px(GIF_TILE.1 + GIF_GAP)).flex().gap(px(GIF_GAP));
                    for gif in this.settings.favorite_gifs.iter().skip(row * 2).take(2) {
                        line = line.child(this.gif_tile(gif, p, cx));
                    }
                    line.into_any_element()
                })
                .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.chat.gif_favorites_scroll.clone())
        .flex_1()
        .min_h(px(0.))
        .px(px(10.))
        .into_any_element()
    }

    fn gif_panel(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.start_time.elapsed().as_secs_f32();
        let searching = !self.chat.gif_query.trim().is_empty();
        let title = match self.chat.gif_shown.as_deref() {
            Some(q) if !q.is_empty() => format!("Resultados para \"{q}\""),
            _ => "Em alta".to_string(),
        };
        let mut body = div()
            .id("gif-grid")
            .flex_1()
            .min_h(px(0.))
            .px(px(10.))
            .pb(px(10.))
            .flex()
            .flex_wrap()
            .content_start()
            .gap(px(GIF_GAP))
            .overflow_y_scroll();
        match &self.chat.gif_results {
            None => body = body.items_center().justify_center().child(loading_dots(t, p.accent)),
            Some(Err(error)) => {
                body = body.items_center().justify_center().child(
                    div()
                        .max_w(px(320.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .text_center()
                        .child(line_icon(line::X, 28., p.danger))
                        .child(div().text_size(ts(FONT)).text_color(rgb(p.text)).child(error.clone())),
                )
            }
            Some(Ok(gifs)) if gifs.is_empty() => {
                body = body.items_center().justify_center().child(
                    div().text_size(ts(FONT)).text_color(rgb(p.muted)).child("Nenhum GIF encontrado."),
                )
            }
            Some(Ok(gifs)) => {
                for gif in gifs {
                    body = body.child(self.gif_tile(gif, p, cx));
                }
            }
        }
        let header = if searching {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_size(ts(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.muted))
                .child(title.to_uppercase())
        } else {
            self.gif_tabs(p, cx)
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .p(px(10.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.field_input("gif-search", Field::GifSearch, "", false, p, cx))
                    .child(header.when(self.chat.gif_loading && !self.showing_favorite_gifs(), |d| {
                        d.child(loading_dots(t, p.muted))
                    })),
            )
            .map(|d| {
                if self.showing_favorite_gifs() {
                    d.child(self.gif_favorites_view(p, cx))
                } else {
                    d.child(body)
                }
            })
            .child(
                div()
                    .h(px(28.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(p.rail_bg())
                    .text_size(ts(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child("Powered by KLIPY"),
            )
    }
}

/// The arithmetic of the message list, which builds only the rows on screen and around
/// it: the rest are spacers as tall as the rows they stand for.
mod virtual_list {
    use std::ops::Range;

    /// A child of the message list.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Child {
        /// "Carregar mensagens anteriores", or the start of the conversation.
        Lead,
        /// Rows left out: one empty block as tall as them.
        Spacer(Range<usize>),
        /// The line of a new day, above the row.
        Day(usize),
        Row(usize),
        /// A message on its way, or the space below the last one.
        Rest,
    }

    /// Where each row starts with rows of `heights` one after the other from 0, and
    /// where the last one ends.
    pub fn tops(heights: &[f32]) -> Vec<f32> {
        let mut tops = Vec::with_capacity(heights.len() + 1);
        let mut y = 0.;
        tops.push(y);
        for height in heights {
            y += height;
            tops.push(y);
        }
        tops
    }

    /// The rows (starting at `tops`) reaching into `from..to`.
    pub fn meeting(tops: &[f32], from: f32, to: f32) -> Range<usize> {
        let rows = tops.len() - 1;
        let start = tops[1..].partition_point(|&bottom| bottom <= from);
        let end = tops[..rows].partition_point(|&top| top < to);
        start..end.max(start)
    }

    /// The row at `y`, and how far into it `y` is; none above the first row.
    pub fn at(tops: &[f32], y: f32) -> Option<(usize, f32)> {
        let rows = tops.len() - 1;
        if rows == 0 || y < tops[0] {
            return None;
        }
        let row = tops[..rows].partition_point(|&top| top <= y) - 1;
        Some((row, y - tops[row]))
    }

    /// The children before the messages on their way: the lead, then the rows `built`
    /// (with their day lines, from `days`) and spacers for the others.
    pub fn children(built: &[bool], days: &[bool]) -> Vec<Child> {
        let mut children = vec![Child::Lead];
        let mut row = 0;
        while row < built.len() {
            if built[row] {
                if days[row] {
                    children.push(Child::Day(row));
                }
                children.push(Child::Row(row));
                row += 1;
            } else {
                let start = row;
                while row < built.len() && !built[row] {
                    row += 1;
                }
                children.push(Child::Spacer(start..row));
            }
        }
        children
    }

    /// The child where `row` starts, and how far into the child (a spacer's) it does.
    pub fn child_of(children: &[Child], tops: &[f32], row: usize) -> Option<(usize, f32)> {
        children.iter().enumerate().find_map(|(ix, child)| match child {
            Child::Day(of) | Child::Row(of) if *of == row => Some((ix, 0.)),
            Child::Spacer(rows) if rows.contains(&row) => Some((ix, tops[row] - tops[rows.start])),
            _ => None,
        })
    }

    /// What a layout of `children`, laid out with their tops at `child_tops`, says of
    /// rows given `heights` (in its spacers).
    pub struct Measure {
        /// The height of each row built: from its top (its day line's) to the next child's.
        pub rows: Vec<(usize, f32)>,
        /// Where each row started, from the first one, as in `tops`.
        pub tops: Vec<f32>,
        /// How far below the top of the list the first row started.
        pub first: f32,
    }

    pub fn measure(children: &[Child], child_tops: &[f32], heights: &[f32]) -> Option<Measure> {
        if children.len() != child_tops.len() || children.first() != Some(&Child::Lead) {
            return None;
        }
        let count = heights.len();
        let mut rows = Vec::new();
        let mut tops = vec![0.; count + 1];
        let mut end = None;
        for (ix, child) in children.iter().enumerate() {
            match child {
                Child::Lead | Child::Day(_) => {}
                Child::Row(row) if *row < count => {
                    let start = if children[ix - 1] == Child::Day(*row) { ix - 1 } else { ix };
                    tops[*row] = child_tops[start];
                    rows.push((*row, child_tops.get(ix + 1)? - child_tops[start]));
                }
                Child::Spacer(spaced) if spaced.end <= count => {
                    let mut y = child_tops[ix];
                    for row in spaced.clone() {
                        tops[row] = y;
                        y += heights[row];
                    }
                }
                Child::Rest => {
                    end.get_or_insert(child_tops[ix]);
                }
                Child::Row(_) | Child::Spacer(_) => return None,
            }
        }
        tops[count] = end?;
        let first = tops[0];
        for top in &mut tops {
            *top -= first;
        }
        Some(Measure { rows, tops, first: first - child_tops[0] })
    }

    /// Up to `count` rows neither `built` nor `known`, the nearest to `around` first.
    pub fn to_measure(built: &[bool], known: &[bool], around: Range<usize>, count: usize) -> Vec<usize> {
        let rows = built.len();
        let (mut up, mut down) = (around.start.min(rows), around.end.min(rows));
        let mut found = Vec::new();
        let wanted = |row: usize| !built[row] && !known[row];
        while found.len() < count && (up > 0 || down < rows) {
            if up > 0 {
                up -= 1;
                if wanted(up) {
                    found.push(up);
                }
            }
            if found.len() < count && down < rows {
                if wanted(down) {
                    found.push(down);
                }
                down += 1;
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use virtual_list::{Child, child_of, children, measure, meeting, to_measure, tops};

    #[test]
    fn rows_meeting_a_range_come_from_their_heights() {
        let tops = tops(&[10., 20., 30.]);
        assert_eq!(tops, [0., 10., 30., 60.]);
        assert_eq!(meeting(&tops, 15., 35.), 1..3);
        assert_eq!(meeting(&tops, 10., 30.), 1..2);
        assert_eq!(meeting(&tops, -50., -1.), 0..0);
        assert_eq!(meeting(&tops, 60., 90.), 3..3);
        assert_eq!(meeting(&tops, -50., 500.), 0..3);
        assert_eq!(meeting(&[0.], 0., 100.), 0..0);
        assert_eq!(virtual_list::at(&tops, 35.), Some((2, 5.)));
        assert_eq!(virtual_list::at(&tops, 0.), Some((0, 0.)));
        assert_eq!(virtual_list::at(&tops, -3.), None);
        assert_eq!(virtual_list::at(&[0.], 5.), None);
    }

    #[test]
    fn rows_left_out_become_one_spacer_each_run() {
        let built = [false, false, true, true, false, true];
        let days = [true, false, true, false, true, false];
        let kids = children(&built, &days);
        assert_eq!(
            kids,
            [Child::Lead, Child::Spacer(0..2), Child::Day(2), Child::Row(2), Child::Row(3), Child::Spacer(4..5), Child::Row(5)]
        );
        let tops = tops(&[10., 20., 30., 40., 50., 60.]);
        // A spacer is as tall as its rows; a row inside one starts that far into it.
        assert_eq!(tops[2] - tops[0], 30.);
        assert_eq!(child_of(&kids, &tops, 1), Some((1, 10.)));
        assert_eq!(child_of(&kids, &tops, 2), Some((2, 0.)));
        assert_eq!(child_of(&kids, &tops, 3), Some((4, 0.)));
        assert_eq!(child_of(&kids, &tops, 4), Some((5, 0.)));
        assert_eq!(child_of(&kids, &tops, 6), None);
        assert_eq!(children(&[], &[]), [Child::Lead]);
    }

    #[test]
    fn a_layout_measures_its_rows_and_places_the_others() {
        // Lead 50 tall, rows 0-1 left out (guessed 10 and 20), row 2 with its day line
        // (16 + 30), row 3 (25), then the space at the bottom.
        let kids = [Child::Lead, Child::Spacer(0..2), Child::Day(2), Child::Row(2), Child::Row(3), Child::Rest];
        let child_tops = [100., 150., 180., 196., 226., 251.];
        let laid = measure(&kids, &child_tops, &[10., 20., 99., 99.]).unwrap();
        assert_eq!(laid.rows, [(2, 46.), (3, 25.)]);
        assert_eq!(laid.tops, [0., 10., 30., 76., 101.]);
        assert_eq!(laid.first, 50.);
        // Another layout than the children built: nothing to learn from it.
        assert!(measure(&kids, &child_tops[1..], &[10., 20., 99., 99.]).is_none());
        assert!(measure(&kids, &child_tops, &[10.]).is_none());
    }

    #[test]
    fn the_row_at_the_top_stays_put_when_rows_above_are_measured() {
        // Rows guessed 40 tall; the list's top is 15 into row 3.
        let guessed = tops(&[40.; 6]);
        let (row, within) = virtual_list::at(&guessed, 135.).unwrap();
        assert_eq!((row, within), (3, 15.));
        // Rows 1 and 2 turn out 70 and 25 tall: the same point of row 3 is now where the
        // top of the list goes, 15 further down, and is asked to stay at the top.
        let real = tops(&[40., 70., 25., 40., 40., 40.]);
        assert_eq!(real[row] + within, 150.);
        let kids = children(&[false, true, true, true, true, false], &[false; 6]);
        let (child, into) = child_of(&kids, &real, row).unwrap();
        assert_eq!((child, into + within), (4, 15.));
        // Anchored in a spacer, it lands as far into it.
        let kids = children(&[false; 6], &[false; 6]);
        assert_eq!(child_of(&kids, &real, row), Some((1, 135.)));
    }

    #[test]
    fn rows_to_measure_are_the_nearest_unknown_ones() {
        let built = [false, false, false, true, true, false, false, false];
        let known = [false, true, false, false, false, false, true, false];
        assert_eq!(to_measure(&built, &known, 3..5, 10), [2, 5, 0, 7]);
        assert_eq!(to_measure(&built, &known, 3..5, 2), [2, 5]);
        assert_eq!(to_measure(&built, &known, 9..9, 1), [7]);
        assert!(to_measure(&[], &[], 0..0, 4).is_empty());
    }

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_724), (2026, 9, 28));
        assert_eq!(civil(11_016), (2000, 2, 29));
    }

    #[test]
    fn typing_and_reaction_lines_read_naturally() {
        assert_eq!(typing_line(&[]), None);
        assert_eq!(typing_line(&["Ana".into()]).unwrap(), "Ana está digitando…");
        assert_eq!(typing_line(&["Ana".into(), "Bia".into()]).unwrap(), "Ana e Bia estão digitando…");
        assert_eq!(typing_line(&["a".into(), "b".into(), "c".into(), "d".into()]).unwrap(), "Várias pessoas estão digitando…");
        assert_eq!(reaction_line(&["Ana".into()], "😂"), "Ana reagiu com 😂");
        assert_eq!(reaction_line(&["Ana".into(), "Bia".into(), "Caio".into()], "🔥"), "Ana, Bia e Caio reagiram com 🔥");
    }

    fn gif(url: &str) -> GifResult {
        GifResult {
            id: url.into(),
            title: String::new(),
            url: url.into(),
            width: 220,
            height: 124,
            preview: url.into(),
            preview_width: 220,
            preview_height: 124,
            sig: "s".into(),
        }
    }

    #[test]
    fn favorite_gifs_toggle_newest_first_up_to_the_limit() {
        let mut favorites = Vec::new();
        assert_eq!(toggle_favorite(&mut favorites, gif("a")), Some(true));
        assert_eq!(toggle_favorite(&mut favorites, gif("b")), Some(true));
        assert_eq!(favorites.iter().map(|g| g.url.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        // The same GIF from a message (other id and preview) unstars it.
        let from_chat = ChatGif { url: "a".into(), width: 220, height: 124, title: String::new(), sig: "s".into() };
        assert_eq!(toggle_favorite(&mut favorites, from_chat.gif_result().unwrap()), Some(false));
        assert_eq!(favorites.len(), 1);
        let unsigned = ChatGif { sig: String::new(), ..from_chat };
        assert!(unsigned.gif_result().is_none());
        favorites = (0..MAX_FAVORITE_GIFS).map(|i| gif(&i.to_string())).collect();
        assert_eq!(toggle_favorite(&mut favorites, gif("new")), None);
        assert_eq!(toggle_favorite(&mut favorites, gif("7")), Some(false));
    }

    #[test]
    fn emoji_rows_have_titles_and_full_rows() {
        let (rows, starts) = emoji_rows("", &[]);
        assert_eq!(starts.len(), CATEGORIES.len() + 1);
        assert!(matches!(rows[starts[1]], Row::Title(_)));
        assert!(rows.iter().all(|r| match r {
            Row::Emojis(g) => !g.is_empty() && g.len() <= EMOJIS_PER_ROW,
            Row::Title(_) => true,
        }));
        let (found, _) = emoji_rows("joy", &[]);
        assert!(matches!(&found[1], Row::Emojis(g) if g[0] == "😂"));
    }
}
