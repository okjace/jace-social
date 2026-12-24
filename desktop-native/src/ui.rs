//! The screens: sign-in, the main layout (server rail, sidebar, chat, member list), the friends
//! page, settings and the picture viewer. Glass panels over the glows, like the website.

use crate::api::site;
use crate::app::{App, FriendsTab, Phase, View, first_text_channel};
use crate::desktop;
use crate::fonts::bold;
use crate::images::Images;
use crate::models::{perm, *};
use crate::theme::{Theme, alpha};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};

/// A person's picture (or their initial on a colour) in a circle, with an optional presence dot.
pub fn avatar(ui: &egui::Ui, images: &mut Images, t: &Theme, r: Rect, uuid: Option<&str>, presence: Option<&str>) {
    let app_people = ui.ctx().data(|d| d.get_temp::<std::sync::Arc<std::collections::HashMap<String, (String, Option<String>)>>>(egui::Id::new("people")));
    let (name, url) = uuid
        .and_then(|u| app_people.as_ref().and_then(|m| m.get(u).cloned()))
        .unwrap_or_else(|| ("?".into(), None));
    avatar_raw(ui, images, t, r, &name, url.as_deref(), uuid.unwrap_or(""), presence);
}

#[allow(clippy::too_many_arguments)]
pub fn avatar_raw(ui: &egui::Ui, images: &mut Images, t: &Theme, r: Rect, name: &str, url: Option<&str>, seed: &str, presence: Option<&str>) {
    let p = ui.painter();
    let px = (r.width() * ui.ctx().pixels_per_point() * 1.0).ceil().clamp(32.0, 256.0) as u32;
    let px = px.next_power_of_two().min(256);
    let mut drawn = false;
    if let Some(u) = url.filter(|u| !u.is_empty()) {
        if let Some((tex, _)) = images.get(u, px) {
            egui::Image::new((tex, r.size())).corner_radius(r.width() / 2.0).paint_at(ui, r);
            drawn = true;
        }
    }
    if !drawn {
        let hue = seed.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 360;
        let c: Color32 = egui::ecolor::Hsva::new(hue as f32 / 360.0, 0.45, 0.55, 1.0).into();
        p.circle_filled(r.center(), r.width() / 2.0, c);
        let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
        p.text(r.center(), Align2::CENTER_CENTER, initial, FontId::proportional(r.width() * 0.45), Color32::WHITE);
    }
    if let Some(s) = presence {
        let d = (r.width() * 0.32).max(9.0);
        let c = r.right_bottom() - vec2(d * 0.38, d * 0.38);
        p.circle_filled(c, d / 2.0 + 2.0, t.panel);
        let col = presence_color(t, s);
        if s == "offline" {
            p.circle_stroke(c, d / 2.0 - 1.0, Stroke::new(2.0, col));
        } else {
            p.circle_filled(c, d / 2.0, col);
        }
    }
}

pub fn presence_color(t: &Theme, s: &str) -> Color32 {
    match s {
        "online" => Color32::from_rgb(0x3d, 0xdc, 0x84),
        "idle" => t.yellow,
        "dnd" => t.red,
        _ => t.muted,
    }
}

/// An unread count; it pops when the number goes up.
fn badge(ui: &egui::Ui, t: &Theme, center: egui::Pos2, n: u32, key: impl std::hash::Hash + std::fmt::Debug) {
    let s = crate::motion::pop(ui.ctx(), egui::Id::new(("badge", key)), n);
    let text = if n > 99 { "99+".to_string() } else { n.to_string() };
    let g = ui.painter().layout_no_wrap(text, FontId::proportional(11.0 * s), Color32::WHITE);
    let w = (g.size().x + 10.0 * s).max(18.0 * s);
    let r = Rect::from_center_size(center, vec2(w, 18.0 * s));
    ui.painter().rect_filled(r, 9.0 * s, t.red);
    ui.painter().galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
}

fn glass(ui: &egui::Ui, t: &Theme, r: Rect, strong: bool) {
    let fill = if strong { t.glass_strong_fill() } else { t.glass_fill() };
    let cr = CornerRadius::same(t.panel_radius.round().min(40.0) as u8);
    ui.painter().add(egui::epaint::Shadow { offset: [0, 8], blur: 30, spread: 0, color: Color32::from_black_alpha(if t.light { 25 } else { 70 }) }.as_shape(r, cr));
    ui.painter().rect(r, cr, fill, Stroke::new(1.0, t.glass_line()), egui::StrokeKind::Inside);
}

/// A row in a list (friend, chat, channel): highlighted when selected or hovered.
fn list_row(ui: &mut egui::Ui, t: &Theme, h: f32, selected: bool, id: impl std::hash::Hash + std::fmt::Debug) -> (Rect, egui::Response) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let resp = ui.interact(r, ui.id().with(id), Sense::click());
    // the highlight fades in and out (hover 5 %, pressed 8 %, selected 10 %)
    let ctx = ui.ctx();
    let hover = crate::motion::fade(ctx, resp.id.with("hover"), resp.hovered());
    let press = crate::motion::fade(ctx, resp.id.with("press"), resp.is_pointer_button_down_on());
    let sel = crate::motion::fade(ctx, resp.id.with("sel"), selected);
    let a = (0.05 * hover + 0.03 * press).max(0.10 * sel);
    if a > 0.002 {
        ui.painter().rect_filled(r, t.control_radius, alpha(t.text, a));
    }
    (r, resp.on_hover_cursor(egui::CursorIcon::PointingHand))
}

fn section_label(ui: &mut egui::Ui, t: &Theme, s: &str) {
    ui.add_space(8.0);
    ui.label(bold(s.to_uppercase()).size(t.font_size * 0.72).color(t.muted));
    ui.add_space(2.0);
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // JACE_FRAMES=1: how long each frame took on the CPU (printed by frame_stats)
        if let Some(cpu) = frame.info().cpu_usage {
            crate::motion::record_frame(cpu);
        }
        App::logic(self, ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.refresh_theme(&ctx);
        // people's names and pictures, for avatars painted deep inside lists
        let people: std::collections::HashMap<String, (String, Option<String>)> =
            self.people.iter().map(|(k, p)| (k.clone(), (p.shown_name().to_string(), p.avatar_url.clone()))).collect();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("people"), std::sync::Arc::new(people)));
        let screen = ui.max_rect();
        self.theme.paint_backdrop(ui.painter(), screen);
        let title = match self.unread_total() {
            0 => desktop::APP_NAME.to_string(),
            n => format!("({n}) {}", desktop::APP_NAME),
        };
        // only when it changes: every viewport command asks for another frame
        if title != self.window_title {
            self.window_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
        match self.phase {
            Phase::Starting => {
                ui.painter().text(screen.center(), Align2::CENTER_CENTER, "Jace Social", FontId::proportional(28.0), self.theme.text);
                ui.painter().text(screen.center() + vec2(0.0, 34.0), Align2::CENTER_CENTER, "Connecting…", FontId::proportional(14.0), self.theme.muted);
            }
            Phase::SignedOut => self.sign_in_screen(ui, screen),
            Phase::Ready => self.main_screen(ui, screen),
        }
        self.overlays(ui, screen);
        self.drive_shots(&ctx);
        if self.first_frame.is_none() {
            self.first_frame = Some(self.started.elapsed());
            if std::env::var_os("JACE_TIMING").is_some() {
                eprintln!("first frame after {:?}", self.started.elapsed());
            }
        }
        if self.phase == Phase::Ready && std::env::var_os("JACE_TIMING").is_some() && self.first_ready.is_none() && !self.friends.friends.is_empty() {
            self.first_ready = Some(self.started.elapsed());
            eprintln!("lists shown after {:?}", self.started.elapsed());
        }
        if std::env::var_os("JACE_REPAINTS").is_some() {
            eprintln!("frame {} causes {:?}", ctx.cumulative_pass_nr(), ctx.repaint_causes());
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        App::on_exit(self);
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        let c = self.theme.deep;
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }
}

