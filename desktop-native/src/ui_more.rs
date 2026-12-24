//! Everything past the chat itself: profiles (yours and others'), group chat and server
//! settings, making and joining servers, forums, pinned messages, server onboarding and updates.
//! Each is a window over the app (an egui Modal) or, for forums, the main panel.

use crate::api::{enc, site};
use crate::app::{App, PendingFile, View};
use crate::desktop;
use crate::fonts::bold;
use crate::models::{perm, *};
use crate::theme::{Theme, alpha};
use crate::ui::{avatar_raw, short};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(PartialEq, Eq, Hash, Clone, Copy, Debug)]
pub enum ServerTab {
    Overview,
    Channels,
    Roles,
    Members,
    Bans,
    Invite,
    Onboarding,
    Discovery,
    Apps,
    Bots,
}

pub struct ProfileForm {
    pub display_name: String,
    pub handle: String,
    pub pronouns: String,
    pub bio: String,
    pub custom_status: String,
    pub status_emoji: String,
    pub accent_color: String,
    pub links: Vec<(String, String)>,
}

pub struct ChannelEdit {
    pub id: String,
    pub name: String,
    pub topic: String,
    pub slowmode: String,
    pub parent: String,
    pub limit: u32,
    /// Permissions: which role or member (type, id) is picked, and unsaved allow / deny bits
    pub target: Option<(String, String)>,
    pub draft: Option<(i64, i64)>,
}

impl ChannelEdit {
    pub fn of(c: &Channel) -> ChannelEdit {
        ChannelEdit {
            id: c.id.clone(),
            name: c.name.clone(),
            topic: c.topic.clone().unwrap_or_default(),
            slowmode: c.slowmode.unwrap_or(0).to_string(),
            parent: c.parent_id.clone().unwrap_or_default(),
            limit: c.user_limit.unwrap_or(0),
            target: None,
            draft: None,
        }
    }
}

pub struct RoleEdit {
    pub id: String,
    pub name: String,
    pub color: String,
    pub perms: i64,
    pub hoist: bool,
    pub mentionable: bool,
}

pub struct ServerForm {
    pub id: String,
    pub tab: ServerTab,
    pub name: String,
    pub description: String,
    pub rules: String,
    pub new_channel: String,
    pub new_kind: String,
    pub new_parent: Option<String>,
    pub channel: Option<ChannelEdit>,
    pub role: Option<RoleEdit>,
    pub new_role: String,
    pub bans: Option<Vec<Ban>>,
    pub nickname: String,
    pub filter: String,
    /// what a tab loaded (Discovery, Apps, Bots), and for which request
    pub extra: Option<Value>,
    pub extra_for: String,
    pub onb: Option<Value>,
    pub listing: Option<(String, Vec<String>)>,
    pub app_cfg: std::collections::HashMap<String, String>,
    pub bridge_key: Option<String>,
    pub q: String,
    pub mine_bots: Option<Vec<Value>>,
    pub vanity: String,
}

pub type Confirmed = Box<dyn FnOnce(&mut App) + Send>;

pub enum Modal {
    EditProfile(ProfileForm),
    NewGroup { name: String, picked: HashSet<String> },
    GroupSettings { id: String, name: String, add: HashSet<String> },
    NewServer { join: bool, name: String, code: String, preview: Option<InvitePreview>, busy: bool },
    Server(Box<ServerForm>),
    NewPost { forum: String, title: String, body: String, tags: HashSet<String>, files: Vec<PendingFile>, busy: bool },
    Confirm { title: String, text: String, button: String, then: Option<Confirmed> },
    Report { about: Value, title: String, note: String, reason: String, details: String },
    /// "Leaving Jace Social": where a link goes, before it opens (Settings -> Links & privacy)
    Leaving { url: String, trust: bool },
    /// "Show previews?" before sending a link or a picture (Settings -> Links & privacy)
    Previews { has_link: bool, has_media: bool, links: bool, media: bool, remember: bool },
}

/// What an invite box holds: a code, or a whole link to one.
/// The code in what was typed or pasted into the join box: a code, or any invite link.
pub fn invite_code(s: &str) -> String {
    if let Some(c) = crate::links::invite_code(s) {
        return c;
    }
    let s = s.trim().split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    s.rsplit('/').next().unwrap_or(s).trim().to_string()
}

fn primary(t: &Theme, text: &str) -> egui::Button<'static> {
    egui::Button::new(bold(text.to_string()).color(t.on_accent)).fill(t.accent).corner_radius(t.control_radius)
}

fn danger(t: &Theme, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(t.red)).corner_radius(t.control_radius)
}

fn heading(ui: &mut egui::Ui, t: &Theme, s: &str) {
    ui.label(bold(s).size(t.font_size * 1.3));
    ui.add_space(6.0);
}

fn label(ui: &mut egui::Ui, t: &Theme, s: &str) {
    ui.add_space(6.0);
    ui.label(bold(s).color(t.muted).size(t.font_size * 0.8));
}

fn line(ui: &mut egui::Ui, value: &mut String, hint: &str) -> egui::Response {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY))
}

/// A picture (or initials) in a rounded square: server and group icons.
fn icon_square(ui: &egui::Ui, app: &mut App, r: Rect, name: &str, url: Option<&str>) {
    let t = app.theme.clone();
    if let Some((tex, _)) = url.filter(|u| !u.is_empty()).and_then(|u| app.images.get(u, 128)) {
        egui::Image::new((tex, r.size())).corner_radius(r.width() * 0.3).paint_at(ui, r);
        return;
    }
    ui.painter().rect_filled(r, r.width() * 0.3, t.glass_soft_fill());
    let ini: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect();
    ui.painter().text(r.center(), Align2::CENTER_CENTER, ini, FontId::proportional(r.width() * 0.32), t.text);
}

impl App {
    pub fn me_uuid(&self) -> String {
        self.me.as_ref().map(|m| m.uuid.clone()).unwrap_or_default()
    }

    pub fn ask(&mut self, title: &str, text: &str, button: &str, then: impl FnOnce(&mut App) + Send + 'static) {
        self.modal = Some(Modal::Confirm { title: title.into(), text: text.into(), button: button.into(), then: Some(Box::new(then)) });
    }

    pub fn edit_profile(&mut self) {
        let Some(m) = &self.me else { return };
        let links = m.links.clone().unwrap_or_default().into_iter().map(|l| (l.label, l.url)).collect();
        self.modal = Some(Modal::EditProfile(ProfileForm {
            display_name: m.display_name.clone().unwrap_or_default(),
            handle: m.handle.clone().unwrap_or_default(),
            pronouns: m.pronouns.clone().unwrap_or_default(),
            bio: m.bio.clone().unwrap_or_default(),
            custom_status: m.custom_status.clone().unwrap_or_default(),
            status_emoji: m.status_emoji.clone().unwrap_or_default(),
            accent_color: m.accent_color.clone().unwrap_or_default(),
            links,
        }));
    }

    pub fn server_settings(&mut self, sid: &str, tab: ServerTab) {
        let Some(d) = self.details.get(sid) else { return };
        let me = self.me_uuid();
        let nickname = d.members.iter().find(|m| m.uuid == me).and_then(|m| m.nickname.clone()).unwrap_or_default();
        self.modal = Some(Modal::Server(Box::new(ServerForm {
            id: sid.to_string(),
            tab,
            name: d.server.name.clone(),
            description: d.server.description.clone().unwrap_or_default(),
            rules: d.server.rules.clone().unwrap_or_default(),
            new_channel: String::new(),
            new_kind: "text".into(),
            new_parent: None,
            channel: None,
            role: None,
            new_role: String::new(),
            bans: None,
            nickname,
            filter: String::new(),
            extra: None,
            extra_for: String::new(),
            onb: None,
            listing: None,
            app_cfg: Default::default(),
            bridge_key: None,
            q: String::new(),
            mine_bots: None,
            vanity: d.server.vanity.clone().unwrap_or_default(),
        })));
        if tab == ServerTab::Bans {
            self.load_bans(sid);
        }
    }

    fn load_bans(&self, sid: &str) {
        let s = sid.to_string();
        self.act("GET", format!("/servers/{}/bans", enc(sid)), None, move |app, v| {
            let bans: Vec<Ban> = serde_json::from_value(v["bans"].clone()).unwrap_or_default();
            if let Some(Modal::Server(f)) = &mut app.modal {
                if f.id == s {
                    f.bans = Some(bans);
                }
            }
        });
    }

    /// After changing a server: load it again (and the server list for its name and icon).
    pub(crate) fn server_changed(&mut self, sid: &str) {
        self.refresh_server(sid);
        self.refresh_servers();
    }

    pub fn leave_server(&mut self, sid: &str) {
        let name = self.details.get(sid).map(|d| d.server.name.clone()).unwrap_or_default();
        let s = sid.to_string();
        self.ask(&format!("Leave {name}?"), "You can join again with an invite.", "Leave server", move |app| {
            let me = app.me_uuid();
            let s2 = s.clone();
            app.act("DELETE", format!("/servers/{}/members?uuid={}", enc(&s), enc(&me)), None, move |app, _| {
                app.details.remove(&s2);
                app.servers.retain(|x| x.id != s2);
                if app.view == View::Server(s2.clone()) {
                    app.view = View::Home;
                    app.open = None;
                    app.forum = None;
                }
                app.refresh_servers();
            });
        });
    }

    pub fn leave_group(&mut self, gid: &str) {
        let name = self.groups.iter().find(|g| g.id == gid).map(|g| g.name.clone()).unwrap_or_default();
        let g = gid.to_string();
        self.ask(&format!("Leave {name}?"), "You won't get its messages any more. Someone in it can add you back.", "Leave group", move |app| {
            let me = app.me_uuid();
            let g2 = g.clone();
            app.act("DELETE", format!("/groups/{}/members?uuid={}", enc(&g), enc(&me)), None, move |app, _| {
                app.groups.retain(|x| x.id != g2);
                if app.open == Some(Target::Channel(g2.clone())) {
                    app.open = None;
                }
                app.refresh_groups();
            });
        });
    }

    // ------------------------------------------------------------------------ the windows

    pub fn more_overlays(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.profile.is_some() {
            self.profile_window(&ctx);
        }
        if self.pins.is_some() {
            self.pins_window(&ctx);
        }
        if self.modal.is_some() {
            self.modal_window(&ctx);
        }
        self.incoming_call(&ctx);
        self.full_screen_view(&ctx);
    }

