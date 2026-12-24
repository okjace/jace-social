//! Settings, laid out like the website's (server/components/Modals.tsx SettingsModal): tabs on the
//! left - My profile, Status, Appearance, Voice & video, Sounds, Notifications, Links & privacy,
//! Accounts, My bots, Advanced - plus This computer (the desktop app's own options).
//! Everything except This computer follows your account (PATCH /me).

use crate::api::{enc, site};
use crate::app::{App, Page};
use crate::desktop;
use crate::fonts::bold;
use crate::models::Me;
use crate::sounds::{BUILTIN, Kind, Playing};
use crate::theme::{Theme, alpha, hex};
use crate::ui::{avatar_raw, short};
use crate::ui_more::ProfileForm;
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum STab {
    Bot,
    Profile,
    Status,
    Appearance,
    Voice,
    Sounds,
    Notifications,
    Links,
    Accounts,
    Bots,
    Advanced,
    Computer,
}

const TABS: &[(STab, &str)] = &[
    (STab::Bot, "Bot"),
    (STab::Profile, "My profile"),
    (STab::Status, "Status"),
    (STab::Appearance, "Appearance"),
    (STab::Voice, "Voice & video"),
    (STab::Sounds, "Sounds"),
    (STab::Notifications, "Notifications"),
    (STab::Links, "Links & privacy"),
    (STab::Accounts, "Accounts"),
    (STab::Bots, "My bots"),
    (STab::Advanced, "Advanced"),
    (STab::Computer, "This computer"),
];

/// The built-in themes (server/lib/theme.ts THEME_NAMES).
pub const THEME_NAMES: &[(&str, &str)] = &[
    ("dark", "Glass"),
    ("midnight", "Midnight"),
    ("forest", "Forest"),
    ("sunset", "Sunset"),
    ("ocean", "Ocean"),
    ("neon", "Neon"),
    ("mono", "Mono"),
    ("terminal", "Terminal · Edge"),
    ("arcade", "Arcade · Top bar"),
    ("aurora", "Aurora · Dock"),
    ("studio", "Studio · Mirror"),
    ("zen", "Zen · Focus"),
    ("sakura", "Sakura"),
    ("light", "Light"),
    ("system", "Match my computer"),
];

pub const ACCENTS: &[&str] = &["#3ddc84", "#4f8fd6", "#b07cf0", "#e0605a", "#e0b44a", "#ef7fb4", "#3cc8d8", "#f08a3c"];

#[derive(Default)]
pub struct SettingsUi {
    pub tab: Option<STab>,
    pub profile: Option<ProfileForm>,
    pub status: Option<(String, String)>,
    pub domain: String,
    pub accent: Option<String>,
    pub css: Option<String>,
    pub bots: Option<Vec<Value>>,
    pub bot_name: String,
    pub token: Option<String>,
    pub code: Option<(String, String, String)>,
    pub sounds_mine: Option<Vec<Value>>,
    pub sounds_lib: Option<Vec<Value>>,
    pub lib_kind: usize,
    pub lib_q: String,
    pub lib_asked: Option<(usize, String)>,
    pub playing: Option<(String, Playing)>,
    pub jace: Option<Value>,
    pub mc_link: Option<Value>,
    pub note: String,
}

const KINDS: &[(Kind, &str, &str, &str)] = &[
    (Kind::Ringtone, "Ringtone", "When someone calls you", "ringtone"),
    (Kind::Calling, "Calling sound", "While you're calling someone", "calling_sound"),
    (Kind::Message, "Message sound", "When a message or mention arrives", "message_sound"),
];

pub fn profile_form(m: &Me) -> ProfileForm {
    ProfileForm {
        display_name: m.display_name.clone().unwrap_or_default(),
        handle: m.handle.clone().unwrap_or_default(),
        pronouns: m.pronouns.clone().unwrap_or_default(),
        bio: m.bio.clone().unwrap_or_default(),
        custom_status: m.custom_status.clone().unwrap_or_default(),
        status_emoji: m.status_emoji.clone().unwrap_or_default(),
        accent_color: m.accent_color.clone().unwrap_or_default(),
        links: m.links.clone().unwrap_or_default().into_iter().map(|l| (l.label, l.url)).collect(),
    }
}

/// An on/off switch like the website's `.toggle` (38 x 22, the knob slides).
pub fn switch(ui: &mut egui::Ui, t: &Theme, on: &mut bool) -> egui::Response {
    let (r, mut resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let k = crate::motion::fade(ui.ctx(), resp.id, *on);
    let gray = Color32::from_rgb(0x6b, 0x71, 0x7c);
    let bg = egui::lerp(egui::Rgba::from(gray)..=egui::Rgba::from(t.accent), k);
    ui.painter().rect_filled(r, 11.0, Color32::from(bg));
    let x = egui::lerp(r.min.x + 11.0..=r.max.x - 11.0, k);
    ui.painter().circle_filled(pos2(x, r.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A setting row: name and description on the left, the switch on the right, a line under it.
pub fn toggle(ui: &mut egui::Ui, t: &Theme, label: &str, desc: &str, value: bool) -> Option<bool> {
    let mut v = value;
    let w = ui.available_width();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.allocate_ui(vec2(w - 56.0, 0.0), |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(bold(label));
                if !desc.is_empty() {
                    ui.label(RichText::new(desc).size(t.font_size * 0.85).color(t.muted));
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = switch(ui, t, &mut v).changed();
        });
    });
    let y = ui.cursor().min.y + 2.0;
    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, alpha(t.line, 0.8)));
    ui.add_space(6.0);
    changed.then_some(v)
}

/// A field name like the website's `.modal label` (small, bold, capitals, muted).
pub fn cap(ui: &mut egui::Ui, t: &Theme, s: &str) {
    ui.add_space(8.0);
    ui.label(bold(s.to_uppercase()).size(t.font_size * 0.78).color(t.muted));
}

pub fn h2(ui: &mut egui::Ui, t: &Theme, s: &str) {
    ui.label(bold(s).size(t.font_size * 1.33));
    ui.add_space(4.0);
}

pub fn small(t: &Theme, s: impl Into<String>) -> RichText {
    RichText::new(s.into()).size(t.font_size * 0.86).color(t.muted)
}

/// A rounded box (the website's `.card`).
pub fn card<R>(ui: &mut egui::Ui, t: &Theme, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(t.glass_soft_fill())
        .stroke(Stroke::new(1.0, t.glass_line()))
        .corner_radius(t.radius.min(14.0))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn primary(t: &Theme, text: &str) -> egui::Button<'static> {
    egui::Button::new(bold(text.to_string()).color(t.on_accent)).fill(t.accent).corner_radius(t.control_radius)
}

pub fn danger(t: &Theme, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(t.red)).stroke(Stroke::new(1.0, alpha(t.red, 0.45))).fill(Color32::TRANSPARENT).corner_radius(t.control_radius)
}

/// A side-list button like the website's `.side-item` (accent wash and bar when it's the one shown).
pub fn side_item(ui: &mut egui::Ui, t: &Theme, text: &str, color: Option<Color32>, active: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let k = crate::motion::fade(ui.ctx(), resp.id, resp.hovered());
    if active {
        paint_active(ui.painter(), t, r);
    } else if k > 0.0 {
        ui.painter().rect_filled(r, 10.0, alpha(t.panel2, t.glass_soft * k));
    }
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(t.font_size * 0.93), if active { t.text } else { color.unwrap_or(t.muted) });
    ui.painter().galley(pos2(r.min.x + 10.0, r.center().y - g.size().y / 2.0), g, t.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// globals.css `.side-item.active`: an accent wash fading to the right, and a glowing bar on the left.
pub fn paint_active(p: &egui::Painter, t: &Theme, r: Rect) {
    use egui::epaint::{Mesh, Vertex, WHITE_UV};
    let a = alpha(t.accent, 0.18);
    let b = alpha(t.accent, 0.04);
    // rounded wash: a rounded rect in the fainter colour, then a gradient strip on top inside it
    p.rect_filled(r, 10.0, b);
    let inner = r.shrink2(vec2(0.0, 0.0));
    let mut m = Mesh::default();
    let mid = Rect::from_min_max(pos2(inner.min.x + 6.0, inner.min.y), pos2(inner.max.x - 6.0, inner.max.y));
    for (pos, c) in [(mid.left_top(), a), (mid.right_top(), b), (mid.right_bottom(), b), (mid.left_bottom(), a)] {
        m.vertices.push(Vertex { pos, uv: WHITE_UV, color: c });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.min.x + 6.0, r.max.y)), egui::CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }, alpha(t.accent, 0.18 - 0.14 * 6.0 / r.width()));
    p.add(egui::Shape::mesh(m));
    let bar = Rect::from_min_max(pos2(r.min.x - 8.0, r.min.y + r.height() * 0.22), pos2(r.min.x - 5.0, r.max.y - r.height() * 0.22));
    p.rect_filled(bar.expand(2.5), 4.0, alpha(t.accent, 0.18));
    p.rect_filled(bar, 2.0, t.accent);
}