impl App {
    // ---------------------------------------------------------------------------- sign in

    fn sign_in_screen(&mut self, ui: &mut egui::Ui, screen: Rect) {
        let t = self.theme.clone();
        let card = Rect::from_center_size(screen.center(), vec2(420.0f32.min(screen.width() - 40.0), 440.0));
        glass(ui, &t, card, true);
        ui.scope_builder(egui::UiBuilder::new().max_rect(card.shrink(32.0)), |ui| {
            ui.vertical_centered(|ui| {
                let logo = self.images.get_bytes("app-icon", &std::sync::Arc::new(desktop::ICON_PNG.to_vec()), 128);
                let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                if let Some((tex, _)) = logo {
                    egui::Image::new((tex, r.size())).corner_radius(18.0).paint_at(ui, r);
                }
                ui.add_space(10.0);
                ui.label(bold("Jace Social").size(26.0));
                ui.label(RichText::new("Friends, chats and servers - with Minecraft built in").color(t.muted));
                ui.add_space(22.0);
                let wide = |s: &str, primary: bool| {
                    let text = bold(s).color(if primary { t.on_accent } else { t.text });
                    let b = egui::Button::new(text).min_size(vec2(300.0, 42.0)).corner_radius(t.control_radius);
                    if primary { b.fill(t.accent) } else { b }
                };
                if let Some(code) = self.signin.code.clone() {
                    ui.label("Go to the page below and enter this code:");
                    ui.add_space(6.0);
                    ui.label(bold(&code.user_code).size(34.0).color(t.accent));
                    ui.add_space(8.0);
                    if ui.add(wide("Copy code and open the page", true)).clicked() {
                        ui.ctx().copy_text(code.user_code.clone());
                        desktop::open_url(&code.verification_uri);
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(&code.verification_uri).color(t.muted).size(13.0));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 160.0) / 2.0);
                        ui.spinner();
                        ui.label(RichText::new("Waiting for Microsoft…").color(t.muted));
                    });
                    ui.add_space(8.0);
                    if ui.button("Cancel").clicked() {
                        self.cancel_sign_in();
                    }
                } else if self.signin.busy {
                    ui.add_space(10.0);
                    ui.spinner();
                    ui.add_space(8.0);
                    ui.label("Finish signing in in your browser");
                    ui.label(RichText::new("This window carries on by itself when you're done.").color(t.muted).size(13.0));
                    ui.add_space(12.0);
                    if let Some(u) = self.signin.jace_url.clone() {
                        if ui.button("Open the sign-in page again").clicked() {
                            desktop::open_url(&u);
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.cancel_sign_in();
                    }
                } else {
                    if ui.add(wide("Sign in with Jace", true)).clicked() {
                        self.sign_in_jace();
                    }
                    ui.add_space(8.0);
                    if ui.add(wide("Sign in with Minecraft", false)).clicked() {
                        self.sign_in_minecraft();
                    }
                    ui.add_space(14.0);
                    ui.label(RichText::new("Signing in opens your browser. Your password never goes through this app.").color(t.muted).size(12.5));
                }
                if let Some(e) = &self.signin.error {
                    ui.add_space(10.0);
                    ui.label(RichText::new(e).color(t.red));
                }
                if self.adding_account && !self.accounts.accounts.is_empty() {
                    ui.add_space(10.0);
                    if ui.button("← Back to my account").clicked() {
                        self.cancel_add_account();
                    }
                }
            });
        });
    }

    // ---------------------------------------------------------------------------- layout

    fn main_screen(&mut self, ui: &mut egui::Ui, screen: Rect) {
        let mut t = self.theme.clone();
        let layout = t.layout.clone();
        // the layouts a theme can pick (globals.css html[data-layout]); narrow windows keep classic
        let wide_enough = screen.width() > 900.0;
        let layout = if wide_enough { layout.as_str() } else { "classic" };
        match layout {
            "compact" => {
                t.panel_gap = 4.0;
                t.rail_w = 58.0;
                t.side_w = 210.0;
                t.right_w = 220.0;
                t.panel_radius = 12.0;
            }
            "wide" => {
                t.panel_gap = 0.0;
                t.panel_radius = 0.0;
            }
            "cards" => {
                t.panel_gap = 18.0;
                t.panel_radius = 30.0;
            }
            _ => {}
        }
        let g = t.panel_gap;
        let area = if layout == "centered" {
            Rect::from_center_size(screen.center(), vec2((screen.width() - 48.0).min(1480.0), (screen.height() - 48.0).min(920.0)))
        } else {
            screen.shrink(g)
        };
        let has_right = match (&self.view, &self.open, &self.forum) {
            (_, _, Some(_)) => false,
            (View::Server(_), _, _) => true,
            (View::Home, Some(Target::Channel(c)), _) => self.groups.iter().any(|gr| gr.id == *c),
            _ => false,
        };
        let show_right = layout != "focus" && t.layout != "focus" && screen.width() > 980.0 && has_right;
        let side_w = if screen.width() < 700.0 { 200.0 } else { t.side_w };
        let right_w = t.right_w;
        // rail along the top or bottom (dock, top), or a column
        let horizontal_rail = matches!(layout, "dock" | "top");
        let rail_h = 64.0;
        let (rail, cols) = if horizontal_rail {
            let n = self.servers.len() as f32 + 2.0;
            let w = (n * 52.0 + 40.0).min(area.width());
            if layout == "dock" {
                let r = Rect::from_center_size(pos2(area.center().x, area.max.y - rail_h / 2.0), vec2(w, rail_h));
                (r, Rect::from_min_max(area.min, pos2(area.max.x, area.max.y - rail_h - g)))
            } else {
                let r = Rect::from_min_size(area.min, vec2(area.width(), rail_h));
                (r, Rect::from_min_max(pos2(area.min.x, area.min.y + rail_h + g), area.max))
            }
        } else {
            (Rect::NOTHING, area)
        };
        // the columns, left to right
        let mut order: Vec<(&str, f32)> = match layout {
            "mirror" => vec![("right", right_w), ("main", 0.0), ("side", side_w), ("rail", t.rail_w)],
            "members-left" => vec![("rail", t.rail_w), ("side", side_w), ("right", right_w), ("main", 0.0)],
            _ => vec![("rail", t.rail_w), ("side", side_w), ("main", 0.0), ("right", right_w)],
        };
        order.retain(|(k, _)| (*k != "rail" || !horizontal_rail) && (*k != "right" || show_right));
        let fixed: f32 = order.iter().map(|(_, w)| *w).sum::<f32>() + g * (order.len() as f32 - 1.0);
        let main_w = (cols.width() - fixed).max(200.0);
        let mut x = cols.min.x;
        let mut rects: std::collections::HashMap<&str, Rect> = std::collections::HashMap::new();
        for (k, w) in &order {
            let w = if *k == "main" { main_w } else { *w };
            rects.insert(k, Rect::from_min_size(pos2(x, cols.min.y), vec2(w, cols.height())));
            x += w + g;
        }
        let rail = rects.get("rail").copied().unwrap_or(rail);
        let side = rects["side"];
        let main = rects["main"];
        let right = rects.get("right").copied();

        glass(ui, &t, rail, false);
        if horizontal_rail {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rail.shrink2(vec2(14.0, 8.0))), |ui| self.rail(ui, true));
        } else {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rail.shrink2(vec2(0.0, 10.0))), |ui| self.rail(ui, false));
        }
        glass(ui, &t, side, false);
        ui.scope_builder(egui::UiBuilder::new().max_rect(side.shrink(8.0)), |ui| self.sidebar(ui, side.shrink(8.0)));
        glass(ui, &t, main, true);
        ui.scope_builder(egui::UiBuilder::new().max_rect(main), |ui| {
            ui.set_clip_rect(main);
            let top = self.update_banner(ui, main);
            let main = Rect::from_min_max(pos2(main.min.x, main.min.y + top), main.max);
            self.main_panel(ui, main)
        });
        if let Some(r) = right {
            glass(ui, &t, r, false);
            ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink(10.0)), |ui| self.members_panel(ui));
        }
        // dropped files go to the open chat
        let dropped: Vec<std::path::PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() {
            self.add_dropped(dropped);
        }
    }

    fn rail(&mut self, ui: &mut egui::Ui, horizontal: bool) {
        let t = self.theme.clone();
        let size = if t.rail_w < 64.0 { 40.0 } else { 48.0 };
        let body = |app: &mut App, ui: &mut egui::Ui| {
            // home: direct messages and group chats
            let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
            let home = app.view == View::Home;
            let round = t.rail_radius.min(size / 2.0);
            let radius = egui::lerp(round..=15.0, crate::motion::fade(ui.ctx(), resp.id.with("morph"), home || resp.hovered()));
            ui.painter().rect_filled(r, radius, if home { t.accent } else { t.glass_soft_fill() });
            if let Some((tex, _)) = app.images.get_bytes("app-icon", &std::sync::Arc::new(desktop::ICON_PNG.to_vec()), 128) {
                egui::Image::new((tex, vec2(size * 0.66, size * 0.66))).paint_at(ui, Rect::from_center_size(r.center(), vec2(size * 0.66, size * 0.66)));
            }
            let dm_unread: u32 = app.friends.friends.iter().chain(app.friends.jace.iter()).chain(app.friends.others.iter().flatten()).map(|p| p.unread.unwrap_or(0)).sum::<u32>()
                + app.groups.iter().map(|g| g.unread).sum::<u32>();
            if dm_unread > 0 {
                badge(ui, &t, r.right_bottom() - vec2(4.0, 4.0), dm_unread, "home");
            }
            if resp.on_hover_text("Direct messages").clicked() {
                app.view = View::Home;
                app.open = None;
                app.forum = None;
            }
            let (sep, _) = ui.allocate_exact_size(if horizontal { vec2(2.0, 32.0) } else { vec2(32.0, 2.0) }, Sense::hover());
            ui.painter().rect_filled(sep, 1.0, t.glass_line());
            let servers = app.servers.clone();
            let in_voice = app.calls.room_server();
            for s in &servers {
                let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
                let active = app.view == View::Server(s.id.clone());
                let round = t.rail_radius.min(size / 2.0);
                let radius = egui::lerp(round..=15.0, crate::motion::fade(ui.ctx(), resp.id.with("morph"), active || resp.hovered()));
                let mut drawn = false;
                if let Some(u) = s.icon_url.as_deref() {
                    if let Some((tex, _)) = app.images.get(u, 128) {
                        egui::Image::new((tex, r.size())).corner_radius(radius).paint_at(ui, r);
                        drawn = true;
                    }
                }
                if !drawn {
                    ui.painter().rect_filled(r, radius, if active { t.accent } else { t.glass_soft_fill() });
                    let ini: String = s.name.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect();
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, ini, FontId::proportional(size * 0.31), if active { t.on_accent } else { t.text });
                }
                // the pill: active / unread
                let pill = if active { 36.0 } else if resp.hovered() { 20.0 } else if s.unread > 0 { 10.0 } else { 0.0 };
                let pill = crate::motion::glide(ui.ctx(), resp.id.with("pill"), pill, crate::motion::NORMAL);
                if pill > 0.5 {
                    let pr = if horizontal {
                        Rect::from_min_size(pos2(r.center().x - pill / 2.0, ui.max_rect().max.y + 3.0), vec2(pill, 4.0))
                    } else if t.layout == "mirror" {
                        Rect::from_min_size(pos2(ui.max_rect().max.x - 3.0, r.center().y - pill / 2.0), vec2(5.0, pill))
                    } else {
                        Rect::from_min_size(pos2(ui.max_rect().min.x - 2.0, r.center().y - pill / 2.0), vec2(5.0, pill))
                    };
                    ui.painter().rect_filled(pr, 3.0, t.text);
                }
                if in_voice.as_deref() == Some(s.id.as_str()) {
                    ui.painter().circle_filled(r.right_top() + vec2(-6.0, 6.0), 7.0, t.panel);
                    ui.painter().text(r.right_top() + vec2(-6.0, 6.0), Align2::CENTER_CENTER, "🔊", FontId::proportional(9.0), t.accent);
                }
                if s.unread > 0 && !active {
                    badge(ui, &t, r.right_bottom() - vec2(4.0, 4.0), s.unread, ("srv", &s.id));
                }
                if resp.on_hover_text(&s.name).clicked() {
                    app.open_server(&s.id);
                }
            }
            let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
            ui.painter().rect(r, size / 2.0, Color32::TRANSPARENT, Stroke::new(1.0, t.glass_line()), egui::StrokeKind::Inside);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "+", FontId::proportional(22.0), t.accent);
            if resp.on_hover_text("Make or join a server").clicked() {
                app.modal = Some(crate::ui_more::Modal::NewServer { join: false, name: String::new(), code: String::new(), preview: None, busy: false });
            }
        };
        if horizontal {
            egui::ScrollArea::horizontal().id_salt("rail").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    body(self, ui)
                });
            });
        } else {
            egui::ScrollArea::vertical().id_salt("rail").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    body(self, ui)
                });
            });
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let t = self.theme.clone();
        let user_h = 56.0 + self.call_bar_height();
        let list = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y - user_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| match self.view.clone() {
            View::Home => self.home_list(ui),
            View::Server(id) => self.channel_list(ui, &id),
        });
        // the call or voice room you're in
        let cb = self.call_bar_height();
        if cb > 0.0 {
            let r = Rect::from_min_max(pos2(rect.min.x, rect.max.y - user_h + 4.0), pos2(rect.max.x, rect.max.y - 56.0 + 2.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| self.call_bar(ui, r));
        }
        // you: picture, name, status, settings
        let ur = Rect::from_min_max(pos2(rect.min.x, rect.max.y - 56.0 + 6.0), rect.max);
        ui.painter().rect_filled(ur, t.control_radius, alpha(t.deep, 0.35));
        let Some(me) = self.me.clone() else { return };
        let ar = Rect::from_min_size(ur.min + vec2(8.0, (ur.height() - 34.0) / 2.0), vec2(34.0, 34.0));
        let presence = if me.status == "invisible" { "offline" } else if me.status.is_empty() { "online" } else { me.status.as_str() };
        avatar_raw(ui, &mut self.images, &t, ar, me.shown_name(), me.avatar_url.as_deref(), &me.uuid, Some(presence));
        if ui.interact(ar, egui::Id::new("me-avatar"), Sense::click()).on_hover_text("Your profile").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.open_profile(&me.uuid);
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(ar.max.x + 8.0, ur.min.y + 6.0), ur.max - vec2(6.0, 4.0))), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold(me.shown_name()).size(t.font_size * 0.9));
                    let label = match me.status.as_str() {
                        "idle" => "Idle",
                        "dnd" => "Do Not Disturb",
                        "invisible" => "Invisible",
                        _ => "Online",
                    };
                    let r = ui.add(egui::Label::new(RichText::new(format!("{label} ▾")).size(t.font_size * 0.75).color(t.muted)).sense(Sense::click()));
                    egui::Popup::menu(&r).show(|ui| {
                        for (s, l) in [("online", "Online"), ("idle", "Idle"), ("dnd", "Do Not Disturb"), ("invisible", "Invisible")] {
                            if ui.button(l).clicked() {
                                self.set_status(s);
                                ui.close();
                            }
                        }
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("⚙").size(18.0)).frame(false)).on_hover_text("Settings").clicked() {
                        self.settings_open = true;
                    }
                });
            });
        });
    }

    fn home_list(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        let pending = self.friends.incoming.len() as u32;
        let (r, resp) = list_row(ui, &t, 40.0, self.open.is_none(), "friends-page");
        ui.painter().text(r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, "👥   Friends", FontId::proportional(t.font_size), t.text);
        if pending > 0 {
            badge(ui, &t, r.right_center() - vec2(18.0, 0.0), pending, "pending");
        }
        if resp.clicked() {
            self.open = None;
        }
        egui::ScrollArea::vertical().id_salt("home-list").auto_shrink(false).show(ui, |ui| {
            section_label(ui, &t, "Direct messages");
            let mut people: Vec<Person> = self.friends.jace.iter().cloned().collect();
            let mut rest: Vec<Person> = self.friends.friends.iter().chain(self.friends.others.iter().flatten()).cloned().collect();
            rest.sort_by(|a, b| {
                (b.unread.unwrap_or(0) > 0, b.presence() != "offline", a.shown_name().to_lowercase()).cmp(&(a.unread.unwrap_or(0) > 0, a.presence() != "offline", b.shown_name().to_lowercase()))
            });
            people.extend(rest);
            for p in people {
                let selected = self.open == Some(Target::Direct(p.uuid.clone()));
                let (r, resp) = list_row(ui, &t, 44.0, selected, ("dm", &p.uuid));
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let ar = Rect::from_min_size(r.min + vec2(8.0, 6.0), vec2(32.0, 32.0));
                avatar_raw(ui, &mut self.images, &t, ar, p.shown_name(), p.avatar_url.as_deref(), &p.uuid, Some(p.presence()));
                let unread = p.unread.unwrap_or(0);
                let name_col = if unread > 0 || selected { t.text } else { alpha(t.text, 0.85) };
                ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 14.0), Align2::LEFT_CENTER, p.shown_name(), FontId::proportional(t.font_size * 0.95), name_col);
                let act = if p.official == Some(true) { "Official bot".to_string() } else { p.short_activity() };
                ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 31.0), Align2::LEFT_CENTER, short(&act, 28), FontId::proportional(t.font_size * 0.72), t.muted);
                if unread > 0 {
                    badge(ui, &t, r.right_center() - vec2(18.0, 0.0), unread, ("dm", &p.uuid));
                }
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{}, {}{}", p.shown_name(), act, if unread > 0 { format!(", {unread} unread") } else { String::new() })));
                if resp.clicked() {
                    self.open_chat(Target::Direct(p.uuid.clone()));
                }
            }
            ui.horizontal(|ui| {
                section_label(ui, &t, "Group chats");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("+").size(16.0).color(t.muted)).frame(false)).on_hover_text("New group chat").clicked() {
                        self.modal = Some(crate::ui_more::Modal::NewGroup { name: String::new(), picked: Default::default() });
                    }
                });
            });
            for g in self.groups.clone() {
                let selected = self.open == Some(Target::Channel(g.id.clone()));
                let (r, resp) = list_row(ui, &t, 44.0, selected, ("grp", &g.id));
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let ar = Rect::from_min_size(r.min + vec2(8.0, 6.0), vec2(32.0, 32.0));
                avatar_raw(ui, &mut self.images, &t, ar, &g.name, g.icon_url.as_deref(), &g.id, None);
                ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 14.0), Align2::LEFT_CENTER, short(&g.name, 24), FontId::proportional(t.font_size * 0.95), t.text);
                ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 31.0), Align2::LEFT_CENTER, format!("{} members", g.members.len()), FontId::proportional(t.font_size * 0.72), t.muted);
                if g.unread > 0 {
                    badge(ui, &t, r.right_center() - vec2(18.0, 0.0), g.unread, ("grp", &g.id));
                }
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Group chat {}", g.name)));
                if resp.clicked() {
                    self.open_chat(Target::Channel(g.id.clone()));
                }
            }
        });
    }

    fn channel_list(&mut self, ui: &mut egui::Ui, sid: &str) {
        let t = self.theme.clone();
        let Some(d) = self.details.get(sid).cloned() else {
            let name = self.servers.iter().find(|s| s.id == sid).map(|s| s.name.clone()).unwrap_or_default();
            ui.label(bold(name).size(t.font_size * 1.05));
            ui.add_space(20.0);
            ui.spinner();
            return;
        };
        ui.add_space(4.0);
        let head = ui.add(egui::Label::new(bold(format!("{}  ▾", d.server.name)).size(t.font_size * 1.05)).sense(Sense::click()).truncate());
        let perms = d.perms.unwrap_or(0);
        let manage = d.owner || [perm::MANAGE_SERVER, perm::MANAGE_CHANNELS, perm::MANAGE_ROLES, perm::KICK, perm::BAN].iter().any(|p| perm::has(perms, *p));
        egui::Popup::menu(&head).show(|ui| {
            if perm::has(perms, perm::INVITE) && ui.button("👋  Invite people").clicked() {
                self.copy_invite(sid);
                ui.close();
            }
            if manage && ui.button("⚙  Server settings").clicked() {
                self.server_settings(sid, crate::ui_more::ServerTab::Overview);
                ui.close();
            }
            if (d.owner || perm::has(perms, perm::MANAGE_CHANNELS)) && ui.button("＋  Create channel").clicked() {
                self.server_settings(sid, crate::ui_more::ServerTab::Channels);
                ui.close();
            }
            if ui.button("👥  Members").clicked() {
                self.server_settings(sid, crate::ui_more::ServerTab::Members);
                ui.close();
            }
            let muted = self.me.as_ref().is_some_and(|m| m.settings.muted.iter().flatten().any(|x| x == sid));
            if ui.button(if muted { "🔔  Unmute server" } else { "🔕  Mute server" }).clicked() {
                self.toggle_mute(sid);
                ui.close();
            }
            if !d.owner && ui.button(RichText::new("🚪  Leave server").color(t.red)).clicked() {
                self.leave_server(sid);
                ui.close();
            }
        });
        ui.add_space(4.0);
        let sep = ui.available_rect_before_wrap();
        ui.painter().line_segment([pos2(sep.min.x, sep.min.y), pos2(sep.max.x, sep.min.y)], Stroke::new(1.0, t.glass_line()));
        let mut top: Vec<&Channel> = d.channels.iter().filter(|c| c.parent_id.is_none() && c.kind() != "category").collect();
        top.sort_by_key(|c| c.position.unwrap_or(0));
        let mut cats: Vec<&Channel> = d.channels.iter().filter(|c| c.kind() == "category").collect();
        cats.sort_by_key(|c| c.position.unwrap_or(0));
        let mut clicked: Option<Channel> = None;
        egui::ScrollArea::vertical().id_salt(("chans", sid)).auto_shrink(false).show(ui, |ui| {
            ui.add_space(6.0);
            let forum = self.forum.clone();
            let in_room = self.calls.room_channel();
            let speaking = self.calls.speaking_set();
            let images = &mut self.images;
            let mut row = |ui: &mut egui::Ui, c: &Channel, clicked: &mut Option<Channel>, open: &Option<Target>| {
                let selected = *open == Some(Target::Channel(c.id.clone())) || forum.as_deref() == Some(c.id.as_str()) || (c.is_voice() && in_room.as_deref() == Some(c.id.as_str()));
                let (r, resp) = list_row(ui, &t, 32.0, selected, ("ch", &c.id));
                let icon = match c.kind() {
                    "announcement" => "📢",
                    "voice" | "stage" => "🔊",
                    "forum" | "media" => "💬",
                    _ => "#",
                };
                let unread = c.unread.unwrap_or(0);
                let col = if selected || unread > 0 { t.text } else { t.muted };
                ui.painter().text(r.left_center() + vec2(12.0, 0.0), Align2::CENTER_CENTER, icon, FontId::proportional(t.font_size * 0.95), t.muted);
                let name = ui.painter().layout_no_wrap(short(&c.name, 26), FontId::proportional(t.font_size * 0.92), col);
                let at = pos2(r.min.x + 26.0, r.center().y - name.size().y / 2.0);
                if unread > 0 {
                    ui.painter().galley(at + vec2(0.4, 0.0), name.clone(), col);
                }
                ui.painter().galley(at, name, col);
                if unread > 0 && !selected {
                    badge(ui, &t, r.right_center() - vec2(18.0, 0.0), unread, ("ch", &c.id));
                }
                let resp = if c.is_voice() { resp.on_hover_text("Voice channel - click to join") } else { resp };
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} channel {}", c.kind(), c.name)));
                if resp.clicked() {
                    *clicked = Some(c.clone());
                }
                // who's in a voice channel
                if c.is_voice() {
                    for v in d.voice.iter().filter(|v| v.channel_id == c.id) {
                        let (vr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                        let ar = Rect::from_min_size(vr.min + vec2(26.0, 3.0), vec2(20.0, 20.0));
                        let speaking = speaking.contains(&v.uuid);
                        if speaking {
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
            let open = self.open.clone();
            for c in &top {
                row(ui, c, &mut clicked, &open);
            }
            for cat in &cats {
                ui.add_space(6.0);
                ui.label(bold(cat.name.to_uppercase()).size(t.font_size * 0.7).color(t.muted));
                let mut kids: Vec<&Channel> = d.channels.iter().filter(|c| c.parent_id.as_deref() == Some(&cat.id)).collect();
                kids.sort_by_key(|c| c.position.unwrap_or(0));
                for c in kids {
                    row(ui, c, &mut clicked, &open);
                }
            }
        });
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
        let _ = first_text_channel;
    }

    fn members_panel(&mut self, ui: &mut egui::Ui) {
        let t = self.theme.clone();
        let members: Vec<Person> = match (&self.view, &self.open) {
            (View::Server(sid), _) => self.details.get(sid).map(|d| d.members.clone()).unwrap_or_default(),
            (View::Home, Some(Target::Channel(c))) => self.groups.iter().find(|g| g.id == *c).map(|g| g.members.clone()).unwrap_or_default(),
            _ => vec![],
        };
        let (mut online, mut offline): (Vec<Person>, Vec<Person>) = members.into_iter().partition(|p| p.presence() != "offline");
        online.sort_by_key(|p| p.shown_name().to_lowercase());
        offline.sort_by_key(|p| p.shown_name().to_lowercase());
        egui::ScrollArea::vertical().id_salt("members").auto_shrink(false).show(ui, |ui| {
            for (label, list) in [("Online", online), ("Offline", offline)] {
                if list.is_empty() {
                    continue;
                }
                section_label(ui, &t, &format!("{label} — {}", list.len()));
                for p in list {
                    let (r, resp) = list_row(ui, &t, 40.0, false, ("mem", &p.uuid));
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let ar = Rect::from_min_size(r.min + vec2(6.0, 4.0), vec2(32.0, 32.0));
                    avatar_raw(ui, &mut self.images, &t, ar, p.shown_name(), p.avatar_url.as_deref(), &p.uuid, Some(p.presence()));
                    let col = self.role_color_for(&p).unwrap_or(if p.presence() == "offline" { t.muted } else { t.text });
                    ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 13.0), Align2::LEFT_CENTER, short(p.shown_name(), 22), FontId::proportional(t.font_size * 0.9), col);
                    let sub = if p.is_bot == Some(true) { "Bot".to_string() } else { p.short_activity() };
                    ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 29.0), Align2::LEFT_CENTER, short(&sub, 26), FontId::proportional(t.font_size * 0.7), t.muted);
                    if resp.on_hover_text("Profile").clicked() {
                        self.open_profile(&p.uuid);
                    }
                }
            }
        });
    }

    fn role_color_for(&self, p: &Person) -> Option<Color32> {
        let View::Server(sid) = &self.view else { return None };
        let d = self.details.get(sid)?;
        let mine = p.roles.as_ref()?;
        let mut roles: Vec<&Role> = d.roles.iter().filter(|r| mine.contains(&r.id) && r.color.is_some()).collect();
        roles.sort_by_key(|r| -r.position);
        roles.first().and_then(|r| crate::theme::hex(r.color.as_deref()?))
    }

    // ------------------------------------------------------------------------ main panel

    fn main_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let t = self.theme.clone();
        // switching chat, channel, forum or page: what comes fades in (and rises 6 px)
        let now_showing = format!("{:?}|{:?}|{:?}", self.view, self.open, self.forum);
        if self.switched.0 != now_showing {
            let first = self.switched.0.is_empty();
            self.switched = (now_showing, if first { f64::MIN } else { ui.ctx().input(|i| i.time) });
        }
        let p = if self.switched.1 == f64::MIN { 1.0 } else { crate::motion::since(ui.ctx(), self.switched.1, crate::motion::NORMAL) };
        if p < 1.0 {
            ui.multiply_opacity(0.35 + 0.65 * p);
            let rect = rect.translate(vec2(0.0, (1.0 - p) * 6.0));
            return self.main_panel_inner(ui, rect, &t);
        }
        self.main_panel_inner(ui, rect, &t)
    }

    fn main_panel_inner(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        let t = t.clone();
        // a server you just joined: its questions and rules first
        if let View::Server(sid) = self.view.clone() {
            if self.details.get(&sid).is_some_and(|d| d.onboarded == Some(false)) {
                self.onboarding_view(ui, rect, &sid);
                return;
            }
        }
        // the call or voice room on top, when it has something to show (people, screens)
        let stage_h = self.call_stage_height(rect);
        let rect = if stage_h > 0.0 {
            let stage = Rect::from_min_size(rect.min, vec2(rect.width(), stage_h));
            ui.scope_builder(egui::UiBuilder::new().max_rect(stage), |ui| self.call_stage(ui, stage));
            Rect::from_min_max(pos2(rect.min.x, rect.min.y + stage_h), rect.max)
        } else {
            rect
        };
        if let Some(f) = self.forum.clone() {
            self.forum_view(ui, rect, &f);
            return;
        }
        let Some(target) = self.open.clone() else {
            if self.view == View::Home {
                self.friends_page(ui, rect);
            } else {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Pick a channel", FontId::proportional(t.font_size), t.muted);
            }
            return;
        };
        let head_h = 54.0;
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), head_h));
        ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, t.glass_line()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(head.shrink2(vec2(18.0, 8.0))), |ui| {
            ui.horizontal_centered(|ui| match &target {
                Target::Direct(u) => {
                    let p = self.people.get(u).cloned().unwrap_or_default();
                    let (ar, ar_resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    avatar_raw(ui, &mut self.images, &t, ar, p.shown_name(), p.avatar_url.as_deref(), u, Some(p.presence()));
                    let name = ui.add(egui::Label::new(bold(p.shown_name()).size(t.font_size * 1.05)).sense(Sense::click()));
                    if ar_resp.clicked() || name.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.open_profile(u);
                    }
                    ui.label(RichText::new(p.short_activity()).color(t.muted).size(t.font_size * 0.8));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if p.is_bot != Some(true) && self.friends.friends.iter().any(|f| f.uuid == *u) {
                            let busy = self.calls.dm_peer().is_some();
                            if ui.add_enabled(!busy, egui::Button::new("📞  Call")).on_hover_text("Voice call").clicked() {
                                self.start_call(u);
                            }
                        }
                    });
                }
                Target::Channel(c) => {
                    if let Some(g) = self.groups.iter().find(|g| g.id == *c).cloned() {
                        let (ir, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                        avatar_raw(ui, &mut self.images, &t, ir, &g.name, g.icon_url.as_deref(), &g.id, None);
                        ui.label(bold(&g.name).size(t.font_size * 1.05));
                        ui.label(RichText::new(format!("{} members", g.members.len())).color(t.muted).size(t.font_size * 0.8));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("⚙").on_hover_text("Group settings").clicked() {
                                self.modal = Some(crate::ui_more::Modal::GroupSettings { id: g.id.clone(), name: g.name.clone(), add: Default::default() });
                            }
                            if ui.button("📌").on_hover_text("Pinned messages").clicked() {
                                self.show_pins(&g.id);
                            }
                            let here = self.calls.room_channel().as_deref() == Some(g.id.as_str());
                            if !here && ui.button("📞  Call").on_hover_text("Start or join the group call").clicked() {
                                self.join_room(&g.id, None, &g.name);
                            }
                        });
                    } else if let Some((forum, title)) = self.posts.get(c).cloned() {
                        // a forum post: back to its forum
                        if ui.button("←").on_hover_text("Back to the forum").clicked() {
                            self.open_forum(&forum);
                        }
                        ui.label(RichText::new("💬").size(t.font_size));
                        ui.label(bold(short(&title, 60)).size(t.font_size * 1.05));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("📌").on_hover_text("Pinned messages").clicked() {
                                self.show_pins(c);
                            }
                        });
                    } else {
                        let ch = self.details.values().flat_map(|d| d.channels.iter()).find(|ch| ch.id == *c).cloned();
                        if let Some(ch) = ch {
                            ui.label(RichText::new(if ch.kind() == "announcement" { "📢" } else { "#" }).color(t.muted).size(t.font_size * 1.2));
                            ui.label(bold(&ch.name).size(t.font_size * 1.05));
                            if let Some(topic) = ch.topic.as_deref().filter(|s| !s.is_empty()) {
                                ui.label(RichText::new(short(topic, 80)).color(t.muted).size(t.font_size * 0.8)).on_hover_text(topic);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("📌").on_hover_text("Pinned messages").clicked() {
                                self.show_pins(c);
                            }
                        });
                    }
                }
            });
        });
        let body = Rect::from_min_max(pos2(rect.min.x, head.max.y), rect.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| self.chat_view(ui, &target));
    }

    fn friends_page(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let t = self.theme.clone();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(20.0)), |ui| {
            ui.horizontal(|ui| {
                ui.label(bold("Friends").size(t.font_size * 1.2));
                ui.add_space(12.0);
                for (tab, label) in [(FriendsTab::Online, "Online"), (FriendsTab::All, "All"), (FriendsTab::Pending, "Pending"), (FriendsTab::Add, "Add friend")] {
                    let n = if tab == FriendsTab::Pending { self.friends.incoming.len() } else { 0 };
                    let text = if n > 0 { format!("{label} ({n})") } else { label.to_string() };
                    let on = self.tab == tab;
                    let b = egui::Button::new(if on { bold(text).color(t.on_accent) } else { RichText::new(text) }).fill(if on { t.accent } else { Color32::TRANSPARENT });
                    if ui.add(b).clicked() {
                        self.tab = tab;
                    }
                }
            });
            ui.add_space(12.0);
            if self.tab == FriendsTab::Add {
                ui.label("Add a friend by their Minecraft name, @handle or Jace name.");
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.add_friend).hint_text("Name or @handle").desired_width(280.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.add(egui::Button::new(bold("Send request").color(t.on_accent)).fill(t.accent)).clicked() || enter {
                        self.add_friend_now();
                    }
                });
                return;
            }
            let list: Vec<(Person, &str)> = match self.tab {
                FriendsTab::Online => self.friends.friends.iter().filter(|p| p.presence() != "offline").map(|p| (p.clone(), "friend")).collect(),
                FriendsTab::All => self.friends.friends.iter().map(|p| (p.clone(), "friend")).collect(),
                _ => self.friends.incoming.iter().map(|p| (p.clone(), "in")).chain(self.friends.outgoing.iter().map(|p| (p.clone(), "out"))).collect(),
            };
            if list.is_empty() {
                ui.add_space(30.0);
                ui.label(RichText::new(match self.tab {
                    FriendsTab::Online => "No friends online right now.",
                    FriendsTab::Pending => "No friend requests.",
                    _ => "No friends yet - add some!",
                }).color(t.muted));
            }
            egui::ScrollArea::vertical().id_salt(("friends", self.tab as u8)).auto_shrink(false).show(ui, |ui| {
                for (p, kind) in list {
                    let (r, resp) = list_row(ui, &t, 56.0, false, ("fr", &p.uuid, kind));
                    let ar = Rect::from_min_size(r.min + vec2(10.0, 8.0), vec2(40.0, 40.0));
                    avatar_raw(ui, &mut self.images, &t, ar, p.shown_name(), p.avatar_url.as_deref(), &p.uuid, Some(p.presence()));
                    ui.painter().text(pos2(ar.max.x + 12.0, r.min.y + 19.0), Align2::LEFT_CENTER, p.shown_name(), FontId::proportional(t.font_size), t.text);
                    let sub = match kind {
                        "in" => "Wants to be your friend".to_string(),
                        "out" => "Request sent".to_string(),
                        _ => p.short_activity(),
                    };
                    ui.painter().text(pos2(ar.max.x + 12.0, r.min.y + 38.0), Align2::LEFT_CENTER, sub, FontId::proportional(t.font_size * 0.78), t.muted);
                    let br = Rect::from_min_max(pos2(r.max.x - 220.0, r.min.y + 12.0), r.max - vec2(10.0, 12.0));
                    let uuid = p.uuid.clone();
                    let mut open = false;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(br).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| match kind {
                        "in" => {
                            if ui.button("Decline").clicked() {
                                let u = uuid.clone();
                                self.friend_action(move |api| api.respond_friend(&u, false));
                            }
                            if ui.add(egui::Button::new(bold("Accept").color(t.on_accent)).fill(t.accent)).clicked() {
                                let u = uuid.clone();
                                self.friend_action(move |api| api.respond_friend(&u, true));
                            }
                        }
                        "out" => {
                            if ui.button("Cancel").clicked() {
                                let u = uuid.clone();
                                self.friend_action(move |api| api.remove_friend(&u));
                            }
                        }
                        _ => {
                            if ui.button("💬  Message").clicked() {
                                open = true;
                            }
                        }
                    });
                    if (resp.double_clicked() && kind == "friend") || open {
                        self.open_chat(Target::Direct(uuid));
                    }
                }
            });
        });
    }

    // ---------------------------------------------------------------- settings, overlays

    fn overlays(&mut self, ui: &mut egui::Ui, screen: Rect) {
        let t = self.theme.clone();
        let ctx = ui.ctx().clone();
        if let Some(url) = self.lightbox.clone() {
            crate::motion::grow_modal(&ctx, egui::Id::new("lightbox"));
            let modal = egui::Modal::new(egui::Id::new("lightbox")).backdrop_color(Color32::from_black_alpha(200)).frame(egui::Frame::NONE).show(&ctx, |ui| {
                let max = screen.size() - vec2(80.0, 120.0);
                match self.images.get(&url, 2048) {
                    Some((tex, size)) => {
                        let s = (max.x / size.x).min(max.y / size.y).min(1.0);
                        ui.add(egui::Image::new((tex, size * s)).corner_radius(10.0));
                    }
                    None => {
                        ui.allocate_ui(vec2(200.0, 120.0), |ui| ui.spinner());
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("Open in browser").clicked() {
                        desktop::open_url(&url);
                    }
                    if ui.button("Close").clicked() {
                        ui.close();
                    }
                });
            });
            if modal.should_close() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.lightbox = None;
            }
        }
        if self.settings_open {
            let mut switch_to: Option<String> = None;
            let mut remove: Option<String> = None;
            crate::motion::grow_modal(&ctx, egui::Id::new("settings"));
            let modal = egui::Modal::new(egui::Id::new("settings")).show(&ctx, |ui| {
                ui.set_width(460.0);
                ui.label(bold("Settings").size(t.font_size * 1.3));
                egui::ScrollArea::vertical().max_height(screen.height() - 160.0).show(ui, |ui| {
                    ui.add_space(8.0);
                    ui.label(bold("Accounts").color(t.muted).size(t.font_size * 0.8));
                    let me = self.me_uuid();
                    for a in self.accounts.accounts.clone() {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                            avatar_raw(ui, &mut self.images, &t, r, &a.name, a.avatar_url.as_deref(), &a.uuid, None);
                            ui.label(if a.uuid == me { bold(&a.name) } else { RichText::new(&a.name) });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if a.uuid == me {
                                    ui.label(RichText::new("in use").color(t.muted).size(12.0));
                                } else {
                                    if ui.small_button("Sign out").clicked() {
                                        remove = Some(a.uuid.clone());
                                    }
                                    if ui.small_button("Switch").clicked() {
                                        switch_to = Some(a.uuid.clone());
                                    }
                                }
                            });
                        });
                    }
                    ui.horizontal(|ui| {
                        if ui.button("＋ Add an account").clicked() {
                            self.add_account();
                        }
                        if ui.button("Edit my profile").clicked() {
                            self.settings_open = false;
                            self.edit_profile();
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(bold("Appearance").color(t.muted).size(t.font_size * 0.8));
                    let before = self.prefs.clone();
                    egui::ComboBox::from_label("Theme")
                        .selected_text(match self.prefs.appearance.as_str() {
                            "glass" => "Glass (dark)",
                            "light" => "Light",
                            "dark" => "Dark",
                            _ => "My Jace Social theme",
                        })
                        .show_ui(ui, |ui| {
                            for (v, l) in [("account", "My Jace Social theme"), ("glass", "Glass (dark)"), ("light", "Light"), ("dark", "Dark")] {
                                ui.selectable_value(&mut self.prefs.appearance, v.to_string(), l);
                            }
                        });
                    ui.add(egui::Slider::new(&mut self.prefs.zoom, 0.7..=1.6).text("Zoom").step_by(0.05));
                    let motion_label = |m: &str| match m {
                        "on" => "On",
                        "off" => "Off",
                        _ => "Follow my account and computer",
                    };
                    egui::ComboBox::from_label("Animations").selected_text(motion_label(&self.prefs.motion)).show_ui(ui, |ui| {
                        for m in ["", "on", "off"] {
                            ui.selectable_value(&mut self.prefs.motion, m.to_string(), motion_label(m));
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(bold("Voice").color(t.muted).size(t.font_size * 0.8));
                    let (mics, outs) = self.calls.devices();
                    egui::ComboBox::from_label("Microphone")
                        .selected_text(if self.prefs.mic.is_empty() { "Default".to_string() } else { short(&self.prefs.mic, 36) })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.prefs.mic, String::new(), "Default");
                            for d in mics {
                                ui.selectable_value(&mut self.prefs.mic, d.clone(), d);
                            }
                        });
                    egui::ComboBox::from_label("Speakers")
                        .selected_text(if self.prefs.speakers.is_empty() { "Default".to_string() } else { short(&self.prefs.speakers, 36) })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.prefs.speakers, String::new(), "Default");
                            for d in outs {
                                ui.selectable_value(&mut self.prefs.speakers, d.clone(), d);
                            }
                        });
                    ui.add_space(8.0);
                    ui.label(bold("This computer").color(t.muted).size(t.font_size * 0.8));
                    let mut sal = self.start_at_login;
                    if ui.checkbox(&mut sal, "Start Jace Social when I sign in to my computer").changed() {
                        self.set_start_at_login(sal);
                    }
                    ui.checkbox(&mut self.prefs.close_to_tray, "Closing the window keeps Jace Social running in the tray");
                    ui.checkbox(&mut self.prefs.notifications, "Show notifications for new messages");
                    ui.label(RichText::new("Your account's notification settings (mentions only, muted chats, Do Not Disturb) apply too.").color(t.muted).size(12.0));
                    ui.checkbox(&mut self.prefs.check_updates, "Look for updates");
                    ui.horizontal(|ui| {
                        if ui.button("Check for updates now").clicked() {
                            self.check_for_update(true);
                        }
                        if self.update.is_some() && ui.button("Update and restart").clicked() {
                            self.apply_update();
                        }
                    });
                    if cfg!(any(target_os = "linux", windows)) {
                        let r = ui.button("Open invite links in this app").on_hover_text("jacesocial:// links from invite pages (\"Open in the desktop app\") open here");
                        if r.clicked() {
                            self.register_links(true);
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(bold("Account").color(t.muted).size(t.font_size * 0.8));
                    if let Some(me) = &self.me {
                        let handle = me.handle.as_deref().map(|h| format!(" (@{h})")).unwrap_or_default();
                        ui.label(format!("Signed in as {}{handle}", me.shown_name()));
                    }
                    ui.horizontal(|ui| {
                        if ui.button("More settings (website)").on_hover_text("Privacy, sounds, connections, bots, the Theme Store…").clicked() {
                            desktop::open_url(&format!("{}/app", site()));
                        }
                        if ui.add(egui::Button::new(RichText::new("Sign out").color(t.red))).clicked() {
                            self.sign_out();
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Jace Social for desktop (native) {}", env!("CARGO_PKG_VERSION"))).color(t.muted).size(12.0));
                    if before.appearance != self.prefs.appearance
                        || before.zoom != self.prefs.zoom
                        || before.close_to_tray != self.prefs.close_to_tray
                        || before.notifications != self.prefs.notifications
                        || before.check_updates != self.prefs.check_updates
                        || before.mic != self.prefs.mic
                        || before.speakers != self.prefs.speakers
                        || before.motion != self.prefs.motion
                    {
                        self.prefs.save();
                        if before.mic != self.prefs.mic || before.speakers != self.prefs.speakers {
                            self.calls.set_devices(&self.prefs.mic, &self.prefs.speakers);
                        }
                    }
                });
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.add(egui::Button::new(bold("Done").color(t.on_accent)).fill(t.accent)).clicked() {
                        ui.close();
                    }
                });
            });
            if modal.should_close() {
                self.settings_open = false;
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
        self.more_overlays(ui);
        if let Some((msg, at)) = &self.toast {
            // rises and fades in, fades out at the end (4 s)
            let age = at.elapsed().as_secs_f32();
            let k = if crate::motion::on(&ctx) {
                let k = egui::emath::easing::cubic_out((age / crate::motion::NORMAL).min(1.0)).min(((4.0 - age) / 0.25).clamp(0.0, 1.0));
                if k < 1.0 {
                    ctx.request_repaint();
                }
                k
            } else {
                1.0
            };
            let g = ui.painter().layout(msg.clone(), FontId::proportional(14.0), t.text.gamma_multiply(k), 420.0);
            let r = Rect::from_center_size(pos2(screen.center().x, screen.max.y - 90.0 + (1.0 - k) * 14.0), g.size() + vec2(28.0, 18.0));
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("toast")));
            p.rect(r, 12.0, t.panel2.gamma_multiply(k), Stroke::new(1.0, t.glass_line().gamma_multiply(k)), egui::StrokeKind::Inside);
            p.galley(r.center() - g.size() / 2.0, g, t.text.gamma_multiply(k));
        }
    }
}

pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

#[allow(dead_code)]
fn _unused(_: Vec2) {}
