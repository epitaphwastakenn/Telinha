//! Friends and private conversations (Discord's Home): the friends page with its
//! tabs, adding friends by @username, "Ativo agora", the private conversation header
//! and the friend's profile panel. A private conversation is a two-person room on the
//! server, so streaming, presence and watching reuse the group machinery, and only
//! the two friends can ever join it.

use crate::ui::anim::ease_out_back;
use crate::ui::decorations::status_avatar;
use crate::ui::fonts::styled_name;
use crate::ui::icons::{self, icon, line, line_icon};
use crate::ui::theme::{
    FONT, FONT_SM, Palette, RAIL_W, dn, mix, rad, ts, with_alpha,
};
use crate::ui::toast::ToastKind;
use crate::ui::widgets::{Tone, btn, elevation, group_avatar, group_glyph, icon_btn, tip, tip_keys, tip_owned};
use crate::{Field, Message, SealScreenApp};
use gpui::{Context, FontWeight, SharedString, Window, div, prelude::*, px, rgb};
use sealscreen_cloud::{Api, Friend, FriendList, Group, Member, User};
use std::{
    collections::{HashMap, HashSet},
    thread,
    time::{Duration, Instant},
};

/// How often the friends list (requests, new friends) is refreshed.
pub const FRIENDS_POLL: Duration = Duration::from_secs(15);
/// `settings.last_room` value for the friends page.
const HOME_ROOM: &str = "@home";

#[derive(Clone, Copy, PartialEq)]
pub enum FriendsTab {
    Online,
    All,
    Pending,
    Add,
}

/// Where a friend is right now, as far as our rooms can tell.
#[derive(Clone, PartialEq)]
pub enum Presence {
    /// Streaming in `room`; `private` when that is your conversation with them.
    Live { room: String, private: bool },
    Online,
    Offline,
}

impl Presence {
    fn rank(&self) -> u8 {
        match self {
            Presence::Live { .. } => 0,
            Presence::Online => 1,
            Presence::Offline => 2,
        }
    }
}

/// See `SealScreenApp::whereabouts`.
#[derive(Default)]
pub(crate) struct Whereabouts<'a> {
    live: HashMap<&'a str, &'a str>,
    online: HashSet<&'a str>,
}

fn member_of(user: &User) -> Member {
    Member {
        id: user.id.clone(),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        avatar_version: user.avatar_version,
        name_color: user.name_color,
        bio: user.bio.clone(),
        decoration: user.decoration.clone(),
        nameplate: user.nameplate.clone(),
        profile_theme: user.profile_theme.clone(),
        name_font: user.name_font.clone(),
        avatar_animated: user.avatar_animated,
        banner_version: user.banner_version,
        banner_color: user.banner_color,
        banner_animated: user.banner_animated,
        role: "member".into(),
        roles: Vec::new(),
    }
}

/// Server errors read "message (HTTP 404)"; show just the message, capitalized.
pub(crate) fn friendly(error: String) -> String {
    let text = error
        .rsplit_once(" (HTTP ")
        .map_or(error.as_str(), |(message, _)| message)
        .trim();
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect::<String>() + ".",
        None => "Algo deu errado.".into(),
    }
}

/// "28 de set. de 2026" for a Unix time in milliseconds (UTC).
pub fn format_date(ms: i64) -> String {
    const MONTHS: [&str; 12] = [
        "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.",
        "dez.",
    ];
    // Days to civil date (Howard Hinnant's algorithm).
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{day} de {} de {year}", MONTHS[(month - 1) as usize])
}

/// Round icon button used on friend rows (message, accept, decline…).
fn round_action(
    id: String,
    glyph: &'static str,
    hover: u32,
    p: Palette,
) -> gpui::Stateful<gpui::Div> {
    let group = SharedString::from(format!("{id}-group"));
    div()
        .id(SharedString::from(id))
        .group(group.clone())
        .size(px(36.))
        .flex_shrink_0()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(with_alpha(p.base, 0.5))
        .hover(move |s| s.bg(with_alpha(p.base, 0.8)))
        .child(line_icon(glyph, 18., p.muted).group_hover(group, move |s| s.text_color(rgb(hover))))
}