    fn profile_window(&mut self, ctx: &egui::Context) {
        let t = self.theme.clone();
        let Some((uuid, data)) = self.profile.clone() else { return };
        crate::motion::grow_modal(ctx, egui::Id::new("profile"));
        let modal = egui::Modal::new(egui::Id::new("profile")).frame(egui::Frame::NONE).show(ctx, |ui| {
            let w = 380.0;
            let p = data.as_ref().map(|d| d.person.clone()).or_else(|| self.people.get(&uuid).cloned()).unwrap_or_default();
            // the banner: a picture, or their colour
            let accent = p.accent_color.as_deref().and_then(crate::theme::hex).unwrap_or(alpha(t.accent, 0.6));
            let frame = egui::Frame::new().fill(t.panel).corner_radius(18.0).stroke(Stroke::new(1.0, t.glass_line()));
            frame.show(ui, |ui| {
                ui.set_width(w);
                let r = ui.max_rect();
                let banner = Rect::from_min_size(r.min, vec2(w, 110.0));
                let mut drew = false;
                if let Some(u) = p.banner_url.as_deref().filter(|u| !u.is_empty()) {
                    if let Some((tex, _)) = self.images.get(u, 720) {
                        egui::Image::new((tex, banner.size())).corner_radius(egui::CornerRadius { nw: 18, ne: 18, sw: 0, se: 0 }).paint_at(ui, banner);
                        drew = true;
                    }
                }
                if !drew {
                    ui.painter().rect_filled(banner, egui::CornerRadius { nw: 18, ne: 18, sw: 0, se: 0 }, accent);
                }
                let ar = Rect::from_min_size(banner.left_bottom() + vec2(18.0, -44.0), vec2(88.0, 88.0));
                ui.painter().circle_filled(ar.center(), 48.0, t.panel);
                avatar_raw(ui, &mut self.images, &t, ar, p.shown_name(), p.avatar_url.as_deref(), &p.uuid, Some(p.presence()));
                ui.add_space(150.0);
                egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 0, bottom: 16 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(bold(p.shown_name()).size(t.font_size * 1.35));
                        if p.is_bot == Some(true) {
                            ui.label(RichText::new(" BOT ").background_color(t.accent).color(t.on_accent).size(11.0));
                        }
                    });
                    let mut sub = vec![];
                    if let Some(h) = p.handle.as_deref().filter(|h| !h.is_empty()) {
                        sub.push(format!("@{h}"));
                    }
                    if let Some(pr) = p.pronouns.as_deref().filter(|x| !x.is_empty()) {
                        sub.push(pr.to_string());
                    }
                    if !sub.is_empty() {
                        ui.label(RichText::new(sub.join("  ·  ")).color(t.muted));
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(p.short_activity()).color(t.muted).size(t.font_size * 0.85));
                    if let Some(b) = p.bio.as_deref().filter(|b| !b.trim().is_empty()) {
                        label(ui, &t, "About me");
                        ui.label(b);
                    }
                    if let Some(mc) = p.minecraft_name.as_deref().filter(|n| !n.is_empty()) {
                        label(ui, &t, "Minecraft");
                        ui.label(mc);
                    }
                    let links = p.links.clone().unwrap_or_default();
                    if !links.is_empty() {
                        label(ui, &t, "Links");
                        ui.horizontal_wrapped(|ui| {
                            for l in links {
                                let text = if l.label.is_empty() { l.url.clone() } else { l.label.clone() };
                                if ui.link(text).on_hover_text(&l.url).clicked() {
                                    self.open_link(&l.url);
                                }
                            }
                        });
                    }
                    if let Some(d) = &data {
                        if !d.mutual_servers.is_empty() && !d.is_you {
                            label(ui, &t, "Servers you share");
                            ui.horizontal_wrapped(|ui| {
                                for s in d.mutual_servers.clone() {
                                    if ui.button(short(&s.name, 24)).clicked() {
                                        self.profile = None;
                                        self.open_server(&s.id);
                                    }
                                }
                            });
                        }
                    } else {
                        ui.add_space(6.0);
                        ui.spinner();
                    }
                    // their roles here
                    if let View::Server(sid) = &self.view {
                        if let Some(dd) = self.details.get(sid) {
                            if let Some(m) = dd.members.iter().find(|m| m.uuid == uuid) {
                                let roles: Vec<&Role> = dd.roles.iter().filter(|r| m.roles.iter().flatten().any(|x| *x == r.id)).collect();
                                if !roles.is_empty() {
                                    label(ui, &t, "Roles");
                                    ui.horizontal_wrapped(|ui| {
                                        for r in roles {
                                            let c = r.color.as_deref().and_then(crate::theme::hex).unwrap_or(t.muted);
                                            ui.label(RichText::new(format!("● {}", r.name)).color(c));
                                        }
                                    });
                                }
                            }
                        }
                    }
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        let Some(d) = &data else { return };
                        if d.is_you {
                            if ui.add(primary(&t, "Edit profile")).clicked() {
                                self.profile = None;
                                self.edit_profile();
                            }
                            return;
                        }
                        let incoming = self.friends.incoming.iter().any(|x| x.uuid == uuid);
                        let outgoing = self.friends.outgoing.iter().any(|x| x.uuid == uuid);
                        if (d.is_friend || d.can_message || p.is_bot == Some(true)) && ui.add(primary(&t, "Message")).clicked() {
                            self.profile = None;
                            self.view = View::Home;
                            self.open_chat(Target::Direct(uuid.clone()));
                        }
                        if d.is_friend && p.is_bot != Some(true) && ui.button("📞 Call").clicked() {
                            self.profile = None;
                            self.start_call(&uuid);
                        }
                        let u = uuid.clone();
                        if incoming {
                            if ui.button("Accept friend request").clicked() {
                                self.friend_action(move |api| api.respond_friend(&u, true));
                                self.profile = None;
                            }
                        } else if outgoing {
                            if ui.button("Cancel friend request").clicked() {
                                self.friend_action(move |api| api.remove_friend(&u));
                                self.profile = None;
                            }
                        } else if !d.is_friend && p.is_bot != Some(true) {
                            if ui.button("Add friend").clicked() {
                                self.act("POST", "/friends", Some(json!({ "uuid": u })), |app, v| {
                                    app.toast(if v["status"] == "accepted" { "You're now friends" } else { "Friend request sent" });
                                    app.refresh_friends();
                                });
                                self.profile = None;
                            }
                        } else if d.is_friend && ui.add(danger(&t, "Remove friend")).clicked() {
                            let name = p.shown_name().to_string();
                            self.profile = None;
                            self.ask(&format!("Remove {name}?"), "You'll stop seeing each other's status, and you can't call each other.", "Remove friend", move |app| {
                                app.friend_action(move |api| api.remove_friend(&u));
                            });
                        }
                        let muted = self.is_muted(&uuid);
                        if ui.button(if muted { "🔔 Unmute" } else { "🔕 Mute" }).on_hover_text("No sounds or badges for their messages").clicked() {
                            self.toggle_mute(&uuid);
                        }
                        if ui.button("Copy ID").on_hover_text("For bots and support").clicked() {
                            ui.ctx().copy_text(uuid.clone());
                        }
                        if uuid != crate::app::JACE_BOT && ui.add(egui::Button::new("🚩").frame(false)).on_hover_text("Report").clicked() {
                            let name = p.shown_name().to_string();
                            self.profile = None;
                            self.report(json!({ "uuid": uuid }), format!("Report {name}"), format!("Jace Social's staff see this (not {name})."));
                        }
                    });
                    // Jace staff: what's on them, and mute or ban for a while or for good
                    if self.me.as_ref().is_some_and(|m| m.jace_staff == Some(true)) && data.as_ref().is_some_and(|d| !d.is_you) {
                        ui.add_space(8.0);
                        let name = p.shown_name().to_string();
                        self.moderation_panel(ui, &t, &uuid, &name);
                    }
                });
            });
        });
        if modal.should_close() {
            self.profile = None;
        }
    }

    fn pins_window(&mut self, ctx: &egui::Context) {
        let t = self.theme.clone();
        let Some((cid, page)) = self.pins.clone() else { return };
        let mut jump: Option<i64> = None;
        let mut unpin: Option<i64> = None;
        let can_pin = self.can_pin(&Target::Channel(cid.clone()));
        crate::motion::grow_modal(ctx, egui::Id::new("pins"));
        let modal = egui::Modal::new(egui::Id::new("pins")).show(ctx, |ui| {
            ui.set_width(480.0);
            heading(ui, &t, "📌 Pinned messages");
            let Some(page) = &page else {
                ui.spinner();
                return;
            };
            if page.messages.is_empty() {
                ui.label(RichText::new("Nothing is pinned here yet. Hover over a message and press 📌 to pin it.").color(t.muted));
            }
            let names: std::collections::HashMap<String, String> = self.people.iter().map(|(k, p)| (k.clone(), p.shown_name().to_string())).collect();
            egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                for m in &page.messages {
                    egui::Frame::new().fill(t.glass_soft_fill()).corner_radius(10.0).inner_margin(10.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let who = m.sender.as_deref().map(|s| self.name_of(s)).unwrap_or_else(|| "Jace Social".into());
                        ui.horizontal(|ui| {
                            ui.label(bold(who));
                            ui.label(RichText::new(m.created_at.get(..10).unwrap_or("")).color(t.muted).size(12.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if can_pin && ui.small_button("Unpin").clicked() {
                                    unpin = Some(m.id);
                                }
                                if ui.small_button("Jump").clicked() {
                                    jump = Some(m.id);
                                }
                            });
                        });
                        ui.label(crate::ui_chat::plain_preview(m, &names, 400));
                    });
                    ui.add_space(6.0);
                }
            });
        });
        let t2 = Target::Channel(cid.clone());
        if let Some(id) = unpin {
            self.toggle_pin(&t2, id);
            if let Some((_, Some(p))) = &mut self.pins {
                p.messages.retain(|m| m.id != id);
            }
        }
        if let Some(id) = jump {
            self.pins = None;
            self.jump_to(&t2, id);
        } else if modal.should_close() {
            self.pins = None;
        }
    }

    /// Pinning: anyone in a group chat; in a server, people who can manage messages.
    pub fn can_pin(&self, t: &Target) -> bool {
        let Target::Channel(c) = t else { return false };
        if self.groups.iter().any(|g| g.id == *c) {
            return true;
        }
        let p = self.chats.get(&t.key()).and_then(|ch| ch.perms).unwrap_or(0);
        perm::has(p, perm::MANAGE_MESSAGES)
    }

    fn modal_window(&mut self, ctx: &egui::Context) {
        let t = self.theme.clone();
        let Some(mut m) = self.modal.take() else { return };
        let mut keep = true;
        crate::motion::grow_modal(ctx, egui::Id::new("app-modal"));
        let resp = egui::Modal::new(egui::Id::new("app-modal")).show(ctx, |ui| {
            ui.set_width(match &m {
                Modal::Server(_) => 860.0,
                Modal::Confirm { .. } => 380.0,
                Modal::Leaving { .. } => 440.0,
                Modal::Previews { .. } => 440.0,
                _ => 480.0,
            });
            match &mut m {
                Modal::Confirm { title, text, button, then } => {
                    heading(ui, &t, title);
                    ui.label(text.as_str());
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(bold(button.clone()).color(Color32::WHITE)).fill(t.red)).clicked() {
                            if let Some(f) = then.take() {
                                keep = false;
                                // runs after the window closes (it may open another)
                                let f2 = f;
                                self.pending_confirm = Some(f2);
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            keep = false;
                        }
                    });
                }
                Modal::EditProfile(f) => keep = self.edit_profile_ui(ui, &t, f),
                Modal::Previews { has_link, has_media, links, media, remember } => {
                    heading(ui, &t, "Show previews?");
                    if *has_link {
                        ui.checkbox(links, "Link preview");
                        ui.label(RichText::new("The site's title, description and picture under your message").size(t.font_size * 0.8).color(t.muted));
                    }
                    if *has_media {
                        ui.checkbox(media, "File preview");
                        ui.label(RichText::new("Pictures and videos show in the chat (and sounds get a player) - off: just a file to download").size(t.font_size * 0.8).color(t.muted));
                    }
                    ui.add_space(4.0);
                    ui.checkbox(remember, "Don't ask again (use these from now on - change it in Settings → Links & privacy)");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            keep = false;
                        }
                        if ui.add(crate::ui_settings::primary(&t, "Send")).clicked() {
                            if *remember {
                                let mut patch = json!({ "preview_ask": false });
                                if *has_link {
                                    patch["preview_links"] = json!(*links);
                                }
                                if *has_media {
                                    patch["preview_files"] = json!(*media);
                                }
                                self.set_setting(patch);
                            }
                            if let Some(c) = self.open.as_ref().map(|t| t.key()).and_then(|k| self.chats.get_mut(&k)) {
                                c.previews = Some((*links, *media));
                            }
                            keep = false;
                            self.pending_send = true;
                        }
                    });
                }
                Modal::Leaving { url, trust } => {
                    heading(ui, &t, "Leaving Jace Social");
                    ui.label(RichText::new("This link goes to a website outside Jace Social. Only open it if you trust it.").color(t.muted));
                    ui.add_space(6.0);
                    egui::Frame::new().fill(t.glass_soft_fill()).stroke(Stroke::new(1.0, t.glass_line())).corner_radius(t.radius).inner_margin(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(RichText::new(url.as_str()).monospace()).wrap());
                    });
                    ui.add_space(6.0);
                    let host = crate::links::host_of(url);
                    ui.checkbox(trust, format!("Trust {host} from now on"));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Go back").clicked() {
                            keep = false;
                        }
                        if ui.add(crate::ui_settings::primary(&t, "Visit site")).clicked() {
                            if *trust && !host.is_empty() {
                                let mut list = self.me.as_ref().and_then(|m| m.settings.trusted_domains.clone()).unwrap_or_default();
                                if !list.contains(&host) {
                                    list.push(host.clone());
                                }
                                self.set_setting(json!({ "trusted_domains": list }));
                            }
                            crate::desktop::open_url(url);
                            keep = false;
                        }
                    });
                }
                Modal::Report { about, title, note, reason, details } => {
                    let (about, title, note) = (about.clone(), title.clone(), note.clone());
                    keep = self.report_ui(ui, &t, &about, &title, &note, reason, details);
                }
                Modal::NewGroup { name, picked } => keep = self.new_group_ui(ui, &t, name, picked),
                Modal::GroupSettings { id, name, add } => {
                    let id = id.clone();
                    keep = self.group_settings_ui(ui, &t, &id, name, add);
                }
                Modal::NewServer { join, name, code, preview, busy } => keep = self.new_server_ui(ui, &t, join, name, code, preview, busy),
                Modal::Server(f) => keep = self.server_settings_ui(ui, &t, f),
                Modal::NewPost { forum, title, body, tags, files, busy } => {
                    let forum = forum.clone();
                    keep = self.new_post_ui(ui, &t, &forum, title, body, tags, files, busy);
                }
            }
        });
        if resp.should_close() {
            keep = false;
        }
        // something in the window may have opened another one meanwhile (keep that)
        if keep && self.modal.is_none() {
            self.modal = Some(m);
        }
        if let Some(f) = self.pending_confirm.take() {
            f(self);
        }
        if std::mem::take(&mut self.pending_send) {
            self.send();
        }
    }

    pub(crate) fn edit_profile_ui(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ProfileForm) -> bool {
        heading(ui, t, "Edit profile");
        let me = self.me.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            let (ar, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            avatar_raw(ui, &mut self.images, t, ar, me.shown_name(), me.avatar_url.as_deref(), &me.uuid, None);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if ui.button("Change picture").clicked() {
                        self.pick_picture(|app, file| {
                            app.act_raw("POST", "/me/avatar", file.mime.clone(), (*file.data).clone(), |app, v| {
                                if let (Some(m), Some(u)) = (&mut app.me, v["avatar_url"].as_str()) {
                                    m.avatar_url = Some(u.to_string());
                                }
                                app.toast("Profile picture changed");
                            });
                        });
                    }
                    if ui.button("Remove").on_hover_text("Back to your Minecraft head").clicked() {
                        self.act("DELETE", "/me/avatar", None, |app, _| {
                            app.spawn(|api| Some(crate::app::Msg::Me(api.me())));
                        });
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Change banner").clicked() {
                        self.pick_picture(|app, file| {
                            app.act_raw("POST", "/me/banner", file.mime.clone(), (*file.data).clone(), |app, _| {
                                app.spawn(|api| Some(crate::app::Msg::Me(api.me())));
                                app.toast("Banner changed");
                            });
                        });
                    }
                    if me.banner_url.is_some() && ui.button("Remove banner").clicked() {
                        self.act("DELETE", "/me/banner", None, |app, _| app.spawn(|api| Some(crate::app::Msg::Me(api.me()))));
                    }
                });
            });
        });
        label(ui, t, "Display name");
        line(ui, &mut f.display_name, &me.name);
        label(ui, t, "Handle (your @name: 3-20 letters, numbers, _ and .)");
        line(ui, &mut f.handle, "handle");
        label(ui, t, "Pronouns");
        line(ui, &mut f.pronouns, "e.g. they/them");
        label(ui, t, "About me");
        ui.add(egui::TextEdit::multiline(&mut f.bio).desired_rows(3).desired_width(f32::INFINITY));
        label(ui, t, "Status");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut f.status_emoji).hint_text("🙂").desired_width(40.0));
            ui.add(egui::TextEdit::singleline(&mut f.custom_status).hint_text("What are you up to?").desired_width(f32::INFINITY));
        });
        label(ui, t, "Profile colour");
        ui.horizontal(|ui| {
            let mut c = crate::theme::hex(&f.accent_color).unwrap_or(t.accent);
            if ui.color_edit_button_srgba(&mut c).changed() {
                f.accent_color = format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
            }
            ui.add(egui::TextEdit::singleline(&mut f.accent_color).hint_text("#3ddc84").desired_width(90.0));
            if ui.small_button("None").clicked() {
                f.accent_color.clear();
            }
        });
        label(ui, t, "Links");
        let mut remove = None;
        for (i, (l, u)) in f.links.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(l).hint_text("Name").desired_width(120.0));
                ui.add(egui::TextEdit::singleline(u).hint_text("https://").desired_width(240.0));
                if ui.small_button("✕").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            f.links.remove(i);
        }
        if f.links.len() < 5 && ui.small_button("+ Add a link").clicked() {
            f.links.push((String::new(), String::new()));
        }
        ui.add_space(12.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add(primary(t, "Save")).clicked() {
                let links: Vec<Value> = f.links.iter().filter(|(_, u)| !u.trim().is_empty()).map(|(l, u)| json!({ "label": l.trim(), "url": u.trim() })).collect();
                let opt = |s: &str| if s.trim().is_empty() { Value::Null } else { Value::String(s.trim().to_string()) };
                let mut body = json!({
                    "display_name": opt(&f.display_name),
                    "pronouns": opt(&f.pronouns),
                    "bio": opt(&f.bio),
                    "custom_status": opt(&f.custom_status),
                    "status_emoji": opt(&f.status_emoji),
                    "accent_color": opt(&f.accent_color),
                    "links": links,
                });
                if f.handle.trim() != me.handle.clone().unwrap_or_default() && !f.handle.trim().is_empty() {
                    body["handle"] = json!(f.handle.trim().trim_start_matches('@'));
                }
                self.act("PATCH", "/me", Some(body), |app, v| {
                    if let Ok(me) = serde_json::from_value::<Me>(v) {
                        if !me.uuid.is_empty() {
                            app.learn_me(me);
                        }
                    }
                    app.toast("Profile saved");
                });
                keep = false;
            }
            if ui.button("Cancel").clicked() {
                keep = false;
            }
        });
        keep
    }

    fn new_group_ui(&mut self, ui: &mut egui::Ui, t: &Theme, name: &mut String, picked: &mut HashSet<String>) -> bool {
        heading(ui, t, "New group chat");
        ui.label(RichText::new("Pick up to 9 friends.").color(t.muted));
        label(ui, t, "Name (optional)");
        line(ui, name, "Group name");
        label(ui, t, "Friends");
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for p in self.friends.friends.clone() {
                let mut on = picked.contains(&p.uuid);
                if ui.checkbox(&mut on, p.shown_name()).changed() {
                    if on && picked.len() < 9 {
                        picked.insert(p.uuid.clone());
                    } else {
                        picked.remove(&p.uuid);
                    }
                }
            }
        });
        ui.add_space(10.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add_enabled(!picked.is_empty(), primary(t, "Start group chat")).clicked() {
                let members: Vec<&String> = picked.iter().collect();
                let mut body = json!({ "members": members });
                if !name.trim().is_empty() {
                    body["name"] = json!(name.trim());
                }
                self.act("POST", "/groups", Some(body), |app, v| {
                    app.refresh_groups();
                    if let Some(id) = v["group"]["id"].as_str() {
                        app.view = View::Home;
                        app.open_chat(Target::Channel(id.to_string()));
                    }
                });
                keep = false;
            }
            if ui.button("Cancel").clicked() {
                keep = false;
            }
        });
        keep
    }

    fn group_settings_ui(&mut self, ui: &mut egui::Ui, t: &Theme, gid: &str, name: &mut String, add: &mut HashSet<String>) -> bool {
        let Some(g) = self.groups.iter().find(|g| g.id == gid).cloned() else { return false };
        let me = self.me_uuid();
        let owner = g.owner.as_deref() == Some(me.as_str());
        heading(ui, t, "Group chat settings");
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
            icon_square(ui, self, r, &g.name, g.icon_url.as_deref());
            if ui.button("Change picture").clicked() {
                let g2 = gid.to_string();
                self.pick_picture(move |app, f| {
                    app.act_raw("POST", format!("/groups/{}/icon", enc(&g2)), f.mime.clone(), (*f.data).clone(), |app, _| app.refresh_groups());
                });
            }
        });
        label(ui, t, "Name");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(name).desired_width(300.0));
            if ui.add_enabled(!name.trim().is_empty() && name.trim() != g.name, primary(t, "Rename")).clicked() {
                self.act("PATCH", format!("/groups/{}", enc(gid)), Some(json!({ "name": name.trim() })), |app, _| app.refresh_groups());
            }
        });
        label(ui, t, &format!("Members ({})", g.members.len()));
        for p in &g.members {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                avatar_raw(ui, &mut self.images, t, r, p.shown_name(), p.avatar_url.as_deref(), &p.uuid, Some(p.presence()));
                ui.label(p.shown_name());
                if g.owner.as_deref() == Some(p.uuid.as_str()) {
                    ui.label(RichText::new("owner").color(t.muted).size(12.0));
                }
                if owner && p.uuid != me && ui.small_button("Remove").clicked() {
                    let u = p.uuid.clone();
                    self.act("DELETE", format!("/groups/{}/members?uuid={}", enc(gid), enc(&u)), None, |app, _| app.refresh_groups());
                }
            });
        }
        let candidates: Vec<Person> = self.friends.friends.iter().filter(|f| !g.members.iter().any(|m| m.uuid == f.uuid)).cloned().collect();
        if !candidates.is_empty() && g.members.len() < 10 {
            label(ui, t, "Add friends");
            egui::ScrollArea::vertical().id_salt("add-to-group").max_height(160.0).show(ui, |ui| {
                for p in candidates {
                    let mut on = add.contains(&p.uuid);
                    if ui.checkbox(&mut on, p.shown_name()).changed() {
                        if on { add.insert(p.uuid.clone()) } else { add.remove(&p.uuid) };
                    }
                }
            });
            if ui.add_enabled(!add.is_empty(), primary(t, "Add")).clicked() {
                for u in add.drain() {
                    self.act("POST", format!("/groups/{}/members", enc(gid)), Some(json!({ "uuid": u })), |app, _| app.refresh_groups());
                }
            }
        }
        ui.add_space(12.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add(danger(t, "Leave group")).clicked() {
                keep = false;
                self.leave_group(gid);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(primary(t, "Done")).clicked() {
                    keep = false;
                }
            });
        });
        keep
    }

    #[allow(clippy::too_many_arguments)]
    fn new_server_ui(&mut self, ui: &mut egui::Ui, t: &Theme, join: &mut bool, name: &mut String, code: &mut String, preview: &mut Option<InvitePreview>, busy: &mut bool) -> bool {
        heading(ui, t, if *join { "Join a server" } else { "Make a server" });
        ui.horizontal(|ui| {
            ui.selectable_value(join, false, "Make my own");
            ui.selectable_value(join, true, "Join with an invite");
        });
        ui.add_space(8.0);
        let mut keep = true;
        if !*join {
            ui.label(RichText::new("A place for you and your friends: it starts with a #general channel.").color(t.muted));
            label(ui, t, "Server name");
            let r = line(ui, name, &format!("{}'s server", self.me.as_ref().map(|m| m.shown_name().to_string()).unwrap_or_default()));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if (ui.add_enabled(!name.trim().is_empty() && !*busy, primary(t, "Create")).clicked() || enter) && !name.trim().is_empty() {
                    *busy = true;
                    self.act("POST", "/servers", Some(json!({ "name": name.trim() })), |app, v| {
                        app.modal = None;
                        app.refresh_servers();
                        if let Some(id) = v["server"]["id"].as_str() {
                            app.open_server(id);
                        }
                    });
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        } else {
            label(ui, t, "Invite link or code");
            let before = code.clone();
            line(ui, code, &format!("{}/invite/…", site()));
            if *code != before {
                *preview = None;
            }
            let c = invite_code(code);
            if let Some(p) = preview.clone() {
                ui.add_space(8.0);
                egui::Frame::new().fill(t.glass_soft_fill()).corner_radius(12.0).inner_margin(12.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                        icon_square(ui, self, r, &p.server.name, p.server.icon_url.as_deref());
                        ui.vertical(|ui| {
                            ui.label(bold(&p.server.name).size(t.font_size * 1.1));
                            ui.label(RichText::new(format!("● {} online   ● {} members", p.server.online, p.server.members)).color(t.muted).size(12.0));
                        });
                    });
                    if let Some(d) = p.server.description.as_deref().filter(|d| !d.is_empty()) {
                        ui.label(d);
                    }
                });
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                match preview.clone() {
                    None => {
                        if ui.add_enabled(!c.is_empty() && !*busy, primary(t, "Look it up")).clicked() {
                            *busy = true;
                            self.act("GET", format!("/invites/{}", enc(&c)), None, |app, v| {
                                if let Some(Modal::NewServer { preview, busy, .. }) = &mut app.modal {
                                    *busy = false;
                                    *preview = serde_json::from_value(v).ok();
                                }
                            });
                        }
                    }
                    Some(p) => {
                        let label = if p.joined { "Open it" } else { "Join server" };
                        if ui.add_enabled(!*busy, primary(t, label)).clicked() {
                            let sid = p.server.id.clone();
                            if p.joined {
                                self.modal = None;
                                self.open_server(&sid);
                            } else {
                                *busy = true;
                                self.act("POST", format!("/invites/{}", enc(&c)), None, move |app, _| {
                                    app.modal = None;
                                    app.refresh_servers();
                                    app.open_server(&sid);
                                });
                            }
                        }
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        }
        if *busy {
            // the answer clears it; an error leaves the window usable again
            if self.toast.is_some() {
                *busy = false;
            }
        }
        keep
    }

    fn server_settings_ui(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ServerForm) -> bool {
        let Some(d) = self.details.get(&f.id).cloned() else { return false };
        let perms = d.perms.unwrap_or(0);
        let can = |p: i64| perm::has(perms, p) || d.owner;
        let sid = f.id.clone();
        let mut keep = true;
        // the website's Server settings: a list of sections on the left, the section on the right
        let height = (ui.ctx().content_rect().height() - 140.0).clamp(380.0, 640.0);
        let nav_w = 180.0;
        let (full, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let nav_r = egui::Rect::from_min_size(full.min, vec2(nav_w, height));
        let body_r = egui::Rect::from_min_max(egui::pos2(nav_r.max.x + 16.0, full.min.y), full.max);
        ui.painter().vline(nav_r.max.x + 8.0, full.y_range(), Stroke::new(1.0, t.glass_line()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(nav_r), |ui| {
            egui::ScrollArea::vertical().id_salt("srv-nav").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    icon_square(ui, self, r, &d.server.name, d.server.icon_url.as_deref());
                    ui.label(bold(crate::ui::short(&d.server.name, 18)).size(t.font_size * 0.95));
                });
                ui.add_space(6.0);
                for (tab, l, ok) in [
                    (ServerTab::Overview, "Overview", true),
                    (ServerTab::Channels, "Channels", can(perm::MANAGE_CHANNELS)),
                    (ServerTab::Roles, "Roles", can(perm::MANAGE_ROLES)),
                    (ServerTab::Members, "Members", true),
                    (ServerTab::Invite, "Invites", can(perm::INVITE) || can(perm::MANAGE_SERVER)),
                    (ServerTab::Onboarding, "Onboarding", can(perm::MANAGE_SERVER)),
                    (ServerTab::Discovery, "Discovery", can(perm::MANAGE_SERVER)),
                    (ServerTab::Apps, "Apps", can(perm::MANAGE_SERVER)),
                    (ServerTab::Bans, "Bans", can(perm::BAN)),
                    (ServerTab::Bots, "Bots", can(262144)),
                ] {
                    if ok && crate::ui_settings::side_item(ui, t, l, None, f.tab == tab).clicked() && f.tab != tab {
                        f.tab = tab;
                        f.extra_for.clear();
                        if tab == ServerTab::Bans && f.bans.is_none() {
                            self.load_bans(&sid);
                        }
                    }
                }
                ui.add_space(8.0);
                if can(perm::MANAGE_SERVER) && crate::ui_settings::side_item(ui, t, "📄 Export server file", None, false).on_hover_text("Save this server's roles, channels, rules and onboarding to a file (no members or messages)").clicked() {
                    self.export_server(&sid, &d.server.name);
                }
                if d.owner {
                    if crate::ui_settings::side_item(ui, t, "Delete server", Some(t.red), false).clicked() {
                        let (s, n) = (sid.clone(), d.server.name.clone());
                        self.ask(&format!("Delete {n} forever?"), "Every channel, message and role is deleted for everyone. This can't be undone.", "Delete server", move |app| {
                            app.act("DELETE", format!("/servers/{}", enc(&s)), None, |app, _| {
                                app.modal = None;
                                app.view = View::Home;
                                app.refresh_servers();
                            });
                        });
                        keep = false;
                    }
                } else if crate::ui_settings::side_item(ui, t, "Leave server", Some(t.red), false).clicked() {
                    self.leave_server(&sid);
                    keep = false;
                }
            });
        });
        let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_r).layout(egui::Layout::top_down(egui::Align::Min)));
        let ui = &mut body_ui;
        let heading_of = match f.tab {
            ServerTab::Overview => Some("Overview"),
            ServerTab::Channels => Some("Channels"),
            ServerTab::Roles => Some("Roles"),
            ServerTab::Members => Some("Members"),
            ServerTab::Bans => Some("Bans"),
            ServerTab::Invite => Some("Invites"),
            _ => None,
        };
        if let Some(h) = heading_of {
            crate::ui_settings::h2(ui, t, h);
        }
        egui::ScrollArea::vertical().id_salt(("srv-body", f.tab)).max_height(height - 44.0 - if heading_of.is_some() { 34.0 } else { 0.0 }).auto_shrink([false, false]).show(ui, |ui| match f.tab {
            ServerTab::Onboarding => self.onboarding_tab(ui, t, f, &d),
            ServerTab::Discovery => self.discovery_tab(ui, t, f, &d),
            ServerTab::Apps => self.apps_tab(ui, t, f, &d),
            ServerTab::Bots => self.bots_tab(ui, t, f, &d),
            ServerTab::Overview => {
                let edit = can(perm::MANAGE_SERVER);
                if d.owner || perm::has(perms, perm::ADMIN) {
                    ui.horizontal(|ui| {
                        if ui.button("Change icon").clicked() {
                            let s = sid.clone();
                            self.pick_picture(move |app, file| {
                                app.act_raw("POST", format!("/servers/{}/icon", enc(&s)), file.mime.clone(), (*file.data).clone(), move |app, _| app.server_changed(&s));
                            });
                        }
                        if edit && ui.button("Change banner").clicked() {
                            let s = sid.clone();
                            self.pick_picture(move |app, file| {
                                app.act_raw("POST", format!("/servers/{}/banner", enc(&s)), file.mime.clone(), (*file.data).clone(), move |app, _| app.server_changed(&s));
                            });
                        }
                    });
                }
                label(ui, t, "Name");
                ui.add_enabled(edit, egui::TextEdit::singleline(&mut f.name).desired_width(f32::INFINITY));
                label(ui, t, "Description");
                ui.add_enabled(edit, egui::TextEdit::multiline(&mut f.description).desired_rows(2).desired_width(f32::INFINITY));
                label(ui, t, "Rules");
                ui.add_enabled(edit, egui::TextEdit::multiline(&mut f.rules).desired_rows(3).desired_width(f32::INFINITY));
                if edit {
                    ui.add_space(6.0);
                    if ui.add(primary(t, "Save")).clicked() {
                        let s = sid.clone();
                        let body = json!({ "name": f.name.trim(), "description": f.description.trim(), "rules": f.rules.trim() });
                        self.act("PATCH", format!("/servers/{}", enc(&sid)), Some(body), move |app, _| {
                            app.server_changed(&s);
                            app.toast("Saved");
                        });
                    }
                }
                label(ui, t, "Your nickname here");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut f.nickname).hint_text("Nickname").desired_width(240.0));
                    if ui.button("Set").clicked() {
                        let s = sid.clone();
                        let nick = f.nickname.trim();
                        let body = json!({ "uuid": self.me_uuid(), "nickname": if nick.is_empty() { Value::Null } else { json!(nick) } });
                        self.act("PATCH", format!("/servers/{}/members", enc(&sid)), Some(body), move |app, _| app.refresh_server(&s));
                    }
                });
                ui.add_space(14.0);
                ui.separator();
                if d.owner {
                    if ui.add(danger(t, "Delete this server")).clicked() {
                        keep = false;
                        let (s, name) = (sid.clone(), d.server.name.clone());
                        self.ask(&format!("Delete {name}?"), "Every channel and message in it is deleted for everyone. This can't be undone.", "Delete server", move |app| {
                            let s2 = s.clone();
                            app.act("DELETE", format!("/servers/{}", enc(&s)), None, move |app, _| {
                                app.servers.retain(|x| x.id != s2);
                                app.details.remove(&s2);
                                app.view = View::Home;
                                app.open = None;
                                app.forum = None;
                                app.refresh_servers();
                            });
                        });
                    }
                } else if ui.add(danger(t, "Leave server")).clicked() {
                    keep = false;
                    self.leave_server(&sid);
                }
            }
            ServerTab::Channels => self.channels_tab(ui, t, f, &d),
            ServerTab::Roles => self.roles_tab(ui, t, f, &d),
            ServerTab::Members => {
                line(ui, &mut f.filter, "Search members");
                let q = f.filter.to_lowercase();
                let mut members = d.members.clone();
                members.sort_by_key(|m| m.shown_name().to_lowercase());
                let me = self.me_uuid();
                for m in members.into_iter().filter(|m| q.is_empty() || m.shown_name().to_lowercase().contains(&q) || m.name.to_lowercase().contains(&q)) {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                        avatar_raw(ui, &mut self.images, t, r, m.shown_name(), m.avatar_url.as_deref(), &m.uuid, Some(m.presence()));
                        if ui.link(m.shown_name()).clicked() {
                            self.open_profile(&m.uuid);
                        }
                        if d.server.owner.as_deref() == Some(m.uuid.as_str()) {
                            ui.label(RichText::new("👑 owner").color(t.muted).size(12.0));
                        }
                        if m.uuid == me || d.server.owner.as_deref() == Some(m.uuid.as_str()) {
                            return;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if can(perm::BAN) && ui.add(danger(t, "Ban")).clicked() {
                                let (s, u, n) = (sid.clone(), m.uuid.clone(), m.shown_name().to_string());
                                self.ask(&format!("Ban {n}?"), "They're removed and can't join again until you unban them.", "Ban", move |app| {
                                    let s2 = s.clone();
                                    app.act("POST", format!("/servers/{}/bans", enc(&s)), Some(json!({ "uuid": u })), move |app, _| app.refresh_server(&s2));
                                });
                            }
                            if can(perm::KICK) && ui.button("Kick").clicked() {
                                let (s, u, n) = (sid.clone(), m.uuid.clone(), m.shown_name().to_string());
                                self.ask(&format!("Kick {n}?"), "They can join again with an invite.", "Kick", move |app| {
                                    let s2 = s.clone();
                                    app.act("DELETE", format!("/servers/{}/members?uuid={}", enc(&s), enc(&u)), None, move |app, _| app.refresh_server(&s2));
                                });
                            }
                            if can(perm::MANAGE_ROLES) {
                                let mine: Vec<String> = m.roles.clone().unwrap_or_default();
                                ui.menu_button("Roles", |ui| {
                                    for r in d.roles.iter().filter(|r| r.is_default != Some(true)) {
                                        let mut on = mine.contains(&r.id);
                                        if ui.checkbox(&mut on, &r.name).changed() {
                                            let mut next = mine.clone();
                                            if on { next.push(r.id.clone()) } else { next.retain(|x| *x != r.id) }
                                            let s = sid.clone();
                                            self.act("PATCH", format!("/servers/{}/members", enc(&sid)), Some(json!({ "uuid": m.uuid, "roles": next })), move |app, _| app.refresh_server(&s));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });
                    });
                }
            }
            ServerTab::Bans => match &f.bans {
                None => {
                    ui.spinner();
                }
                Some(bans) if bans.is_empty() => {
                    ui.label(RichText::new("Nobody is banned.").color(t.muted));
                }
                Some(bans) => {
                    for b in bans.clone() {
                        ui.horizontal(|ui| {
                            let name = b.person.as_ref().map(|p| p.shown_name().to_string()).unwrap_or_else(|| short(&b.uuid, 8));
                            ui.label(bold(name));
                            if let Some(r) = b.reason.as_deref().filter(|r| !r.is_empty()) {
                                ui.label(RichText::new(r).color(t.muted));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Unban").clicked() {
                                    let s = sid.clone();
                                    self.act("DELETE", format!("/servers/{}/bans?uuid={}", enc(&sid), enc(&b.uuid)), None, move |app, _| app.load_bans(&s));
                                }
                            });
                        });
                    }
                }
            },
            ServerTab::Invite => {
                let code = d.server.vanity.clone().filter(|v| !v.is_empty()).or(d.server.invite_code.clone());
                match &code {
                    Some(c) => {
                        let link = format!("{}/invite/{c}", site());
                        ui.label("Send this link to people you want in the server:");
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut link.clone()).desired_width(380.0));
                            if ui.add(primary(t, "Copy")).clicked() {
                                ui.ctx().copy_text(link.clone());
                                self.toast("Invite link copied");
                            }
                        });
                    }
                    None => {
                        ui.label(RichText::new("No invite link yet.").color(t.muted));
                    }
                }
                ui.add_space(8.0);
                if ui.button("Make a new link").on_hover_text("The old code stops working").clicked() {
                    let s = sid.clone();
                    self.ask("Make a new link?", "The old one will stop working.", "New link", move |app| {
                        app.act("POST", format!("/servers/{}/invite", enc(&s)), Some(json!({})), move |app, _| app.refresh_server(&s));
                    });
                }
                ui.label(RichText::new("Opening the link shows a page where people choose the desktop app or the web.").size(t.font_size * 0.8).color(t.muted));
                if d.server.invites_paused {
                    ui.label(RichText::new("Invites are paused: nobody new can join right now.").color(t.yellow));
                }
                if can(perm::MANAGE_SERVER) {
                    ui.add_space(8.0);
                    label(ui, t, "Custom link");
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}/", site().trim_start_matches("https://"))).color(t.muted));
                        let r = ui.add(egui::TextEdit::singleline(&mut f.vanity).hint_text("yourserver").char_limit(32).desired_width(180.0));
                        if r.changed() {
                            f.vanity = f.vanity.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
                        }
                        if ui.add(primary(t, "Save")).clicked() {
                            let s = sid.clone();
                            self.act("PATCH", format!("/servers/{}", enc(&sid)), Some(json!({ "vanity": f.vanity })), move |app, _| {
                                app.refresh_server(&s);
                                app.toast("Saved");
                            });
                        }
                    });
                    ui.label(RichText::new("3-32 lowercase letters, numbers and dashes. It works like an invite that never changes.").size(t.font_size * 0.8).color(t.muted));
                    let mut paused = d.server.invites_paused;
                    if ui.checkbox(&mut paused, "Pause invites (nobody new can join for now)").changed() {
                        let s = sid.clone();
                        self.act("PATCH", format!("/servers/{}", enc(&sid)), Some(json!({ "invites_paused": paused })), move |app, _| app.refresh_server(&s));
                    }
                }
            }
        });
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if ui.add(primary(t, "Done")).clicked() {
                keep = false;
            }
        });
        keep
    }

    fn channels_tab(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ServerForm, d: &ServerDetail) {
        let sid = f.id.clone();
        label(ui, t, "New channel");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut f.new_channel).hint_text("channel-name").desired_width(200.0));
            egui::ComboBox::from_id_salt("new-kind")
                .selected_text(kind_label(&f.new_kind))
                .show_ui(ui, |ui| {
                    for k in ["text", "announcement", "voice", "forum", "category"] {
                        ui.selectable_value(&mut f.new_kind, k.to_string(), kind_label(k));
                    }
                });
            let cats: Vec<&Channel> = d.channels.iter().filter(|c| c.kind() == "category").collect();
            if f.new_kind != "category" && !cats.is_empty() {
                egui::ComboBox::from_id_salt("new-parent")
                    .selected_text(f.new_parent.as_ref().and_then(|p| cats.iter().find(|c| c.id == *p)).map(|c| c.name.clone()).unwrap_or_else(|| "No category".into()))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut f.new_parent, None, "No category");
                        for c in &cats {
                            ui.selectable_value(&mut f.new_parent, Some(c.id.clone()), &c.name);
                        }
                    });
            }
            if ui.add_enabled(!f.new_channel.trim().is_empty(), primary(t, "Add")).clicked() {
                let mut body = json!({ "name": f.new_channel.trim(), "kind": f.new_kind });
                if let Some(p) = &f.new_parent {
                    if f.new_kind != "category" {
                        body["parent_id"] = json!(p);
                    }
                }
                let s = sid.clone();
                self.act("POST", format!("/servers/{}/channels", enc(&sid)), Some(body), move |app, _| app.refresh_server(&s));
                f.new_channel.clear();
            }
        });
        ui.add_space(8.0);
        let mut chans: Vec<Channel> = d.channels.clone();
        chans.sort_by_key(|c| (c.parent_id.clone().unwrap_or_else(|| c.id.clone()), c.kind() != "category", c.position.unwrap_or(0)));
        for c in chans {
            let editing = f.channel.as_ref().is_some_and(|e| e.id == c.id);
            ui.horizontal(|ui| {
                if c.parent_id.is_some() {
                    ui.add_space(16.0);
                }
                let icon = match c.kind() {
                    "category" => "▾",
                    "announcement" => "📢",
                    "voice" | "stage" => "🔊",
                    "forum" | "media" => "💬",
                    _ => "#",
                };
                ui.label(RichText::new(icon).color(t.muted));
                if c.kind() == "category" { ui.label(bold(c.name.to_uppercase())) } else { ui.label(&c.name) };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(danger(t, "Delete")).clicked() {
                        let (s, id, n) = (sid.clone(), c.id.clone(), c.name.clone());
                        self.ask(&format!("Delete #{n}?"), "Its messages are deleted too. This can't be undone.", "Delete channel", move |app| {
                            let s2 = s.clone();
                            app.act("DELETE", format!("/channels/{}", enc(&id)), None, move |app, _| app.refresh_server(&s2));
                        });
                    }
                    if !editing && ui.button("Edit").clicked() {
                        f.channel = Some(ChannelEdit::of(&c));
                    }
                });
            });
            if editing {
                let mut done = false;
                if let Some(e) = &mut f.channel {
                    egui::Frame::new().fill(t.glass_soft_fill()).corner_radius(10.0).inner_margin(10.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Name");
                            ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(220.0));
                        });
                        if c.kind() != "category" && c.kind() != "voice" {
                            ui.horizontal(|ui| {
                                ui.label("Topic");
                                ui.add(egui::TextEdit::singleline(&mut e.topic).desired_width(360.0));
                            });
                        }
                        if !matches!(c.kind(), "category" | "voice" | "stage" | "forum" | "media") {
                            ui.horizontal(|ui| {
                                ui.label("Slowmode (time between someone's messages)");
                                let secs: u32 = e.slowmode.trim().parse().unwrap_or(0);
                                let label = |v: u32| match v { 0 => "Off".to_string(), v if v < 60 => format!("{v} seconds"), v if v < 3600 => format!("{} minutes", v / 60), v => format!("{} hours", v / 3600) };
                                egui::ComboBox::from_id_salt(("slow", &c.id)).selected_text(label(secs)).show_ui(ui, |ui| {
                                    for v in [0u32, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 21600] {
                                        if ui.selectable_label(secs == v, label(v)).clicked() {
                                            e.slowmode = v.to_string();
                                        }
                                    }
                                });
                            });
                        }
                        if c.kind() == "voice" {
                            let none = e.limit == 0;
                            ui.add(egui::Slider::new(&mut e.limit, 0..=8).text(if none { "User limit: none" } else { "User limit" }));
                        }
                        if c.kind() != "category" {
                            let cats: Vec<&Channel> = d.channels.iter().filter(|x| x.kind() == "category").collect();
                            ui.horizontal(|ui| {
                                ui.label("Category");
                                egui::ComboBox::from_id_salt(("parent", &c.id)).selected_text(cats.iter().find(|x| x.id == e.parent).map(|x| x.name.clone()).unwrap_or_else(|| "No category".into())).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut e.parent, String::new(), "No category");
                                    for x in &cats {
                                        ui.selectable_value(&mut e.parent, x.id.clone(), &x.name);
                                    }
                                });
                            });
                        }
                        ui.horizontal(|ui| {
                            if ui.add(primary(t, "Save")).clicked() {
                                let mut body = json!({ "name": e.name.trim() });
                                if c.kind() != "category" {
                                    body["topic"] = json!(e.topic.trim());
                                    body["slowmode"] = json!(e.slowmode.trim().parse::<u32>().unwrap_or(0));
                                    body["user_limit"] = json!(e.limit);
                                    body["parent_id"] = if e.parent.is_empty() { Value::Null } else { json!(e.parent) };
                                }
                                let s = sid.clone();
                                self.act("PATCH", format!("/channels/{}", enc(&e.id)), Some(body), move |app, _| app.refresh_server(&s));
                                done = true;
                            }
                            if ui.button("Cancel").clicked() {
                                done = true;
                            }
                        });
                        if perm::has(d.perms.unwrap_or(0), perm::MANAGE_ROLES) || d.owner {
                            ui.add_space(6.0);
                            ui.separator();
                            self.channel_permissions(ui, t, e, &c, d);
                        }
                    });
                }
                if done {
                    f.channel = None;
                }
            }
        }
    }

    fn roles_tab(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ServerForm, d: &ServerDetail) {
        let sid = f.id.clone();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut f.new_role).hint_text("New role").desired_width(220.0));
            if ui.add_enabled(!f.new_role.trim().is_empty(), primary(t, "Create role")).clicked() {
                let s = sid.clone();
                self.act("POST", format!("/servers/{}/roles", enc(&sid)), Some(json!({ "name": f.new_role.trim() })), move |app, _| app.refresh_server(&s));
                f.new_role.clear();
            }
        });
        ui.add_space(8.0);
        let mut roles = d.roles.clone();
        roles.sort_by_key(|r| -r.position);
        for r in roles {
            let editing = f.role.as_ref().is_some_and(|e| e.id == r.id);
            ui.horizontal(|ui| {
                let c = r.color.as_deref().and_then(crate::theme::hex).unwrap_or(t.muted);
                ui.label(RichText::new("●").color(c));
                ui.label(bold(&r.name));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if r.is_default != Some(true) && ui.add(danger(t, "Delete")).clicked() {
                        let (s, id, n) = (sid.clone(), r.id.clone(), r.name.clone());
                        self.ask(&format!("Delete the {n} role?"), "Everyone who has it loses it.", "Delete role", move |app| {
                            let s2 = s.clone();
                            app.act("DELETE", format!("/servers/{}/roles/{}", enc(&s), enc(&id)), None, move |app, _| app.refresh_server(&s2));
                        });
                    }
                    if !editing && ui.button("Edit").clicked() {
                        f.role = Some(RoleEdit {
                            id: r.id.clone(),
                            name: r.name.clone(),
                            color: r.color.clone().unwrap_or_default(),
                            perms: r.permissions,
                            hoist: r.hoist.unwrap_or(false),
                            mentionable: r.mentionable.unwrap_or(false),
                        });
                    }
                });
            });
            if editing {
                let mut done = false;
                if let Some(e) = &mut f.role {
                    egui::Frame::new().fill(t.glass_soft_fill()).corner_radius(10.0).inner_margin(10.0).show(ui, |ui| {
                        if r.is_default != Some(true) {
                            ui.horizontal(|ui| {
                                ui.label("Name");
                                ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(200.0));
                                let mut col = crate::theme::hex(&e.color).unwrap_or(t.muted);
                                if ui.color_edit_button_srgba(&mut col).changed() {
                                    e.color = format!("#{:02x}{:02x}{:02x}", col.r(), col.g(), col.b());
                                }
                            });
                            ui.checkbox(&mut e.hoist, "Show members with this role separately");
                            ui.checkbox(&mut e.mentionable, "Anyone can @mention this role");
                        }
                        ui.label(bold("Permissions").color(t.muted).size(12.0));
                        egui::Grid::new(("perms", &e.id)).num_columns(2).show(ui, |ui| {
                            for (i, (bit, name)) in perm::NAMED.iter().enumerate() {
                                let mut on = e.perms & bit == *bit;
                                if ui.checkbox(&mut on, *name).changed() {
                                    if on { e.perms |= bit } else { e.perms &= !bit }
                                }
                                if i % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.add(primary(t, "Save")).clicked() {
                                let mut body = json!({ "permissions": e.perms });
                                if r.is_default != Some(true) {
                                    body["name"] = json!(e.name.trim());
                                    body["color"] = if e.color.is_empty() { Value::Null } else { json!(e.color) };
                                    body["hoist"] = json!(e.hoist);
                                    body["mentionable"] = json!(e.mentionable);
                                }
                                let s = sid.clone();
                                self.act("PATCH", format!("/servers/{}/roles/{}", enc(&sid), enc(&e.id)), Some(body), move |app, _| app.refresh_server(&s));
                                done = true;
                            }
                            if ui.button("Cancel").clicked() {
                                done = true;
                            }
                        });
                    });
                }
                if done {
                    f.role = None;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn new_post_ui(&mut self, ui: &mut egui::Ui, t: &Theme, forum: &str, title: &mut String, body: &mut String, tags: &mut HashSet<String>, files: &mut Vec<PendingFile>, busy: &mut bool) -> bool {
        heading(ui, t, "New post");
        let info = self.forums.get(forum).and_then(|f| f.page.as_ref()).map(|p| p.forum.clone()).unwrap_or_default();
        label(ui, t, "Title");
        line(ui, title, "What's it about?");
        label(ui, t, "Message");
        ui.add(egui::TextEdit::multiline(body).desired_rows(5).desired_width(f32::INFINITY));
        if !info.available_tags.is_empty() {
            label(ui, t, "Tags");
            ui.horizontal_wrapped(|ui| {
                for tag in &info.available_tags {
                    let mut on = tags.contains(&tag.id);
                    let text = format!("{}{}", tag.emoji.clone().map(|e| e + " ").unwrap_or_default(), tag.name);
                    if ui.toggle_value(&mut on, text).changed() {
                        if on && tags.len() < 5 { tags.insert(tag.id.clone()) } else { tags.remove(&tag.id) };
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Attach a picture or file").clicked() {
                let f2 = forum.to_string();
                let tx_files: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
                let _ = tx_files;
                self.pick_picture(move |app, file| {
                    if let Some(Modal::NewPost { forum, files, .. }) = &mut app.modal {
                        if *forum == f2 && files.len() < 10 {
                            files.push(file);
                        }
                    }
                });
            }
            for f in files.iter() {
                ui.label(RichText::new(format!("📎 {}", short(&f.name, 20))).color(t.muted));
            }
        });
        ui.add_space(10.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            let ok = !title.trim().is_empty() && (!body.trim().is_empty() || !files.is_empty()) && !*busy;
            if ui.add_enabled(ok, primary(t, if *busy { "Posting…" } else { "Post" })).clicked() {
                *busy = true;
                let (fid, title, text, tags, files) = (forum.to_string(), title.trim().to_string(), body.trim().to_string(), tags.iter().cloned().collect::<Vec<_>>(), files.clone());
                self.spawn(move |api| {
                    let mut atts = vec![];
                    for f in files {
                        match api.upload(&f.name, &f.mime, (*f.data).clone(), f.dims) {
                            Ok(a) => atts.push(a),
                            Err(e) => return Some(crate::app::Msg::Acted(Err(e), None)),
                        }
                    }
                    let body = json!({ "title": title, "body": text, "tags": tags, "attachments": atts });
                    let r = api.call("POST", &format!("/channels/{}/posts", enc(&fid)), Some(&body));
                    let fid2 = fid.clone();
                    let after: crate::app::After = Box::new(move |app: &mut App, v: Value| {
                        app.modal = None;
                        app.load_forum(&fid2);
                        if let (Some(id), Some(title)) = (v["post"]["id"].as_str(), v["post"]["title"].as_str()) {
                            app.open_post(&fid2, id, title);
                        }
                    });
                    Some(crate::app::Msg::Acted(r, Some(after)))
                });
            }
            if ui.button("Cancel").clicked() {
                keep = false;
            }
        });
        if *busy && self.toast.is_some() {
            *busy = false;
        }
        keep
    }

    // ---------------------------------------------------------------------------- forums

    /// A forum in the main panel: its posts as cards, search, tags, sorting, a new post.
    pub fn forum_view(&mut self, ui: &mut egui::Ui, rect: Rect, fid: &str) {
        let t = self.theme.clone();
        let ch = self.details.values().flat_map(|d| d.channels.iter()).find(|c| c.id == fid).cloned().unwrap_or_default();
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), 54.0));
        ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, t.glass_line()));
        let mut reload = false;
        let mut new_post = false;
        let can_post = self.forums.get(fid).and_then(|f| f.page.as_ref()).is_none_or(|p| p.can_post);
        ui.scope_builder(egui::UiBuilder::new().max_rect(head.shrink2(vec2(18.0, 8.0))), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new("💬").size(t.font_size * 1.1));
                ui.label(bold(&ch.name).size(t.font_size * 1.05));
                if let Some(topic) = ch.topic.as_deref().filter(|s| !s.is_empty()) {
                    ui.label(RichText::new(short(topic, 60)).color(t.muted).size(t.font_size * 0.8));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if can_post && ui.add(primary(&t, "＋ New post")).clicked() {
                        new_post = true;
                    }
                });
            });
        });
        let body = Rect::from_min_max(pos2(rect.min.x, head.max.y), rect.max).shrink2(vec2(18.0, 10.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            let f = self.forums.entry(fid.to_string()).or_default();
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut f.query).hint_text("🔍 Search posts").desired_width(220.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    reload = true;
                }
                for (v, l) in [("active", "Recent activity"), ("new", "Newest")] {
                    if ui.selectable_label(f.sort == v, l).clicked() && f.sort != v {
                        f.sort = v.to_string();
                        reload = true;
                    }
                }
            });
            if let Some(p) = &f.page {
                if !p.forum.available_tags.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.selectable_label(f.tag.is_none(), "All").clicked() && f.tag.is_some() {
                            f.tag = None;
                            reload = true;
                        }
                        for tag in &p.forum.available_tags {
                            let text = format!("{}{}", tag.emoji.clone().map(|e| e + " ").unwrap_or_default(), tag.name);
                            if ui.selectable_label(f.tag.as_deref() == Some(&tag.id), text).clicked() {
                                f.tag = Some(tag.id.clone());
                                reload = true;
                            }
                        }
                    });
                }
            }
            ui.add_space(6.0);
            let Some(page) = f.page.clone() else {
                ui.spinner();
                return;
            };
            if page.posts.is_empty() {
                ui.add_space(30.0);
                ui.label(RichText::new(if can_post { "No posts yet - start one!" } else { "No posts yet." }).color(t.muted));
            }
            let tags = page.forum.available_tags.clone();
            let mut open: Option<(String, String)> = None;
            egui::ScrollArea::vertical().id_salt(("forum", fid)).auto_shrink(false).show(ui, |ui| {
                for p in &page.posts {
                    let h = 86.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
                    if !ui.is_rect_visible(r) {
                        ui.add_space(8.0);
                        continue;
                    }
                    let fill = if resp.hovered() { alpha(t.text, 0.07) } else { t.glass_soft_fill() };
                    ui.painter().rect(r, 14.0, fill, Stroke::new(1.0, t.glass_line()), egui::StrokeKind::Inside);
                    let mut x = r.min.x + 16.0;
                    if let Some(img) = p.image.as_deref() {
                        let ir = Rect::from_min_size(pos2(r.max.x - 86.0, r.min.y + 8.0), vec2(70.0, 70.0));
                        if let Some((tex, _)) = self.images.get(img, 160) {
                            egui::Image::new((tex, ir.size())).corner_radius(10.0).paint_at(ui, ir);
                        }
                    }
                    let mut title = String::new();
                    if p.pinned {
                        title.push_str("📌 ");
                    }
                    if p.locked {
                        title.push_str("🔒 ");
                    }
                    title.push_str(&p.title);
                    let tg = crate::fonts::bold_galley(ui.painter(), short(&title, 70), t.font_size * 1.02, t.text);
                    ui.painter().galley(pos2(x, r.min.y + 12.0), tg, t.text);
                    if p.new {
                        ui.painter().circle_filled(pos2(r.min.x + 7.0, r.min.y + 21.0), 3.5, t.accent);
                    }
                    let preview = p.preview.clone().unwrap_or_default().replace('\n', " ");
                    ui.painter().text(pos2(x, r.min.y + 42.0), Align2::LEFT_CENTER, short(&preview, 90), FontId::proportional(t.font_size * 0.85), t.muted);
                    let author = p.author.as_ref().map(|a| a.shown_name().to_string()).unwrap_or_default();
                    let when = crate::ui_chat::time_label(&p.last_activity, false);
                    let meta = format!("{author}  ·  💬 {}  ·  {when}", p.messages.saturating_sub(1));
                    let mg = ui.painter().layout_no_wrap(meta, FontId::proportional(t.font_size * 0.75), t.muted);
                    let mw = mg.size().x;
                    ui.painter().galley(pos2(x, r.min.y + 60.0), mg, t.muted);
                    x += mw + 12.0;
                    for id in p.tags.iter().take(3) {
                        if let Some(tag) = tags.iter().find(|tg| tg.id == *id) {
                            let g = ui.painter().layout_no_wrap(format!("{}{}", tag.emoji.clone().map(|e| e + " ").unwrap_or_default(), tag.name), FontId::proportional(11.0), t.text);
                            let tr = Rect::from_min_size(pos2(x, r.min.y + 52.0), g.size() + vec2(14.0, 6.0));
                            ui.painter().rect_filled(tr, 9.0, alpha(t.accent, 0.18));
                            ui.painter().galley(tr.min + vec2(7.0, 3.0), g, t.text);
                            x = tr.max.x + 6.0;
                        }
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        open = Some((p.id.clone(), p.title.clone()));
                    }
                    ui.add_space(8.0);
                }
            });
            if let Some((id, title)) = open {
                self.open_post(fid, &id, &title);
            }
        });
        if reload {
            self.load_forum(fid);
        }
        if new_post {
            self.modal = Some(Modal::NewPost { forum: fid.to_string(), title: String::new(), body: String::new(), tags: HashSet::new(), files: vec![], busy: false });
        }
    }

    // ------------------------------------------------------------------------- onboarding

    /// A server you just joined asks its questions (and shows its rules) first.
    pub fn onboarding_view(&mut self, ui: &mut egui::Ui, rect: Rect, sid: &str) {
        let t = self.theme.clone();
        let Some(d) = self.details.get(sid).cloned() else { return };
        let qs = d.server.onboarding.clone();
        let st = self.onboarding.entry(sid.to_string()).or_insert_with(|| (vec![HashSet::new(); qs.len()], false));
        if st.0.len() != qs.len() {
            st.0 = vec![HashSet::new(); qs.len()];
        }
        let mut finish = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(28.0)), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                    icon_square(ui, self, r, &d.server.name, d.server.icon_url.as_deref());
                    ui.add_space(8.0);
                    ui.label(bold(format!("Welcome to {}", d.server.name)).size(t.font_size * 1.5));
                    if let Some(desc) = d.server.description.as_deref().filter(|x| !x.is_empty()) {
                        ui.label(RichText::new(desc).color(t.muted));
                    }
                });
                let st = self.onboarding.get_mut(sid).unwrap();
                for (qi, q) in qs.iter().enumerate() {
                    ui.add_space(14.0);
                    ui.label(bold(&q.question).size(t.font_size * 1.1));
                    ui.label(RichText::new(if q.multiple { "Pick as many as you like" } else { "Pick one" }).color(t.muted).size(12.0));
                    ui.horizontal_wrapped(|ui| {
                        for (oi, o) in q.options.iter().enumerate() {
                            let mut on = st.0[qi].contains(&oi);
                            let text = format!("{}{}", o.emoji.clone().map(|e| e + "  ").unwrap_or_default(), o.label);
                            if ui.toggle_value(&mut on, text).changed() {
                                if !q.multiple {
                                    st.0[qi].clear();
                                }
                                if on { st.0[qi].insert(oi) } else { st.0[qi].remove(&oi) };
                            }
                        }
                    });
                }
                if let Some(rules) = d.server.rules.as_deref().filter(|r| !r.trim().is_empty()) {
                    ui.add_space(16.0);
                    ui.label(bold("Rules").size(t.font_size * 1.1));
                    egui::Frame::new().fill(t.glass_soft_fill()).corner_radius(12.0).inner_margin(12.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(rules);
                    });
                    ui.checkbox(&mut st.1, "I've read the rules and I'll follow them");
                }
                ui.add_space(16.0);
                let needs_rules = d.server.rules.as_deref().is_some_and(|r| !r.trim().is_empty());
                if ui.add_enabled(!needs_rules || st.1, primary(&t, "Finish")).clicked() {
                    finish = true;
                }
            });
        });
        if finish {
            let (answers, agreed) = self.onboarding.get(sid).cloned().unwrap_or_default();
            let answers: Vec<Vec<usize>> = answers.into_iter().map(|s| { let mut v: Vec<usize> = s.into_iter().collect(); v.sort(); v }).collect();
            let s = sid.to_string();
            self.act("POST", format!("/servers/{}/onboarding", enc(sid)), Some(json!({ "answers": answers, "agreed": agreed })), move |app, _| {
                if let Some(d) = app.details.get_mut(&s) {
                    d.onboarded = Some(true);
                }
                app.onboarding.remove(&s);
                app.refresh_server(&s);
            });
        }
    }

    // ---------------------------------------------------------------------------- updates

    /// The update banner at the top of the main panel.
    pub fn update_banner(&mut self, ui: &mut egui::Ui, rect: Rect) -> f32 {
        let Some(r) = self.update.clone() else { return 0.0 };
        if self.update_dismissed.as_deref() == Some(r.version.as_str()) {
            return 0.0;
        }
        let t = self.theme.clone();
        let bar = Rect::from_min_size(rect.min + vec2(10.0, 8.0), vec2(rect.width() - 20.0, 38.0));
        ui.painter().rect_filled(bar, 12.0, alpha(t.accent, 0.2));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(12.0, 4.0))), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(bold(format!("Jace Social {} is out", r.version)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✕").on_hover_text("Not now").clicked() {
                        self.update_dismissed = Some(r.version.clone());
                    }
                    if ui.small_button("What's new").on_hover_text(short(&r.notes, 600)).clicked() {
                        desktop::open_url(&r.page);
                    }
                    let label = if self.updating { "Updating…" } else { "Update and restart" };
                    if ui.add_enabled(!self.updating, primary(&t, label)).clicked() {
                        self.apply_update();
                    }
                });
            });
        });
        46.0
    }
}

