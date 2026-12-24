//! The sidebar, like the website's (server/components/SocialApp.tsx): Friends, Find people, Poly+,
//! Appeals and Reports (staff), group chats, the Jace bot, direct messages and "Not friends"; or a
//! server's banner, menu and channels in folding categories. Right-click anything to mute it
//! (muted ones are dimmed and show no badges), mark it read or copy its id.

use crate::api::site;
use crate::app::{App, Page};
use crate::desktop;
use crate::fonts::bold;
use crate::models::{Channel, Person, Target, perm};
use crate::theme::{Theme, alpha};
use crate::ui::{avatar, avatar_raw, badge, list_row, section_label, short};
use crate::ui_more::Modal;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

/// What a right-click menu is about.
#[derive(Clone)]
pub enum Place {
    Person(Person),
    Group(String, String),
    Channel(String, Channel),
    Server(String, String),
}

impl App {
    /// The right-click menu for a chat, channel or server.
    pub fn place_menu(&mut self, resp: &egui::Response, place: Place) {
        let t = self.theme.clone();
        resp.context_menu(|ui| {
            ui.set_min_width(190.0);
            let (id, name) = match &place {
                Place::Person(p) => (p.uuid.clone(), p.shown_name().to_string()),
                Place::Group(id, n) => (id.clone(), n.clone()),
                Place::Channel(_, c) => (c.id.clone(), format!("#{}", c.name)),
                Place::Server(id, n) => (id.clone(), n.clone()),
            };
            let muted = self.is_muted(&id);
            if ui.button(if muted { format!("🔔  Unmute {}", short(&name, 24)) } else { format!("🔕  Mute {}", short(&name, 24)) }).clicked() {
                self.toggle_mute(&id);
                ui.close();
            }
            let unread = match &place {
                Place::Person(p) => p.unread.unwrap_or(0) > 0,
                Place::Group(id, _) => self.groups.iter().any(|g| g.id == *id && g.unread > 0),
                Place::Channel(_, c) => c.unread.unwrap_or(0) > 0,
                Place::Server(id, _) => self.servers.iter().any(|s| s.id == *id && self.server_unread(s) > 0),
            };
            if unread && ui.button("✓  Mark as read").clicked() {
                match &place {
                    Place::Person(p) => self.mark_read(&Target::Direct(p.uuid.clone())),
                    Place::Group(id, _) => self.mark_read(&Target::Channel(id.clone())),
                    Place::Channel(_, c) => self.mark_read(&Target::Channel(c.id.clone())),
                    Place::Server(sid, _) => {
                        let chans: Vec<String> = self.details.get(sid).map(|d| d.channels.iter().filter(|c| c.unread.unwrap_or(0) > 0).map(|c| c.id.clone()).collect()).unwrap_or_default();
                        for c in chans {
                            self.mark_read(&Target::Channel(c));
                        }
                        self.refresh_servers();
                    }
                }
                ui.close();
            }
            match &place {
                Place::Person(p) => {
                    if ui.button("👤  Profile").clicked() {
                        self.open_profile(&p.uuid);
                        ui.close();
                    }
                    if p.is_bot != Some(true) && ui.button("📞  Call").clicked() {
                        self.calls.call(&p.uuid, p.shown_name());
                        ui.close();
                    }
                }
                Place::Group(gid, gname) => {
                    if ui.button("⚙  Group settings").clicked() {
                        self.modal = Some(Modal::GroupSettings { id: gid.clone(), name: gname.clone(), add: Default::default() });
                        ui.close();
                    }
                    if ui.button(RichText::new("🚪  Leave group").color(t.red)).clicked() {
                        self.leave_group(gid);
                        ui.close();
                    }
                }
                Place::Channel(sid, c) => {
                    let manage = self.details.get(sid).is_some_and(|d| d.owner || perm::has(d.perms.unwrap_or(0), perm::MANAGE_CHANNELS));
                    if manage && ui.button("⚙  Channel settings").clicked() {
                        self.edit_channel(sid, c);
                        ui.close();
                    }
                }
                Place::Server(sid, sname) => {
                    if ui.button("⚙  Server settings").clicked() {
                        self.server_settings(sid, crate::ui_more::ServerTab::Overview);
                        ui.close();
                    }
                    let mine = self.details.get(sid).is_some_and(|d| d.owner);
                    if !mine && ui.button(RichText::new("🚪  Leave server").color(t.red)).clicked() {
                        self.leave_server(sid);
                        ui.close();
                    }
                    let _ = sname;
                }
            }
            if self.developer() && ui.button("#  Copy ID").clicked() {
                ui.ctx().copy_text(id.clone());
                ui.close();
            }
        });
    }

    /// Open a link from a message: an invite joins here; with "Warn me before opening links" on,
    /// sites that aren't Jace Social's or ones you trust ask first (the website's LinkGuard).
    pub fn open_link(&mut self, url: &str) {
        if let Some(code) = crate::links::invite_code(url) {
            self.join_invite(code);
            return;
        }
        let host = crate::links::host_of(url);
        if host.is_empty() {
            return;
        }
        let s = self.me.as_ref().map(|m| m.settings.clone()).unwrap_or_default();
        let trusted = s.trusted_domains.clone().unwrap_or_default();
        let safe = crate::links::OWN_HOSTS.contains(&host.as_str()) || trusted.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")));
        if s.link_warning == Some(false) || safe {
            crate::desktop::open_url(url);
        } else {
            self.modal = Some(Modal::Leaving { url: url.to_string(), trust: false });
        }
    }