fn section_label(text: String, p: Palette) -> gpui::Div {
    div()
        .pt(px(16.))
        .pb(px(8.))
        .text_size(ts(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(p.muted))
        .child(text)
}

fn empty_state(glyph: &'static str, title: &'static str, text: String, p: Palette) -> gpui::Div {
    div()
        .flex_1()
        .py(px(48.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .text_center()
        .child(
            div()
                .size(px(112.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(with_alpha(p.accent, 0.08))
                .border_1()
                .border_color(with_alpha(p.accent, 0.2))
                .child(line_icon(glyph, 48., p.accent)),
        )
        .child(
            div()
                .mt_2()
                .text_size(ts(17.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.text))
                .child(title),
        )
        .child(
            div()
                .max_w(px(380.))
                .text_size(ts(FONT))
                .text_color(rgb(p.muted))
                .child(text),
        )
}

/// Small red counter bubble (pending requests, notifications).
pub fn badge(count: usize, p: Palette) -> gpui::Div {
    div()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(4.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(p.danger))
        .text_size(ts(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(0xFFFFFF))
        .child(if count > 99 { "99+".to_string() } else { count.to_string() })
}

impl SealScreenApp {
    pub(crate) fn friend(&self, user_id: &str) -> Option<&Friend> {
        self.friends.friends.iter().find(|f| f.user.id == user_id)
    }

    pub(crate) fn friend_by_dm(&self, dm_id: &str) -> Option<&Friend> {
        self.friends
            .friends
            .iter()
            .find(|f| f.dm_id.as_deref() == Some(dm_id))
    }

    /// The friend on the other side of the open private conversation.
    pub(crate) fn dm_partner(&self) -> Option<&Friend> {
        self.selected
            .as_ref()
            .filter(|g| g.is_dm())
            .and_then(|g| self.friend_by_dm(&g.id))
    }

    /// Anyone we know from the friends list or a pending request.
    pub(crate) fn known_user(&self, user_id: &str) -> Option<&User> {
        self.friend(user_id).map(|f| &f.user).or_else(|| {
            self.friends
                .incoming
                .iter()
                .chain(&self.friends.outgoing)
                .find(|r| r.user.id == user_id)
                .map(|r| &r.user)
        })
    }

    pub(crate) fn presence(&self, friend: &Friend) -> Presence {
        let id = &friend.user.id;
        let streams_in = |room: &String| {
            self.room_streams
                .get(room)
                .is_some_and(|streams| streams.iter().any(|s| &s.user_id == id))
        };
        self.presence_from(
            friend,
            || self.groups.iter().find(|g| streams_in(&g.id)).map(|g| g.id.as_str()),
            || self.groups.iter().any(|g| self.room_online.get(&g.id).is_some_and(|set| set.contains(id))),
        )
    }

    /// `presence` of `friend`, looked up in the groups' `whereabouts` (for lists, which
    /// would otherwise search every group for each friend).
    pub(crate) fn presence_in(&self, friend: &Friend, groups: &Whereabouts) -> Presence {
        let id = friend.user.id.as_str();
        self.presence_from(friend, || groups.live.get(id).copied(), || groups.online.contains(id))
    }

    /// Who is live in our groups (the first group, in the rail's order, for someone
    /// live in several) and who is online in them, gathered once for a list of friends.
    pub(crate) fn whereabouts(&self) -> Whereabouts<'_> {
        let mut found = Whereabouts::default();
        for group in &self.groups {
            for stream in self.room_streams.get(&group.id).into_iter().flatten() {
                found.live.entry(stream.user_id.as_str()).or_insert(group.id.as_str());
            }
            found.online.extend(self.room_online.get(&group.id).into_iter().flatten().map(String::as_str));
        }
        found
    }

    /// `presence` of `friend`, given the group they are live in and whether they are
    /// online in one: streaming in your private conversation comes first.
    fn presence_from<'a>(
        &self,
        friend: &Friend,
        live_in: impl FnOnce() -> Option<&'a str>,
        online_in_group: impl FnOnce() -> bool,
    ) -> Presence {
        let id = &friend.user.id;
        if let Some(dm) = friend.dm_id.as_ref().filter(|dm| {
            self.room_streams
                .get(*dm)
                .is_some_and(|streams| streams.iter().any(|s| &s.user_id == id))
        }) {
            return Presence::Live {
                room: dm.clone(),
                private: true,
            };
        }
        if let Some(room) = live_in() {
            return Presence::Live {
                room: room.to_string(),
                private: false,
            };
        }
        let online_in_dm = friend
            .dm_id
            .as_ref()
            .and_then(|dm| self.room_online.get(dm))
            .is_some_and(|set| set.contains(id));
        if online_in_dm || online_in_group() {
            Presence::Online
        } else {
            Presence::Offline
        }
    }

    pub(crate) fn presence_label(&self, presence: &Presence, p: Palette) -> (String, u32) {
        match presence {
            Presence::Live { private: true, .. } => ("Transmitindo para você".into(), p.danger),
            Presence::Live { room, .. } => (format!("Ao vivo em {}", self.group_name(room)), p.danger),
            Presence::Online => ("Online".into(), p.green),
            Presence::Offline => ("Offline".into(), p.muted),
        }
    }

    pub(crate) fn load_friends(&mut self) {
        self.friends_loading = true;
        self.friends_polled = Instant::now();
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let _ = tx.send(Message::Friends(api.friends().map_err(|e| e.to_string())));
        });
    }

    /// Takes a fresh friends list: announces news, opens rooms of new friends and closes
    /// the ones of friendships that ended. Returns whether anything shown changed (most
    /// refreshes bring the same list).
    pub(crate) fn apply_friends(&mut self, list: FriendList, window: &mut Window) -> bool {
        if self.friends_loaded {
            for request in &list.incoming {
                if !self.friends.incoming.iter().any(|r| r.user.id == request.user.id) {
                    self.toast(
                        ToastKind::Info,
                        format!("{} (@{}) quer ser seu amigo.", request.user.display_name, request.user.username),
                    );
                }
            }
            for friend in &list.friends {
                if self.friends.outgoing.iter().any(|r| r.user.id == friend.user.id) {
                    self.toast(
                        ToastKind::Success,
                        format!("{} aceitou seu pedido de amizade.", friend.user.display_name),
                    );
                }
            }
        }
        let rooms: HashSet<String> = list.friends.iter().filter_map(|f| f.dm_id.clone()).collect();
        let ended: Vec<String> = self.dm_rooms.difference(&rooms).cloned().collect();
        // The news announced above comes with a changed list.
        let changed = !ended.is_empty() || list != self.friends;
        for room in ended {
            self.forget_group(&room, window);
        }
        let people: Vec<_> = list
            .friends
            .iter()
            .map(|f| &f.user)
            .chain(list.incoming.iter().chain(&list.outgoing).map(|r| &r.user))
            .map(|u| (u.id.clone(), u.avatar_version, u.banner_version))
            .collect();
        for (id, avatar, banner) in people {
            self.request_avatar(id.clone(), avatar);
            self.request_banner(id, banner);
        }
        self.friends = list;
        self.friends_loaded = true;
        for room in rooms {
            if self.dm_rooms.insert(room.clone()) {
                self.watch_room(room);
            }
        }
        changed
    }

    /// Stand-in for a private conversation until the server's copy arrives.
    pub(crate) fn dm_placeholder(&self, room: &str) -> Option<Group> {
        let friend = self.friend_by_dm(room)?;
        let me = self.user.as_ref()?;
        Some(Group {
            id: room.to_string(),
            name: friend.user.display_name.clone(),
            owner_id: String::new(),
            icon_version: 0,
            kind: "dm".into(),
            members: vec![member_of(me), member_of(&friend.user)],
            channels: Vec::new(),
            roles: Vec::new(),
        })
    }

    pub(crate) fn open_dm(&mut self, user_id: &str) {
        if let Some(room) = self.friend(user_id).and_then(|f| f.dm_id.clone()) {
            self.select_group(room);
        }
    }

    /// Shows the friends page, leaving whatever room was open.
    pub(crate) fn go_home(&mut self) {
        self.home = true;
        self.friend_menu = None;
        self.create_group_open = false;
        if self.settings.last_room.as_deref() != Some(HOME_ROOM) {
            self.settings.last_room = Some(HOME_ROOM.into());
            self.settings.save();
        }
        if self.selected.take().is_some() {
            // Home is at the top of the rail: it comes down from above.
            self.group_dir = -1.;
            self.rail_pop = Some(("home".into(), Instant::now()));
            self.invite_code = None;
            self.invite_menu_open = false;
            self.member_menu = None;
            self.focused = None;
            self.stream_menu = None;
            self.volume_dragging = None;
            self.group_settings_open = false;
            self.streams.clear();
        }
        self.chat_room_changed();
    }

    /// Reopens where the user left off: a group, a private conversation or Home.
    pub(crate) fn open_initial_room(&mut self) {
        let last = self.settings.last_room.clone();
        if last.as_deref() == Some(HOME_ROOM) {
            return self.go_home();
        }
        let known = |id: &String| self.groups.iter().any(|g| &g.id == id) || self.dm_rooms.contains(id);
        match last
            .filter(known)
            .or_else(|| self.groups.first().map(|g| g.id.clone()))
        {
            Some(id) => self.select_group(id),
            None => self.go_home(),
        }
    }

    pub(crate) fn location_title(&self) -> Option<String> {
        if let Some(friend) = self.dm_partner() {
            return Some(friend.user.display_name.clone());
        }
        if self.home {
            return Some("Amigos".into());
        }
        self.selected.as_ref().map(|g| g.name.clone())
    }

    /// Sends the request typed in the add-friend tab.
    pub(crate) fn send_friend_request(&mut self) {
        let username = self.add_friend.trim().trim_start_matches('@').to_string();
        if !username.is_empty() {
            self.add_friend_status = None;
            self.request_friendship(username, false);
        }
    }

    /// Sends a friend request to `username`; `from_card` answers with a toast.
    pub(crate) fn request_friendship(&mut self, username: String, from_card: bool) {
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = api.add_friend(&username).map_err(|e| e.to_string());
            let _ = tx.send(Message::FriendAdded(from_card, result));
        });
    }

    pub(crate) fn friend_added(
        &mut self,
        from_card: bool,
        result: Result<sealscreen_cloud::FriendAdded, String>,
    ) {
        let outcome = result
            .map(|added| {
                let name = added
                    .user
                    .map(|u| format!("@{}", u.username))
                    .unwrap_or_else(|| "essa pessoa".into());
                if added.status == "accepted" {
                    format!("Pronto! Agora você e {name} são amigos.")
                } else {
                    format!("Pedido de amizade enviado para {name}.")
                }
            })
            .map_err(friendly);
        if from_card {
            match outcome {
                Ok(text) => self.toast(ToastKind::Success, text),
                Err(text) => self.toast(ToastKind::Error, text),
            }
        } else {
            if outcome.is_ok() {
                self.add_friend.clear();
                if self.active_field == Field::AddFriend {
                    self.set_field(Field::AddFriend);
                }
            }
            self.add_friend_status = Some(outcome);
        }
        self.load_friends();
    }

    fn friend_job(&mut self, done: String, job: impl FnOnce(&Api) -> anyhow::Result<()> + Send + 'static) {
        let (api, tx) = (self.api.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = job(&api).map(|()| done).map_err(|e| friendly(e.to_string()));
            let _ = tx.send(Message::FriendAction(result));
        });
    }

    pub(crate) fn accept_friend(&mut self, user_id: String, name: String) {
        self.friends.incoming.retain(|r| r.user.id != user_id);
        self.friend_job(format!("Agora você e {name} são amigos!"), move |api| {
            api.accept_friend(&user_id)
        });
    }

    /// Declines, cancels or ends a friendship; ending one closes the private room.
    pub(crate) fn remove_friend(&mut self, user_id: String, done: String, window: &mut Window) {
        if let Some(room) = self.friend(&user_id).and_then(|f| f.dm_id.clone()) {
            self.forget_group(&room, window);
        }
        self.friends.friends.retain(|f| f.user.id != user_id);
        self.friends.incoming.retain(|r| r.user.id != user_id);
        self.friends.outgoing.retain(|r| r.user.id != user_id);
        self.friend_menu = None;
        self.friend_remove_confirm = false;
        self.friend_job(done, move |api| api.remove_friend(&user_id));
    }

    pub(crate) fn join_with_code(&mut self) {
        let code = self.join_code.trim().to_string();
        if code.is_empty() {
            return;
        }
        if !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            self.toast(ToastKind::Error, "Esse código de convite não é válido.");
            return;
        }
        self.accept_invite(code);
    }

    /// Opens (or switches to) the room where `user_id` streams and starts watching.
    pub(crate) fn watch_friend(&mut self, user_id: String, room: String) {
        if self.selected.as_ref().map(|g| g.id.as_str()) != Some(room.as_str()) {
            self.select_group(room);
        }
        self.watch_stream(user_id);
    }

    pub(crate) fn open_friend_menu(&mut self, user_id: String, x: f32, y: f32, window: &Window) {
        let viewport = window.viewport_size();
        let (width, height, edge) = (220.0, 150.0, 8.0);
        self.friend_menu_x = x.clamp(edge, (f32::from(viewport.width) - width - edge).max(edge));
        self.friend_menu_y = y.clamp(edge, (f32::from(viewport.height) - height - edge).max(edge));
        self.friend_menu = Some(user_id);
        self.friend_menu_anim = 0.;
        self.friend_remove_confirm = false;
        self.profile_card = None;
    }

    // ---------------------------------------------------------------- views

    pub(crate) fn friends_page(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let pending = self.friends.incoming.len() + self.pending_invites.len();
        // The selected tab's background springs from tab to tab (`friends_tabs`).
        self.friends_tabs.mark(true);
        let tab = |id: &'static str, label: &'static str, which: FriendsTab| {
            let on = self.friends_tab == which;
            div()
                .id(id)
                .relative()
                .h(px(28.))
                .px(px(10.))
                .flex_shrink_0()
                .rounded(rad(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .text_size(ts(FONT + 1.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if on { p.text } else { p.muted }))
                .when(on, |d| d.child(self.friends_tabs.target.cover()))
                .when(!on, move |d| d.hover(move |s| s.bg(p.hover()).text_color(rgb(p.text))))
                .child(label)
                .on_click(cx.listener(move |this, _, _, _| {
                    this.friends_tab = which;
                    this.set_field(if which == FriendsTab::Add { Field::AddFriend } else { Field::Search });
                }))
        };
        let adding = self.friends_tab == FriendsTab::Add;
        let green = mix(p.green, 0x000000, 0.28);
        let (tight, compact) = (self.layout.tight(), self.layout.content < 470.);
        let header = div()
            .relative()
            .h(px(48.))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(gpui::rgba(p.glass_border))
            .overflow_hidden()
            .child(self.friends_tabs.origin.corner())
            .children(self.friends_tabs.highlight().map(|selected| {
                let selected = selected.rounded(rad(6.));
                if adding { selected.bg(with_alpha(p.green, 0.14)) } else { selected.bg(p.active()) }
            }))
            .child(line_icon(line::USERS, 20., p.muted))
            .when(!tight, |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .text_size(ts(15.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text))
                        .child("Amigos"),
                )
                .child(div().w(px(1.)).h(px(24.)).flex_shrink_0().bg(gpui::rgba(p.glass_border)))
            })
            .child(tab("friends-tab-online", "Online", FriendsTab::Online))
            .child(tab("friends-tab-all", "Todos", FriendsTab::All))
            .child(
                tab("friends-tab-pending", "Pendentes", FriendsTab::Pending)
                    .when(pending > 0, |d| d.child(badge(pending, p))),
            )
            .child(
                div()
                    .id("friends-tab-add")
                    .relative()
                    .h(px(28.))
                    .px(px(10.))
                    .flex_shrink_0()
                    .rounded(rad(6.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .text_size(ts(FONT + 1.))
                    .font_weight(FontWeight::MEDIUM)
                    // Picked, its background is the tabs' sliding highlight.
                    .when(adding, |d| {
                        d.text_color(rgb(p.green)).child(self.friends_tabs.target.cover())
                    })
                    .when(!adding, |d| {
                        d.bg(rgb(green))
                            .text_color(rgb(0xFFFFFF))
                            .hover(|s| s.opacity(0.88))
                    })
                    .child(line_icon(line::USER_PLUS, 15., if adding { p.green } else { 0xFFFFFF }))
                    .when(compact, |d| d.tooltip(tip("Adicionar amigo", p)))
                    .when(!compact, |d| d.child(if tight { "Adicionar" } else { "Adicionar amigo" }))
                    .on_click(cx.listener(|this, _, _, _| {
                        this.friends_tab = FriendsTab::Add;
                        this.set_field(Field::AddFriend);
                    })),
            );
        let body = match self.friends_tab {
            FriendsTab::Add => self.add_friend_view(p, cx),
            _ => self.friends_list(p, cx),
        };
        // It comes in from the side of the tab picked, over the old one sliding away
        // (`friends_slide`). Clipped, so nothing slides over the header.
        let (slide_x, slide_alpha) = self.friends_slide.incoming(self.settings.motion_speed());
        let body = div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.friends_slide.area.cover())
            .child(
                div()
                    .relative()
                    .left(px(slide_x))
                    .opacity(slide_alpha)
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .child(body),
            );
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(header)
            .child(body)
    }

    fn friends_list(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let q = self.search_query.trim().trim_start_matches('@').to_lowercase();
        let matches = |user: &User| {
            q.is_empty()
                || user.display_name.to_lowercase().contains(&q)
                || user.username.to_lowercase().contains(&q)
        };
        let mut list = div()
            .id("friends-list")
            .flex_1()
            .min_h(px(0.))
            .px(px(20.))
            .pt(px(16.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .child(self.field_input("friends-search", Field::Search, "", false, p, cx));
        if self.friends_tab == FriendsTab::Pending {
            let incoming: Vec<_> = self.friends.incoming.iter().filter(|r| matches(&r.user)).collect();
            let outgoing: Vec<_> = self.friends.outgoing.iter().filter(|r| matches(&r.user)).collect();
            if incoming.is_empty() && outgoing.is_empty() && self.pending_invites.is_empty() {
                return list.child(empty_state(
                    line::INBOX,
                    "Nada pendente",
                    "Não há pedidos de amizade nem convites esperando por você.".into(),
                    p,
                ));
            }
            if !incoming.is_empty() {
                list = list.child(section_label(format!("RECEBIDOS — {}", incoming.len()), p));
                for request in incoming {
                    list = list.child(self.request_row(&request.user, true, p, cx));
                }
            }
            if !outgoing.is_empty() {
                list = list.child(section_label(format!("ENVIADOS — {}", outgoing.len()), p));
                for request in outgoing {
                    list = list.child(self.request_row(&request.user, false, p, cx));
                }
            }
            if !self.pending_invites.is_empty() {
                list = list.child(section_label(
                    format!("CONVITES PARA GRUPOS — {}", self.pending_invites.len()),
                    p,
                ));
                for invite in &self.pending_invites {
                    let id = invite.id.clone();
                    list = list.child(
                        div()
                            .h(dn(62.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_3()
                            .border_t_1()
                            .border_color(gpui::rgba(p.glass_border))
                            .child(group_glyph(&invite.name, 32.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .text_size(ts(FONT + 1.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.text))
                                            .truncate()
                                            .child(invite.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(ts(FONT_SM))
                                            .text_color(rgb(p.muted))
                                            .child("Convite para entrar no grupo"),
                                    ),
                            )
                            .child(
                                round_action(format!("join-invite-{id}"), line::CHECK, p.green, p)
                                    .tooltip(tip("Entrar no grupo", p))
                                    .on_click(cx.listener(move |this, _, _, _| this.accept_invite(id.clone()))),
                            ),
                    );
                }
            }
            return list;
        }
        let online_only = self.friends_tab == FriendsTab::Online;
        let groups = self.whereabouts();
        let mut rows: Vec<(&Friend, Presence)> = self
            .friends
            .friends
            .iter()
            .filter(|f| matches(&f.user))
            .map(|f| (f, self.presence_in(f, &groups)))
            .filter(|(_, presence)| !online_only || *presence != Presence::Offline)
            .collect();
        rows.sort_by_cached_key(|(friend, presence)| (presence.rank(), friend.user.display_name.to_lowercase()));
        if rows.is_empty() {
            let (glyph, title, text) = if !q.is_empty() {
                (line::SEARCH, "Ninguém encontrado", format!("Nenhum amigo corresponde a \"{}\".", self.search_query.trim()))
            } else if self.friends.friends.is_empty() {
                (
                    line::USER_PLUS,
                    "Você ainda não tem amigos",
                    "Adicione alguém pelo nome de usuário para conversar e transmitir só entre vocês.".into(),
                )
            } else {
                (
                    line::USERS,
                    "Ninguém online por aqui",
                    "Nenhum amigo está online agora. Quando alguém abrir o Telinha, aparece aqui.".into(),
                )
            };
            let mut empty = empty_state(glyph, title, text, p);
            if self.friends.friends.is_empty() && q.is_empty() {
                empty = empty.child(
                    btn("empty-add-friend", None, "Adicionar amigo", p, Tone::Primary)
                        .mt_2()
                        .on_click(cx.listener(|this, _, _, _| {
                            this.friends_tab = FriendsTab::Add;
                            this.set_field(Field::AddFriend);
                        })),
                );
            }
            return list.child(empty);
        }
        list = list.child(section_label(
            format!("{} — {}", if online_only { "ONLINE" } else { "TODOS OS AMIGOS" }, rows.len()),
            p,
        ));
        for (friend, presence) in rows {
            list = list.child(self.friend_row(friend, &presence, p, cx));
        }
        list
    }

    fn friend_row(
        &self,
        friend: &Friend,
        presence: &Presence,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let user = &friend.user;
        let id = user.id.clone();
        let art_key = format!("friend-{id}");
        let t = self.art_t_of(&art_key);
        let (label, color) = self.presence_label(presence, p);
        let live = matches!(presence, Presence::Live { .. });
        let open_id = id.clone();
        let message_id = id.clone();
        let menu_id = id.clone();
        let mut actions = div().flex().items_center().gap_2();
        if let Presence::Live { room, .. } = presence {
            let (watch_id, room) = (id.clone(), room.clone());
            actions = actions.child(
                round_action(format!("friend-watch-{id}"), line::EYE, p.danger, p)
                    .tooltip(tip("Assistir", p))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.watch_friend(watch_id.clone(), room.clone());
                    })),
            );
        }
        actions = actions
            .child(
                round_action(format!("friend-message-{id}"), line::MESSAGE, p.text, p)
                    .tooltip(tip("Abrir conversa privada", p))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_dm(&message_id);
                    })),
            )
            .child(
                round_action(format!("friend-more-{id}"), line::MORE, p.text, p)
                    .tooltip(tip("Mais", p))
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        cx.stop_propagation();
                        let at = event.position();
                        this.open_friend_menu(menu_id.clone(), f32::from(at.x), f32::from(at.y), window);
                    })),
            );
        div()
            .id(SharedString::from(format!("friend-{id}")))
            .relative()
            .children(crate::ui::nameplates::nameplate(user.nameplate.as_deref(), 8., t))
            .on_hover(self.track_art_hover(art_key, cx))
            .h(dn(62.))
            .flex_shrink_0()
            .px(px(10.))
            .mx(px(-10.))
            .rounded(rad(8.))
            .border_t_1()
            .border_color(gpui::rgba(p.glass_border))
            .flex()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover()))
            .on_click(cx.listener(move |this, _, _, _| this.open_dm(&open_id)))
            .child(status_avatar(
                self.avatar_for(&user.id),
                32.,
                user.decoration.as_deref(),
                t,
                color,
                p.content_solid(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                styled_name(user.display_name.clone(), user.name_font.as_deref(), FONT + 1.)
                                    .min_w(px(0.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(self.name_color_for(&user.id, p.content_solid(), p.text)))
                                    .truncate(),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(ts(FONT_SM))
                                    .text_color(rgb(p.muted))
                                    .child(format!("@{}", user.username)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(if live { p.danger } else { p.muted }))
                            .when(live, |d| d.child(line_icon(line::LIVE, 12., p.danger)))
                            .child(label),
                    ),
            )
            .child(actions)
    }

    fn request_row(
        &self,
        user: &User,
        incoming: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = user.id.clone();
        let art_key = format!("request-{id}");
        let t = self.art_t_of(&art_key);
        let (accept_id, accept_name) = (id.clone(), user.display_name.clone());
        let (drop_id, drop_name) = (id.clone(), user.display_name.clone());
        let card_id = id.clone();
        div()
            .id(SharedString::from(format!("request-{id}")))
            .on_hover(self.track_art_hover(art_key, cx))
            .h(dn(62.))
            .flex_shrink_0()
            .px(px(10.))
            .mx(px(-10.))
            .rounded(rad(8.))
            .border_t_1()
            .border_color(gpui::rgba(p.glass_border))
            .flex()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover()))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                let at = event.position();
                this.open_profile_card(card_id.clone(), f32::from(at.x), f32::from(at.y));
            }))
            .child(crate::ui::decorations::decorated_avatar(
                self.avatar_for(&user.id),
                32.,
                user.decoration.as_deref(),
                t,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                styled_name(user.display_name.clone(), user.name_font.as_deref(), FONT + 1.)
                                    .min_w(px(0.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(self.name_color_for(&user.id, p.content_solid(), p.text)))
                                    .truncate(),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(ts(FONT_SM))
                                    .text_color(rgb(p.muted))
                                    .child(format!("@{}", user.username)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child(if incoming {
                                "Pedido de amizade recebido"
                            } else {
                                "Pedido de amizade enviado"
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .when(incoming, |d| {
                        d.child(
                            round_action(format!("accept-friend-{id}"), line::CHECK, p.green, p)
                                .tooltip(tip("Aceitar", p))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.accept_friend(accept_id.clone(), accept_name.clone());
                                })),
                        )
                    })
                    .child(
                        round_action(format!("drop-friend-{id}"), line::X, p.danger, p)
                            .tooltip(tip(if incoming { "Recusar" } else { "Cancelar pedido" }, p))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                let done = if incoming {
                                    format!("Pedido de {drop_name} recusado.")
                                } else {
                                    format!("Pedido para {drop_name} cancelado.")
                                };
                                this.remove_friend(drop_id.clone(), done, window);
                            })),
                    ),
            )
    }

    fn add_friend_view(&self, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let ready = !self.add_friend.trim().trim_start_matches('@').is_empty();
        let username = self.user.as_ref().map(|u| u.username.clone()).unwrap_or_default();
        let copy = format!("@{username}");
        let (status_color, status) = match &self.add_friend_status {
            Some(Ok(text)) => (p.green, Some(text.clone())),
            Some(Err(text)) => (p.danger, Some(text.clone())),
            None => (p.muted, None),
        };
        div()
            .id("add-friend")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .px(px(30.))
            .py(px(22.))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(ts(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.text))
                    .child("ADICIONAR AMIGO"),
            )
            .child(
                div()
                    .text_size(ts(FONT + 0.5))
                    .text_color(rgb(p.muted))
                    .min_w(px(0.))
                    .child("Você pode adicionar amigos pelo nome de usuário deles no Telinha."),
            )
            .child(
                div()
                    .p(px(6.))
                    .rounded(rad(12.))
                    .bg(with_alpha(p.base, 0.45))
                    .border_1()
                    .border_color(match &self.add_friend_status {
                        Some(Ok(_)) => with_alpha(p.green, 0.7),
                        Some(Err(_)) => with_alpha(p.danger, 0.7),
                        None => gpui::rgba(p.glass_border),
                    })
                    .flex()
                    .when(self.layout.content < 600., |d| d.flex_col())
                    .when(self.layout.content >= 600., |d| d.items_center())
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(self.field_input("add-friend-input", Field::AddFriend, "", false, p, cx)),
                    )
                    .child(
                        btn("send-friend-request", None, "Enviar pedido de amizade", p, Tone::Primary)
                            .opacity(if ready { 1. } else { 0.5 })
                            .when(ready, |d| {
                                d.on_click(cx.listener(|this, _, _, _| this.send_friend_request()))
                            }),
                    ),
            )
            .when_some(status, |d, text| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(ts(FONT))
                        .text_color(rgb(status_color))
                        .child(line_icon(
                            if matches!(self.add_friend_status, Some(Ok(_))) { line::CHECK } else { line::X },
                            14.,
                            status_color,
                        ))
                        .child(text),
                )
            })
            .child(div().my_3().h(px(1.)).bg(gpui::rgba(p.glass_border)))
            .child(
                div()
                    .text_size(ts(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(p.muted))
                    .child("SEU NOME DE USUÁRIO"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .h(px(40.))
                            .px_3()
                            .rounded(rad(10.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .bg(with_alpha(p.base, 0.45))
                            .border_1()
                            .border_color(gpui::rgba(p.glass_border))
                            .child(line_icon(line::AT, 16., p.accent))
                            .child(
                                div()
                                    .text_size(ts(FONT + 2.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text))
                                    .child(username),
                            ),
                    )
                    .child(
                        btn("copy-username", Some(icons::COPY), "Copiar", p, Tone::Secondary).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()));
                                this.toast(ToastKind::Success, "Nome de usuário copiado.");
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .text_size(ts(FONT_SM))
                    .text_color(rgb(p.muted))
                    .child("Envie para seus amigos para eles adicionarem você."),
            )
            .child(
                div()
                    .mt_5()
                    .p_4()
                    .rounded(rad(14.))
                    .flex()
                    .items_center()
                    .gap_4()
                    .bg(with_alpha(p.accent, 0.07))
                    .border_1()
                    .border_color(with_alpha(p.accent, 0.22))
                    .child(
                        div()
                            .size(px(52.))
                            .flex_shrink_0()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(with_alpha(p.accent, 0.14))
                            .child(line_icon(line::LOCK, 24., p.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(ts(FONT + 1.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text))
                                    .child("Transmissões só entre vocês"),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .text_size(ts(FONT_SM + 0.5))
                                    .text_color(rgb(p.muted))
                                    .child("Cada amigo tem uma conversa privada. O que você compartilha nela só essa pessoa pode assistir."),
                            ),
                    ),
            )
    }

    /// Right column of the friends page: friends who are live right now.
    pub(crate) fn active_now_panel(&self, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.layout.right == crate::ui::room::RightPanel::Rail {
            return self
                .side_rail("active-now-rail", line::LIVE, "Mostrar ativo agora", p, cx)
                .into_any_element();
        }
        let fade = self.members_anim;
        let groups = self.whereabouts();
        let mut live: Vec<(&Friend, String, bool)> = self
            .friends
            .friends
            .iter()
            .filter_map(|f| match self.presence_in(f, &groups) {
                Presence::Live { room, private } => Some((f, room, private)),
                _ => None,
            })
            .collect();
        live.sort_by_key(|(_, _, private)| !*private);
        let mut list = div()
            .id("active-now-list")
            .flex_1()
            .min_h(px(0.))
            .opacity(fade)
            .flex()
            .flex_col()
            .gap_3()
            .overflow_y_scroll();
        if live.is_empty() {
            list = list.child(
                div()
                    .pt_5()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .text_center()
                    .child(line_icon(line::LIVE, 34., p.muted))
                    .child(
                        div()
                            .text_size(ts(FONT + 1.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child("Está tudo quieto por enquanto…"),
                    )
                    .child(
                        div()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(p.muted))
                            .child("Quando um amigo começar a transmitir, ele aparece aqui."),
                    ),
            );
        }
        for (friend, room, private) in live {
            let user = &friend.user;
            let stream = self
                .room_streams
                .get(&room)
                .and_then(|s| s.iter().find(|s| s.user_id == user.id));
            let quality = stream.map_or(String::new(), |s| format!("{}p · {} FPS", s.height, s.fps));
            let (watch_id, watch_room) = (user.id.clone(), room.clone());
            let where_ = if private {
                "Só para você".to_string()
            } else {
                format!("Em {}", self.group_name(&room))
            };
            let art_key = format!("active-{}", user.id);
            let art_t = self.art_t_of(&art_key);
            list = list.child(
                div()
                    .id(SharedString::from(art_key.clone()))
                    .on_hover(self.track_art_hover(art_key, cx))
                    .p_3()
                    .rounded(rad(12.))
                    .bg(with_alpha(p.base, 0.35))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(status_avatar(
                                self.avatar_for(&user.id),
                                32.,
                                user.decoration.as_deref(),
                                art_t,
                                p.danger,
                                p.channel_solid(),
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        styled_name(user.display_name.clone(), user.name_font.as_deref(), FONT + 1.)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(self.name_color_for(&user.id, p.channel_solid(), p.text)))
                                            .truncate(),
                                    )
                                    .child(
                                        div()
                                            .text_size(ts(FONT_SM))
                                            .text_color(rgb(p.muted))
                                            .truncate()
                                            .child(where_),
                                    ),
                            )
                            .when(private, |d| d.child(line_icon(line::LOCK, 14., p.accent))),
                    )
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(rad(10.))
                            .bg(gpui::rgba(p.glass_elevated))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(line_icon(line::SHARE, 20., p.danger))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .text_size(ts(FONT_SM))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.text))
                                            .child("Compartilhando a tela"),
                                    )
                                    .child(
                                        div()
                                            .text_size(ts(FONT_SM - 1.))
                                            .text_color(rgb(p.muted))
                                            .child(quality),
                                    ),
                            )
                            .child(
                                btn(
                                    SharedString::from(format!("active-watch-{}", user.id)),
                                    Some(icons::EYE),
                                    "Assistir",
                                    p,
                                    Tone::Primary,
                                )
                                .h(px(30.))
                                .px_3()
                                .text_size(ts(FONT_SM))
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.watch_friend(watch_id.clone(), watch_room.clone())
                                })),
                            ),
                    ),
            );
        }
        self.side_panel("active-now", p, cx)
            .child(
                div()
                    .h(px(32.))
                    .opacity(fade)
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_size(ts(17.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child("Ativo agora"),
                    )
                    .child(
                        icon_btn("collapse-active-now", icons::FORWARD, p, false)
                            .tooltip(tip_keys("Recolher", crate::ui::shortcuts::shown("pessoas"), p))
                            .on_click(cx.listener(|this, _, _, _| this.toggle_members())),
                    ),
            )
            .child(list)
            .into_any_element()
    }

    /// Right-hand panel frame (same width, handle and colors as the people list).
    fn side_panel(&self, id: &'static str, p: Palette, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .relative()
            .flex_shrink_0()
            .w(px(self.layout.right_w))
            .h_full()
            .p(px(14.))
            .gap(px(12.))
            .bg(p.channel_bg())
            .border_color(gpui::rgba(p.glass_border))
            .border_l(px(1.))
            .flex()
            .flex_col()
            .child(self.members_handle(p, cx))
    }

    /// Collapsed right panel: a thin rail with the button that opens it again.
    fn side_rail(
        &self,
        id: &'static str,
        glyph: &'static str,
        label: &'static str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .relative()
            .w(px(RAIL_W))
            .flex_shrink_0()
            .h_full()
            .py_2()
            .gap_2()
            .bg(p.channel_bg())
            .border_color(gpui::rgba(p.glass_border))
            .border_l(px(1.))
            .flex()
            .flex_col()
            .items_center()
            .child(self.members_handle(p, cx))
            .child(
                div()
                    .id(SharedString::from(format!("{id}-expand")))
                    .size(px(36.))
                    .rounded(rad(9.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hover()))
                    .tooltip(tip_keys(label, crate::ui::shortcuts::shown("pessoas"), p))
                    .child(line_icon(glyph, 18., p.muted))
                    .on_click(cx.listener(|this, _, _, _| this.toggle_members())),
            )
    }

    /// Header of a private conversation: who it is with and the share button.
    pub(crate) fn dm_header(&self, friend: &Friend, p: Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.art_t_of("dm-header-user");
        let user = &friend.user;
        let presence = self.presence(friend);
        let (label, color) = self.presence_label(&presence, p);
        let card_id = user.id.clone();
        div()
            .h(px(48.))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(gpui::rgba(p.glass_border))
            .child(
                div()
                    .id("dm-header-user")
                    .on_hover(self.track_art_hover("dm-header-user", cx))
                    .flex()
                    .flex_shrink()
                    .items_center()
                    .gap(px(10.))
                    .min_w(px(0.))
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                        let at = event.position();
                        this.open_profile_card(card_id.clone(), f32::from(at.x), f32::from(at.y));
                    }))
                    .child(status_avatar(
                        self.avatar_for(&user.id),
                        26.,
                        user.decoration.as_deref(),
                        t,
                        color,
                        p.content_solid(),
                    ))
                    .child(
                        styled_name(user.display_name.clone(), user.name_font.as_deref(), 15.)
                            .min_w(px(0.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(self.name_color_for(&user.id, p.content_solid(), p.text)))
                            .truncate(),
                    ),
            )
            .when(!self.layout.tight(), |d| {
                d.child(div().w(px(1.)).h(px(22.)).flex_shrink_0().bg(gpui::rgba(p.glass_border)))
                    .child(
                        div()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(ts(FONT_SM))
                            .text_color(rgb(if matches!(presence, Presence::Live { .. }) { p.danger } else { p.muted }))
                            .child(label),
                    )
            })
            .child(
                div()
                    .id("dm-private-chip")
                    .flex_shrink_0()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .bg(with_alpha(p.accent, 0.12))
                    .text_size(ts(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.accent))
                    .tooltip(tip_owned(
                        format!("Só você e {} podem entrar nesta conversa e assistir ao que é compartilhado aqui.", user.display_name),
                        p,
                    ))
                    .child(line_icon(line::LOCK, 11., p.accent))
                    .when(!self.layout.compact(), |d| d.child("Privado")),
            )
            .child(div().flex_1().min_w(px(0.)))
            // The stage covers the chat: a way back that does not need the hover
            // controls, with what arrived meanwhile.
            .when(self.dm_chat_hidden(), |d| {
                let compact = self.layout.compact();
                let unread = self.selected.as_ref().map_or(0, |g| self.dm_unread(&g.id));
                d.child(
                    btn("dm-show-chat", None, "", p, Tone::Secondary)
                        .relative()
                        .h(px(32.))
                        .when(compact, |d| d.w(px(36.)).px_0())
                        .child(line_icon(line::MESSAGE, 15., p.text))
                        .when(!compact, |d| d.child("Mostrar chat"))
                        .when(unread > 0, |d| {
                            d.child(div().absolute().top(px(-6.)).right(px(-6.)).child(badge(unread as usize, p)))
                        })
                        .tooltip(tip("Devolver o chat para baixo da tela", p))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_dm_chat();
                            cx.notify();
                        })),
                )
            })
            .child(self.share_button(p, cx))
    }

    /// Right column of a private conversation: the friend's full profile.
    pub(crate) fn dm_profile_panel(&self, friend: &Friend, p: Palette, cx: &mut Context<Self>) -> gpui::AnyElement {
        let user = &friend.user;
        let presence = self.presence(friend);
        let (label, color) = self.presence_label(&presence, p);
        if self.layout.right == crate::ui::room::RightPanel::Rail {
            let card_id = user.id.clone();
            return self
                .side_rail("dm-profile-rail", line::USERS, "Mostrar perfil", p, cx)
                .child(
                    div()
                        .id("dm-profile-rail-avatar")
                        .on_hover(self.track_art_hover("dm-profile-rail-avatar", cx))
                        .mt_1()
                        .cursor_pointer()
                        .tooltip(tip_owned(format!("{} · {label}", user.display_name), p))
                        .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, _| {
                            let at = event.position();
                            this.open_profile_card(card_id.clone(), f32::from(at.x), f32::from(at.y));
                        }))
                        .child(status_avatar(
                            self.avatar_for(&user.id),
                            32.,
                            user.decoration.as_deref(),
                            self.art_t_of("dm-profile-rail-avatar"),
                            color,
                            p.channel_solid(),
                        )),
                )
                .into_any_element();
        }
        let fade = self.members_anim;
        let Some(info) = self.profile_info(&user.id) else {
            return div().into_any_element();
        };
        let avatar_size = 80.;
        let banner_h = 110.;
        let confirm = self.friend_remove_confirm;
        let (remove_id, remove_name) = (user.id.clone(), user.display_name.clone());
        let label_style = |text: String| {
            div()
                .text_size(ts(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.muted))
                .child(text)
        };
        let mut groups = div().flex().flex_col().gap(px(2.));
        for group in &friend.mutual_groups {
            let id = group.id.clone();
            groups = groups.child(
                div()
                    .id(SharedString::from(format!("mutual-{}", group.id)))
                    .h(px(36.))
                    .px_2()
                    .mx(px(-8.))
                    .rounded(rad(8.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hover()))
                    .child(group_avatar(&group.name, self.group_icon_for(&group.id), 24.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(ts(FONT))
                            .text_color(rgb(p.text))
                            .truncate()
                            .child(group.name.clone()),
                    )
                    .on_click(cx.listener(move |this, _, _, _| {
                        if this.groups.iter().any(|g| g.id == id) {
                            this.select_group(id.clone());
                        }
                    })),
            );
        }
        let t = self.art_t_of("dm-profile-scroll");
        let content = div()
            .id("dm-profile-scroll")
            .on_hover(self.track_art_hover("dm-profile-scroll", cx))
            .flex_1()
            .min_h(px(0.))
            .opacity(fade)
            .overflow_y_scroll()
            .child(
                div()
                    .relative()
                    .child(crate::ui::profile_card::banner_strip(&info, p, banner_h, 0., t))
                    .child(
                        div()
                            .absolute()
                            .top(px(banner_h - avatar_size / 2. - 6.))
                            .left(px(14.))
                            .p(px(6.))
                            .rounded_full()
                            .bg(rgb(p.channel_solid()))
                            .child(status_avatar(
                                info.avatar.clone(),
                                avatar_size,
                                info.decoration.as_deref(),
                                t,
                                color,
                                p.channel_solid(),
                            )),
                    ),
            )
            .child(
                div()
                    .px_4()
                    .pt(px(avatar_size / 2. + 16.))
                    .pb_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .child(
                                styled_name(info.display_name.clone(), info.font.as_deref(), 20.)
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(self.name_color_for(&user.id, p.channel_solid(), p.text))),
                            )
                            .child(
                                div()
                                    .text_size(ts(FONT_SM + 0.5))
                                    .text_color(rgb(p.muted))
                                    .child(format!("@{}", info.username)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .child(
                                div()
                                    .px(px(8.))
                                    .h(px(22.))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .rounded_full()
                                    .bg(gpui::rgba(p.glass_elevated))
                                    .text_size(ts(11.))
                                    .text_color(rgb(p.text))
                                    .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                                    .child(label),
                            ),
                    )
                    .child(
                        div()
                            .p_3()
                            .rounded(rad(10.))
                            .bg(with_alpha(p.base, 0.45))
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(label_style("SOBRE MIM".into()))
                                    .child(
                                        div()
                                            .text_size(ts(FONT))
                                            .text_color(rgb(if info.bio.is_empty() { p.muted } else { p.text }))
                                            .child(if info.bio.is_empty() {
                                                "Nenhuma descrição ainda.".to_string()
                                            } else {
                                                info.bio.clone()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(label_style("AMIGOS DESDE".into()))
                                    .child(
                                        div()
                                            .text_size(ts(FONT))
                                            .text_color(rgb(p.text))
                                            .child(format_date(friend.since)),
                                    ),
                            ),
                    )
                    .when(!friend.mutual_groups.is_empty(), |d| {
                        d.child(
                            div()
                                .p_3()
                                .rounded(rad(10.))
                                .bg(with_alpha(p.base, 0.45))
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(label_style(format!("GRUPOS EM COMUM — {}", friend.mutual_groups.len())))
                                .child(groups),
                        )
                    })
                    .child(
                        div()
                            .id("dm-remove-friend")
                            .h(px(34.))
                            .px_2()
                            .rounded(rad(8.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .text_size(ts(FONT))
                            .text_color(rgb(p.danger))
                            .when(confirm, |d| d.bg(with_alpha(p.danger, 0.15)).font_weight(FontWeight::SEMIBOLD))
                            .hover(move |s| s.bg(with_alpha(p.danger, 0.12)))
                            .child(line_icon(line::USER_MINUS, 16., p.danger))
                            .child(if confirm {
                                "Confirmar: remover amizade e fechar esta conversa"
                            } else {
                                "Remover amizade"
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if this.friend_remove_confirm {
                                    this.remove_friend(
                                        remove_id.clone(),
                                        format!("{remove_name} foi removido dos seus amigos."),
                                        window,
                                    );
                                } else {
                                    this.friend_remove_confirm = true;
                                }
                                cx.notify();
                            })),
                    ),
            );
        self.side_panel("dm-profile", p, cx)
            .p_0()
            .gap_0()
            .child(content)
            .child(
                div().absolute().top(px(8.)).right(px(8.)).opacity(fade).child(
                    div()
                        .id("collapse-dm-profile")
                        .size(px(28.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(with_alpha(0x000000, 0.45))
                        .hover(|s| s.bg(with_alpha(0x000000, 0.7)))
                        .tooltip(tip_keys("Ocultar perfil", crate::ui::shortcuts::shown("pessoas"), p))
                        .child(icon(icons::FORWARD, 11.).text_color(rgb(0xFFFFFF)))
                        .on_click(cx.listener(|this, _, _, _| this.toggle_members())),
                ),
            )
            .into_any_element()
    }

    /// "⋮" menu of a friend row.
    pub(crate) fn friend_menu_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(friend) = self.friend_menu.as_deref().and_then(|id| self.friend(id)) else {
            return div().id("friend-menu-backdrop");
        };
        let anim = ease_out_back(self.friend_menu_anim);
        let confirm = self.friend_remove_confirm;
        let (x, y) = (self.friend_menu_x, self.friend_menu_y);
        let (open_id, card_id, remove_id) = (friend.user.id.clone(), friend.user.id.clone(), friend.user.id.clone());
        let remove_name = friend.user.display_name.clone();
        let item = |id: &'static str, glyph: &'static str, text: &'static str, color: u32| {
            div()
                .id(id)
                .h(px(34.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(rad(8.))
                .cursor_pointer()
                .text_size(ts(FONT))
                .text_color(rgb(color))
                .hover(move |s| s.bg(if color == p.danger { with_alpha(p.danger, 0.12) } else { p.hover() }))
                .child(line_icon(glyph, 16., color))
                .child(text)
        };
        div()
            .id("friend-menu-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, _| this.friend_menu = None))
            .on_mouse_down(gpui::MouseButton::Right, cx.listener(|this, _, _, _| this.friend_menu = None))
            .child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y + (1. - anim) * -6.))
                    .opacity(self.friend_menu_anim)
                    .w(px(220.))
                    .p(px(6.))
                    .rounded(rad(12.))
                    .bg(with_alpha(p.panel, 0.985))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .shadow(elevation(1.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        item("friend-menu-open", line::MESSAGE, "Abrir conversa", p.text).on_click(
                            cx.listener(move |this, _, _, _| {
                                this.friend_menu = None;
                                this.open_dm(&open_id);
                            }),
                        ),
                    )
                    .child(
                        item("friend-menu-profile", line::USER_CHECK, "Ver perfil", p.text).on_click(
                            cx.listener(move |this, _, _, _| {
                                let (x, y) = (this.friend_menu_x, this.friend_menu_y);
                                this.friend_menu = None;
                                this.open_profile_card(card_id.clone(), x, y);
                            }),
                        ),
                    )
                    .child(div().my_1().h(px(1.)).bg(gpui::rgba(p.glass_border)))
                    .child(
                        item(
                            "friend-menu-remove",
                            line::USER_MINUS,
                            if confirm { "Confirmar remoção" } else { "Remover amizade" },
                            p.danger,
                        )
                        .when(confirm, |d| d.bg(with_alpha(p.danger, 0.15)).font_weight(FontWeight::SEMIBOLD))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            // First click arms, second removes: it also closes your private room.
                            if this.friend_remove_confirm {
                                this.remove_friend(
                                    remove_id.clone(),
                                    format!("{remove_name} foi removido dos seus amigos."),
                                    window,
                                );
                            } else {
                                this.friend_remove_confirm = true;
                            }
                            cx.notify();
                        })),
                    ),
            )
    }

    /// Modal behind the rail's "+": create a group or join one with a code.
    pub(crate) fn create_group_view(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let anim = self.create_group_anim;
        let shown = if self.create_group_open { ease_out_back(anim) } else { anim };
        let can_create = !self.group_name.trim().is_empty() && !self.loading;
        let can_join = !self.join_code.trim().is_empty();
        let preview = if self.group_name.trim().is_empty() { "Novo grupo" } else { self.group_name.trim() };
        div()
            .id("create-group-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(with_alpha(0x000000, 0.55 * anim))
            .when(self.create_group_open, |d| {
                d.occlude().on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, _| this.create_group_open = false),
                )
            })
            .child(
                div()
                    .id("create-group")
                    .relative()
                    .w(px(440.))
                    .max_w(gpui::relative(0.94))
                    .max_h(gpui::relative(0.94))
                    .p_5()
                    .rounded(rad(18.))
                    .bg(rgb(p.panel))
                    .border_1()
                    .border_color(gpui::rgba(p.glass_border))
                    .shadow(elevation(1.4))
                    .opacity(anim)
                    .mt(px((1. - shown) * 24.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .text_color(rgb(p.text))
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .id("create-group-close")
                            .absolute()
                            .top(px(12.))
                            .right(px(12.))
                            .size(px(30.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hover()))
                            .child(line_icon(line::X, 16., p.muted))
                            .on_click(cx.listener(|this, _, _, _| this.create_group_open = false)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_2()
                            .text_center()
                            .child(
                                div()
                                    .text_size(ts(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("Crie seu grupo"),
                            )
                            .child(
                                div()
                                    .max_w(px(340.))
                                    .text_size(ts(FONT + 0.5))
                                    .text_color(rgb(p.muted))
                                    .child("Um grupo é onde você e seus amigos assistem juntos. Dê um nome agora e convide as pessoas depois."),
                            )
                            .child(div().mt_2().child(group_glyph(preview, 72.))),
                    )
                    .child(self.field_input("create-group-name", Field::GroupName, "NOME DO GRUPO", false, p, cx))
                    .child(
                        btn("create-group-submit", Some(icons::ADD), "Criar grupo", p, Tone::Primary)
                            .w_full()
                            .opacity(if can_create { 1. } else { 0.5 })
                            .when(can_create, |d| d.on_click(cx.listener(|this, _, _, _| this.create_group()))),
                    )
                    .child(
                        div()
                            .my_1()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().flex_1().h(px(1.)).bg(gpui::rgba(p.glass_border)))
                            .child(
                                div()
                                    .text_size(ts(11.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.muted))
                                    .child("OU ENTRE COM UM CONVITE"),
                            )
                            .child(div().flex_1().h(px(1.)).bg(gpui::rgba(p.glass_border))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap_2()
                            .child(div().flex_1().min_w(px(0.)).child(self.field_input(
                                "join-group-code",
                                Field::JoinCode,
                                "",
                                false,
                                p,
                                cx,
                            )))
                            .child(
                                btn("join-group-submit", None, "Entrar", p, Tone::Secondary)
                                    .h(px(38.))
                                    .opacity(if can_join { 1. } else { 0.5 })
                                    .when(can_join, |d| d.on_click(cx.listener(|this, _, _, _| this.join_with_code()))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AssetSource;

    #[test]
    fn dates_read_in_portuguese() {
        assert_eq!(format_date(0), "1 de jan. de 1970");
        // 2026-09-28T12:00:00Z
        assert_eq!(format_date(1_790_596_800_000), "28 de set. de 2026");
        assert_eq!(format_date(951_782_400_000), "29 de fev. de 2000");
    }

    #[test]
    fn server_errors_become_sentences() {
        assert_eq!(
            friendly("você já enviou um pedido para @bia (HTTP 409)".into()),
            "Você já enviou um pedido para @bia."
        );
        assert_eq!(friendly(String::new()), "Algo deu errado.");
    }

    #[test]
    fn every_line_icon_is_embedded() {
        for path in line::ALL {
            assert!(
                crate::assets::Assets.load(path).unwrap().is_some(),
                "{path} ausente"
            );
        }
    }
}