fn kind_label(k: &str) -> &'static str {
    match k {
        "announcement" => "📢 Announcements",
        "voice" => "🔊 Voice",
        "forum" => "💬 Forum",
        "category" => "▾ Category",
        _ => "# Text",
    }
}

impl App {
    /// Mute or unmute a server or chat (your account's "muted" setting: no notifications or badges).
    pub fn toggle_mute(&mut self, id: &str) {
        let Some(me) = &mut self.me else { return };
        let list = me.settings.muted.get_or_insert_with(Vec::new);
        let on = !list.iter().any(|x| x == id);
        if on { list.push(id.to_string()) } else { list.retain(|x| x != id) }
        let list = list.clone();
        let name = self.name_of_place(id);
        self.act("PATCH", "/me", Some(json!({ "settings": { "muted": list } })), move |app, _| app.toast(&if on { format!("Muted {name}") } else { format!("Unmuted {name}") }));
    }

    pub fn join_room(&mut self, channel: &str, server: Option<&str>, name: &str) {
        if self.calls.room_channel().as_deref() == Some(channel) {
            return;
        }
        if self.calls.dm_peer().is_some() {
            self.toast("Hang up your call first");
            return;
        }
        self.calls.join(channel, server, name);
    }

    /// The sidebar's call bar: what you're in, and its buttons.
    pub fn call_bar_height(&self) -> f32 {
        if self.calls.active() { 84.0 } else { 0.0 }
    }