    pub fn developer(&self) -> bool {
        self.me.as_ref().is_some_and(|m| m.settings.developer == Some(true))
    }

    /// A channel's settings (Server settings → Channels, with it open).
    pub fn edit_channel(&mut self, sid: &str, c: &Channel) {
        self.server_settings(sid, crate::ui_more::ServerTab::Channels);
        if let Some(Modal::Server(f)) = &mut self.modal {
            f.channel = Some(crate::ui_more::ChannelEdit::of(c));
        }
    }

    /// The website's Report box (POST /reports): `about` says what (a message, person, server...).
    pub fn report(&mut self, about: Value, title: String, note: String) {
        self.modal = Some(Modal::Report { about, title, note, reason: String::new(), details: String::new() });
    }

    /// One row of the side list: an icon or picture, a name and a line under it, a badge.
    #[allow(clippy::too_many_arguments)]
    fn side_row(&mut self, ui: &mut egui::Ui, t: &Theme, key: (&str, &str), selected: bool, pic: Option<(&str, Option<&str>, Option<&str>)>, icon: &str, name: &str, sub: &str, unread: u32, muted: bool) -> egui::Response {
        let h = if sub.is_empty() { 36.0 } else { 44.0 };
        let (r, resp) = list_row(ui, t, h, selected, key);
        if !ui.is_rect_visible(r) {
            return resp;
        }
        let dim = if muted { 0.5 } else { 1.0 };
        let mut p = ui.painter().clone();
        p.set_opacity(dim);
        let x = if let Some((n, url, presence)) = pic {
            let ar = Rect::from_min_size(pos2(r.min.x + 8.0, r.center().y - 16.0), vec2(32.0, 32.0));
            avatar_raw(ui, &mut self.images, t, ar, n, url, key.1, presence);
            ar.max.x + 10.0
        } else {
            p.text(pos2(r.min.x + 24.0, r.center().y), Align2::CENTER_CENTER, icon, FontId::proportional(t.font_size * 1.05), t.text);
            r.min.x + 46.0
        };
        let bold_name = unread > 0 && !muted;
        let col = if selected || bold_name { t.text } else { alpha(t.text, 0.85) };
        let w = r.max.x - x - if unread > 0 && !muted { 34.0 } else { 6.0 };
        let name_y = if sub.is_empty() { r.center().y } else { r.min.y + 14.0 };
        let g = if bold_name { crate::fonts::bold_galley(&p, name.to_string(), t.font_size * 0.95, col) } else { p.layout_no_wrap(name.to_string(), FontId::proportional(t.font_size * 0.95), col) };
        let g = if g.size().x > w { p.layout_no_wrap(short(name, ((w / (t.font_size * 0.52)) as usize).max(4)), FontId::proportional(t.font_size * 0.95), col) } else { g };
        p.galley(pos2(x, name_y - g.size().y / 2.0), g, col);
        if !sub.is_empty() {
            let sg = p.layout_no_wrap(short(sub, ((w / (t.font_size * 0.4)) as usize).max(4)), FontId::proportional(t.font_size * 0.72), t.muted);
            p.galley(pos2(x, r.min.y + 31.0 - sg.size().y / 2.0), sg, t.muted);
        }
        if unread > 0 && !muted && !selected {
            badge(ui, t, r.right_center() - vec2(18.0, 0.0), unread, key);
        }
        resp
    }