impl App {
    pub fn open_settings(&mut self, tab: Option<STab>) {
        self.settings_ui = SettingsUi { tab, ..Default::default() };
        self.settings_open = true;
    }

    pub fn settings_window(&mut self, ctx: &egui::Context, screen: Rect) {
        if !self.settings_open {
            return;
        }
        let t = self.theme.clone();
        let Some(me) = self.me.clone() else { return };
        let is_bot = me.is_bot == Some(true);
        let tab = self.settings_ui.tab.unwrap_or(if is_bot { STab::Bot } else { STab::Profile });
        let h = (screen.height() - 80.0).clamp(360.0, 720.0);
        let w = (screen.width() - 60.0).clamp(420.0, 820.0);
        let mut close = false;
        crate::motion::grow_modal(ctx, egui::Id::new("settings"));
        let modal = egui::Modal::new(egui::Id::new("settings"))
            .frame(egui::Frame::new().fill(t.glass_strong_fill()).stroke(Stroke::new(1.0, alpha(t.text, 0.14))).corner_radius(16.0))
            .show(ctx, |ui| {
                ui.set_width(w);
                ui.set_height(h);
                let full = ui.max_rect();
                let nav = Rect::from_min_size(full.min, vec2(190.0, h));
                ui.painter().rect_filled(nav, egui::CornerRadius { nw: 16, sw: 16, ne: 0, se: 0 }, alpha(t.bg2, 0.85));
                ui.scope_builder(egui::UiBuilder::new().max_rect(nav.shrink2(vec2(12.0, 16.0))), |ui| {
                    egui::ScrollArea::vertical().id_salt("settings-nav").show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (k, name) in TABS {
                            if (*k == STab::Bot && !is_bot) || (*k == STab::Bots && is_bot) {
                                continue;
                            }
                            if side_item(ui, &t, name, None, tab == *k).clicked() {
                                self.settings_ui.tab = Some(*k);
                                self.settings_ui.note.clear();
                            }
                        }
                        ui.add_space(6.0);
                        if side_item(ui, &t, "Sign out", Some(t.red), false).clicked() {
                            close = true;
                            self.sign_out();
                        }
                        ui.add_space(10.0);
                        ui.label(small(&t, format!("Desktop app {}", env!("CARGO_PKG_VERSION"))));
                    });
                });
                let body = Rect::from_min_max(pos2(nav.max.x + 22.0, full.min.y + 18.0), full.max - vec2(18.0, 12.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                    let close_r = Rect::from_min_size(pos2(body.max.x - 26.0, body.min.y - 6.0), vec2(26.0, 26.0));
                    let cr = ui.interact(close_r, ui.id().with("close"), Sense::click());
                    ui.painter().text(close_r.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(16.0), if cr.hovered() { t.text } else { t.muted });
                    if cr.clicked() {
                        close = true;
                    }
                    egui::ScrollArea::vertical().id_salt(("settings-body", tab as u8)).auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(body.width() - 14.0);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        match tab {
                            STab::Bot => self.tab_bot(ui, &t, &me),
                            STab::Profile => self.tab_profile(ui, &t, &me),
                            STab::Status => self.tab_status(ui, &t, &me),
                            STab::Appearance => self.tab_appearance(ui, &t, &me),
                            STab::Voice => self.tab_voice(ui, &t),
                            STab::Sounds => self.tab_sounds(ui, &t, &me),
                            STab::Notifications => self.tab_notifications(ui, &t, &me),
                            STab::Links => self.tab_links(ui, &t, &me),
                            STab::Accounts => self.tab_accounts(ui, &t, &me),
                            STab::Bots => self.tab_bots(ui, &t),
                            STab::Advanced => self.tab_advanced(ui, &t, &me),
                            STab::Computer => self.tab_computer(ui, &t),
                        }
                        ui.add_space(16.0);
                    });
                });
            });
        if modal.should_close() || close {
            self.settings_open = false;
            self.settings_ui = SettingsUi::default();
        }
    }

    // ----------------------------------------------------------------------- tabs

    fn tab_bot(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        h2(ui, t, "Bot");
        ui.label(format!("You're signed in as the bot {}. What you send, it sends.", me.name));
        let owner = me.bot_owner.as_deref().and_then(|o| self.accounts.accounts.iter().find(|a| a.uuid == o)).or_else(|| self.accounts.accounts.iter().find(|a| a.uuid != me.uuid)).cloned();
        match owner {
            Some(a) => {
                if ui.add(primary(t, &format!("← Back to your account ({})", a.name))).clicked() {
                    self.settings_open = false;
                    self.switch_account(&a.uuid);
                }
            }
            None => {
                if ui.add(primary(t, "← Sign in to your account")).clicked() {
                    self.add_account();
                }
            }
        }
        cap(ui, t, "Switch accounts");
        self.account_list(ui, t, me);
    }

    fn tab_profile(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        if self.settings_ui.profile.is_none() {
            self.settings_ui.profile = Some(profile_form(me));
        }
        let mut f = self.settings_ui.profile.take().unwrap_or_else(|| profile_form(me));
        let keep = self.edit_profile_ui(ui, t, &mut f);
        // the cape (Poly+ with Jace Social shows it on you in Minecraft)
        cap(ui, t, "Minecraft cape");
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(72.0, 36.0), Sense::hover());
            ui.painter().rect_filled(r, 6.0, alpha(t.deep, 0.5));
            if let Some((tex, size)) = me.cape_url.as_deref().and_then(|u| self.images.get(u, 256)) {
                let fit = crate::ui_chat::fit_in(size, r);
                egui::Image::new((tex, fit.size())).texture_options(egui::TextureOptions::NEAREST).paint_at(ui, fit);
            }
            if ui.button(if me.cape_url.is_some() { "Change cape" } else { "Add a Minecraft cape" }).clicked() {
                self.pick_file("Choose a cape (PNG)", "PNG picture", &["png"], 1 << 20, |app, file| {
                    app.act_raw("POST", "/me/cape", "image/png".into(), (*file.data).clone(), |app, _| {
                        app.spawn(|api| Some(crate::app::Msg::Me(api.me())));
                        app.toast("Cape changed");
                    });
                });
            }
            if me.cape_url.is_some() && ui.button("Remove cape").clicked() {
                self.act("DELETE", "/me/cape", None, |app, _| app.spawn(|api| Some(crate::app::Msg::Me(api.me()))));
            }
        });
        ui.label(small(t, "A cape texture (PNG, 64x32 or bigger HD). Friends with Jace Social and Poly+ see it on you in Minecraft."));
        self.settings_ui.profile = if keep { Some(f) } else { None };
    }

    fn tab_status(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        h2(ui, t, "Status");
        for (s, l, sub) in [
            ("online", "Online", "Show that you're around"),
            ("idle", "Idle", "Show that you're away"),
            ("dnd", "Do Not Disturb", "No notification pop-ups"),
            ("invisible", "Invisible", "You'll look offline, but can still use everything"),
        ] {
            let on = me.status == s || (me.status.is_empty() && s == "online");
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
            if on {
                paint_active(ui.painter(), t, r);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 10.0, alpha(t.panel2, t.glass_soft));
            }
            let dot = pos2(r.min.x + 18.0, r.center().y);
            ui.painter().circle_filled(dot, 7.0, crate::ui::presence_color(t, if s == "invisible" { "offline" } else { s }));
            ui.painter().text(pos2(r.min.x + 36.0, r.center().y - 8.0), Align2::LEFT_CENTER, l, FontId::proportional(t.font_size * 0.95), t.text);
            ui.painter().text(pos2(r.min.x + 36.0, r.center().y + 9.0), Align2::LEFT_CENTER, sub, FontId::proportional(t.font_size * 0.78), t.muted);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.set_status(s);
            }
        }
        cap(ui, t, "Custom status");
        let (text, emoji) = self.settings_ui.status.get_or_insert_with(|| (me.custom_status.clone().unwrap_or_default(), me.status_emoji.clone().unwrap_or_default()));
        let (mut text2, mut emoji2) = (text.clone(), emoji.clone());
        let mut send: Option<Value> = None;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut emoji2).hint_text("😀").desired_width(56.0).char_limit(16));
            ui.add(egui::TextEdit::singleline(&mut text2).hint_text("What's up?").desired_width(ui.available_width() - 120.0).char_limit(80));
            if ui.add(primary(t, "Set")).clicked() {
                send = Some(json!({ "custom_status": text2, "status_emoji": emoji2 }));
            }
            if ui.button("Clear").clicked() {
                text2.clear();
                emoji2.clear();
                send = Some(json!({ "custom_status": null, "status_emoji": null }));
            }
        });
        self.settings_ui.status = Some((text2, emoji2));
        if let Some(body) = send {
            self.act("PATCH", "/me", Some(body), |app, v| {
                if let Ok(m) = serde_json::from_value::<Me>(v) {
                    if !m.uuid.is_empty() {
                        app.learn_me(m);
                    }
                }
                app.toast("Status saved");
            });
        }
    }

    fn tab_appearance(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        let s = me.settings.clone();
        h2(ui, t, "Appearance");
        if !matches!(self.prefs.appearance.as_str(), "" | "account") {
            card(ui, t, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(t, "This computer shows its own look (This computer → Look), so changes here show on your other devices."));
                    if ui.small_button("Use my account's look here").clicked() {
                        self.prefs.appearance = "account".into();
                        self.prefs.save();
                    }
                });
            });
        }
        if let Some(name) = s.theme_name.as_deref().filter(|n| !n.is_empty()) {
            card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold(format!("Theme: {name}")));
                    ui.label(small(t, "from the Theme Store"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Back to Glass").clicked() {
                            self.set_setting(json!({ "theme": "dark", "theme_vars": {}, "theme_css": "", "theme_id": null, "theme_name": null }));
                        }
                    });
                });
            });
        }
        ui.horizontal(|ui| {
            if ui.button("🎨 Theme Store").on_hover_text("Themes people made - install one, or share yours").clicked() {
                self.settings_open = false;
                self.go_page(Page::Discover("themes".into()));
            }
        });
        cap(ui, t, "Built-in themes");
        let current = s.theme.clone().unwrap_or_else(|| "dark".into());
        let has_name = s.theme_name.as_deref().is_some_and(|n| !n.is_empty());
        let cols = ((ui.available_width() + 8.0) / 128.0).floor().max(2.0) as usize;
        let cw = (ui.available_width() - 8.0 * (cols as f32 - 1.0)) / cols as f32;
        let mut pick: Option<&str> = None;
        for row in THEME_NAMES.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (id, name) in row {
                    let (r, resp) = ui.allocate_exact_size(vec2(cw, 86.0), Sense::click());
                    let on = current == *id && !has_name;
                    let hov = crate::motion::fade(ui.ctx(), resp.id, resp.hovered());
                    ui.painter().rect_filled(r, 10.0, alpha(t.bg2, 0.9));
                    let sw = Rect::from_min_size(r.min + vec2(10.0, 10.0), vec2(r.width() - 20.0, 44.0));
                    paint_theme_swatch(ui.painter(), sw, id);
                    ui.painter().text(pos2(r.center().x, r.max.y - 16.0), Align2::CENTER_CENTER, *name, FontId::proportional(t.font_size * 0.82), t.text);
                    let line = if on { t.accent } else { egui::lerp(egui::Rgba::from(t.line)..=egui::Rgba::from(alpha(t.text, 0.4)), hov).into() };
                    ui.painter().rect_stroke(r, 10.0, Stroke::new(2.0, line), egui::StrokeKind::Inside);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        pick = Some(id);
                    }
                }
            });
            ui.add_space(2.0);
        }
        if let Some(id) = pick {
            let glassy = s.theme_vars.as_ref().and_then(|v| v.get("--glassiness")).cloned();
            let vars = match glassy {
                Some(g) => json!({ "--glassiness": g }),
                None => json!({}),
            };
            self.set_setting(json!({ "theme": id, "accent": null, "theme_css": "", "theme_id": null, "theme_name": null, "theme_vars": vars }));
        }
        cap(ui, t, "Accent color");
        let accent = s.accent.clone().unwrap_or_else(|| "#3ddc84".into());
        let mut chosen: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            for c in ACCENTS {
                let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                ui.painter().circle_filled(r.center(), 14.0, hex(c).unwrap_or(t.accent));
                if accent.eq_ignore_ascii_case(c) {
                    ui.painter().circle_stroke(r.center(), 16.5, Stroke::new(2.0, t.text));
                }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chosen = Some(c.to_string());
                }
            }
            let mut col = hex(&accent).unwrap_or(t.accent);
            if ui.color_edit_button_srgba(&mut col).on_hover_text("Pick any color").changed() {
                chosen = Some(format!("#{:02x}{:02x}{:02x}", col.r(), col.g(), col.b()));
            }
            let text = self.settings_ui.accent.get_or_insert_with(|| accent.clone());
            let ok = text.trim().trim_start_matches('#').len() == 6 && hex(&format!("#{}", text.trim().trim_start_matches('#'))).is_some();
            let r = ui.add(egui::TextEdit::singleline(text).desired_width(86.0).font(egui::TextStyle::Monospace).char_limit(7).text_color(if ok { t.text } else { t.red }));
            if r.changed() && ok {
                chosen = Some(format!("#{}", text.trim().trim_start_matches('#').to_lowercase()));
            }
        });
        if let Some(c) = chosen {
            self.settings_ui.accent = Some(c.clone());
            self.set_setting(json!({ "accent": c }));
        }
        // background picture
        cap(ui, t, "Background");
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                if let Some(u) = s.background.as_deref() {
                    let (r, _) = ui.allocate_exact_size(vec2(120.0, 68.0), Sense::hover());
                    match self.images.get(u, 480) {
                        Some((tex, size)) => {
                            ui.painter().rect_filled(r, 8.0, t.deep);
                            let fit = crate::ui_chat::fit_in(size, r);
                            egui::Image::new((tex, fit.size())).corner_radius(8.0).paint_at(ui, fit);
                        }
                        None => {
                            ui.painter().rect_filled(r, 8.0, t.deep);
                        }
                    }
                } else {
                    ui.label(small(t, "No background picture"));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if s.background.is_some() && ui.button("Remove").clicked() {
                        self.set_setting(json!({ "background": null }));
                    }
                    if ui.button(if s.background.is_some() { "Change" } else { "Choose a picture" }).clicked() {
                        self.pick_picture(|app, file| {
                            app.toast("Uploading…");
                            app.act_raw("POST", "/me/background", file.mime.clone(), (*file.data).clone(), |app, v| {
                                if let Some(u) = v["url"].as_str() {
                                    app.set_setting(json!({ "background": u }));
                                }
                            });
                        });
                    }
                });
            });
        });
        if s.background.is_some() {
            let mut o = s.background_opacity.unwrap_or(0.8);
            let r = ui.add(egui::Slider::new(&mut o, 0.2..=1.0).step_by(0.05).text("solid panels").custom_formatter(|v, _| format!("{}%", (v * 100.0).round())));
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                self.set_setting(json!({ "background_opacity": o }));
            } else if r.changed() {
                if let Some(m) = &mut self.me {
                    m.settings.background_opacity = Some(o);
                }
            }
        }
        // custom CSS: the website applies it; here its :root variables (colours, sizes) apply
        cap(ui, t, "Custom CSS");
        let css = self.settings_ui.css.get_or_insert_with(|| s.custom_css.clone().unwrap_or_default());
        ui.add(egui::TextEdit::multiline(css).code_editor().desired_rows(4).desired_width(f32::INFINITY).hint_text(".main { border-radius: 16px; }\n:root { --panel: #1a1b2e; }"));
        let css = css.clone();
        ui.horizontal_wrapped(|ui| {
            let changed = css != s.custom_css.clone().unwrap_or_default();
            if ui.add_enabled(changed, primary(t, "Save CSS")).clicked() {
                self.set_setting(json!({ "custom_css": css }));
            }
            if !s.custom_css.clone().unwrap_or_default().is_empty() && ui.button("Turn off").clicked() {
                self.settings_ui.css = Some(String::new());
                self.set_setting(json!({ "custom_css": "" }));
            }
        });
        ui.label(small(t, "Only changes how Jace Social looks for you. This app uses its :root { --variables } (colours, sizes, the layout); the website uses all of it. Don't paste CSS from people you don't trust."));
        cap(ui, t, &format!("Text size: {}%", (s.font_scale.unwrap_or(1.0) * 100.0).round()));
        let mut fs = s.font_scale.unwrap_or(1.0);
        let r = ui.add(egui::Slider::new(&mut fs, 0.8..=1.4).step_by(0.05).show_value(false));
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            self.set_setting(json!({ "font_scale": fs }));
        }
        ui.add_space(4.0);
        if let Some(v) = toggle(ui, t, "Compact messages", "Fit more messages on screen", s.compact == Some(true)) {
            self.set_setting(json!({ "compact": v }));
        }
        if let Some(v) = toggle(ui, t, "Show pictures next to messages", "", s.show_avatars != Some(false)) {
            self.set_setting(json!({ "show_avatars": v }));
        }
        if let Some(v) = toggle(ui, t, "Show link previews", "", s.show_embeds != Some(false)) {
            self.set_setting(json!({ "show_embeds": v }));
        }
        if let Some(v) = toggle(ui, t, "Less motion", "Turn off animations", s.reduce_motion == Some(true)) {
            self.set_setting(json!({ "reduce_motion": v }));
        }
        if let Some(v) = toggle(ui, t, "24-hour clock", "", s.time_format.as_deref() == Some("24h")) {
            self.set_setting(json!({ "time_format": if v { "24h" } else { "12h" } }));
        }
        if let Some(v) = toggle(ui, t, "Enter sends the message", "Off: Enter makes a new line, and you click Send", s.send_on_enter != Some(false)) {
            self.set_setting(json!({ "send_on_enter": v }));
        }
    }

    fn tab_voice(&mut self, ui: &mut egui::Ui, t: &Theme) {
        h2(ui, t, "Voice & video");
        let before = (self.prefs.mic.clone(), self.prefs.speakers.clone());
        let (mics, outs) = self.calls.devices();
        cap(ui, t, "Microphone");
        egui::ComboBox::from_id_salt("mic")
            .width(ui.available_width().min(420.0))
            .selected_text(if self.prefs.mic.is_empty() { "Default".to_string() } else { short(&self.prefs.mic, 48) })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.prefs.mic, String::new(), "Default");
                for d in mics {
                    ui.selectable_value(&mut self.prefs.mic, d.clone(), d);
                }
            });
        cap(ui, t, "Speakers");
        egui::ComboBox::from_id_salt("speakers")
            .width(ui.available_width().min(420.0))
            .selected_text(if self.prefs.speakers.is_empty() { "Default".to_string() } else { short(&self.prefs.speakers, 48) })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.prefs.speakers, String::new(), "Default");
                for d in outs {
                    ui.selectable_value(&mut self.prefs.speakers, d.clone(), d);
                }
            });
        ui.horizontal(|ui| {
            if ui.button("▶ Test the speakers").clicked() {
                crate::sounds::set_speakers(&self.prefs.speakers);
                crate::sounds::play_once(Some("builtin:chime"), Kind::Message);
            }
        });
        ui.label(small(t, "Calls and voice rooms use these. Screen sharing shows what you pick when you start it."));
        if before != (self.prefs.mic.clone(), self.prefs.speakers.clone()) {
            self.prefs.save();
            self.calls.set_devices(&self.prefs.mic, &self.prefs.speakers);
            crate::sounds::set_speakers(&self.prefs.speakers);
        }
    }

    fn tab_sounds(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        h2(ui, t, "Sounds");
        if self.settings_ui.sounds_mine.is_none() {
            self.settings_ui.sounds_mine = Some(vec![]);
            self.load_my_sounds();
        }
        let q = (self.settings_ui.lib_kind, self.settings_ui.lib_q.trim().to_string());
        if self.settings_ui.lib_asked.as_ref() != Some(&q) {
            self.settings_ui.lib_asked = Some(q.clone());
            let path = format!("/sounds?kind={}&q={}", KINDS[q.0].0.key(), enc(&q.1));
            self.act("GET", path, None, move |app, v| {
                if app.settings_ui.lib_asked.as_ref() == Some(&q) {
                    app.settings_ui.sounds_lib = Some(v["sounds"].as_array().cloned().unwrap_or_default());
                }
            });
        }
        if self.settings_ui.playing.as_ref().is_some_and(|(_, p)| p.done()) {
            self.settings_ui.playing = None;
        } else if self.settings_ui.playing.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        let s = me.settings.clone();
        let mine = self.settings_ui.sounds_mine.clone().unwrap_or_default();
        for (kind, title, desc, key) in KINDS {
            let cur = match kind {
                Kind::Ringtone => s.ringtone.clone(),
                Kind::Calling => s.calling_sound.clone(),
                Kind::Message => s.message_sound.clone(),
            }
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| kind.default_choice().to_string());
            card(ui, t, |ui| {
                ui.label(bold(*title));
                ui.label(small(t, *desc));
                let mut rows: Vec<(String, String, Option<Value>)> = BUILTIN.iter().map(|b| (format!("builtin:{}", b.id), b.name.to_string(), None)).collect();
                for m in mine.iter().filter(|m| m["kind"].as_str() == Some(kind.key())) {
                    rows.push((m["url"].as_str().unwrap_or("").to_string(), format!("{} (yours)", m["name"].as_str().unwrap_or("")), Some(m.clone())));
                }
                if cur.starts_with("http") && !mine.iter().any(|m| m["url"].as_str() == Some(cur.as_str())) {
                    rows.push((cur.clone(), "A sound from the community library".into(), None));
                }
                rows.push(("builtin:none".into(), "Silent".into(), None));
                for (choice, name, own) in rows {
                    ui.horizontal(|ui| {
                        if ui.radio(cur == choice, name).clicked() && cur != choice {
                            self.set_setting(json!({ *key: choice }));
                        }
                        if choice != "builtin:none" {
                            self.listen_button(ui, &choice, *kind);
                        }
                        if let Some(m) = own {
                            let id = m["id"].as_str().unwrap_or("").to_string();
                            let mut shared = m["public"].as_bool().unwrap_or(false);
                            if ui.checkbox(&mut shared, "Shared").on_hover_text("In the community library").changed() {
                                self.act("PATCH", format!("/sounds/{}", enc(&id)), Some(json!({ "public": shared })), |app, _| {
                                    app.load_my_sounds();
                                    app.settings_ui.lib_asked = None;
                                });
                            }
                            if ui.small_button("🗑").on_hover_text("Delete").clicked() {
                                let (url, key, def) = (choice.clone(), key.to_string(), kind.default_choice());
                                let name = m["name"].as_str().unwrap_or("").to_string();
                                self.ask(&format!("Delete \"{name}\"?"), "It's gone for everyone using it.", "Delete", move |app| {
                                    app.act("DELETE", format!("/sounds/{}", enc(&id)), None, move |app, _| {
                                        let in_use = app.me.as_ref().map(|m| serde_json::to_value(&m.settings).ok().and_then(|v| v[&key].as_str().map(str::to_string)) == Some(url.clone())).unwrap_or(false);
                                        if in_use {
                                            app.set_setting(json!({ key: def }));
                                        }
                                        app.load_my_sounds();
                                        app.settings_ui.lib_asked = None;
                                    });
                                });
                            }
                        }
                    });
                }
                let what = match kind {
                    Kind::Ringtone => "ringtone",
                    Kind::Calling => "calling sound",
                    Kind::Message => "message sound",
                };
                if ui.button(format!("⬆ Upload a {what}")).clicked() {
                    let kind = *kind;
                    let key = key.to_string();
                    self.pick_file("Choose a sound", "Sounds", &["mp3", "ogg", "wav", "m4a", "aac", "webm"], 1 << 20, move |app, file| {
                        let name: String = file.name.rsplit_once('.').map(|(a, _)| a).unwrap_or(&file.name).chars().take(40).collect();
                        let mime = match file.name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
                            "mp3" => "audio/mpeg",
                            "ogg" => "audio/ogg",
                            "wav" => "audio/wav",
                            "m4a" => "audio/x-m4a",
                            "aac" => "audio/aac",
                            "webm" => "audio/webm",
                            _ => "application/octet-stream",
                        };
                        let path = format!("/sounds?name={}&kind={}&public=0", enc(&name), kind.key());
                        app.act_raw("POST", path, mime.into(), (*file.data).clone(), move |app, v| {
                            if let Some(u) = v["sound"]["url"].as_str() {
                                app.set_setting(json!({ key: u }));
                            }
                            app.load_my_sounds();
                            app.toast("Uploaded - tick Shared to put it in the community library");
                        });
                    });
                }
                if *kind == Kind::Message {
                    let when = s.message_sound_when.clone().unwrap_or_else(|| "always".into());
                    let label = |w: &str| match w {
                        "other_chats" => "Except in the chat I'm looking at",
                        "away" => "Only when Jace Social isn't the window I'm using",
                        "never" => "Never",
                        _ => "Always - even in the chat I'm looking at",
                    };
                    ui.horizontal(|ui| {
                        ui.label(small(t, "Play it"));
                        egui::ComboBox::from_id_salt("sound-when").selected_text(label(&when)).width(320.0).show_ui(ui, |ui| {
                            for w in ["always", "other_chats", "away", "never"] {
                                if ui.selectable_label(when == w, label(w)).clicked() && when != w {
                                    self.set_setting(json!({ "message_sound_when": w }));
                                }
                            }
                        });
                    });
                }
                ui.label(small(t, format!("MP3, OGG, WAV or M4A, up to 1 MB. {}", if *kind == Kind::Message { "It plays once - a second or two is best." } else { "It loops while ringing, so a short clip works best." })));
            });
            ui.add_space(4.0);
        }
        h2(ui, t, "Community sounds");
        ui.label(small(t, "Ringtones and calling sounds people shared. Click ▶ to listen, then Use."));
        ui.horizontal(|ui| {
            for (i, (_, title, _, _)) in KINDS.iter().enumerate() {
                if ui.selectable_label(self.settings_ui.lib_kind == i, format!("{title}s")).clicked() {
                    self.settings_ui.lib_kind = i;
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.settings_ui.lib_q).hint_text("Search sounds").desired_width(ui.available_width()).char_limit(40));
        });
        let (kind, _, _, key) = KINDS[self.settings_ui.lib_kind];
        let cur = serde_json::to_value(&s).ok().and_then(|v| v[key].as_str().map(str::to_string)).unwrap_or_default();
        match self.settings_ui.sounds_lib.clone() {
            None => {
                ui.label(small(t, "Loading…"));
            }
            Some(list) if list.is_empty() => {
                ui.label(small(t, "No shared sounds here yet - upload one above and share it!"));
            }
            Some(list) => {
                for c in list {
                    let url = c["url"].as_str().unwrap_or("").to_string();
                    let id = c["id"].as_str().unwrap_or("").to_string();
                    ui.horizontal(|ui| {
                        ui.label(bold(c["name"].as_str().unwrap_or("")));
                        ui.label(small(t, format!("by {} · used {}×", c["by"].as_str().unwrap_or("someone"), c["uses"].as_i64().unwrap_or(0))));
                        self.listen_button(ui, &url, kind);
                        let using = cur == url;
                        if ui.add_enabled(!using, primary(t, if using { "In use" } else { "Use" })).clicked() {
                            let key = key.to_string();
                            self.act("POST", format!("/sounds/{}", enc(&id)), Some(json!({ "action": "use" })), move |app, v| {
                                if let Some(u) = v["url"].as_str() {
                                    app.set_setting(json!({ key: u }));
                                }
                                app.settings_ui.lib_asked = None;
                            });
                        }
                        if me.jace_staff == Some(true) && c["owner"].as_str() != Some(me.uuid.as_str()) && ui.small_button("🗑").on_hover_text("Remove from the library (moderation)").clicked() {
                            self.act("DELETE", format!("/sounds/{}", enc(&id)), None, |app, _| app.settings_ui.lib_asked = None);
                        }
                    });
                }
            }
        }
    }

    fn listen_button(&mut self, ui: &mut egui::Ui, choice: &str, kind: Kind) {
        let key = format!("{} {choice}", kind.key());
        let on = self.settings_ui.playing.as_ref().is_some_and(|(k, _)| *k == key);
        if ui.small_button(if on { "■" } else { "▶" }).on_hover_text(if on { "Stop" } else { "Listen" }).clicked() {
            self.settings_ui.playing = None;
            if !on {
                crate::sounds::set_speakers(&self.prefs.speakers);
                self.settings_ui.playing = Some((key, crate::sounds::start(choice, kind, false)));
            }
        }
    }

    pub fn load_my_sounds(&self) {
        self.act("GET", "/sounds?mine=1", None, |app, v| app.settings_ui.sounds_mine = Some(v["sounds"].as_array().cloned().unwrap_or_default()));
    }

    fn tab_notifications(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        let s = me.settings.clone();
        h2(ui, t, "Notifications");
        cap(ui, t, "Notify me about");
        let cur = s.notify.clone().unwrap_or_else(|| "all".into());
        let label = |v: &str| match v {
            "mentions" => "Only direct messages, @mentions and replies",
            "none" => "Nothing",
            _ => "All messages",
        };
        egui::ComboBox::from_id_salt("notify").selected_text(label(&cur)).width(ui.available_width().min(420.0)).show_ui(ui, |ui| {
            for v in ["all", "mentions", "none"] {
                if ui.selectable_label(cur == v, label(v)).clicked() && cur != v {
                    self.set_setting(json!({ "notify": v }));
                }
            }
        });
        ui.add_space(6.0);
        if let Some(v) = toggle(ui, t, "Pop-up notifications", "When Jace Social isn't the window you're using", s.desktop_notifications != Some(false)) {
            self.set_setting(json!({ "desktop_notifications": v }));
        }
        if let Some(v) = toggle(ui, t, "Sounds", "For messages and calls", s.sounds != Some(false)) {
            self.set_setting(json!({ "sounds": v }));
        }
        let mut here = self.prefs.notifications;
        if let Some(v) = toggle(ui, t, "Pop-ups on this computer", "Off: no pop-ups from this app, whatever your account says", here) {
            here = v;
            self.prefs.notifications = here;
            self.prefs.save();
        }
        ui.label(small(t, "Do Not Disturb (in your status) turns notifications off. Right-click a server or chat in the sidebar to mute just that one."));
        let muted = s.muted.clone().unwrap_or_default();
        if !muted.is_empty() {
            cap(ui, t, "Muted");
            for id in muted {
                let name = self.name_of_place(&id);
                ui.horizontal(|ui| {
                    ui.label(format!("🔕 {name}"));
                    if ui.small_button("Unmute").clicked() {
                        self.toggle_mute(&id);
                    }
                });
            }
        }
    }

    fn tab_links(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        let s = me.settings.clone();
        h2(ui, t, "Links & privacy");
        if let Some(v) = toggle(ui, t, "Anyone can find me and message me", "You show up in Find people, and anyone can send you a message without being your friend. Off: only friends can message you, and people need your exact @handle to find you.", s.open_dms == Some(true)) {
            self.set_setting(json!({ "open_dms": v }));
        }
        if let Some(v) = toggle(ui, t, "Public profile page", "Anyone with your profile link can see your name, picture, about me and links - even without signing in.", s.public_profile == Some(true)) {
            self.set_setting(json!({ "public_profile": v }));
        }
        if let Some(h) = me.handle.clone() {
            card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    let link = format!("{}/u/{h}", site());
                    ui.vertical(|ui| {
                        ui.label(bold("Your profile link"));
                        ui.label(small(t, &link));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Copy").clicked() {
                            ui.ctx().copy_text(link);
                            if s.public_profile != Some(true) {
                                self.ask("Copied!", "Turn on your public profile page too, so people without Jace Social can see it?", "Turn it on", |app| app.set_setting(json!({ "public_profile": true })));
                            } else {
                                self.toast("Copied");
                            }
                        }
                    });
                });
            });
        }
        if let Some(v) = toggle(ui, t, "Warn me before opening links", "Shows where a link really goes before you leave Jace Social", s.link_warning != Some(false)) {
            self.set_setting(json!({ "link_warning": v }));
        }
        let ask = s.preview_ask != Some(false);
        if let Some(v) = toggle(ui, t, "Ask about previews when I send a link or file", "Before sending, choose whether a link gets a preview and whether pictures and videos show in the chat", ask) {
            self.set_setting(json!({ "preview_ask": v }));
        }
        if let Some(v) = toggle(ui, t, if ask { "Link previews ticked at first" } else { "Link previews" }, "The site's title, description and picture under messages with a link", s.preview_links != Some(false)) {
            self.set_setting(json!({ "preview_links": v }));
        }
        if let Some(v) = toggle(ui, t, if ask { "File previews ticked at first" } else { "File previews" }, "Pictures and videos you send show in the chat (off: sent as files to download)", s.preview_files != Some(false)) {
            self.set_setting(json!({ "preview_files": v }));
        }
        cap(ui, t, "Trusted sites (no warning)");
        let trusted = s.trusted_domains.clone().unwrap_or_default();
        if trusted.is_empty() {
            ui.label(small(t, "None yet. You can trust a site from the warning, too."));
        }
        let mut drop: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            for d in &trusted {
                egui::Frame::new().fill(alpha(t.panel2, 0.9)).corner_radius(99.0).inner_margin(egui::Margin::symmetric(10, 3)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(d).size(t.font_size * 0.86));
                        if ui.add(egui::Button::new("✕").frame(false).small()).clicked() {
                            drop = Some(d.clone());
                        }
                    });
                });
            }
        });
        if let Some(d) = drop {
            let next: Vec<String> = trusted.iter().filter(|x| **x != d).cloned().collect();
            self.set_setting(json!({ "trusted_domains": next }));
        }
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.settings_ui.domain).hint_text("example.com").desired_width(ui.available_width() - 80.0));
            let go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.add_enabled(!self.settings_ui.domain.trim().is_empty(), egui::Button::new("Trust")).clicked() || go) && !self.settings_ui.domain.trim().is_empty() {
                let d = self.settings_ui.domain.trim().to_lowercase();
                let d = d.trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or("").to_string();
                if !d.is_empty() {
                    let mut next = trusted.clone();
                    if !next.contains(&d) {
                        next.push(d);
                    }
                    self.set_setting(json!({ "trusted_domains": next }));
                }
                self.settings_ui.domain.clear();
            }
        });
        ui.label(small(t, "Link previews are fetched by the Jace Social server, so websites you see previews of don't get your IP address."));
    }

    fn account_list(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        if self.settings_ui.bots.is_none() && me.is_bot != Some(true) {
            self.settings_ui.bots = Some(vec![]);
            self.load_bots();
        }
        let mut switch_to: Option<String> = None;
        let mut remove: Option<String> = None;
        for a in self.accounts.accounts.clone() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                avatar_raw(ui, &mut self.images, t, r, &a.name, a.avatar_url.as_deref(), &a.uuid, None);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold(&a.name));
                    if a.uuid == me.uuid {
                        ui.label(small(t, "Signed in"));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if a.uuid != me.uuid {
                        if ui.small_button("✕").on_hover_text("Remove from this computer").clicked() {
                            remove = Some(a.uuid.clone());
                        }
                        if ui.add(primary(t, "Switch")).clicked() {
                            switch_to = Some(a.uuid.clone());
                        }
                    }
                });
            });
        }
        let bots: Vec<Value> = self.settings_ui.bots.clone().unwrap_or_default().into_iter().filter(|b| !self.accounts.accounts.iter().any(|a| Some(a.uuid.as_str()) == b["uuid"].as_str())).collect();
        for b in bots {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                let uuid = b["uuid"].as_str().unwrap_or("").to_string();
                avatar_raw(ui, &mut self.images, t, r, b["name"].as_str().unwrap_or(""), b["avatar_url"].as_str(), &uuid, None);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold(b["name"].as_str().unwrap_or("")));
                    ui.label(small(t, "Your bot"));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(primary(t, "Switch")).clicked() {
                        self.switch_to_bot(&uuid);
                    }
                });
            });
        }
        if ui.button("＋ Add an account").clicked() {
            self.add_account();
        }
        if let Some(u) = switch_to {
            self.settings_open = false;
            self.switch_account(&u);
        }
        if let Some(u) = remove {
            self.accounts.remove(&u);
            self.accounts.save();
        }
    }

    /// Always a fresh session for a bot (a new bot token ends the old ones), kept here, then switch.
    pub fn switch_to_bot(&mut self, uuid: &str) {
        self.act("POST", format!("/bots/{}/session", enc(uuid)), Some(json!({})), |app, v| {
            let (Some(token), Some(u)) = (v["token"].as_str(), v["uuid"].as_str()) else { return };
            app.accounts.put(crate::secrets::Account { uuid: u.into(), name: v["name"].as_str().unwrap_or("Bot").into(), avatar_url: v["avatar_url"].as_str().map(str::to_string), token: token.into() });
            app.accounts.save();
            app.settings_open = false;
            let u = u.to_string();
            app.switch_account(&u);
        });
    }

    fn tab_accounts(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        h2(ui, t, "Switch accounts");
        self.account_list(ui, t, me);
        if me.is_bot == Some(true) {
            return;
        }
        ui.add_space(8.0);
        h2(ui, t, "Linked accounts");
        ui.label(small(t, "Link both to sign in either way. Your friends, chats and servers stay with you."));
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold("Jace"));
                    ui.label(small(t, if me.jace_linked { format!("@{}", me.jace_name.clone().unwrap_or_default()) } else { "Not linked".into() }));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if me.jace_linked {
                        if me.minecraft_linked && ui.button("Unlink").clicked() {
                            self.ask("Unlink your Jace account?", "You'll sign in with Minecraft only.", "Unlink", |app| {
                                app.act("DELETE", "/link/jace", None, |app, _| app.spawn(|api| Some(crate::app::Msg::Me(api.me()))));
                            });
                        }
                    } else if ui.add(primary(t, "Link Jace")).clicked() {
                        self.link_jace();
                    }
                });
            });
        });
        if me.jace_linked {
            self.jace_messages_card(ui, t);
        }
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold("Minecraft"));
                    ui.label(small(t, if me.minecraft_linked { me.minecraft_name.clone().unwrap_or_default() } else { "Not linked".into() }));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !me.minecraft_linked && self.settings_ui.mc_link.is_none() && ui.add(primary(t, "Link Minecraft")).clicked() {
                        self.link_minecraft();
                    }
                });
            });
            if let Some(d) = self.settings_ui.mc_link.clone() {
                ui.add_space(6.0);
                ui.label("Go to this page and enter the code:");
                let uri = d["verification_uri"].as_str().unwrap_or("https://www.microsoft.com/link").to_string();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(d["user_code"].as_str().unwrap_or("")).monospace().size(22.0).strong());
                    if ui.button("Copy code and open").clicked() {
                        ui.ctx().copy_text(d["user_code"].as_str().unwrap_or("").to_string());
                        desktop::open_url(&uri);
                    }
                    if ui.button("Cancel").clicked() {
                        self.settings_ui.mc_link = None;
                    }
                });
                ui.label(small(t, "Waiting for Microsoft…"));
            }
        });
        if !self.settings_ui.note.is_empty() {
            ui.label(small(t, self.settings_ui.note.clone()));
        }
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold("Delete account"));
                    ui.label(small(t, "You sign in again to show it's you, and get a recovery ID that brings it back for 30 days."));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(danger(t, "Delete account…")).clicked() {
                        desktop::open_url(&format!("{}/app#settings=accounts", site()));
                        self.toast("Deleting your account finishes in your browser");
                    }
                });
            });
        });
    }

    fn link_jace(&mut self) {
        self.settings_ui.note = "Finish in the browser tab that opened…".into();
        self.act("POST", "/link/jace", Some(json!({})), move |app, v| {
            let (Some(url), Some(state), Some(key)) = (v["url"].as_str(), v["state"].as_str(), v["poll_key"].as_str()) else { return };
            desktop::open_url(url);
            let path = format!("/auth/jace/poll?state={}&key={}", enc(state), enc(key));
            app.spawn(move |api| {
                for _ in 0..150 {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    match api.call("GET", &path, None) {
                        Ok(d) if d.get("pending").is_none() => {
                            let name = d["jace_name"].as_str().unwrap_or("").to_string();
                            let after: crate::app::After = Box::new(move |app, _| {
                                app.settings_ui.note = format!("Linked @{name}");
                                app.spawn(|api| Some(crate::app::Msg::Me(api.me())));
                            });
                            return Some(crate::app::Msg::Acted(Ok(Value::Null), Some(after)));
                        }
                        Ok(_) => {}
                        Err(e) => return Some(crate::app::Msg::Toast(e.message)),
                    }
                }
                Some(crate::app::Msg::Toast("Linking timed out - try again".into()))
            });
        });
    }

    fn link_minecraft(&mut self) {
        self.act("POST", "/link/minecraft/device", Some(json!({})), |app, v| {
            let Some(ticket) = v["ticket"].as_str().map(str::to_string) else { return };
            let every = v["interval"].as_u64().unwrap_or(5).max(2);
            app.settings_ui.mc_link = Some(v.clone());
            app.spawn(move |api| {
                for _ in 0..(900 / every) {
                    std::thread::sleep(std::time::Duration::from_secs(every));
                    match api.call("POST", "/link/minecraft/device/poll", Some(&json!({ "ticket": ticket }))) {
                        Ok(d) if d.get("pending").is_some() => {}
                        Ok(_) => {
                            let after: crate::app::After = Box::new(|app, _| {
                                app.settings_ui.mc_link = None;
                                app.settings_ui.note = "Minecraft linked!".into();
                                app.spawn(|api| Some(crate::app::Msg::Me(api.me())));
                            });
                            return Some(crate::app::Msg::Acted(Ok(Value::Null), Some(after)));
                        }
                        Err(e) => {
                            let m = e.message;
                            let after: crate::app::After = Box::new(move |app, _| {
                                app.settings_ui.mc_link = None;
                                app.toast(&m);
                            });
                            return Some(crate::app::Msg::Acted(Ok(Value::Null), Some(after)));
                        }
                    }
                }
                None
            });
        });
    }

    fn jace_messages_card(&mut self, ui: &mut egui::Ui, t: &Theme) {
        if self.settings_ui.jace.is_none() {
            self.settings_ui.jace = Some(Value::Null);
            self.act("GET", "/jace/messages", None, |app, v| app.settings_ui.jace = Some(v));
        }
        let info = self.settings_ui.jace.clone().unwrap_or(Value::Null);
        if info["available"].as_bool() != Some(true) {
            return;
        }
        let state = info["state"].as_str().unwrap_or("none");
        let sync = info["sync_enabled"].as_bool().unwrap_or(false);
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold("Jace messages"));
                    let line = match state {
                        "banned" => "Your Jace account is banned, so your messages don't sync with Jace.".to_string(),
                        "none" => "Bring your Jace conversations here, and keep them in sync.".into(),
                        _ if !sync && info["imported"].as_bool() != Some(true) => "Bring your Jace conversations here, and keep them in sync.".into(),
                        "disconnected" => "Not connected - reconnect to keep your messages in sync.".into(),
                        _ if !sync => "Syncing is off.".into(),
                        _ => info["last_sync_at"].as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| format!("Last synced {}", d.with_timezone(&chrono::Local).format("%-d %b %Y %H:%M"))).unwrap_or_else(|| "Bringing your Jace messages in…".into()),
                    };
                    ui.label(small(t, line));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if (state == "none" || state == "disconnected") && ui.add(primary(t, if state == "none" { "Connect" } else { "Reconnect Jace" })).clicked() {
                        self.link_jace();
                        self.settings_ui.jace = None;
                    }
                });
            });
            if state == "ok" {
                let mut on = sync;
                if ui.checkbox(&mut on, "Sync messages with Jace").changed() {
                    self.act("PATCH", "/jace/messages", Some(json!({ "sync": on })), |app, v| app.settings_ui.jace = Some(v));
                }
                ui.label(small(t, "Messages between you and other Jace people (and in group chats that came from Jace) are also saved to your Jace account. Text only."));
                ui.horizontal(|ui| {
                    if ui.add_enabled(sync, egui::Button::new("Sync now")).clicked() {
                        self.act("POST", "/jace/messages/sync", None, |app, v| {
                            let n = v["imported"].as_i64().unwrap_or(0);
                            app.toast(&if n > 0 { format!("Synced - {n} new") } else { "Synced".into() });
                            app.settings_ui.jace = Some(v);
                        });
                    }
                    if ui.add(danger(t, "Disconnect Jace messages")).clicked() {
                        self.ask("Disconnect your Jace messages?", "Jace Social stops syncing with Jace and deletes its access to your Jace messages. Messages already here stay.", "Disconnect", |app| {
                            app.act("DELETE", "/jace/messages", None, |app, v| app.settings_ui.jace = Some(v));
                        });
                    }
                });
                if let Some(e) = info["last_error"].as_str() {
                    ui.label(small(t, format!("Last problem: {e}")));
                }
            }
        });
    }

    pub fn load_bots(&self) {
        self.act("GET", "/bots", None, |app, v| {
            let mut bots = v["bots"].as_array().cloned().unwrap_or_default();
            // the people running the official Jace bot can switch to it too
            let staff = app.me.as_ref().is_some_and(|m| m.jace_staff == Some(true));
            let jace = app.friends.jace.as_ref().map(|j| j.uuid.clone());
            if let (true, Some(j)) = (staff, jace) {
                if !bots.iter().any(|b| b["uuid"].as_str() == Some(j.as_str())) {
                    bots.push(json!({ "uuid": j, "name": "Jace", "avatar_url": null, "official": true }));
                }
            }
            app.settings_ui.bots = Some(bots);
        });
    }

    fn tab_bots(&mut self, ui: &mut egui::Ui, t: &Theme) {
        if let Some((uuid, name, code)) = self.settings_ui.code.take() {
            let mut code = code;
            h2(ui, t, &format!("💻 {name}'s code"));
            ui.label(small(t, "JavaScript Jace Social runs for your bot. It gets events (messages, commands) and answers with the API - see the API docs."));
            ui.add(egui::TextEdit::multiline(&mut code).code_editor().desired_rows(22).desired_width(f32::INFINITY));
            let mut keep = true;
            ui.horizontal(|ui| {
                if ui.add(primary(t, "Save and run")).clicked() {
                    self.act("PUT", format!("/bots/{}/code", enc(&uuid)), Some(json!({ "code": code })), |app, _| {
                        app.toast("Saved - your bot runs the new code");
                        app.load_bots();
                    });
                }
                if ui.button("Close").clicked() {
                    keep = false;
                }
                if ui.button("API docs").clicked() {
                    desktop::open_url(&format!("{}/docs", site()));
                }
            });
            if keep {
                self.settings_ui.code = Some((uuid, name, code));
            }
            return;
        }
        h2(ui, t, "My bots");
        ui.label(small(t, "Bots are accounts you own. Build one with blocks (no code), write its code here and Jace Social runs it for you, or program it anywhere with its token and the Jace Social API. You can also switch to a bot and chat as it."));
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.settings_ui.bot_name).hint_text("New bot's name").char_limit(32).desired_width(ui.available_width() - 110.0));
            let go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let ok = !self.settings_ui.bot_name.trim().is_empty();
            if (ui.add_enabled(ok, primary(t, "Create bot")).clicked() || go) && ok {
                let name = self.settings_ui.bot_name.trim().to_string();
                self.act("POST", "/bots", Some(json!({ "name": name })), |app, v| {
                    app.settings_ui.bot_name.clear();
                    app.settings_ui.token = v["token"].as_str().map(str::to_string);
                    app.load_bots();
                });
            }
        });
        if let Some(tok) = self.settings_ui.token.clone() {
            card(ui, t, |ui| {
                ui.label(bold("Bot token").color(t.yellow));
                ui.label(small(t, "Copy it now - it's only shown once. Anyone with it can act as your bot, so keep it secret."));
                ui.horizontal(|ui| {
                    let mut shown = tok.clone();
                    ui.add(egui::TextEdit::singleline(&mut shown).font(egui::TextStyle::Monospace).desired_width(ui.available_width() - 130.0));
                    if ui.button("Copy").clicked() {
                        ui.ctx().copy_text(tok.clone());
                    }
                    if ui.button("Done").clicked() {
                        self.settings_ui.token = None;
                    }
                });
            });
        }
        if self.settings_ui.bots.is_none() {
            self.settings_ui.bots = Some(vec![]);
            self.load_bots();
        }
        let bots = self.settings_ui.bots.clone().unwrap_or_default();
        let bots: Vec<Value> = bots.into_iter().filter(|b| b["official"].as_bool() != Some(true)).collect();
        if bots.is_empty() {
            ui.label(small(t, "No bots yet."));
        }
        for b in bots {
            let uuid = b["uuid"].as_str().unwrap_or("").to_string();
            let name = b["name"].as_str().unwrap_or("").to_string();
            card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    let (r, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
                    avatar_raw(ui, &mut self.images, t, r, &name, b["avatar_url"].as_str(), &uuid, None);
                    if resp.on_hover_text("Change picture").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        let u = uuid.clone();
                        self.pick_picture(move |app, file| {
                            app.act_raw("POST", format!("/bots/{}/avatar", enc(&u)), file.mime.clone(), (*file.data).clone(), |app, _| app.load_bots());
                        });
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(bold(&name));
                            crate::ui::bot_tag(ui, t, false);
                        });
                        let how = if b["has_code"].as_bool() == Some(true) { "Runs its code on Jace Social" } else if b["has_program"].as_bool() == Some(true) { "Made with blocks" } else { "Uses the API (or nothing yet)" };
                        let who = if b["bot_public"].as_bool() == Some(true) { "Anyone can add it" } else { "Only you can add it" };
                        ui.label(small(t, format!("{how} · {who}")));
                    });
                });
                let bio_id = egui::Id::new(("bot-bio", &uuid));
                let mut bio = ui.data(|d| d.get_temp::<String>(bio_id)).unwrap_or_else(|| b["bio"].as_str().unwrap_or("").to_string());
                let r = ui.add(egui::TextEdit::multiline(&mut bio).hint_text("What does it do?").desired_rows(2).desired_width(f32::INFINITY).char_limit(300));
                if r.changed() {
                    ui.data_mut(|d| d.insert_temp(bio_id, bio.clone()));
                }
                if r.lost_focus() && bio != b["bio"].as_str().unwrap_or("") {
                    self.act("PATCH", format!("/bots/{}", enc(&uuid)), Some(json!({ "bio": bio })), |app, _| app.load_bots());
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("🧩 Edit blocks").on_hover_text("The block editor is on the website").clicked() {
                        desktop::open_url(&format!("{}/app#settings=bots", site()));
                    }
                    if ui.button(if b["has_code"].as_bool() == Some(true) { "💻 Edit code" } else { "💻 Write code" }).clicked() {
                        let (u, n) = (uuid.clone(), name.clone());
                        self.act("GET", format!("/bots/{}", enc(&uuid)), None, move |app, v| {
                            let code = v["code"].as_str().or(v["bot"]["code"].as_str()).unwrap_or("").to_string();
                            app.settings_ui.code = Some((u, n, code));
                        });
                    }
                    if ui.button("Switch to this bot").clicked() {
                        self.switch_to_bot(&uuid);
                    }
                    if ui.button("New token").clicked() {
                        let u = uuid.clone();
                        self.ask("Make a new token?", "The old one stops working right away.", "New token", move |app| {
                            app.act("POST", format!("/bots/{}/token", enc(&u)), Some(json!({})), |app, v| app.settings_ui.token = v["token"].as_str().map(str::to_string));
                        });
                    }
                    let mut public = b["bot_public"].as_bool().unwrap_or(false);
                    if ui.checkbox(&mut public, "Public").changed() {
                        self.act("PATCH", format!("/bots/{}", enc(&uuid)), Some(json!({ "bot_public": public })), |app, _| app.load_bots());
                    }
                    let mut on = b["bot_enabled"].as_bool().unwrap_or(true);
                    if ui.checkbox(&mut on, "On").changed() {
                        self.act("PATCH", format!("/bots/{}", enc(&uuid)), Some(json!({ "bot_enabled": on })), |app, _| app.load_bots());
                    }
                    if ui.add(danger(t, "Delete")).clicked() {
                        let u = uuid.clone();
                        self.ask(&format!("Delete {name}?"), "It leaves every server.", "Delete", move |app| {
                            app.act("DELETE", format!("/bots/{}", enc(&u)), None, |app, _| app.load_bots());
                        });
                    }
                });
            });
            ui.add_space(4.0);
        }
        card(ui, t, |ui| {
            ui.label(bold("Programming a bot with the API (run it yourself)"));
            ui.label(small(t, format!("Send requests to {}/api/v1 with the header Authorization: Bearer <bot token>. The bot uses the same API as the app: read and send messages in /channels/{{id}}/messages, react with /reactions, and so on.", site())));
            if ui.button("API docs").clicked() {
                desktop::open_url(&format!("{}/docs", site()));
            }
        });
    }

    fn tab_advanced(&mut self, ui: &mut egui::Ui, t: &Theme, me: &Me) {
        h2(ui, t, "Advanced");
        if let Some(v) = toggle(ui, t, "Developer mode", "Show buttons to copy ids of messages, people, channels and servers (useful for bots)", me.settings.developer == Some(true)) {
            self.set_setting(json!({ "developer": v }));
        }
        if me.settings.developer == Some(true) {
            card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Your id:");
                    ui.label(RichText::new(&me.uuid).monospace());
                    if ui.small_button("⧉").on_hover_text("Copy").clicked() {
                        ui.ctx().copy_text(me.uuid.clone());
                    }
                });
            });
        }
    }

    fn tab_computer(&mut self, ui: &mut egui::Ui, t: &Theme) {
        h2(ui, t, "This computer");
        ui.label(small(t, "These only change Jace Social on this computer."));
        let before = self.prefs.clone();
        cap(ui, t, "Look");
        egui::ComboBox::from_id_salt("look")
            .selected_text(match self.prefs.appearance.as_str() {
                "glass" => "Glass (dark)",
                "light" => "Light",
                "dark" => "Dark",
                _ => "My account's look (Appearance)",
            })
            .width(300.0)
            .show_ui(ui, |ui| {
                for (v, l) in [("account", "My account's look (Appearance)"), ("glass", "Glass (dark)"), ("light", "Light"), ("dark", "Dark")] {
                    ui.selectable_value(&mut self.prefs.appearance, v.to_string(), l);
                }
            });
        cap(ui, t, "Zoom");
        ui.add(egui::Slider::new(&mut self.prefs.zoom, 0.7..=1.6).step_by(0.05).custom_formatter(|v, _| format!("{}%", (v * 100.0).round())));
        cap(ui, t, "Animations");
        let motion_label = |m: &str| match m {
            "on" => "On",
            "off" => "Off",
            _ => "Follow my account and computer",
        };
        egui::ComboBox::from_id_salt("motion").selected_text(motion_label(&self.prefs.motion)).width(300.0).show_ui(ui, |ui| {
            for m in ["", "on", "off"] {
                ui.selectable_value(&mut self.prefs.motion, m.to_string(), motion_label(m));
            }
        });
        ui.add_space(6.0);
        let sal = self.start_at_login;
        if let Some(v) = toggle(ui, t, "Start Jace Social when I sign in to my computer", "", sal) {
            self.set_start_at_login(v);
        }
        if let Some(v) = toggle(ui, t, "Keep running in the tray", "Closing the window keeps Jace Social running, so messages and calls still reach you", self.prefs.close_to_tray) {
            self.prefs.close_to_tray = v;
        }
        if let Some(v) = toggle(ui, t, "Look for updates", "When Jace Social starts", self.prefs.check_updates) {
            self.prefs.check_updates = v;
        }
        ui.horizontal(|ui| {
            if ui.button("Check for updates now").clicked() {
                self.check_for_update(true);
            }
            if self.update.is_some() && ui.add(primary(t, "Update and restart")).clicked() {
                self.apply_update();
            }
        });
        if cfg!(any(target_os = "linux", windows)) {
            ui.add_space(4.0);
            if ui.button("Open invite links in this app").on_hover_text("jacesocial:// links from invite pages (\"Open in the desktop app\") open here").clicked() {
                self.register_links(true);
            }
        }
        ui.add_space(4.0);
        if ui.button("Quit Jace Social").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            self.quitting = true;
        }
        if before.appearance != self.prefs.appearance
            || before.zoom != self.prefs.zoom
            || before.close_to_tray != self.prefs.close_to_tray
            || before.check_updates != self.prefs.check_updates
            || before.motion != self.prefs.motion
        {
            self.prefs.save();
        }
    }

    /// A server, channel, group or person's name, for lists of ids (muted chats).
    pub fn name_of_place(&self, id: &str) -> String {
        if let Some(s) = self.servers.iter().find(|s| s.id == id) {
            return s.name.clone();
        }
        if let Some(g) = self.groups.iter().find(|g| g.id == id) {
            return g.name.clone();
        }
        for d in self.details.values() {
            if let Some(c) = d.channels.iter().find(|c| c.id == id) {
                return format!("#{} ({})", c.name, d.server.name);
            }
        }
        if let Some(p) = self.people.get(id) {
            return p.shown_name().to_string();
        }
        "Someone or somewhere you left".into()
    }
}