    pub fn call_bar(&mut self, ui: &mut egui::Ui, r: Rect) {
        let t = self.theme.clone();
        let (dm, room, muted, deafened, sharing, no_mic, connected) = {
            let v = self.calls.view.lock();
            (v.dm.clone(), v.room.clone(), v.muted, v.deafened, v.sharing, v.no_mic, v.connected.clone())
        };
        ui.painter().rect_filled(r, 12.0, alpha(t.accent, 0.12));
        let green = Color32::from_rgb(0x3d, 0xdc, 0x84);
        let (title, sub, color) = if let Some(d) = &dm {
            match d.phase {
                crate::calls::Phase::Calling => ("Calling…".to_string(), d.name.clone(), t.yellow),
                crate::calls::Phase::Ringing => ("Incoming call".to_string(), d.name.clone(), t.yellow),
                crate::calls::Phase::InCall => {
                    let time = d.since.map(|s| { let n = s.elapsed().as_secs(); format!("{}:{:02}", n / 60, n % 60) }).unwrap_or_default();
                    (if d.connected { format!("In a call · {time}") } else { "Connecting…".into() }, d.name.clone(), if d.connected { green } else { t.yellow })
                }
            }
        } else if let Some(rm) = &room {
            let others = rm.participants.iter().filter(|p| p.uuid != self.me_uuid()).count();
            let ok = others == 0 || rm.participants.iter().any(|p| connected.contains(&p.uuid));
            (if rm.connecting { "Joining…".into() } else if ok { "Voice connected".into() } else { "Connecting…".into() }, rm.name.clone(), if ok && !rm.connecting { green } else { t.yellow })
        } else {
            return;
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink2(vec2(10.0, 6.0))), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let on = self.page == Some(crate::app::Page::Call) && self.open.is_none();
                    let tr = ui.add(egui::Label::new(bold(&title).color(color).size(t.font_size * 0.85)).sense(Sense::click()));
                    if tr.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Open the call").clicked() && !on {
                        self.open_call_view();
                    }
                    let sub = ui.add(egui::Label::new(RichText::new(short(&sub, 22)).color(t.muted).size(t.font_size * 0.78)).sense(Sense::click()));
                    if let Some(rm) = &room {
                        if sub.on_hover_text("Open the channel").clicked() {
                            if let Some(sid) = &rm.server {
                                self.open_server(sid);
                            } else {
                                self.view = View::Home;
                                self.open_chat(crate::models::Target::Channel(rm.channel.clone()));
                            }
                        }
                    } else if let Some(d) = &dm {
                        if sub.clicked() {
                            self.view = View::Home;
                            self.open_chat(crate::models::Target::Direct(d.peer.clone()));
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                // the buttons share the bar's width
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().button_padding = vec2(4.0, 4.0);
                let in_call = dm.as_ref().is_some_and(|d| d.phase == crate::calls::Phase::InCall);
                let n = 3.0 + if room.is_some() { 1.0 } else { 0.0 } + if in_call || room.as_ref().is_some_and(|r| r.can_stream && !r.connecting) { 1.0 } else { 0.0 };
                let bw = ((ui.available_width() - 6.0 * (n - 1.0)) / n).floor().clamp(26.0, 44.0);
                let b = |ui: &mut egui::Ui, icon: &str, on: bool, tip: &str| {
                    let fill = if on { alpha(t.red, 0.35) } else { t.glass_soft_fill() };
                    ui.add(egui::Button::new(RichText::new(icon).size(15.0)).fill(fill).corner_radius(8.0).min_size(vec2(bw, 28.0))).on_hover_text(tip).clicked()
                };
                let ringing = dm.as_ref().is_some_and(|d| d.phase == crate::calls::Phase::Ringing);
                if ringing {
                    if ui.add(egui::Button::new(bold("Answer").color(Color32::WHITE)).fill(green).corner_radius(8.0)).clicked() {
                        self.calls.answer();
                    }
                    if ui.add(egui::Button::new(bold("Decline").color(Color32::WHITE)).fill(t.red).corner_radius(8.0)).clicked() {
                        self.calls.decline();
                    }
                    return;
                }
                let mic_tip = if no_mic { "No microphone found" } else if muted { "Unmute" } else { "Mute" };
                if b(ui, if muted || no_mic { "🔇" } else { "🎤" }, muted || no_mic, mic_tip) && !no_mic {
                    self.calls.set_muted(!muted);
                }
                if room.is_some() && b(ui, "🎧", deafened, if deafened { "Undeafen" } else { "Deafen (hear nobody)" }) {
                    self.calls.set_deafened(!deafened);
                }
                let can_share = dm.as_ref().is_some_and(|d| d.phase == crate::calls::Phase::InCall) || room.as_ref().is_some_and(|r| r.can_stream && !r.connecting);
                if can_share && b(ui, "🖥", sharing, if sharing { "Stop sharing your screen" } else { "Share your screen" }) {
                    self.calls.share(!sharing);
                }
                let on = self.page == Some(crate::app::Page::Call) && self.open.is_none();
                if b(ui, "📺", false, if on { "Back to the chat" } else { "Open the call (everyone big)" }) {
                    if on { self.page = None } else { self.open_call_view() }
                }
                let hang = egui::Button::new(RichText::new("📞").size(15.0).color(Color32::WHITE)).fill(t.red).corner_radius(8.0).min_size(vec2(bw, 28.0));
                if ui.add(hang).on_hover_text(if room.is_some() { "Leave" } else { "Hang up" }).clicked() {
                    if room.is_some() { self.calls.leave() } else { self.calls.hang_up() }
                }
            });
        });
    }

    /// The people in the call (and shared screens) above the chat, while you're in one that
    /// this chat or channel belongs to.
    pub fn call_stage_height(&self, r: Rect) -> f32 {
        if self.page == Some(crate::app::Page::Call) && self.open.is_none() {
            return 0.0;
        }
        let v = self.calls.view.lock();
        let here = match (&v.dm, &v.room, &self.open) {
            (Some(d), _, Some(crate::models::Target::Direct(u))) => d.peer == *u && d.phase == crate::calls::Phase::InCall,
            (_, Some(rm), Some(crate::models::Target::Channel(c))) => rm.channel == *c,
            (_, Some(rm), None) => self.forum.is_none() && matches!(&self.view, View::Server(s) if rm.server.as_deref() == Some(s.as_str())) && self.stage_open,
            _ => false,
        };
        if !here && !(v.room.is_some() && self.stage_open && self.open.is_none() && self.forum.is_none()) {
            return 0.0;
        }
        if v.screens.is_empty() { 190.0f32.min(r.height() * 0.4) } else { (r.height() * 0.62).max(240.0) }
    }

    pub fn call_stage(&mut self, ui: &mut egui::Ui, r: Rect) {
        let t = self.theme.clone();
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        let (dm, room, screens, connected, muted) = {
            let v = self.calls.view.lock();
            (v.dm.clone(), v.room.clone(), v.screens.clone(), v.connected.clone(), v.muted)
        };
        ui.painter().rect_filled(r.shrink(6.0), 14.0, alpha(t.deep, 0.55));
        let me = self.me_uuid();
        // who: (uuid, name, avatar, muted)
        let mut people: Vec<(String, String, Option<String>, bool)> = vec![];
        if let Some(d) = &dm {
            let p = self.people.get(&d.peer).cloned().unwrap_or_default();
            people.push((d.peer.clone(), d.name.clone(), p.avatar_url.clone(), false));
            let m = self.me.clone().unwrap_or_default();
            people.push((me.clone(), m.shown_name().to_string(), m.avatar_url.clone(), muted));
        } else if let Some(rm) = &room {
            for p in &rm.participants {
                let person = p.person.clone().or_else(|| self.people.get(&p.uuid).cloned()).unwrap_or_default();
                people.push((p.uuid.clone(), person.shown_name().to_string(), person.avatar_url.clone(), p.muted));
            }
        }
        let inner = r.shrink(14.0);
        // screens: the one picked (or the first) big, the rest small
        let mut keys: Vec<String> = screens.keys().cloned().collect();
        keys.sort();
        let tiles_h = if keys.is_empty() { inner.height() } else { 84.0 };
        if !keys.is_empty() {
            let main_key = self.focused_screen.clone().filter(|k| screens.contains_key(k)).unwrap_or_else(|| keys.iter().find(|k| !k.starts_with(&format!("{me}/"))).cloned().unwrap_or(keys[0].clone()));
            let area = Rect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - tiles_h - 8.0));
            let thumbs: Vec<String> = keys.iter().filter(|k| **k != main_key).cloned().collect();
            let tw = if thumbs.is_empty() { 0.0 } else { (area.width() * 0.22).min(220.0) };
            let big = Rect::from_min_max(area.min, pos2(area.max.x - if tw > 0.0 { tw + 8.0 } else { 0.0 }, area.max.y));
            self.paint_screen(ui, &main_key, &screens[&main_key], big, true);
            let mut y = area.min.y;
            for k in thumbs {
                let s = &screens[&k];
                let h = tw * s.frame.height as f32 / s.frame.width.max(1) as f32;
                let tr = Rect::from_min_size(pos2(area.max.x - tw, y), vec2(tw, h.min(area.max.y - y)));
                if tr.height() < 30.0 {
                    break;
                }
                self.paint_screen(ui, &k, s, tr, false);
                if ui.interact(tr, egui::Id::new(("thumb", &k)), Sense::click()).on_hover_text("Show this one big").clicked() {
                    self.focused_screen = Some(k.clone());
                }
                y = tr.max.y + 8.0;
            }
        }
        // the people, as tiles with a ring while they talk
        let row = Rect::from_min_max(pos2(inner.min.x, inner.max.y - tiles_h), inner.max);
        let n = people.len().max(1) as f32;
        let size = if keys.is_empty() { (row.height() - 26.0).min(96.0).min((row.width() - 16.0 * n) / n).max(36.0) } else { 52.0 };
        let total = n * (size + 28.0);
        let mut x = row.center().x - total / 2.0 + 14.0;
        for (uuid, name, avatar, is_muted) in people {
            let ar = Rect::from_min_size(pos2(x, row.min.y + (row.height() - size - 20.0) / 2.0), vec2(size, size));
            let lvl = self.calls.level(&uuid);
            if lvl > 0.06 && !is_muted {
                ui.painter().circle_stroke(ar.center(), size / 2.0 + 3.0, Stroke::new(3.0, Color32::from_rgb(0x3d, 0xdc, 0x84)));
            }
            avatar_raw(ui, &mut self.images, &t, ar, &name, avatar.as_deref(), &uuid, None);
            let reachable = uuid == me || dm.is_some() || connected.contains(&uuid);
            if !reachable {
                ui.painter().circle_filled(ar.center(), size / 2.0, alpha(t.deep, 0.55));
            }
            if is_muted {
                ui.painter().circle_filled(ar.right_bottom() - vec2(6.0, 6.0), 10.0, t.panel);
                ui.painter().text(ar.right_bottom() - vec2(6.0, 6.0), Align2::CENTER_CENTER, "🔇", FontId::proportional(11.0), t.red);
            }
            ui.painter().text(pos2(ar.center().x, ar.max.y + 12.0), Align2::CENTER_CENTER, short(&name, 14), FontId::proportional(t.font_size * 0.78), t.text);
            if ui.interact(ar, egui::Id::new(("tile", &uuid)), Sense::click()).on_hover_text(&name).clicked() {
                self.open_profile(&uuid);
            }
            x += size + 28.0;
        }
        if let Some(rm) = &room {
            if self.open.is_none() {
                let close = Rect::from_min_size(pos2(r.max.x - 40.0, r.min.y + 12.0), vec2(26.0, 26.0));
                if ui.put(close, egui::Button::new("✕")).on_hover_text("Hide").clicked() {
                    self.stage_open = false;
                }
            }
            let _ = rm;
        }
    }

    pub(crate) fn paint_screen(&mut self, ui: &mut egui::Ui, key: &str, s: &crate::calls::Screen, r: Rect, big: bool) {
        let t = self.theme.clone();
        let tex = match self.screen_tex.get_mut(key) {
            Some((seq, tex)) if *seq == s.frame.seq => tex.clone(),
            Some((seq, tex)) => {
                let img = egui::ColorImage::from_rgba_unmultiplied([s.frame.width, s.frame.height], &s.frame.rgba);
                tex.set(img, egui::TextureOptions::LINEAR);
                *seq = s.frame.seq;
                tex.clone()
            }
            None => {
                let img = egui::ColorImage::from_rgba_unmultiplied([s.frame.width, s.frame.height], &s.frame.rgba);
                let tex = ui.ctx().load_texture(format!("screen-{key}"), img, egui::TextureOptions::LINEAR);
                self.screen_tex.insert(key.to_string(), (s.frame.seq, tex.clone()));
                tex
            }
        };
        ui.painter().rect_filled(r, 10.0, Color32::BLACK);
        let fit = crate::ui_chat::fit_in(vec2(s.frame.width as f32, s.frame.height as f32), r);
        egui::Image::new((tex.id(), fit.size())).corner_radius(8.0).paint_at(ui, fit);
        let who = key.split('/').next().unwrap_or("");
        let name = if who == self.me_uuid() { "Your screen".to_string() } else { format!("{}{}", self.name_of(who), if s.camera { "" } else { "'s screen" }) };
        let g = ui.painter().layout_no_wrap(name, FontId::proportional(if big { 13.0 } else { 11.0 }), Color32::WHITE);
        let lr = Rect::from_min_size(r.left_bottom() + vec2(8.0, -g.size().y - 14.0), g.size() + vec2(12.0, 6.0));
        ui.painter().rect_filled(lr, 6.0, alpha(Color32::BLACK, 0.6));
        ui.painter().galley(lr.min + vec2(6.0, 3.0), g, Color32::WHITE);
        let _ = t;
        if big {
            let fs = Rect::from_min_size(pos2(r.max.x - 36.0, r.min.y + 8.0), vec2(28.0, 26.0));
            if ui.put(fs, egui::Button::new("⛶")).on_hover_text("Full window").clicked() {
                self.full_screen = Some(key.to_string());
            }
        }
    }

    /// A shared screen over the whole window (Esc or ✕ closes it).
    pub fn full_screen_view(&mut self, ctx: &egui::Context) {
        let Some(key) = self.full_screen.clone() else { return };
        let s = self.calls.view.lock().screens.get(&key).cloned();
        let Some(s) = s else {
            self.full_screen = None;
            return;
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
        egui::Area::new(egui::Id::new("full-screen")).order(egui::Order::Foreground).fixed_pos(pos2(0.0, 0.0)).show(ctx, |ui| {
            let r = ctx.content_rect();
            ui.painter().rect_filled(r, 0.0, Color32::BLACK);
            self.paint_screen(ui, &key, &s, r, false);
            let close = Rect::from_min_size(pos2(r.max.x - 44.0, r.min.y + 12.0), vec2(32.0, 30.0));
            if ui.put(close, egui::Button::new("✕")).on_hover_text("Close (Esc)").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.full_screen = None;
            }
        });
    }

    /// A friend calling: a card over everything.
    pub fn incoming_call(&mut self, ctx: &egui::Context) {
        let d = self.calls.view.lock().dm.clone();
        let Some(d) = d.filter(|d| d.phase == crate::calls::Phase::Ringing) else { return };
        let t = self.theme.clone();
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        let p = self.people.get(&d.peer).cloned().unwrap_or_default();
        crate::motion::grow_modal(ctx, egui::Id::new("incoming-call"));
        egui::Area::new(egui::Id::new("incoming-call")).order(egui::Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, 24.0)).show(ctx, |ui| {
            egui::Frame::new().fill(t.panel2).corner_radius(18.0).stroke(Stroke::new(1.0, t.glass_line())).inner_margin(16.0).shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: alpha(Color32::BLACK, 0.45) }).show(ui, |ui| {
                ui.set_width(320.0);
                ui.horizontal(|ui| {
                    let (ar, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                    let pulse = (ctx.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
                    ui.painter().circle_stroke(ar.center(), 28.0 + pulse * 4.0, Stroke::new(2.0, alpha(Color32::from_rgb(0x3d, 0xdc, 0x84), 1.0 - pulse * 0.6)));
                    avatar_raw(ui, &mut self.images, &t, ar, &d.name, p.avatar_url.as_deref(), &d.peer, None);
                    ui.vertical(|ui| {
                        ui.label(bold(&d.name).size(t.font_size * 1.15));
                        ui.label(RichText::new("is calling you…").color(t.muted));
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let green = Color32::from_rgb(0x2f, 0xb8, 0x6a);
                    if ui.add(egui::Button::new(bold("📞  Answer").color(Color32::WHITE)).fill(green).corner_radius(10.0).min_size(vec2(150.0, 36.0))).clicked() {
                        self.calls.answer();
                        self.view = View::Home;
                        self.open_chat(crate::models::Target::Direct(d.peer.clone()));
                    }
                    if ui.add(egui::Button::new(bold("Decline").color(Color32::WHITE)).fill(t.red).corner_radius(10.0).min_size(vec2(140.0, 36.0))).clicked() {
                        self.calls.decline();
                    }
                });
            });
        });
    }
}