    pub(crate) fn home_list(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        let Some(me) = self.me.clone() else { return };
        let pending = self.friends.incoming.len() as u32;
        let on_home = self.open.is_none() && self.page.is_none();
        if self.side_row(ui, &t, ("side", "friends"), on_home, None, "👥", "Friends", "", pending, false).clicked() {
            self.open = None;
            self.page = None;
        }
        if self.side_row(ui, &t, ("side", "people"), self.page == Some(Page::FindPeople), None, "🔎", "Find people", "", 0, false).clicked() {
            self.go_page(Page::FindPeople);
        }
        let poly = self.poly.clone();
        if me.is_bot != Some(true) && poly.as_ref().is_some_and(|p| p["available"].as_bool() == Some(true) || p["linked"].as_bool() == Some(true)) {
            let p = poly.unwrap_or(Value::Null);
            let sub = if p["linked"].as_bool() == Some(true) { format!("Chats as {}", p["name"].as_str().unwrap_or("you")) } else { "Link your Poly+ chats".into() };
            if self.side_row(ui, &t, ("side", "poly"), self.page == Some(Page::PolyPlus), None, "P+", "Poly+", &sub, self.poly_unread, false).clicked() {
                self.go_page(Page::PolyPlus);
            }
        }
        if me.appeals.as_deref().is_some_and(|a| a != "none") && self.side_row(ui, &t, ("side", "appeals"), matches!(self.page, Some(Page::Appeals(_))), None, "⚖", "Appeals", "Jace bans and mutes", self.appeals_unread, false).clicked() {
            self.go_page(Page::Appeals(None));
        }
        if me.jace_staff == Some(true) && self.side_row(ui, &t, ("side", "reports"), self.page == Some(Page::Reports), None, "🚩", "Reports", "Messages and people reported", self.reports_open, false).clicked() {
            self.go_page(Page::Reports);
        }
        let typing_of = |app: &App, key: String| app.typing.get(&key).is_some_and(|v| !v.is_empty());
        egui::ScrollArea::vertical().id_salt("home-list").auto_shrink(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                section_label(ui, &t, "Group chats");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("＋").size(15.0).color(t.muted)).frame(false)).on_hover_text("New group chat").clicked() {
                        self.modal = Some(Modal::NewGroup { name: String::new(), picked: Default::default() });
                    }
                });
            });
            if self.groups.is_empty() {
                ui.label(RichText::new("None yet").size(t.font_size * 0.85).color(t.muted));
            }
            let in_room = self.calls.room_channel();
            for g in self.groups.clone() {
                let selected = self.open == Some(Target::Channel(g.id.clone()));
                let muted = self.is_muted(&g.id);
                let sub = if in_room.as_deref() == Some(g.id.as_str()) {
                    "🔊 In a call".to_string()
                } else if typing_of(self, format!("ch:{}", g.id)) {
                    "typing…".into()
                } else {
                    format!("{} members", g.members.len())
                };
                let resp = self.side_row(ui, &t, ("grp", &g.id), selected, Some((&g.name, g.icon_url.as_deref(), None)), "", &g.name, &sub, g.unread, muted);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Group chat {}", g.name)));
                if resp.clicked() {
                    self.open_chat(Target::Channel(g.id.clone()));
                }
                self.place_menu(&resp, Place::Group(g.id.clone(), g.name.clone()));
            }
            if me.uuid == crate::app::JACE_BOT && self.side_row(ui, &t, ("side", "broadcast"), self.page == Some(Page::Broadcast), None, "📣", "Broadcast", "Send to everyone", 0, false).clicked() {
                self.go_page(Page::Broadcast);
            }
            // the official Jace bot
            if let Some(j) = self.friends.jace.clone() {
                let selected = self.open == Some(Target::Direct(j.uuid.clone()));
                let resp = self.side_row(ui, &t, ("dm", &j.uuid), selected, Some((j.shown_name(), j.avatar_url.as_deref(), None)), "", j.shown_name(), "Ask me a question", j.unread.unwrap_or(0), false);
                if resp.clicked() {
                    self.open_chat(Target::Direct(j.uuid.clone()));
                }
            }
            section_label(ui, &t, "Direct messages");
            let mut friends: Vec<Person> = self.friends.friends.clone();
            friends.sort_by(|a, b| {
                (b.unread.unwrap_or(0) > 0, b.presence() != "offline", a.shown_name().to_lowercase()).cmp(&(a.unread.unwrap_or(0) > 0, a.presence() != "offline", b.shown_name().to_lowercase()))
            });
            if friends.is_empty() {
                ui.label(RichText::new("Add a friend to start chatting").size(t.font_size * 0.85).color(t.muted));
            }
            for p in friends {
                self.dm_row(ui, &t, &p, false);
            }
            // chats with people who aren't friends (someone who lets anyone message them)
            let others = self.friends.others.clone().unwrap_or_default();
            if !others.is_empty() {
                section_label(ui, &t, "Not friends");
                for p in others {
                    self.dm_row(ui, &t, &p, true);
                }
            }
        });
    }

    fn dm_row(&mut self, ui: &mut egui::Ui, t: &Theme, p: &Person, stranger: bool) {
        let selected = self.open == Some(Target::Direct(p.uuid.clone()));
        let muted = self.is_muted(&p.uuid);
        let typing = self.typing.get(&format!("dm:{}", p.uuid)).is_some_and(|v| !v.is_empty());
        let sub = if typing {
            "typing…".to_string()
        } else if stranger {
            p.handle.as_deref().map(|h| format!("@{h}")).unwrap_or_else(|| "Not your friend".into())
        } else {
            p.short_activity()
        };
        let presence = if stranger { None } else { Some(p.presence()) };
        let resp = self.side_row(ui, t, ("dm", &p.uuid), selected, Some((p.shown_name(), p.avatar_url.as_deref(), presence)), "", p.shown_name(), &sub, p.unread.unwrap_or(0), muted);
        let unread = p.unread.unwrap_or(0);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}, {}{}", p.shown_name(), sub, if unread > 0 { format!(", {unread} unread") } else { String::new() })));
        if resp.clicked() {
            self.open_chat(Target::Direct(p.uuid.clone()));
        }
        self.place_menu(&resp, Place::Person(p.clone()));
    }

    pub(crate) fn channel_list(&mut self, ui: &mut egui::Ui, sid: &str) {
        let t = self.theme.clone();
        let Some(d) = self.details.get(sid).cloned() else {
            let name = self.servers.iter().find(|s| s.id == sid).map(|s| s.name.clone()).unwrap_or_default();
            ui.label(bold(name).size(t.font_size * 1.05));
            ui.add_space(20.0);
            ui.spinner();
            return;
        };
        let perms = d.perms.unwrap_or(0);
        let manage_channels = d.owner || perm::has(perms, perm::MANAGE_CHANNELS);
        // the banner, then the name with the server menu
        if let Some(b) = d.server.banner_url.clone() {
            let full = ui.available_rect_before_wrap();
            let r = Rect::from_min_size(full.min - vec2(8.0, 8.0), vec2(full.width() + 16.0, 84.0));
            let (_, _) = ui.allocate_exact_size(vec2(full.width(), 76.0), Sense::hover());
            if let Some((tex, size)) = self.images.get(&b, 640) {
                let s = (r.width() / size.x).max(r.height() / size.y);
                let img = Rect::from_center_size(r.center(), size * s);
                let uv = Rect::from_min_max(pos2((r.min.x - img.min.x) / img.width(), (r.min.y - img.min.y) / img.height()), pos2((r.max.x - img.min.x) / img.width(), (r.max.y - img.min.y) / img.height()));
                let cr = egui::CornerRadius { nw: t.panel_radius as u8, ne: t.panel_radius as u8, sw: 0, se: 0 };
                ui.painter().add(egui::epaint::RectShape::filled(r, cr, Color32::WHITE).with_texture(tex, uv));
            }
        }
        let head_r = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 36.0));
        let head = ui.interact(head_r, ui.id().with("server-head"), Sense::click());
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&head));
        if head.hovered() || open {
            ui.painter().rect_filled(head_r, 10.0, alpha(t.text, 0.05));
        }
        ui.allocate_exact_size(head_r.size(), Sense::hover());
        let name_g = crate::fonts::bold_galley(ui.painter(), short(&d.server.name, 26), t.font_size * 1.05, t.text);
        ui.painter().galley(pos2(head_r.min.x + 8.0, head_r.center().y - name_g.size().y / 2.0), name_g, t.text);
        ui.painter().text(pos2(head_r.max.x - 10.0, head_r.center().y), Align2::RIGHT_CENTER, if open { "✕" } else { "▾" }, FontId::proportional(14.0), t.muted);
        if let Some(c) = d.server.accent_color.as_deref().and_then(crate::theme::hex) {
            ui.painter().hline(head_r.x_range(), head_r.max.y, Stroke::new(2.0, c));
        }
        let muted_server = self.is_muted(sid);
        egui::Popup::menu(&head).width(head_r.width()).show(|ui| {
            if perm::has(perms, perm::INVITE) && ui.button("👋  Invite people").clicked() {
                self.server_settings(sid, crate::ui_more::ServerTab::Invite);
                ui.close();
            }
            if ui.button("⚙  Server settings").clicked() {
                self.server_settings(sid, crate::ui_more::ServerTab::Overview);
                ui.close();
            }
            let has_welcome = d.server.rules.as_deref().is_some_and(|r| !r.is_empty()) || !d.server.onboarding.is_empty();
            if has_welcome && ui.button(if d.server.onboarding.is_empty() { "📜  Rules & welcome" } else { "🔁  Redo onboarding" }).clicked() {
                if let Some(dd) = self.details.get_mut(sid) {
                    dd.onboarded = Some(false);
                }
                ui.close();
            }
            if manage_channels && ui.button("＃  Create channel").clicked() {
                self.server_settings(sid, crate::ui_more::ServerTab::Channels);
                ui.close();
            }
            if manage_channels && ui.button("📁  Create category").clicked() {
                if let Some(Modal::Server(f)) = { self.server_settings(sid, crate::ui_more::ServerTab::Channels); &mut self.modal } {
                    f.new_kind = "category".into();
                }
                ui.close();
            }
            if ui.button("👥  Members").clicked() {
                self.server_settings(sid, crate::ui_more::ServerTab::Members);
                ui.close();
            }
            if ui.button(if muted_server { "🔔  Unmute server" } else { "🔕  Mute server" }).clicked() {
                self.toggle_mute(sid);
                ui.close();
            }
            if !d.owner && ui.button("🚩  Report server").clicked() {
                self.report(json!({ "kind": "server", "server_id": sid }), format!("Report the server \"{}\"", d.server.name), "Jace Social's staff see this.".into());
                ui.close();
            }
            if self.developer() && ui.button("#  Copy server ID").clicked() {
                ui.ctx().copy_text(sid.to_string());
                ui.close();
            }
            if !d.owner && ui.button(RichText::new("🚪  Leave server").color(t.red)).clicked() {
                self.leave_server(sid);
                ui.close();
            }
        });
        if let Some(desc) = d.server.description.as_deref().filter(|x| !x.is_empty()) {
            ui.label(RichText::new(short(desc, 140)).size(t.font_size * 0.8).color(t.muted));
        }
        ui.add_space(2.0);
        let mut top: Vec<&Channel> = d.channels.iter().filter(|c| c.parent_id.is_none() && c.kind() != "category").collect();
        top.sort_by_key(|c| c.position.unwrap_or(0));
        let mut cats: Vec<&Channel> = d.channels.iter().filter(|c| c.kind() == "category").collect();
        cats.sort_by_key(|c| c.position.unwrap_or(0));
        let mut clicked: Option<Channel> = None;
        let mut menu: Vec<(egui::Response, Channel)> = vec![];
        let mut fold: Option<String> = None;
        let mut new_in: Option<String> = None;
        let mut cat_settings: Option<Channel> = None;
        let mut chan_settings: Option<Channel> = None;
        egui::ScrollArea::vertical().id_salt(("chans", sid)).auto_shrink(false).show(ui, |ui| {
            ui.add_space(4.0);
            let forum = self.forum.clone();
            let in_room = self.calls.room_channel();
            let speaking = self.calls.speaking_set();
            let muted_list: Vec<String> = self.me.as_ref().and_then(|m| m.settings.muted.clone()).unwrap_or_default();
            let collapsed = self.prefs.collapsed.clone();
            let images = &mut self.images;
            let open = self.open.clone();
            let mut row = |ui: &mut egui::Ui, c: &Channel| {
                let selected = open == Some(Target::Channel(c.id.clone())) || forum.as_deref() == Some(c.id.as_str()) || (c.is_voice() && in_room.as_deref() == Some(c.id.as_str()));
                let muted = muted_list.contains(&c.id);
                let (r, resp) = list_row(ui, &t, 32.0, selected, ("ch", &c.id));
                let mut p = ui.painter().clone();
                p.set_opacity(if muted { 0.5 } else { 1.0 });
                let icon = match c.kind() {
                    "announcement" => "📢",
                    "voice" => "🔊",
                    "stage" => "🎙",
                    "forum" => "💬",
                    "media" => "🖼",
                    _ => "#",
                };
                let unread = if muted { 0 } else { c.unread.unwrap_or(0) };
                let col = if selected || unread > 0 { t.text } else { t.muted };
                p.text(r.left_center() + vec2(14.0, 0.0), Align2::CENTER_CENTER, icon, FontId::proportional(t.font_size * 0.95), t.muted);
                let name = if unread > 0 { crate::fonts::bold_galley(&p, short(&c.name, 24), t.font_size * 0.92, col) } else { p.layout_no_wrap(short(&c.name, 24), FontId::proportional(t.font_size * 0.92), col) };
                p.galley(pos2(r.min.x + 28.0, r.center().y - name.size().y / 2.0), name, col);
                if unread > 0 && !selected {
                    badge(ui, &t, r.right_center() - vec2(18.0, 0.0), unread, ("ch", &c.id));
                } else if manage_channels && resp.hovered() {
                    let gr = Rect::from_center_size(r.right_center() - vec2(16.0, 0.0), vec2(22.0, 22.0));
                    let g = ui.interact(gr, resp.id.with("gear"), Sense::click());
                    ui.painter().text(gr.center(), Align2::CENTER_CENTER, "⚙", FontId::proportional(13.0), if g.hovered() { t.text } else { t.muted });
                    if g.on_hover_text("Channel settings").clicked() {
                        chan_settings = Some(c.clone());
                        return;
                    }
                }
                let resp = if c.is_voice() { resp.on_hover_text("Voice channel - click to join") } else { resp };
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} channel {}", c.kind(), c.name)));
                if resp.clicked() {
                    clicked = Some(c.clone());
                }
                menu.push((resp, c.clone()));
                // who's in a voice channel
                if c.is_voice() {
                    for v in d.voice.iter().filter(|v| v.channel_id == c.id) {
                        let (vr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                        let ar = Rect::from_min_size(vr.min + vec2(28.0, 3.0), vec2(20.0, 20.0));
                        if speaking.contains(&v.uuid) {
                            ui.painter().circle_stroke(ar.center(), 11.5, Stroke::new(2.0, Color32::from_rgb(0x3d, 0xdc, 0x84)));
                        }
                        avatar(ui, images, &t, ar, Some(&v.uuid), None);
                        let name = d.members.iter().find(|m| m.uuid == v.uuid).map(|m| m.shown_name().to_string()).unwrap_or_else(|| "Someone".into());
                        ui.painter().text(pos2(ar.max.x + 8.0, vr.center().y), Align2::LEFT_CENTER, short(&name, 18), FontId::proportional(t.font_size * 0.82), t.muted);
                        let marks = format!("{}{}{}", if v.streaming { "🖥 " } else { "" }, if v.muted { "🔇" } else { "" }, if v.deafened { "🎧" } else { "" });
                        ui.painter().text(pos2(vr.max.x - 8.0, vr.center().y), Align2::RIGHT_CENTER, marks, FontId::proportional(11.0), t.muted);
                    }
                }
            };
            for c in &top {
                row(ui, c);
            }
            for cat in &cats {
                ui.add_space(6.0);
                let folded = collapsed.contains(&cat.id);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                let col = if resp.hovered() { t.text } else { t.muted };
                let label = format!("{} {}", if folded { "›" } else { "⌄" }, cat.name.to_uppercase());
                let g = crate::fonts::bold_galley(ui.painter(), label, t.font_size * 0.72, col);
                ui.painter().galley(pos2(r.min.x + 4.0, r.center().y - g.size().y / 2.0), g, col);
                if manage_channels && resp.hovered() {
                    for (i, (icon, tip)) in [("＋", "Create a channel here"), ("⚙", "Category settings")].iter().enumerate() {
                        let br = Rect::from_center_size(pos2(r.max.x - 12.0 - i as f32 * 22.0, r.center().y), vec2(20.0, 20.0));
                        let b = ui.interact(br, resp.id.with(i), Sense::click());
                        ui.painter().text(br.center(), Align2::CENTER_CENTER, *icon, FontId::proportional(13.0), if b.hovered() { t.text } else { t.muted });
                        if b.on_hover_text(*tip).clicked() {
                            if i == 0 { new_in = Some(cat.id.clone()) } else { cat_settings = Some((*cat).clone()) }
                        }
                    }
                }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && new_in.is_none() && cat_settings.is_none() {
                    fold = Some(cat.id.clone());
                }
                let mut kids: Vec<&Channel> = d.channels.iter().filter(|c| c.parent_id.as_deref() == Some(&cat.id)).collect();
                kids.sort_by_key(|c| c.position.unwrap_or(0));
                for c in kids {
                    // folded: only the one you're in (and your voice room) stay
                    let keep = open == Some(Target::Channel(c.id.clone())) || in_room.as_deref() == Some(c.id.as_str());
                    if !folded || keep {
                        row(ui, c);
                    }
                }
            }
        });
        for (resp, c) in menu {
            self.place_menu(&resp, Place::Channel(sid.to_string(), c));
        }
        if let Some(id) = fold {
            if let Some(i) = self.prefs.collapsed.iter().position(|x| *x == id) {
                self.prefs.collapsed.remove(i);
            } else {
                self.prefs.collapsed.push(id);
            }
            self.prefs.save();
        }
        if let Some(cat) = new_in {
            self.server_settings(sid, crate::ui_more::ServerTab::Channels);
            if let Some(Modal::Server(f)) = &mut self.modal {
                f.new_parent = Some(cat);
            }
        }
        if let Some(c) = cat_settings.or(chan_settings) {
            self.edit_channel(sid, &c);
        }
        if let Some(c) = clicked {
            if c.is_chat() {
                self.last_channel.insert(sid.to_string(), c.id.clone());
                self.open_chat(Target::Channel(c.id.clone()));
            } else if c.is_voice() {
                self.join_room(&c.id, Some(sid), &c.name);
            } else if c.is_forum() {
                self.open_forum(&c.id);
            } else {
                desktop::open_url(&format!("{}/app", site()));
            }
        }
    }

    /// The Report window's contents.
    pub(crate) fn report_ui(&mut self, ui: &mut egui::Ui, t: &Theme, about: &Value, title: &str, note: &str, reason: &mut String, details: &mut String) -> bool {
        crate::ui_settings::h2(ui, t, title);
        ui.label(RichText::new(note).size(t.font_size * 0.86).color(t.muted));
        ui.add_space(4.0);
        for (id, name) in [("spam", "Spam"), ("harassment", "Harassment or bullying"), ("hate", "Hate"), ("sexual", "Sexual content"), ("violence", "Violence or threats"), ("scam", "Scam or phishing"), ("other", "Something else")] {
            if ui.radio(reason == id, name).clicked() {
                *reason = id.to_string();
            }
        }
        ui.add(egui::TextEdit::multiline(details).hint_text("Anything else staff should know (optional)").desired_rows(3).desired_width(f32::INFINITY).char_limit(1000));
        ui.add_space(8.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.button("Cancel").clicked() {
                keep = false;
            }
            if ui.add_enabled(!reason.is_empty(), crate::ui_settings::danger(t, "Send report")).clicked() {
                let mut body = about.clone();
                body["reason"] = json!(reason.clone());
                body["details"] = json!(details.clone());
                self.act("POST", "/reports", Some(body), |app, _| app.toast("Thanks - Jace Social's staff will look at it"));
                keep = false;
            }
        });
        keep
    }
}