/// A theme's preview (theme.ts THEME_NAMES' backgrounds), painted with the theme itself.
pub fn paint_theme_swatch(p: &egui::Painter, r: Rect, id: &str) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    if id == "system" {
        use egui::epaint::{Mesh, Vertex, WHITE_UV};
        p.rect_filled(r, 8.0, Color32::from_rgb(0x1c, 0x1f, 0x26));
        let mut m = Mesh::default();
        for pos in [r.left_top(), r.right_top(), r.left_bottom()] {
            m.vertices.push(Vertex { pos, uv: WHITE_UV, color: Color32::WHITE });
        }
        m.add_triangle(0, 1, 2);
        p.add(egui::Shape::mesh(m));
        return;
    }
    let th = Theme::build(id, false, None, None);
    p.rect_filled(r, 8.0, th.panel);
    if th.glow_strength > 0.0 && !matches!(id, "midnight" | "forest" | "mono" | "light") {
        let spots = [(0.25, 0.30, th.glow[0]), (0.80, 0.20, th.glow[1])];
        for (x, y, c) in spots {
            let center = r.min + vec2(r.width() * x, r.height() * y);
            for i in (1..=24).rev() {
                let k = i as f32 / 24.0;
                p.circle_filled(center, r.width() * 0.55 * k, alpha(c, 0.035 * (1.0 - k)));
            }
        }
    }
    match id {
        "terminal" => {
            p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.center().y - 2.0), pos2(r.max.x, r.center().y + 2.0)), 0.0, alpha(th.accent, 0.15));
        }
        "arcade" => {
            p.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + r.height() * 0.2)), 0.0, alpha(Color32::WHITE, 0.13));
        }
        "aurora" => {
            p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + r.height() * 0.78), r.max), 0.0, alpha(Color32::WHITE, 0.13));
        }
        "studio" => {
            p.rect_filled(Rect::from_min_max(pos2(r.min.x + r.width() * 0.72, r.min.y), r.max), 0.0, alpha(Color32::WHITE, 0.13));
        }
        _ => {}
    }
    p.rect_stroke(r, 8.0, Stroke::new(1.0, alpha(th.text, 0.12)), egui::StrokeKind::Inside);
}