/// Staff's Mute / Ban box on a profile (Moderation.tsx ModerationPanel).
#[derive(Default)]
pub struct ModPanel {
    pub uuid: String,
    pub status: Option<Value>,
    pub form: Option<&'static str>,
    pub dur: String,
    pub reason: String,
    pub jace: bool,
}

const DURATIONS: &[(&str, &str)] = &[("10m", "10 minutes"), ("1h", "1 hour"), ("6h", "6 hours"), ("1d", "1 day"), ("3d", "3 days"), ("1w", "1 week"), ("30d", "30 days"), ("forever", "For good")];

impl App {
    pub(crate) fn moderation_panel(&mut self, ui: &mut egui::Ui, t: &Theme, uuid: &str, name: &str) {
        if self.modp.uuid != uuid {
            self.modp = ModPanel { uuid: uuid.to_string(), dur: "1d".into(), ..Default::default() };
            let u = uuid.to_string();
            self.act("GET", format!("/moderation?uuid={}", crate::api::enc(uuid)), None, move |app, v| {
                if app.modp.uuid == u {
                    app.modp.status = Some(v);
                }
            });
        }
        let Some(s) = self.modp.status.clone() else { return };
        let from = |k: &Value| match k.as_str() {
            Some("staff") => " · by staff".to_string(),
            Some("jace") => " · by their Jace account".to_string(),
            Some("automod") => " · by Jace's auto moderation".to_string(),
            Some(x) => format!(" · by {x}"),
            None => String::new(),
        };
        let until = |k: &Value| k.as_str().map(|x| format!("until {}", crate::ui_chat::time_label(x, false))).unwrap_or_else(|| "for good".into());
        crate::ui_settings::card(ui, t, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("Moderation"));
                if s["banned"].as_bool() == Some(true) {
                    ui.label(RichText::new(format!("Banned {}{}", until(&s["ban_until"]), from(&s["ban_from"]))).color(t.red));
                }
                if s["muted"].as_bool() == Some(true) {
                    ui.label(RichText::new(format!("Muted {}{}", until(&s["mute_until"]), from(&s["mute_from"]))).color(t.yellow));
                }
                let n = s["reports"].as_i64().unwrap_or(0);
                ui.label(crate::ui_settings::small(t, format!("{n} report{} · auto moderation blocked {} in 30 days", if n == 1 { "" } else { "s" }, s["automod_blocks_30d"].as_i64().unwrap_or(0))));
            });
            let reasons: Vec<&str> = [s["ban_reason"].as_str(), s["mute_reason"].as_str()].into_iter().flatten().collect();
            if !reasons.is_empty() {
                ui.label(crate::ui_settings::small(t, reasons.join(" · ")));
            }
            let uuid = uuid.to_string();
            let act = move |app: &mut App, action: &str, extra: Value| {
                let mut body = json!({ "uuid": uuid, "action": action });
                if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
                    b.extend(e.clone());
                }
                app.act("POST", "/moderation", Some(body), |app, v| {
                    if let Some(e) = v["jace_error"].as_str() {
                        app.toast(&format!("Done here, but Jace said: {e}"));
                    }
                    app.modp.uuid.clear();
                });
            };
            if let Some(form) = self.modp.form {
                ui.horizontal_wrapped(|ui| {
                    let shown = DURATIONS.iter().find(|d| d.0 == self.modp.dur).map(|d| d.1).unwrap_or("1 day");
                    egui::ComboBox::from_id_salt("mod-dur").selected_text(shown).show_ui(ui, |ui| {
                        for (v, l) in DURATIONS {
                            ui.selectable_value(&mut self.modp.dur, v.to_string(), *l);
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut self.modp.reason).hint_text("Reason (they see it)").char_limit(400).desired_width(200.0));
                    if s["jace_linked"].as_bool() == Some(true) {
                        ui.checkbox(&mut self.modp.jace, "Their Jace account too");
                    }
                    if ui.button("Cancel").clicked() {
                        self.modp.form = None;
                    }
                    let label = if form == "ban" { format!("Ban {name}") } else { format!("Mute {name}") };
                    let b = if form == "ban" { crate::ui_settings::danger(t, &label) } else { crate::ui_settings::primary(t, &label) };
                    if ui.add(b).clicked() {
                        let extra = json!({ "duration": self.modp.dur, "reason": self.modp.reason, "jace": self.modp.jace });
                        act(self, form, extra);
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    if s["muted"].as_bool() == Some(true) {
                        if ui.button("Unmute").clicked() {
                            act(self, "unmute", json!({ "jace": s["mute_from"].as_str() == Some("jace") }));
                        }
                    } else if ui.button("🔇 Mute…").clicked() {
                        self.modp.form = Some("mute");
                        self.modp.dur = "1d".into();
                    }
                    if s["banned"].as_bool() == Some(true) {
                        if ui.button("Unban").clicked() {
                            act(self, "unban", json!({ "jace": s["ban_from"].as_str() == Some("jace") }));
                        }
                    } else if ui.add(crate::ui_settings::danger(t, "⛔ Ban…")).clicked() {
                        self.modp.form = Some("ban");
                        self.modp.dur = "forever".into();
                    }
                });
            }
        });
    }
}

impl App {
    /// A channel's Permissions (ChannelSettings.tsx): Private, then each role or member's
    /// allow / inherit / deny for every permission, saved with PUT /channels/{id}/overrides.
    pub(crate) fn channel_permissions(&mut self, ui: &mut egui::Ui, t: &Theme, e: &mut crate::ui_more::ChannelEdit, c: &Channel, d: &crate::models::ServerDetail) {
        use crate::models::perm;
        let sid = d.server.id.clone();
        let overrides: Vec<crate::models::Override> = d.overrides.iter().filter(|o| o.channel_id == c.id).cloned().collect();
        let Some(everyone) = d.roles.iter().find(|r| r.is_default == Some(true)).cloned() else { return };
        ui.label(bold("Permissions"));
        let path = format!("/channels/{}/overrides", crate::api::enc(&c.id));
        let refresh = move |app: &mut App| app.refresh_server(&sid);
        let ev = overrides.iter().find(|o| o.target_type == "role" && o.target_id == everyone.id).cloned().unwrap_or_default();
        let mut private = ev.deny & perm::VIEW != 0;
        if ui.checkbox(&mut private, "Private: only the roles and members below can see it").changed() {
            let deny = if private { ev.deny | perm::VIEW } else { ev.deny & !perm::VIEW };
            let r = refresh.clone();
            self.act("PUT", path.clone(), Some(json!({ "target_type": "role", "target_id": everyone.id, "allow": ev.allow & !perm::VIEW, "deny": deny })), move |app, _| r(app));
        }
        // who: @everyone first, then everyone with an override
        let mut targets: Vec<(String, String, String)> = vec![("role".into(), everyone.id.clone(), "@everyone".into())];
        for o in &overrides {
            if o.target_type == "role" && o.target_id == everyone.id {
                continue;
            }
            let label = if o.target_type == "role" {
                d.roles.iter().find(|r| r.id == o.target_id).map(|r| r.name.clone()).unwrap_or_else(|| "deleted role".into())
            } else {
                format!("👤 {}", d.members.iter().find(|m| m.uuid == o.target_id).map(|m| m.shown_name().to_string()).unwrap_or_else(|| "someone".into()))
            };
            targets.push((o.target_type.clone(), o.target_id.clone(), label));
        }
        let sel = e.target.clone().filter(|(ty, id)| targets.iter().any(|x| x.0 == *ty && x.1 == *id)).unwrap_or((targets[0].0.clone(), targets[0].1.clone()));
        ui.horizontal_wrapped(|ui| {
            for (ty, id, label) in &targets {
                if ui.selectable_label(sel.0 == *ty && sel.1 == *id, label).clicked() {
                    e.target = Some((ty.clone(), id.clone()));
                    e.draft = None;
                }
            }
            egui::ComboBox::from_id_salt(("add-ov", &c.id)).selected_text("＋ Add role or member").show_ui(ui, |ui| {
                ui.label(crate::ui_settings::small(t, "Roles"));
                for r in d.roles.iter().filter(|r| r.is_default != Some(true) && !targets.iter().any(|x| x.1 == r.id)) {
                    if ui.selectable_label(false, &r.name).clicked() {
                        e.target = Some(("role".into(), r.id.clone()));
                        let rf = refresh.clone();
                        self.act("PUT", path.clone(), Some(json!({ "target_type": "role", "target_id": r.id, "allow": 0, "deny": 0 })), move |app, _| rf(app));
                    }
                }
                ui.label(crate::ui_settings::small(t, "Members"));
                for m in d.members.iter().filter(|m| !targets.iter().any(|x| x.1 == m.uuid)) {
                    if ui.selectable_label(false, m.shown_name()).clicked() {
                        e.target = Some(("member".into(), m.uuid.clone()));
                        let rf = refresh.clone();
                        self.act("PUT", path.clone(), Some(json!({ "target_type": "member", "target_id": m.uuid, "allow": 0, "deny": 0 })), move |app, _| rf(app));
                    }
                }
            });
        });
        let current = overrides.iter().find(|o| o.target_type == sel.0 && o.target_id == sel.1).map(|o| (o.allow, o.deny)).unwrap_or((0, 0));
        let (mut allow, mut deny) = e.draft.unwrap_or(current);
        let voice_bits = perm::VIEW | perm::CONNECT | perm::SPEAK | perm::STREAM | perm::MANAGE_CHANNELS | perm::MANAGE_ROLES;
        let editable = if d.owner { i64::MAX } else { d.perms.unwrap_or(0) };
        for (bit, name) in perm::NAMED {
            let fits = match c.kind() {
                "voice" | "stage" => bit & voice_bits != 0,
                "category" => true,
                _ => bit & (perm::CONNECT | perm::SPEAK | perm::STREAM) == 0,
            };
            if !fits || bit == perm::ADMIN {
                continue;
            }
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(170.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(170.0);
                    ui.label(name);
                });
                let state = if allow & bit != 0 { 1 } else if deny & bit != 0 { -1 } else { 0 };
                ui.add_enabled_ui(editable & bit != 0 || perm::has(editable, perm::ADMIN), |ui| {
                    for (v, label, col) in [(-1, "✕", t.red), (0, "/", t.muted), (1, "✓", Color32::from_rgb(0x3d, 0xdc, 0x84))] {
                        let on = state == v;
                        let b = egui::Button::new(RichText::new(label).color(if on { Color32::WHITE } else { col })).fill(if on { col } else { Color32::TRANSPARENT }).min_size(vec2(28.0, 20.0));
                        if ui.add(b).on_hover_text(match v { -1 => "Deny", 1 => "Allow", _ => "Inherit (from roles)" }).clicked() {
                            allow &= !bit;
                            deny &= !bit;
                            if v == 1 {
                                allow |= bit;
                            } else if v == -1 {
                                deny |= bit;
                            }
                            e.draft = Some((allow, deny));
                        }
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(e.draft.is_some(), crate::ui_settings::primary(t, "Save permissions")).clicked() {
                let rf = refresh.clone();
                self.act("PUT", path.clone(), Some(json!({ "target_type": sel.0, "target_id": sel.1, "allow": allow, "deny": deny })), move |app, _| rf(app));
                e.draft = None;
            }
            let is_everyone = sel.0 == "role" && sel.1 == everyone.id;
            if !is_everyone && overrides.iter().any(|o| o.target_id == sel.1) && ui.add(crate::ui_settings::danger(t, "Remove")).clicked() {
                let rf = refresh.clone();
                self.act("DELETE", format!("{path}?target_type={}&target_id={}", sel.0, crate::api::enc(&sel.1)), None, move |app, _| rf(app));
                e.target = None;
                e.draft = None;
            }
        });
    }
}
