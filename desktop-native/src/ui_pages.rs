//! The website's other pages, in the main panel: Discover (servers, bots, apps - server/components/
//! Discover.tsx) with the Theme Store (Themes.tsx), Find people (FindPeople.tsx), Poly+ (PolyPlus.tsx),
//! and for Jace staff Reports (Moderation.tsx), Appeals (Appeals.tsx) and Broadcast (JaceBot.tsx).

use crate::api::enc;
use crate::app::{App, Page};
use crate::fonts::bold;
use crate::theme::{Theme, alpha, hex};
use crate::ui::{avatar_raw, short};
use crate::ui_settings::{card, danger, primary, small};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};
use std::collections::HashMap;

/// What a page loaded and what you typed into it (kept while you're on it).
#[derive(Default)]
pub struct PageState {
    /// the request the data is for (a new one loads again)
    pub asked: String,
    pub data: Option<Value>,
    pub q: String,
    pub tag: String,
    pub sort: String,
    pub tab: String,
    /// an open thing inside the page (an appeal, a Poly+ chat)
    pub open: Option<String>,
    pub sub: Option<Value>,
    pub text: String,
    pub busy: String,
    /// "Add to server": (bot or app, id, name)
    pub pick: Option<(String, String, String)>,
    /// the Theme editor: a draft (id?, name, description, base, vars, css, published)
    pub draft: Option<ThemeDraft>,
}

#[derive(Clone, Default)]
pub struct ThemeDraft {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub base: String,
    pub vars: HashMap<String, String>,
    pub css: String,
    pub published: bool,
    pub group: String,
}

/// The variables a theme can change (server/lib/themeVars.ts THEME_VARS): (key, label, group, kind)
/// kind: "c" colour, "n:min:max:unit" number, "layout", "font".
const THEME_VARS: &[(&str, &str, &str, &str)] = &[
    ("--bg", "Background", "Colours", "c"),
    ("--bg2", "Sidebar", "Colours", "c"),
    ("--panel", "Panels", "Colours", "c"),
    ("--panel2", "Raised panels", "Colours", "c"),
    ("--deep", "Behind everything", "Colours", "c"),
    ("--line", "Lines", "Colours", "c"),
    ("--text", "Text", "Colours", "c"),
    ("--muted", "Quiet text", "Colours", "c"),
    ("--green", "Accent", "Colours", "c"),
    ("--accent-hover", "Accent (hover)", "Colours", "c"),
    ("--on-accent", "Text on accent", "Colours", "c"),
    ("--red", "Danger", "Colours", "c"),
    ("--yellow", "Mentions", "Colours", "c"),
    ("--purple", "Purple", "Colours", "c"),
    ("--blue", "Blue", "Colours", "c"),
    ("--btn", "Buttons", "Colours", "c"),
    ("--glassiness", "How glassy (0% solid - 100% all glass)", "Glass", "n:0:100:%"),
    ("--glass-alpha", "Panel solidness", "Glass", "n:0:100:%"),
    ("--glass-strong-alpha", "Chat panel solidness", "Glass", "n:0:100:%"),
    ("--glass-soft-alpha", "Buttons and cards solidness", "Glass", "n:0:100:%"),
    ("--glow-a-color", "Glow 1", "Glows", "c"),
    ("--glow-b-color", "Glow 2", "Glows", "c"),
    ("--glow-c-color", "Glow 3", "Glows", "c"),
    ("--glow-strength", "Glow strength", "Glows", "n:0:250:%"),
    ("--panel-radius", "Panel corners", "Shapes", "n:0:40:px"),
    ("--panel-gap", "Space between panels", "Shapes", "n:0:32:px"),
    ("--radius", "Card corners", "Shapes", "n:0:32:px"),
    ("--control-radius", "Button and box corners", "Shapes", "n:0:24:px"),
    ("--rail-item-radius", "Server icon corners", "Shapes", "n:0:24:px"),
    ("--font", "Font", "Text", "font"),
    ("--font-size", "Text size", "Text", "n:11:22:px"),
    ("--msg-gap", "Space between messages", "Text", "n:0:16:px"),
    ("--layout", "Layout", "Layout", "layout"),
    ("--rail-w", "Server list width", "Layout", "n:56:120:px"),
    ("--side-w", "Sidebar width", "Layout", "n:180:420:px"),
    ("--right-w", "Member list width", "Layout", "n:180:420:px"),
];

const LAYOUTS: &[(&str, &str)] = &[
    ("classic", "Classic"),
    ("mirror", "Mirror (sidebar on the right)"),
    ("dock", "Dock (servers along the bottom)"),
    ("top", "Top bar (servers along the top)"),
    ("focus", "Focus (no member list)"),
    ("members-left", "Members on the left"),
    ("compact", "Compact (small and tight)"),
    ("wide", "Edge to edge (no gaps)"),
    ("cards", "Cards (roomy)"),
    ("centered", "Centered"),
];

const FONTS: &[(&str, &str)] = &[
    ("Inter, \"Segoe UI\", system-ui, -apple-system, sans-serif", "Inter"),
    ("system-ui, -apple-system, \"Segoe UI\", sans-serif", "System"),
    ("\"Nunito\", \"Varela Round\", \"Segoe UI\", system-ui, sans-serif", "Rounded (Nunito)"),
    ("ui-monospace, \"Cascadia Code\", Menlo, monospace", "Monospace"),
    ("\"Comic Neue\", cursive", "Comic"),
    ("\"Poppins\", system-ui, sans-serif", "Poppins"),
    ("\"Outfit\", system-ui, sans-serif", "Outfit"),
    ("\"Space Grotesk\", system-ui, sans-serif", "Space Grotesk"),
    ("\"Manrope\", system-ui, sans-serif", "Manrope"),
    ("\"Lexend\", system-ui, sans-serif", "Lexend (easy to read)"),
    ("\"DM Sans\", system-ui, sans-serif", "DM Sans"),
    ("\"Rubik\", system-ui, sans-serif", "Rubik"),
    ("\"IBM Plex Sans\", system-ui, sans-serif", "IBM Plex Sans"),
    ("\"Atkinson Hyperlegible\", system-ui, sans-serif", "Atkinson Hyperlegible"),
    ("\"Quicksand\", system-ui, sans-serif", "Quicksand"),
    ("\"Comfortaa\", system-ui, sans-serif", "Comfortaa"),
    ("\"Fredoka\", system-ui, sans-serif", "Fredoka"),
    ("\"Lora\", Georgia, serif", "Lora"),
    ("\"Merriweather\", Georgia, serif", "Merriweather"),
    ("\"Playfair Display\", Georgia, serif", "Playfair Display"),
    ("\"JetBrains Mono\", ui-monospace, monospace", "JetBrains Mono"),
    ("\"Fira Code\", ui-monospace, monospace", "Fira Code"),
];

const DISCOVER_TABS: &[(&str, &str, &str, &str)] = &[
    ("servers", "🏰", "Servers", "Communities to join - Minecraft groups, friends, art, gaming and more."),
    ("bots", "🤖", "Bots", "Add helpers, games and tools to your server."),
    ("apps", "🧩", "Apps", "Plug Minecraft and more into your server."),
    ("themes", "✨", "Themes", "Themes people made - use one, try it on, or remix it into your own."),
];

/// The page's top bar (globals.css .main-head): a title, a quieter line, things on the right.
fn page_head(ui: &mut egui::Ui, t: &Theme, rect: Rect, title: &str, topic: &str) -> Rect {
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 54.0));
    ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, t.glass_line()));
    let g = crate::fonts::bold_galley(ui.painter(), title.to_string(), t.font_size * 1.05, t.text);
    let x = head.min.x + 18.0;
    let w = g.size().x;
    ui.painter().galley(pos2(x, head.center().y - g.size().y / 2.0), g, t.text);
    ui.painter().text(pos2(x + w + 12.0, head.center().y), Align2::LEFT_CENTER, topic, FontId::proportional(t.font_size * 0.9), t.muted);
    Rect::from_min_max(pos2(rect.min.x, head.max.y), rect.max)
}

fn chip(ui: &mut egui::Ui, t: &Theme, text: &str, on: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(t.font_size * 0.84), t.text);
    let (r, resp) = ui.allocate_exact_size(g.size() + vec2(20.0, 8.0), Sense::click());
    let hov = crate::motion::fade(ui.ctx(), resp.id, resp.hovered());
    let fill = if on { alpha(t.accent, 0.16) } else { alpha(t.panel2, 0.8 + 0.2 * hov) };
    ui.painter().rect_filled(r, 99.0, fill);
    if on {
        ui.painter().rect_stroke(r, 99.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    ui.painter().galley(r.center() - g.size() / 2.0, g, t.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn tag_chip(ui: &mut egui::Ui, t: &Theme, text: &str) {
    egui::Frame::new().fill(alpha(t.panel2, 0.9)).corner_radius(99.0).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
        ui.label(RichText::new(text).size(t.font_size * 0.78));
    });
}

impl App {
    /// Show a page (the sidebar stays on your chats).
    pub fn go_page(&mut self, p: Page) {
        self.view = crate::app::View::Home;
        self.open = None;
        self.forum = None;
        if self.page.as_ref() != Some(&p) {
            self.page_state = PageState::default();
            if let Page::Discover(tab) = &p {
                self.page_state.tab = tab.clone();
            }
        }
        self.page = Some(p);
    }

    /// Load `path` for the page once (again when `path` changes).
    fn page_load(&mut self, path: String) {
        if self.page_state.asked == path {
            return;
        }
        self.page_state.asked = path.clone();
        self.page_state.data = None;
        let want = path.clone();
        self.spawn(move |api| {
            let r = api.call("GET", &path, None);
            let after: crate::app::After = Box::new(move |app, _| {
                if app.page_state.asked == want {
                    match r {
                        Ok(v) => app.page_state.data = Some(v),
                        Err(e) => {
                            app.page_state.data = Some(json!({}));
                            if e.status != 404 {
                                app.toast(&e.message);
                            }
                        }
                    }
                }
            });
            Some(crate::app::Msg::Acted(Ok(Value::Null), Some(after)))
        });
    }

    fn page_reload(&mut self) {
        self.page_state.asked.clear();
    }

    pub fn page_view(&mut self, ui: &mut egui::Ui, rect: Rect, p: Page) {
        let t = self.theme.clone();
        match p {
            Page::Discover(_) => self.discover(ui, rect, &t),
            Page::FindPeople => self.find_people(ui, rect, &t),
            Page::Reports => self.reports_page(ui, rect, &t),
            Page::Appeals(_) => self.appeals_page(ui, rect, &t),
            Page::PolyPlus => self.poly_page(ui, rect, &t),
            Page::Broadcast => self.broadcast_page(ui, rect, &t),
            Page::Call => self.call_page(ui, rect, &t),
        }
        self.pick_server_window(ui.ctx(), &t);
        self.theme_editor(ui.ctx(), &t);
    }

    // -------------------------------------------------------------------- Discover

    fn discover(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        if self.page_state.tab.is_empty() {
            self.page_state.tab = "servers".into();
        }
        let tab = self.page_state.tab.clone();
        let q = self.page_state.q.trim().to_string();
        let path = if tab == "themes" {
            let sort = if self.page_state.sort.is_empty() { "popular".to_string() } else { self.page_state.sort.clone() };
            if self.page_state.tag == "mine" { "/themes?mine=1".to_string() } else { format!("/themes?sort={sort}{}", if q.is_empty() { String::new() } else { format!("&q={}", enc(&q)) }) }
        } else {
            format!("/explore?tab={tab}&q={}&tag={}", enc(&q), enc(&self.page_state.tag))
        };
        self.page_load(path);
        let blurb = DISCOVER_TABS.iter().find(|x| x.0 == tab).map(|x| x.3).unwrap_or("");
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            egui::ScrollArea::vertical().id_salt("discover").auto_shrink(false).show(ui, |ui| {
                // the hero: a glow, the title, the search box and the tabs
                let hero = Rect::from_min_size(ui.cursor().min, vec2(rect.width(), 190.0));
                {
                    let p = ui.painter().with_clip_rect(hero.intersect(ui.clip_rect()));
                    for (i, (x, c)) in [(0.25, t.glow[0]), (0.75, t.glow[1])].iter().enumerate() {
                        let center = pos2(hero.min.x + hero.width() * x, hero.min.y + 40.0 + i as f32 * 20.0);
                        for k in (1..=20).rev() {
                            let f = k as f32 / 20.0;
                            p.circle_filled(center, 220.0 * f, alpha(*c, 0.022 * (1.0 - f) * t.glow_strength.max(0.3)));
                        }
                    }
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(hero.shrink2(vec2(28.0, 22.0))), |ui| {
                    ui.set_min_height(hero.height() - 44.0);
                    ui.vertical_centered(|ui| {
                        ui.label(bold("🧭 Discover").size(t.font_size * 2.1));
                        ui.label(RichText::new(blurb).color(t.muted));
                        ui.add_space(8.0);
                        let label = DISCOVER_TABS.iter().find(|x| x.0 == tab).map(|x| x.2.to_lowercase()).unwrap_or_default();
                        let r = ui.add(egui::TextEdit::singleline(&mut self.page_state.q).hint_text(format!("Search {label}")).desired_width(420.0f32.min(hero.width() - 80.0)).margin(vec2(12.0, 8.0)));
                        if r.changed() {
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(260));
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let w: f32 = DISCOVER_TABS.iter().map(|x| x.2.len() as f32 * 8.5 + 46.0).sum();
                            ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                            for (id, icon, label, _) in DISCOVER_TABS {
                                if chip(ui, t, &format!("{icon} {label}"), tab == *id).clicked() && tab != *id {
                                    self.page_state.tab = id.to_string();
                                    self.page_state.tag.clear();
                                    self.page_state.q.clear();
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
                egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 0)).show(ui, |ui| {
                    ui.set_width(rect.width() - 48.0);
                    if tab == "themes" {
                        self.theme_store(ui, t);
                    } else {
                        self.discover_list(ui, t, &tab, rect.width() - 48.0);
                    }
                });
                ui.add_space(24.0);
            });
        });
    }

    fn discover_list(&mut self, ui: &mut egui::Ui, t: &Theme, tab: &str, width: f32) {
        let data = self.page_state.data.clone();
        if let Some(tags) = data.as_ref().and_then(|d| d["tags"].as_array()).filter(|_| tab != "apps") {
            ui.horizontal_wrapped(|ui| {
                if chip(ui, t, "All", self.page_state.tag.is_empty()).clicked() {
                    self.page_state.tag.clear();
                }
                for tag in tags.iter().filter_map(|x| x.as_str()).filter(|x| *x != "official") {
                    let on = self.page_state.tag == tag;
                    if chip(ui, t, &format!("#{tag}"), on).clicked() {
                        self.page_state.tag = if on { String::new() } else { tag.to_string() };
                    }
                }
            });
            ui.add_space(8.0);
        }
        let Some(data) = data else {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| ui.spinner());
            return;
        };
        let staff = data["staff"].as_bool() == Some(true);
        let list: Vec<Value> = data[tab].as_array().cloned().unwrap_or_default();
        if list.is_empty() {
            let q = !self.page_state.q.trim().is_empty() || !self.page_state.tag.is_empty();
            ui.label(RichText::new(if q { "Nothing matches - try another search." } else if tab == "bots" { "No bots listed yet. List yours from Settings → My bots!" } else { "Nothing here yet - list your server from Server settings → Discovery!" }).color(t.muted));
            return;
        }
        let featured: Vec<Value> = if tab == "servers" && self.page_state.q.trim().is_empty() && self.page_state.tag.is_empty() { list.iter().filter(|s| s["featured"].as_bool() == Some(true)).cloned().collect() } else { vec![] };
        let rest: Vec<Value> = if featured.is_empty() { list } else { list.into_iter().filter(|s| s["featured"].as_bool() != Some(true)).collect() };
        let cols = ((width + 14.0) / 280.0).floor().max(1.0) as usize;
        let cw = (width - 14.0 * (cols as f32 - 1.0)) / cols as f32;
        let grid = |app: &mut App, ui: &mut egui::Ui, items: &[Value]| {
            for row in items.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for it in row {
                        ui.allocate_ui_with_layout(vec2(cw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(cw);
                            match tab {
                                "servers" => app.server_card(ui, t, it, staff),
                                "bots" => app.bot_card(ui, t, it, staff),
                                _ => app.app_card(ui, t, it),
                            }
                        });
                    }
                });
                ui.add_space(10.0);
            }
        };
        if !featured.is_empty() {
            ui.label(bold("⭐ Featured").size(t.font_size * 1.2));
            ui.add_space(4.0);
            grid(self, ui, &featured);
            ui.label(bold("More servers").size(t.font_size * 1.2));
            ui.add_space(4.0);
        } else {
            let title = DISCOVER_TABS.iter().find(|x| x.0 == tab).map(|x| x.2).unwrap_or("");
            ui.label(bold(title).size(t.font_size * 1.2));
            ui.add_space(4.0);
        }
        grid(self, ui, &rest);
    }

    fn server_card(&mut self, ui: &mut egui::Ui, t: &Theme, s: &Value, staff: bool) {
        let id = s["id"].as_str().unwrap_or("").to_string();
        let name = s["name"].as_str().unwrap_or("").to_string();
        let accent = s["accent_color"].as_str().and_then(hex).unwrap_or(t.accent);
        egui::Frame::new().fill(t.glass_soft_fill()).stroke(Stroke::new(1.0, t.glass_line())).corner_radius(t.radius).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 74.0)).shrink2(vec2(1.0, 0.0)).translate(vec2(0.0, 1.0));
            let cr = egui::CornerRadius { nw: t.radius as u8, ne: t.radius as u8, sw: 0, se: 0 };
            let banner = s["banner_url"].as_str().and_then(|u| self.images.get(u, 640));
            match banner {
                Some((tex, size)) => {
                    let k = (top.width() / size.x).max(top.height() / size.y);
                    let img = Rect::from_center_size(top.center(), size * k);
                    let uv = Rect::from_min_max(pos2((top.min.x - img.min.x) / img.width(), (top.min.y - img.min.y) / img.height()), pos2((top.max.x - img.min.x) / img.width(), (top.max.y - img.min.y) / img.height()));
                    ui.painter().add(egui::epaint::RectShape::filled(top, cr, Color32::WHITE).with_texture(tex, uv));
                }
                None => {
                    use egui::epaint::{Mesh, Vertex, WHITE_UV};
                    let b: Color32 = egui::lerp(egui::Rgba::from(accent)..=egui::Rgba::from(t.blue), 0.65).into();
                    ui.painter().rect_filled(top, cr, accent);
                    let mut m = Mesh::default();
                    let inner = top.shrink2(vec2(0.0, 0.0));
                    for (pos, c) in [(inner.left_top(), alpha(accent, 0.0)), (inner.right_top(), alpha(b, 0.6)), (inner.right_bottom(), b), (inner.left_bottom(), alpha(b, 0.3))] {
                        m.vertices.push(Vertex { pos, uv: WHITE_UV, color: c });
                    }
                    m.add_triangle(0, 1, 2);
                    m.add_triangle(0, 2, 3);
                    ui.painter().add(egui::Shape::mesh(m));
                }
            }
            ui.add_space(74.0 + 30.0);
            let ir = Rect::from_min_size(pos2(top.min.x + 14.0, top.max.y - 26.0), vec2(52.0, 52.0));
            ui.painter().circle_filled(ir.center(), 29.0, t.panel);
            avatar_raw(ui, &mut self.images, t, ir, &name, s["icon_url"].as_str(), &id, None);
            egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 4, bottom: 12 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold(&name).size(t.font_size * 1.05));
                    if s["verified"].as_bool() == Some(true) {
                        ui.label(RichText::new("✓").color(t.accent).strong()).on_hover_text("Verified by Jace");
                    }
                    if s["official"].as_bool() == Some(true) {
                        tag_chip(ui, t, "Official");
                    }
                });
                ui.label(RichText::new(short(s["summary"].as_str().unwrap_or(""), 160)).size(t.font_size * 0.88));
                ui.horizontal_wrapped(|ui| {
                    for tag in s["tags"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).take(4) {
                        tag_chip(ui, t, &format!("#{tag}"));
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let n = s["members"].as_i64().unwrap_or(0);
                    ui.painter().circle_filled(ui.cursor().min + vec2(5.0, 10.0), 4.0, Color32::from_rgb(0x3d, 0xdc, 0x84));
                    ui.add_space(12.0);
                    ui.label(small(t, format!("{n} {}", if n == 1 { "member" } else { "members" })));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if s["official"].as_bool() != Some(true) && ui.add(egui::Button::new("🚩").frame(false)).on_hover_text("Report this server").clicked() {
                            self.report(json!({ "kind": "server", "server_id": id }), format!("Report the server \"{name}\""), "Jace Social's staff see this.".into());
                        }
                        let joined = s["joined"].as_bool() == Some(true);
                        let busy = self.page_state.busy == id;
                        let b = if joined { egui::Button::new("Open") } else { primary(t, if busy { "Joining…" } else { "Join" }) };
                        if ui.add_enabled(!busy, b).clicked() {
                            if joined {
                                self.open_server(&id);
                            } else if let Some(code) = s["invite"].as_str() {
                                self.page_state.busy = id.clone();
                                let sid = id.clone();
                                self.act("POST", format!("/invites/{}", enc(code)), Some(json!({})), move |app, _| {
                                    app.page_state.busy.clear();
                                    app.refresh_servers();
                                    app.open_server(&sid);
                                });
                            } else {
                                self.toast("This server isn't taking new members right now");
                            }
                        }
                    });
                });
                if staff && s["official"].as_bool() != Some(true) {
                    self.staff_buttons(ui, t, "servers", &id, &name, s);
                }
            });
        });
    }

    fn staff_buttons(&mut self, ui: &mut egui::Ui, t: &Theme, kind: &str, id: &str, name: &str, it: &Value) {
        ui.horizontal(|ui| {
            let v = it["verified"].as_bool() == Some(true);
            let f = it["featured"].as_bool() == Some(true);
            let path = format!("/explore/{kind}/{}/staff", enc(id));
            if ui.small_button(if v { "Unverify" } else { "Verify" }).clicked() {
                self.act("POST", path.clone(), Some(json!({ "verified": !v })), |app, _| app.page_reload());
            }
            if ui.small_button(if f { "Unfeature" } else { "Feature" }).clicked() {
                self.act("POST", path.clone(), Some(json!({ "featured": !f })), |app, _| app.page_reload());
            }
            if ui.add(danger(t, "Remove")).clicked() {
                self.ask(&format!("Remove \"{name}\" from Discovery?"), "It can't be listed again.", "Remove", move |app| {
                    app.act("POST", path, Some(json!({ "removed": true })), |app, _| app.page_reload());
                });
            }
        });
    }

    fn bot_card(&mut self, ui: &mut egui::Ui, t: &Theme, b: &Value, staff: bool) {
        let id = b["uuid"].as_str().unwrap_or("").to_string();
        let name = b["name"].as_str().unwrap_or("").to_string();
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                avatar_raw(ui, &mut self.images, t, r, &name, b["avatar_url"].as_str(), &id, None);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(bold(&name).size(t.font_size * 1.05));
                        if b["verified"].as_bool() == Some(true) {
                            ui.label(RichText::new("✓").color(t.accent).strong()).on_hover_text("Verified by Jace");
                        }
                    });
                    crate::ui::bot_tag(ui, t, b["official"].as_bool() == Some(true));
                });
            });
            ui.label(RichText::new(short(b["summary"].as_str().filter(|x| !x.is_empty()).unwrap_or("No description yet."), 160)).size(t.font_size * 0.88));
            ui.horizontal_wrapped(|ui| {
                for tag in b["tags"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
                    tag_chip(ui, t, &format!("#{tag}"));
                }
            });
            ui.horizontal(|ui| {
                if ui.add(primary(t, "＋ Add to server")).clicked() {
                    self.page_state.pick = Some(("bot".into(), id.clone(), name.clone()));
                }
                if ui.button("Profile").clicked() {
                    self.open_profile(&id);
                }
                if b["official"].as_bool() != Some(true) && ui.add(egui::Button::new("🚩").frame(false)).on_hover_text("Report").clicked() {
                    self.report(json!({ "uuid": id }), format!("Report {name}"), format!("Jace Social's staff see this (not {name})."));
                }
            });
            if staff && b["official"].as_bool() != Some(true) {
                self.staff_buttons(ui, t, "bots", &id, &name, b);
            }
        });
    }

    fn app_card(&mut self, ui: &mut egui::Ui, t: &Theme, a: &Value) {
        let id = a["id"].as_str().unwrap_or("").to_string();
        let name = a["name"].as_str().unwrap_or("").to_string();
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(a["icon"].as_str().unwrap_or("🧩")).size(34.0));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(bold(&name).size(t.font_size * 1.05));
                        if a["verified"].as_bool() == Some(true) {
                            ui.label(RichText::new("✓").color(t.accent).strong()).on_hover_text("Made by Jace Social");
                        }
                    });
                    ui.label(small(t, "By Jace Social"));
                });
            });
            ui.label(bold(a["summary"].as_str().unwrap_or("")).size(t.font_size * 0.9));
            ui.label(small(t, a["description"].as_str().unwrap_or("")));
            if ui.add(primary(t, "＋ Add to server")).clicked() {
                self.page_state.pick = Some(("app".into(), id.clone(), name.clone()));
            }
        });
    }

    /// "Add <bot or app> to…": the servers you own or manage.
    fn pick_server_window(&mut self, ctx: &egui::Context, t: &Theme) {
        let Some((kind, id, name)) = self.page_state.pick.clone() else { return };
        let mut close = false;
        let m = egui::Modal::new(egui::Id::new("pick-server")).show(ctx, |ui| {
            ui.set_width(380.0);
            crate::ui_settings::h2(ui, t, &format!("Add {name} to…"));
            let mine: Vec<crate::models::ServerItem> = self.servers.iter().filter(|s| matches!(s.role.as_deref(), Some("owner" | "admin")) || self.details.get(&s.id).is_some_and(|d| d.owner)).cloned().collect();
            if mine.is_empty() {
                ui.label(RichText::new("You need a server you own or manage. Make one with ＋ in the server list.").color(t.muted));
            }
            for s in mine {
                if crate::ui_settings::side_item(ui, t, &s.name, Some(t.text), false).clicked() {
                    let (path, body) = if kind == "bot" { (format!("/servers/{}/bots", enc(&s.id)), json!({ "bot": id })) } else { (format!("/servers/{}/apps", enc(&s.id)), json!({ "app": id })) };
                    let sid = s.id.clone();
                    self.act("POST", path, Some(body), move |app, _| {
                        app.open_server(&sid);
                        app.toast("Added");
                    });
                    close = true;
                }
            }
            ui.add_space(6.0);
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
        if close || m.should_close() {
            self.page_state.pick = None;
        }
    }

    // ------------------------------------------------------------------ Theme Store

    fn theme_store(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let s = self.me.as_ref().map(|m| m.settings.clone()).unwrap_or_default();
        let mine_tab = self.page_state.tag == "mine";
        ui.horizontal(|ui| {
            if chip(ui, t, "Browse", !mine_tab).clicked() {
                self.page_state.tag.clear();
            }
            if chip(ui, t, "My themes", mine_tab).clicked() {
                self.page_state.tag = "mine".into();
            }
            ui.add_space(12.0);
            if !mine_tab {
                let sort = if self.page_state.sort.is_empty() { "popular".to_string() } else { self.page_state.sort.clone() };
                let label = |v: &str| match v {
                    "new" => "Newest",
                    "verified" => "Verified first",
                    _ => "Most used",
                };
                egui::ComboBox::from_id_salt("theme-sort").selected_text(label(&sort)).show_ui(ui, |ui| {
                    for v in ["popular", "new", "verified"] {
                        if ui.selectable_label(sort == v, label(v)).clicked() {
                            self.page_state.sort = v.into();
                        }
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(primary(t, "🎨 Make a theme")).clicked() {
                    let base = s.theme.clone().filter(|b| b != "system").unwrap_or_else(|| "dark".into());
                    self.page_state.draft = Some(ThemeDraft { name: s.theme_name.clone().unwrap_or_else(|| "My theme".into()), base, vars: s.theme_vars.clone().unwrap_or_default(), css: s.theme_css.clone().unwrap_or_default(), group: "Colours".into(), ..Default::default() });
                }
                if (s.theme_name.as_deref().is_some_and(|n| !n.is_empty()) || self.theme_try.is_some()) && ui.button("Back to my theme").clicked() {
                    self.theme_try = None;
                }
            });
        });
        ui.add_space(8.0);
        let Some(data) = self.page_state.data.clone() else {
            ui.vertical_centered(|ui| ui.spinner());
            return;
        };
        let staff = data["staff"].as_bool() == Some(true);
        let list = data["themes"].as_array().cloned().unwrap_or_default();
        if list.is_empty() {
            ui.label(RichText::new(if mine_tab { "You haven't made a theme yet. Make one, then publish it for everyone." } else if self.page_state.q.trim().is_empty() { "No themes in the store yet - be the first to publish one!" } else { "No themes match." }).color(t.muted));
        }
        let trying = self.theme_try.as_ref().and_then(|x| x["id"].as_str().map(str::to_string));
        for th in list {
            let id = th["id"].as_str().unwrap_or("").to_string();
            let name = th["name"].as_str().unwrap_or("").to_string();
            let mine = th["mine"].as_bool() == Some(true);
            let using = s.theme_id.as_deref() == Some(id.as_str());
            card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(150.0, 84.0), Sense::hover());
                    paint_store_preview(ui.painter(), r, th["base"].as_str().unwrap_or("dark"), &th["vars"]);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(bold(&name).size(t.font_size * 1.05));
                            if th["verified"].as_bool() == Some(true) {
                                ui.label(RichText::new("✓ Verified").color(t.accent).size(t.font_size * 0.8)).on_hover_text("Verified by Jace");
                            }
                        });
                        if let Some(d) = th["description"].as_str().filter(|x| !x.is_empty()) {
                            ui.label(small(t, short(d, 160)));
                        }
                        let n = th["installs"].as_i64().unwrap_or(0);
                        let by = th["author"]["name"].as_str().map(|a| format!("{a} · ")).unwrap_or_default();
                        let state = if mine { if th["removed"].as_bool() == Some(true) { " · taken down by Jace" } else if th["published"].as_bool() == Some(true) { " · in the store" } else { " · private" } } else { "" };
                        ui.label(small(t, format!("{by}{n} {}{}{state}", if n == 1 { "use" } else { "uses" }, if th["has_css"].as_bool() == Some(true) { " · custom CSS" } else { "" })));
                        ui.horizontal_wrapped(|ui| {
                            if using {
                                tag_chip(ui, t, "Using");
                            } else if ui.add(primary(t, "Use")).clicked() {
                                self.use_store_theme(&th);
                            }
                            if !mine && !using {
                                let on = trying.as_deref() == Some(id.as_str());
                                if ui.button(if on { "Stop trying" } else { "Try" }).on_hover_text("See it on the app until you use it or stop").clicked() {
                                    self.theme_try = if on { None } else { Some(json!({ "id": id, "base": th["base"], "vars": th["vars"], "css": th["css"] })) };
                                }
                            }
                            if ui.button(if mine { "Edit" } else { "Remix" }).clicked() {
                                let vars: HashMap<String, String> = serde_json::from_value(th["vars"].clone()).unwrap_or_default();
                                self.page_state.draft = Some(ThemeDraft {
                                    id: if mine { Some(id.clone()) } else { None },
                                    name: if mine { name.clone() } else { format!("{name} remix") },
                                    description: th["description"].as_str().unwrap_or("").into(),
                                    base: th["base"].as_str().unwrap_or("dark").into(),
                                    vars,
                                    css: th["css"].as_str().unwrap_or("").into(),
                                    published: mine && th["published"].as_bool() == Some(true),
                                    group: "Colours".into(),
                                });
                            }
                            if mine && th["removed"].as_bool() != Some(true) {
                                let p = th["published"].as_bool() == Some(true);
                                if ui.button(if p { "Unpublish" } else { "Publish" }).clicked() {
                                    self.act("PATCH", format!("/themes/{}", enc(&id)), Some(json!({ "published": !p })), |app, _| app.page_reload());
                                }
                            }
                            if mine && ui.add(danger(t, "Delete")).clicked() {
                                let i = id.clone();
                                self.ask(&format!("Delete \"{name}\"?"), "People using it keep their look, but it leaves the store.", "Delete", move |app| {
                                    app.act("DELETE", format!("/themes/{}", enc(&i)), None, |app, _| app.page_reload());
                                });
                            }
                            if !mine && ui.add(egui::Button::new("🚩").frame(false)).on_hover_text("Report this theme").clicked() {
                                self.report(json!({ "kind": "theme", "item_id": id }), format!("Report the theme \"{name}\""), "Jace Social's staff see this.".into());
                            }
                            if staff && !mine {
                                let v = th["verified"].as_bool() == Some(true);
                                let path = format!("/themes/{}/staff", enc(&id));
                                if ui.small_button(if v { "Unverify" } else { "Verify" }).clicked() {
                                    self.act("POST", path.clone(), Some(json!({ "verified": !v })), |app, _| app.page_reload());
                                }
                                if ui.add(danger(t, "Take down")).clicked() {
                                    self.act("POST", path, Some(json!({ "removed": true })), |app, _| app.page_reload());
                                }
                            }
                        });
                    });
                });
            });
            ui.add_space(6.0);
        }
    }

    fn use_store_theme(&mut self, th: &Value) {
        let id = th["id"].as_str().unwrap_or("").to_string();
        self.act("POST", format!("/themes/{}/install", enc(&id)), Some(json!({})), |_, _| {});
        self.theme_try = None;
        self.set_setting(json!({ "theme": th["base"], "theme_vars": th["vars"], "theme_css": th["css"], "theme_id": id, "theme_name": th["name"] }));
        self.page_reload();
    }

    /// The Theme editor: a panel at the side while the whole app shows your changes.
    fn theme_editor(&mut self, ctx: &egui::Context, t: &Theme) {
        let Some(mut d) = self.page_state.draft.take() else { return };
        let mut keep = true;
        let screen = ctx.content_rect();
        egui::Window::new("🎨 Theme editor")
            .id(egui::Id::new("theme-editor"))
            .default_pos(pos2(screen.max.x - 380.0, screen.min.y + 30.0))
            .default_size(vec2(340.0, screen.height() - 80.0))
            .collapsible(false)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(t.glass_strong_fill()).corner_radius(16.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(screen.height() - 200.0).show(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut d.name).hint_text("Theme name").char_limit(40).desired_width(f32::INFINITY));
                    ui.add(egui::TextEdit::multiline(&mut d.description).hint_text("What's it like? (shown in the store)").char_limit(300).desired_rows(2).desired_width(f32::INFINITY));
                    ui.label(small(t, "Starts from"));
                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in crate::ui_settings::THEME_NAMES.iter().filter(|x| x.0 != "system") {
                            let (r, resp) = ui.allocate_exact_size(vec2(34.0, 24.0), Sense::click());
                            crate::ui_settings::paint_theme_swatch(ui.painter(), r, id);
                            if d.base == *id {
                                ui.painter().rect_stroke(r.expand(2.0), 8.0, Stroke::new(2.0, t.accent), egui::StrokeKind::Outside);
                            }
                            if resp.on_hover_text(*label).clicked() {
                                d.base = id.to_string();
                            }
                        }
                    });
                    let groups = ["Colours", "Glass", "Glows", "Shapes", "Text", "Layout"];
                    for g in groups {
                        let set = THEME_VARS.iter().filter(|v| v.2 == g && d.vars.contains_key(v.0)).count();
                        let open = d.group == g;
                        let head = ui.add(egui::Button::new(format!("{} {g}{}", if open { "▾" } else { "▸" }, if set > 0 { format!("  ({set})") } else { String::new() })).frame(false));
                        if head.clicked() {
                            d.group = if open { String::new() } else { g.to_string() };
                        }
                        if !open {
                            continue;
                        }
                        let base = Theme::build(&d.base, false, None, None);
                        for (key, label, _, kind) in THEME_VARS.iter().filter(|v| v.2 == g) {
                            ui.horizontal(|ui| {
                                let cur = d.vars.get(*key).cloned();
                                match *kind {
                                    "c" => {
                                        let def = default_colour(&base, key);
                                        let mut c = cur.as_deref().and_then(hex).unwrap_or(def);
                                        if ui.color_edit_button_srgba(&mut c).changed() {
                                            d.vars.insert(key.to_string(), format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()));
                                        }
                                        ui.label(*label);
                                    }
                                    "font" => {
                                        let shown = cur.as_deref().and_then(|v| FONTS.iter().find(|f| f.0 == v)).map(|f| f.1).unwrap_or("Inter");
                                        ui.label(*label);
                                        egui::ComboBox::from_id_salt(*key).selected_text(shown).show_ui(ui, |ui| {
                                            for (v, l) in FONTS {
                                                if ui.selectable_label(cur.as_deref() == Some(*v), *l).clicked() {
                                                    d.vars.insert(key.to_string(), v.to_string());
                                                }
                                            }
                                        });
                                    }
                                    "layout" => {
                                        let shown = cur.as_deref().and_then(|v| LAYOUTS.iter().find(|f| f.0 == v)).map(|f| f.1).unwrap_or("Classic");
                                        ui.label(*label);
                                        egui::ComboBox::from_id_salt(*key).selected_text(shown).show_ui(ui, |ui| {
                                            for (v, l) in LAYOUTS {
                                                if ui.selectable_label(cur.as_deref() == Some(*v), *l).clicked() {
                                                    d.vars.insert(key.to_string(), v.to_string());
                                                }
                                            }
                                        });
                                    }
                                    n => {
                                        let parts: Vec<&str> = n.split(':').collect();
                                        let (min, max, unit) = (parts[1].parse::<f32>().unwrap_or(0.0), parts[2].parse::<f32>().unwrap_or(100.0), parts[3]);
                                        let mut v: f32 = cur.as_deref().and_then(|x| x.trim_end_matches(unit).parse().ok()).unwrap_or((min + max) / 2.0);
                                        if ui.add(egui::Slider::new(&mut v, min..=max).step_by(1.0).text(*label).suffix(unit)).changed() {
                                            d.vars.insert(key.to_string(), format!("{}{unit}", v.round()));
                                        }
                                    }
                                }
                                if cur.is_some() && ui.small_button("↺").on_hover_text("Back to the theme's own").clicked() {
                                    d.vars.remove(*key);
                                }
                            });
                        }
                    }
                    let open = d.group == "css";
                    if ui.add(egui::Button::new(format!("{} Your own CSS", if open { "▾" } else { "▸" })).frame(false)).clicked() {
                        d.group = if open { String::new() } else { "css".into() };
                    }
                    if open {
                        ui.add(egui::TextEdit::multiline(&mut d.css).code_editor().desired_rows(8).desired_width(f32::INFINITY).char_limit(20000));
                        ui.label(small(t, "For anything the knobs don't cover. The website uses all of it; this app uses its :root { --variables }."));
                    }
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Reset").clicked() {
                        d.vars.clear();
                        d.css.clear();
                    }
                    if ui.button(if d.id.is_some() { "Save" } else { "Save to My themes" }).clicked() {
                        self.save_theme(&d, None);
                    }
                    if ui.button(if d.published { "Unpublish" } else { "Publish" }).clicked() {
                        let p = !d.published;
                        d.published = p;
                        self.save_theme(&d, Some(p));
                    }
                    if ui.add(primary(t, "Use it")).clicked() {
                        self.set_setting(json!({ "theme": d.base, "theme_vars": d.vars, "theme_css": d.css, "theme_id": d.id, "theme_name": d.name }));
                        keep = false;
                    }
                    if ui.button("Close").clicked() {
                        keep = false;
                    }
                });
            });
        if keep {
            // the whole app shows the draft while you edit it
            self.theme_try = Some(json!({ "id": d.id, "base": d.base, "vars": d.vars, "css": d.css, "editing": true }));
            self.page_state.draft = Some(d);
        } else {
            self.theme_try = None;
        }
    }

    fn save_theme(&mut self, d: &ThemeDraft, publish: Option<bool>) {
        let mut body = json!({ "name": d.name, "description": d.description, "base": d.base, "vars": d.vars, "css": d.css });
        if let Some(p) = publish {
            body["published"] = json!(p);
        }
        let (method, path) = match &d.id {
            Some(id) => ("PATCH", format!("/themes/{}", enc(id))),
            None => ("POST", "/themes".to_string()),
        };
        self.act(method, path, Some(body), |app, v| {
            if let (Some(d), Some(id)) = (&mut app.page_state.draft, v["theme"]["id"].as_str()) {
                d.id = Some(id.to_string());
                d.published = v["theme"]["published"].as_bool().unwrap_or(false);
            }
            app.toast(if v["theme"]["published"].as_bool() == Some(true) { "Saved - it's in the Theme Store" } else { "Saved to My themes" });
            app.page_reload();
        });
    }

    // ------------------------------------------------------------------ Find people

    fn find_people(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        let body = page_head(ui, t, rect, "🔎 Find people", "Look someone up and see their profile");
        let term = self.page_state.q.trim().trim_start_matches(['@', '#']).to_string();
        if term.chars().count() >= 2 {
            self.page_load(format!("/users?q={}", enc(&term)));
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 14.0))), |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.page_state.q).hint_text("@handle, name, Jace or Minecraft name").char_limit(40).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
            if self.page_state.asked.is_empty() {
                r.request_focus();
            }
            ui.add_space(8.0);
            if term.chars().count() < 2 {
                ui.label(small(t, "Type at least 2 letters. People show up here if they let anyone find them (or you're friends) - type someone's exact @handle to find anyone."));
                return;
            }
            let Some(d) = self.page_state.data.clone() else {
                ui.spinner();
                return;
            };
            let users = d["users"].as_array().cloned().unwrap_or_default();
            if users.is_empty() {
                ui.label(RichText::new("Nobody found. Try their exact @handle.").color(t.muted));
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for p in users {
                    let uuid = p["uuid"].as_str().unwrap_or("").to_string();
                    let name = p["display_name"].as_str().filter(|x| !x.is_empty()).or(p["name"].as_str()).unwrap_or("").to_string();
                    let (r, resp) = crate::ui::list_row(ui, t, 56.0, false, ("find", &uuid));
                    let ar = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(40.0, 40.0));
                    avatar_raw(ui, &mut self.images, t, ar, &name, p["avatar_url"].as_str(), &uuid, None);
                    let g = crate::fonts::bold_galley(ui.painter(), name.clone(), t.font_size, t.text);
                    let gw = g.size().x;
                    ui.painter().galley(pos2(ar.max.x + 12.0, r.min.y + 9.0), g, t.text);
                    if p["is_bot"].as_bool() == Some(true) {
                        ui.painter().text(pos2(ar.max.x + 18.0 + gw, r.min.y + 17.0), Align2::LEFT_CENTER, "BOT", FontId::proportional(10.0), t.blue);
                    }
                    let line: Vec<String> = [p["handle"].as_str().map(|h| format!("@{h}")), p["minecraft_name"].as_str().map(|m| format!("⛏ {m}")), (p["is_friend"].as_bool() == Some(true)).then(|| "Friend".to_string())].into_iter().flatten().collect();
                    ui.painter().text(pos2(ar.max.x + 12.0, r.min.y + 38.0), Align2::LEFT_CENTER, line.join(" · "), FontId::proportional(t.font_size * 0.8), t.muted);
                    ui.painter().text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, "View profile ›", FontId::proportional(t.font_size * 0.8), t.muted);
                    if resp.clicked() {
                        self.open_profile(&uuid);
                    }
                }
            });
        });
    }

    // ---------------------------------------------------------------------- Reports

    fn reports_page(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        let body = page_head(ui, t, rect, "🚩 Reports", "Messages and people reported to Jace Social's staff");
        let all = self.page_state.tab == "all";
        self.page_load(format!("/reports?status={}", if all { "all" } else { "open" }));
        if let Some(n) = self.page_state.data.as_ref().and_then(|d| d["open"].as_u64()) {
            self.reports_open = n as u32;
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 12.0))), |ui| {
            ui.horizontal(|ui| {
                let open_n = self.page_state.data.as_ref().and_then(|d| d["open"].as_u64()).map(|n| format!(" ({n})")).unwrap_or_default();
                if chip(ui, t, &format!("Open{open_n}"), !all).clicked() {
                    self.page_state.tab.clear();
                }
                if chip(ui, t, "All", all).clicked() {
                    self.page_state.tab = "all".into();
                }
            });
            ui.add_space(8.0);
            let Some(d) = self.page_state.data.clone() else {
                ui.spinner();
                return;
            };
            let reports = d["reports"].as_array().cloned().unwrap_or_default();
            if reports.is_empty() {
                ui.label(RichText::new(if all { "No reports yet." } else { "Nothing to look at - no open reports." }).color(t.muted));
            }
            let people = d["people"].clone();
            let name_of = |id: &Value| -> String {
                id.as_str().and_then(|i| people.get(i)).map(|w| w["display_name"].as_str().filter(|x| !x.is_empty()).or(w["name"].as_str()).unwrap_or("someone").to_string()).unwrap_or_else(|| "someone".into())
            };
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for r in reports {
                    let id = r["id"].as_i64().unwrap_or(0);
                    card(ui, t, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            tag_chip(ui, t, r["reason"].as_str().unwrap_or(""));
                            let what = if r["message_id"].as_i64().is_some() {
                                format!("a {} from", if r["scope"].as_str() == Some("d") { "direct message" } else if r["server_id"].is_string() { "server message" } else { "group chat message" })
                            } else {
                                r["kind"].as_str().map(|k| format!("the {k}")).unwrap_or_default()
                            };
                            ui.label(small(t, format!("{} reported {what}", name_of(&r["reporter"]))));
                            if let Some(target) = r["target"].as_str() {
                                if ui.link(name_of(&r["target"])).clicked() {
                                    self.open_profile(target);
                                }
                            }
                            ui.label(small(t, crate::ui_chat::time_label(r["created_at"].as_str().unwrap_or(""), false)));
                        });
                        if let Some(x) = r["excerpt"].as_str() {
                            egui::Frame::new().fill(alpha(t.deep, 0.4)).corner_radius(8.0).inner_margin(8).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(x);
                            });
                        }
                        if let Some(x) = r["details"].as_str() {
                            ui.label(format!("“{x}”"));
                        }
                        let status = r["status"].as_str().unwrap_or("open");
                        if status != "open" {
                            ui.label(small(t, format!("{} by {}{}", if status == "dismissed" { "Dismissed" } else { "Resolved" }, name_of(&r["resolved_by"]), r["resolution"].as_str().map(|x| format!(" - {x}")).unwrap_or_default())));
                        }
                        ui.horizontal_wrapped(|ui| {
                            let path = format!("/reports/{id}");
                            if status == "open" {
                                if let Some(target) = r["target"].as_str() {
                                    if ui.button("Mute / ban…").on_hover_text("On their profile").clicked() {
                                        self.open_profile(target);
                                    }
                                }
                                if r["message_id"].as_i64().is_some() && ui.add(danger(t, "Delete message")).clicked() {
                                    let p = path.clone();
                                    self.ask("Delete the message for everyone?", "It's gone for everyone.", "Delete", move |app| {
                                        app.act("PATCH", p, Some(json!({ "status": "resolved", "delete_message": true })), |app, _| app.page_reload());
                                    });
                                }
                                if let Some(k) = r["kind"].as_str().filter(|k| ["server", "group", "channel", "post", "theme"].contains(k)) {
                                    if ui.add(danger(t, &format!("Delete {k}"))).clicked() {
                                        let p = path.clone();
                                        self.ask(&format!("Delete this {k} for everyone?"), "This can't be undone.", "Delete", move |app| {
                                            app.act("PATCH", p, Some(json!({ "status": "resolved", "delete_target": true })), |app, _| app.page_reload());
                                        });
                                    }
                                }
                                if ui.button("Dismiss").clicked() {
                                    self.act("PATCH", path.clone(), Some(json!({ "status": "dismissed" })), |app, _| app.page_reload());
                                }
                                if ui.add(primary(t, "Resolved")).clicked() {
                                    self.act("PATCH", path.clone(), Some(json!({ "status": "resolved", "resolution": "" })), |app, _| app.page_reload());
                                }
                            } else if ui.button("Reopen").clicked() {
                                self.act("PATCH", path, Some(json!({ "status": "open" })), |app, _| app.page_reload());
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        });
    }

    // ---------------------------------------------------------------------- Appeals

    fn appeals_page(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        if let Some(user) = self.page_state.open.clone() {
            self.appeal_thread(ui, rect, t, &user);
            return;
        }
        let body = page_head(ui, t, rect, "⚖ Appeals", "Jace bans and mutes - reply as Jace Official");
        self.page_load("/appeals".into());
        ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 12.0))), |ui| {
            let Some(d) = self.page_state.data.clone() else {
                ui.spinner();
                return;
            };
            if d["reconnect"].as_bool() == Some(true) {
                ui.label("Reconnect your Jace account to read appeals.");
                if ui.add(primary(t, "Reconnect Jace")).clicked() {
                    self.open_settings(Some(crate::ui_settings::STab::Accounts));
                }
                return;
            }
            let filter = if self.page_state.tab.is_empty() { "waiting".to_string() } else { self.page_state.tab.clone() };
            ui.horizontal(|ui| {
                for (f, l) in [("waiting", "Waiting"), ("banned", "Banned"), ("muted", "Muted"), ("all", "All")] {
                    if chip(ui, t, l, filter == f).clicked() {
                        self.page_state.tab = f.into();
                    }
                }
            });
            ui.add_space(8.0);
            let rows: Vec<Value> = d["appeals"].as_array().cloned().unwrap_or_default().into_iter().filter(|a| match filter.as_str() {
                "waiting" => a["waiting"].as_bool() == Some(true),
                "banned" => a["status"].as_str() == Some("banned"),
                "muted" => a["status"].as_str() == Some("muted"),
                _ => true,
            }).collect();
            self.appeals_unread = d["appeals"].as_array().map(|a| a.iter().filter(|x| x["unread"].as_bool() == Some(true)).count() as u32).unwrap_or(0);
            if rows.is_empty() {
                ui.label(RichText::new("Nothing here.").color(t.muted));
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for a in rows {
                    let uid = a["user_id"].as_str().unwrap_or("").to_string();
                    let name = a["username"].as_str().unwrap_or("").to_string();
                    let (r, resp) = crate::ui::list_row(ui, t, 54.0, false, ("appeal", &uid));
                    let ar = Rect::from_min_size(r.min + vec2(8.0, 9.0), vec2(36.0, 36.0));
                    avatar_raw(ui, &mut self.images, t, ar, &name, a["picture"].as_str(), &uid, None);
                    let unread = a["unread"].as_bool() == Some(true);
                    let g = if unread { crate::fonts::bold_galley(ui.painter(), format!("@{name}"), t.font_size, t.text) } else { ui.painter().layout_no_wrap(format!("@{name}"), FontId::proportional(t.font_size), t.text) };
                    ui.painter().galley(pos2(ar.max.x + 12.0, r.min.y + 8.0), g, t.text);
                    let last = a["last_message"]["body"].as_str().unwrap_or("");
                    ui.painter().text(pos2(ar.max.x + 12.0, r.min.y + 38.0), Align2::LEFT_CENTER, short(last, 70), FontId::proportional(t.font_size * 0.8), t.muted);
                    let st = a["status"].as_str().unwrap_or("");
                    let col = match st { "banned" => t.red, "muted" => t.yellow, _ => t.muted };
                    ui.painter().text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, st, FontId::proportional(t.font_size * 0.8), col);
                    if resp.clicked() {
                        self.page_state.open = Some(uid.clone());
                        self.page_state.sub = None;
                    }
                }
            });
        });
    }

    fn appeal_thread(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme, user: &str) {
        if self.page_state.sub.is_none() {
            self.page_state.sub = Some(Value::Null);
            let u = user.to_string();
            self.act("GET", format!("/appeals/{}", enc(user)), None, move |app, v| {
                if app.page_state.open.as_deref() == Some(u.as_str()) {
                    app.page_state.sub = Some(v);
                }
            });
        }
        let d = self.page_state.sub.clone().unwrap_or(Value::Null);
        let name = d["appeal"]["username"].as_str().unwrap_or("…").to_string();
        let status = d["appeal"]["status"].as_str().unwrap_or("").to_string();
        let body = page_head(ui, t, rect, &format!("‹  @{name}"), &status);
        let back = ui.interact(Rect::from_min_size(rect.min, vec2(220.0, 54.0)), ui.id().with("appeal-back"), Sense::click());
        if back.on_hover_text("All appeals").clicked() {
            self.page_state.open = None;
            self.page_state.sub = None;
            self.page_reload();
            return;
        }
        let reply_h = 150.0;
        let list = Rect::from_min_max(body.min + vec2(18.0, 10.0), pos2(body.max.x - 18.0, body.max.y - reply_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink(false).show(ui, |ui| {
                for m in d["messages"].as_array().into_iter().flatten() {
                    let theirs = m["from_id"].as_str() == Some(user);
                    ui.with_layout(egui::Layout::top_down(if theirs { egui::Align::Min } else { egui::Align::Max }), |ui| {
                        ui.label(small(t, format!("{} · {}", if theirs { format!("@{}", m["from_name"].as_str().unwrap_or("")) } else { "Jace Official".into() }, crate::ui_chat::time_label(m["created_at"].as_str().unwrap_or(""), false))));
                        egui::Frame::new().fill(if theirs { alpha(t.panel2, 0.9) } else { alpha(t.accent, 0.18) }).corner_radius(12.0).inner_margin(10).show(ui, |ui| {
                            ui.set_max_width(list.width() * 0.7);
                            ui.label(m["body"].as_str().unwrap_or(""));
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        });
        let reply = Rect::from_min_max(pos2(body.min.x + 18.0, body.max.y - reply_h + 6.0), body.max - vec2(18.0, 10.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(reply), |ui| {
            ui.label(small(t, "Replying as Jace Official - they see it on Jace's \"You're banned\" page"));
            ui.add(egui::TextEdit::multiline(&mut self.page_state.text).hint_text(format!("Reply to @{name} as Jace Official…")).desired_rows(3).desired_width(f32::INFINITY).char_limit(4000));
            ui.horizontal(|ui| {
                let text = self.page_state.text.trim().to_string();
                let u = user.to_string();
                if ui.add_enabled(!text.is_empty(), primary(t, "Send as Jace Official")).clicked() {
                    self.act("POST", format!("/appeals/{}", enc(user)), Some(json!({ "body": text })), move |app, _| {
                        app.page_state.text.clear();
                        if app.page_state.open.as_deref() == Some(u.as_str()) {
                            app.page_state.sub = None;
                        }
                    });
                }
                if status == "banned" {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(primary(t, "Unban")).clicked() {
                            let u = user.to_string();
                            self.ask(&format!("Unban @{name} on Jace?"), "They can use Jace (and sign in to Jace Social) again.", "Unban", move |app| {
                                let u2 = u.clone();
                                app.act("POST", format!("/appeals/{}/decision", enc(&u)), Some(json!({ "action": "unban" })), move |app, v| {
                                    let r = &v["result"];
                                    let who = r["username"].as_str().unwrap_or("");
                                    app.toast(&if r["banned"].as_bool() == Some(true) { format!("Jace says @{who} is still banned.") } else { format!("Jace says @{who} is no longer banned.") });
                                    if app.page_state.open.as_deref() == Some(u2.as_str()) {
                                        app.page_state.sub = None;
                                    }
                                });
                            });
                        }
                        let text = self.page_state.text.trim().to_string();
                        if ui.button("Keep banned").clicked() {
                            let u = user.to_string();
                            self.act("POST", format!("/appeals/{}/decision", enc(user)), Some(json!({ "action": "keep", "body": text })), move |app, _| {
                                app.page_state.text.clear();
                                if app.page_state.open.as_deref() == Some(u.as_str()) {
                                    app.page_state.sub = None;
                                }
                            });
                        }
                    });
                } else if status == "muted" {
                    ui.label(small(t, "Mutes are lifted on Jace - you can reply here."));
                }
            });
        });
    }

    // ----------------------------------------------------------------------- Poly+

    fn poly_page(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        let state = self.poly.clone().unwrap_or(Value::Null);
        let linked = state["linked"].as_bool() == Some(true);
        let tab = if self.page_state.tab.is_empty() { "chats".to_string() } else { self.page_state.tab.clone() };
        let body = page_head(ui, t, rect, "Poly+", &if linked { format!("as {}", state["name"].as_str().unwrap_or("")) } else { "Polyfrost's friends and chats".into() });
        if !linked {
            ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink(24.0)), |ui| {
                ui.label(bold("Link your Poly+ chats").size(t.font_size * 1.2));
                ui.label(RichText::new("Poly+ is the friends and chat in Polyfrost's OneClient. Link it once and your Poly+ friends and chats show here too.").color(t.muted));
                ui.add_space(6.0);
                ui.label("Linking signs in to Polyfrost with your Minecraft account: do it once from Jace Social on the web or the Jace OneClient launcher, then it shows here.");
                if ui.button("Open Jace Social on the web").clicked() {
                    crate::desktop::open_url(&format!("{}/app", crate::api::site()));
                }
            });
            return;
        }
        // a chat open
        if let Some(chat) = self.page_state.open.clone() {
            self.poly_chat(ui, body, t, &chat);
            return;
        }
        self.page_load(if tab == "chats" { "/polyplus/chats".into() } else { "/polyplus/friends".into() });
        ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 12.0))), |ui| {
            ui.horizontal(|ui| {
                if chip(ui, t, "Chats", tab == "chats").clicked() {
                    self.page_state.tab = "chats".into();
                }
                if chip(ui, t, "Friends", tab == "friends").clicked() {
                    self.page_state.tab = "friends".into();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("⏏").on_hover_text("Unlink Poly+").clicked() {
                        self.ask("Unlink Poly+?", "Your Poly+ chats stop showing here. You can link again later.", "Unlink", |app| {
                            app.act("DELETE", "/polyplus", None, |app, v| app.poly = Some(v));
                        });
                    }
                    if ui.small_button("🔄").on_hover_text("Refresh").clicked() {
                        self.page_reload();
                    }
                });
            });
            ui.add_space(6.0);
            let Some(d) = self.page_state.data.clone() else {
                ui.spinner();
                return;
            };
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if tab == "chats" {
                    let chats = d["chats"].as_array().cloned().unwrap_or_default();
                    self.poly_unread = chats.iter().filter(|c| c["unread"].as_bool() == Some(true)).count() as u32;
                    if chats.is_empty() {
                        ui.label(RichText::new("No Poly+ chats yet. Message a friend from Friends.").color(t.muted));
                    }
                    for c in chats {
                        let id = c["id"].as_i64().unwrap_or(0).to_string();
                        let name = c["name"].as_str().unwrap_or("").to_string();
                        let (r, resp) = crate::ui::list_row(ui, t, 50.0, false, ("poly", &id));
                        let ar = Rect::from_min_size(r.min + vec2(8.0, 7.0), vec2(36.0, 36.0));
                        avatar_raw(ui, &mut self.images, t, ar, &name, c["avatar_url"].as_str(), &id, None);
                        let unread = c["unread"].as_bool() == Some(true);
                        let g = if unread { crate::fonts::bold_galley(ui.painter(), name.clone(), t.font_size, t.text) } else { ui.painter().layout_no_wrap(name.clone(), FontId::proportional(t.font_size), t.text) };
                        ui.painter().galley(pos2(ar.max.x + 12.0, r.min.y + 7.0), g, t.text);
                        let lm = &c["last_message"];
                        let line = if lm.is_object() { format!("{}{}", if c["kind"].as_str() == Some("group") { lm["sender_name"].as_str().map(|s| format!("{s}: ")).unwrap_or_default() } else { String::new() }, lm["content"].as_str().unwrap_or("")) } else { "No messages yet".into() };
                        ui.painter().text(pos2(ar.max.x + 12.0, r.min.y + 35.0), Align2::LEFT_CENTER, short(&line, 70), FontId::proportional(t.font_size * 0.8), t.muted);
                        if unread {
                            crate::ui::badge(ui, t, r.right_center() - vec2(22.0, 0.0), 1, ("poly", &id));
                        }
                        if resp.clicked() {
                            self.page_state.open = Some(id.clone());
                            self.page_state.sub = None;
                            self.page_state.text.clear();
                        }
                    }
                } else {
                    for r in d["incoming"].as_array().cloned().unwrap_or_default() {
                        ui.horizontal(|ui| {
                            let rid = r["id"].as_i64().unwrap_or(0);
                            let (ar, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                            avatar_raw(ui, &mut self.images, t, ar, r["name"].as_str().unwrap_or(""), r["avatar_url"].as_str(), r["uuid"].as_str().unwrap_or(""), None);
                            ui.label(bold(r["name"].as_str().unwrap_or("")));
                            ui.label(small(t, "Wants to be friends on Poly+"));
                            if ui.add(primary(t, "Accept")).clicked() {
                                self.act("POST", format!("/polyplus/requests/{rid}"), Some(json!({ "accept": true })), |app, _| app.page_reload());
                            }
                            if ui.button("Decline").clicked() {
                                self.act("POST", format!("/polyplus/requests/{rid}"), Some(json!({ "accept": false })), |app, _| app.page_reload());
                            }
                        });
                    }
                    let friends = d["friends"].as_array().cloned().unwrap_or_default();
                    let online = friends.iter().filter(|f| f["online"].as_bool() == Some(true)).count();
                    crate::ui::section_label(ui, t, &format!("Friends — {online} online of {}", friends.len()));
                    if friends.is_empty() {
                        ui.label(RichText::new("No Poly+ friends yet. Add them in OneClient or Jace OneClient.").color(t.muted));
                    }
                    for f in friends {
                        ui.horizontal(|ui| {
                            let uuid = f["uuid"].as_str().unwrap_or("").to_string();
                            let (ar, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                            avatar_raw(ui, &mut self.images, t, ar, f["name"].as_str().unwrap_or(""), f["avatar_url"].as_str(), &uuid, Some(if f["online"].as_bool() == Some(true) { "online" } else { "offline" }));
                            ui.vertical(|ui| {
                                ui.label(bold(format!("{}{}", f["name"].as_str().unwrap_or(""), if f["best"].as_bool() == Some(true) { " ★" } else { "" })));
                                ui.label(small(t, if f["online"].as_bool() == Some(true) { "Online" } else { "Offline" }));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Message").clicked() {
                                    self.act("POST", format!("/polyplus/dm/{}", enc(&uuid)), None, |app, v| {
                                        if let Some(id) = v["id"].as_i64() {
                                            app.page_state.open = Some(id.to_string());
                                            app.page_state.sub = None;
                                        }
                                    });
                                }
                            });
                        });
                    }
                    let out = d["outgoing"].as_array().cloned().unwrap_or_default();
                    if !out.is_empty() {
                        crate::ui::section_label(ui, t, &format!("Sent — {}", out.len()));
                        for r in out {
                            ui.label(format!("{} - waiting for them to accept", r["name"].as_str().unwrap_or("")));
                        }
                    }
                }
            });
        });
    }

    fn poly_chat(&mut self, ui: &mut egui::Ui, body: Rect, t: &Theme, chat: &str) {
        if self.page_state.sub.is_none() {
            self.page_state.sub = Some(Value::Null);
            let c = chat.to_string();
            self.act("GET", format!("/polyplus/chats/{}/messages", enc(chat)), None, move |app, v| {
                if app.page_state.open.as_deref() == Some(c.as_str()) {
                    if let Some(last) = v["messages"].as_array().and_then(|m| m.last()).and_then(|m| m["id"].as_i64()) {
                        app.act("POST", format!("/polyplus/chats/{c}/read"), Some(json!({ "message_id": last })), |_, _| {});
                    }
                    app.page_state.sub = Some(v);
                }
            });
        }
        // new messages: look again every 8 s while it's open (Poly+ has no live events)
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(8));
        let at = ui.ctx().input(|i| i.time);
        let last: f64 = ui.ctx().data(|d| d.get_temp(egui::Id::new("poly-poll"))).unwrap_or(at);
        if at - last > 8.0 {
            self.page_state.sub = None;
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("poly-poll"), at));
        } else if last == at {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("poly-poll"), at));
        }
        let d = self.page_state.sub.clone().unwrap_or(Value::Null);
        let me = d["me"].as_str().unwrap_or("").to_string();
        let top = Rect::from_min_size(body.min + vec2(18.0, 8.0), vec2(body.width() - 36.0, 28.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(top), |ui| {
            if ui.button("‹ All chats").clicked() {
                self.page_state.open = None;
                self.page_state.sub = None;
                self.page_reload();
            }
        });
        let list = Rect::from_min_max(pos2(body.min.x + 18.0, top.max.y + 6.0), pos2(body.max.x - 18.0, body.max.y - 70.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink(false).show(ui, |ui| {
                for m in d["messages"].as_array().into_iter().flatten() {
                    let mine = m["uuid"].as_str() == Some(me.as_str());
                    ui.horizontal(|ui| {
                        let (ar, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                        avatar_raw(ui, &mut self.images, t, ar, m["name"].as_str().unwrap_or(""), m["avatar_url"].as_str(), m["uuid"].as_str().unwrap_or(""), None);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(bold(m["name"].as_str().unwrap_or("")).color(if mine { t.accent } else { t.text }));
                                ui.label(small(t, crate::ui_chat::time_label(m["sent_at"].as_str().unwrap_or(""), false)));
                            });
                            ui.label(m["content"].as_str().unwrap_or(""));
                        });
                    });
                    ui.add_space(4.0);
                }
            });
        });
        let input = Rect::from_min_max(pos2(body.min.x + 18.0, body.max.y - 60.0), body.max - vec2(18.0, 12.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(input), |ui| {
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.page_state.text).hint_text("Message on Poly+").desired_width(ui.available_width() - 80.0).margin(vec2(10.0, 8.0)));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let text = self.page_state.text.trim().to_string();
                if (ui.add_enabled(!text.is_empty(), primary(t, "Send")).clicked() || enter) && !text.is_empty() {
                    self.page_state.text.clear();
                    let c = chat.to_string();
                    self.act("POST", format!("/polyplus/chats/{}/messages", enc(chat)), Some(json!({ "content": text })), move |app, _| {
                        if app.page_state.open.as_deref() == Some(c.as_str()) {
                            app.page_state.sub = None;
                        }
                    });
                    r.request_focus();
                }
            });
        });
    }

    // ------------------------------------------------------------- the Jace bot's chat

    /// The tabs in the Jace bot chat's header, and "Talk to a person" / "Back to the AI".
    pub fn jace_tabs(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let Some(me) = self.me.clone() else { return };
        let is_bot = me.uuid == crate::app::JACE_BOT;
        if self.jace_mode.is_none() && !is_bot {
            self.jace_mode = Some("ai".into());
            self.get_quiet("/jace-bot/thread", |app, v| app.jace_mode = v["mode"].as_str().map(str::to_string));
        }
        ui.add_space(10.0);
        let mut tabs = vec![("chat", "💬 Chat"), ("announcements", "📢 Announcements"), ("docs", "📖 Docs")];
        if me.jace_staff == Some(true) {
            tabs.push(("broadcast", "📣 Broadcast"));
        }
        for (id, label) in tabs {
            if chip(ui, t, label, self.jace_tab == id).clicked() && self.jace_tab != id {
                self.jace_tab = id.to_string();
                self.jace = PageState::default();
            }
        }
        if !is_bot && self.jace_tab == "chat" {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ai = self.jace_mode.as_deref() != Some("human");
                if ui.button(if ai { "🙋 Talk to a person" } else { "🤖 Back to the AI" }).clicked() {
                    self.act("POST", "/jace-bot/thread", Some(json!({ "human": ai })), |app, v| app.jace_mode = v["mode"].as_str().map(str::to_string));
                }
            });
        }
    }

    pub fn jace_pane(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        let staff = self.me.as_ref().is_some_and(|m| m.jace_staff == Some(true));
        let tab = self.jace_tab.clone();
        if tab == "broadcast" {
            std::mem::swap(&mut self.page_state, &mut self.jace);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(20.0)), |ui| {
                ui.label(small(t, "A message from the Jace bot in everyone's chat with it. Unlike an announcement, it isn't listed in Announcements."));
            });
            self.broadcast_body(ui, Rect::from_min_max(rect.min + vec2(0.0, 30.0), rect.max), t);
            std::mem::swap(&mut self.page_state, &mut self.jace);
            return;
        }
        let path = if tab == "docs" { "/jace-bot/docs" } else { "/jace-bot/announcements" };
        if self.jace.asked != path {
            self.jace.asked = path.to_string();
            self.jace.data = None;
            let p = path.to_string();
            self.act("GET", path, None, move |app, v| {
                if app.jace.asked == p {
                    app.jace.data = Some(v);
                }
            });
        }
        let reload = |app: &mut App| app.jace.asked.clear();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(20.0, 14.0))), |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if tab == "announcements" {
                    if staff {
                        card(ui, t, |ui| {
                            ui.label(bold("New announcement"));
                            ui.add(egui::TextEdit::multiline(&mut self.jace.text).hint_text("What's new?").desired_rows(3).desired_width(f32::INFINITY).char_limit(4000));
                            ui.horizontal(|ui| {
                                let text = self.jace.text.trim().to_string();
                                if ui.add_enabled(!text.is_empty(), primary(t, "Post to everyone")).clicked() {
                                    self.ask("Post this?", "It also goes to everyone on Jace Social as a message from the Jace bot.", "Post", move |app| {
                                        app.act("POST", "/jace-bot/announcements", Some(json!({ "body": text })), move |app, _| {
                                            app.jace.text.clear();
                                            reload(app);
                                        });
                                    });
                                }
                                ui.label(small(t, "Shows here and is sent to everyone as a message."));
                            });
                        });
                        ui.add_space(6.0);
                    }
                    let Some(d) = self.jace.data.clone() else {
                        ui.spinner();
                        return;
                    };
                    let list = d["announcements"].as_array().cloned().unwrap_or_default();
                    if list.is_empty() {
                        ui.label(RichText::new("No announcements yet.").color(t.muted));
                    }
                    for a in list {
                        card(ui, t, |ui| {
                            ui.horizontal(|ui| {
                                let sent = a["sent_to"].as_i64().filter(|n| staff && *n > 0).map(|n| format!(" · sent to {n}")).unwrap_or_default();
                                ui.label(small(t, format!("{}{sent}", crate::ui_chat::time_label(a["created_at"].as_str().unwrap_or(""), false))));
                                if staff {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("🗑").on_hover_text("Remove from this list").clicked() {
                                            let id = a["id"].as_i64().unwrap_or(0);
                                            self.ask("Remove it from Announcements?", "Messages already sent stay.", "Remove", move |app| {
                                                app.act("DELETE", format!("/jace-bot/announcements?id={id}"), None, move |app, _| reload(app));
                                            });
                                        }
                                    });
                                }
                            });
                            ui.add(egui::Label::new(a["body"].as_str().unwrap_or("")).wrap());
                        });
                        ui.add_space(6.0);
                    }
                } else {
                    // Docs: the list, one doc, or (staff) editing one
                    if let Some(edit) = self.jace.sub.as_mut() {
                        card(ui, t, |ui| {
                            ui.label(bold(if edit["id"].is_string() { "Edit doc" } else { "New doc" }));
                            let mut title = edit["title"].as_str().unwrap_or("").to_string();
                            if ui.add(egui::TextEdit::singleline(&mut title).hint_text("Title").char_limit(120).desired_width(f32::INFINITY)).changed() {
                                edit["title"] = json!(title);
                            }
                            let mut body = edit["body"].as_str().unwrap_or("").to_string();
                            if ui.add(egui::TextEdit::multiline(&mut body).hint_text("Write it in Markdown (**bold**, lists, links)…").desired_rows(14).desired_width(f32::INFINITY).char_limit(20000)).changed() {
                                edit["body"] = json!(body);
                            }
                            let mut pos = edit["position"].as_i64().unwrap_or(0);
                            ui.horizontal(|ui| {
                                ui.label("Order");
                                if ui.add(egui::DragValue::new(&mut pos)).changed() {
                                    edit["position"] = json!(pos);
                                }
                            });
                            ui.label(small(t, "The Jace AI answers questions from these Docs."));
                        });
                        let e = self.jace.sub.clone().unwrap_or(Value::Null);
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!e["title"].as_str().unwrap_or("").trim().is_empty(), primary(t, "Save")).clicked() {
                                let method = if e["id"].is_string() { "PATCH" } else { "POST" };
                                self.act(method, "/jace-bot/docs", Some(e.clone()), move |app, _| {
                                    app.jace.sub = None;
                                    reload(app);
                                });
                            }
                            if ui.button("Cancel").clicked() {
                                self.jace.sub = None;
                            }
                            if let Some(id) = e["id"].as_str().map(str::to_string) {
                                if ui.add(danger(t, "Delete")).clicked() {
                                    let title = e["title"].as_str().unwrap_or("").to_string();
                                    self.ask(&format!("Delete \"{title}\"?"), "The Jace AI stops using it.", "Delete", move |app| {
                                        app.act("DELETE", format!("/jace-bot/docs?id={}", enc(&id)), None, move |app, _| {
                                            app.jace.sub = None;
                                            app.jace.open = None;
                                            reload(app);
                                        });
                                    });
                                }
                            }
                        });
                        return;
                    }
                    let Some(d) = self.jace.data.clone() else {
                        ui.spinner();
                        return;
                    };
                    let docs = d["docs"].as_array().cloned().unwrap_or_default();
                    if let Some(doc) = self.jace.open.clone().and_then(|id| docs.iter().find(|x| x["id"].as_str() == Some(id.as_str())).cloned()) {
                        ui.horizontal(|ui| {
                            if ui.button("← All docs").clicked() {
                                self.jace.open = None;
                            }
                            if staff && ui.button("✎ Edit").clicked() {
                                self.jace.sub = Some(json!({ "id": doc["id"], "title": doc["title"], "body": doc["body"], "position": doc["position"] }));
                            }
                        });
                        crate::ui_settings::h2(ui, t, doc["title"].as_str().unwrap_or(""));
                        card(ui, t, |ui| {
                            ui.add(egui::Label::new(doc["body"].as_str().unwrap_or("")).wrap());
                        });
                        return;
                    }
                    if staff && ui.add(primary(t, "＋ New doc")).clicked() {
                        self.jace.sub = Some(json!({ "title": "", "body": "", "position": docs.len() + 1 }));
                    }
                    if docs.is_empty() {
                        ui.label(RichText::new("No docs yet.").color(t.muted));
                    }
                    for doc in docs {
                        let id = doc["id"].as_str().unwrap_or("").to_string();
                        let (r, resp) = crate::ui::list_row(ui, t, 52.0, false, ("doc", &id));
                        let g = crate::fonts::bold_galley(ui.painter(), doc["title"].as_str().unwrap_or("").to_string(), t.font_size, t.text);
                        ui.painter().galley(r.min + vec2(12.0, 8.0), g, t.text);
                        let preview: String = doc["body"].as_str().unwrap_or("").chars().filter(|c| !"*`#_>~".contains(*c)).take(110).collect();
                        ui.painter().text(pos2(r.min.x + 12.0, r.min.y + 38.0), Align2::LEFT_CENTER, format!("{}…", preview.replace('\n', " ")), FontId::proportional(t.font_size * 0.8), t.muted);
                        if resp.clicked() {
                            self.jace.open = Some(id);
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(small(t, "Can't find it? Ask in the Chat tab."));
                }
            });
        });
    }

    // -------------------------------------------------------------------- Broadcast

    fn broadcast_page(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        let body = page_head(ui, t, rect, "📣 Broadcast", "A message from the Jace bot to everyone");
        self.broadcast_body(ui, body, t);
    }

    fn broadcast_body(&mut self, ui: &mut egui::Ui, body: Rect, t: &Theme) {
        ui.scope_builder(egui::UiBuilder::new().max_rect(body.shrink(20.0)), |ui| {
            ui.label(RichText::new("Everyone on Jace Social gets this as a direct message from the Jace bot. Use it rarely.").color(t.muted));
            ui.add(egui::TextEdit::multiline(&mut self.page_state.text).hint_text("What's new?").desired_rows(6).desired_width(f32::INFINITY).char_limit(4000));
            let text = self.page_state.text.trim().to_string();
            if ui.add_enabled(!text.is_empty(), primary(t, "Send to everyone")).clicked() {
                self.ask("Send this to everyone?", "Everyone on Jace Social gets it as a message from the Jace bot.", "Send", move |app| {
                    app.act("POST", "/jace-bot/broadcast", Some(json!({ "body": text })), |app, _| {
                        app.page_state.text.clear();
                        app.toast("Sending to everyone…");
                    });
                });
            }
        });
    }
}

fn default_colour(base: &Theme, key: &str) -> Color32 {
    match key {
        "--bg" => base.bg,
        "--bg2" => base.bg2,
        "--panel" => base.panel,
        "--panel2" => base.panel2,
        "--deep" => base.deep,
        "--line" => base.line,
        "--text" => base.text,
        "--muted" => base.muted,
        "--green" => base.accent,
        "--accent-hover" => base.accent_hover,
        "--on-accent" => base.on_accent,
        "--red" => base.red,
        "--yellow" => base.yellow,
        "--blue" => base.blue,
        "--btn" => base.btn,
        "--glow-a-color" => base.glow[0],
        "--glow-b-color" => base.glow[1],
        "--glow-c-color" => base.glow[2],
        _ => Color32::from_rgb(0xb0, 0x7c, 0xf0),
    }
}

/// A store theme's little picture of the app (Themes.tsx ThemePreview): background, glows, panels, accent.
fn paint_store_preview(p: &egui::Painter, r: Rect, base: &str, vars: &Value) {
    let vars: HashMap<String, String> = serde_json::from_value(vars.clone()).unwrap_or_default();
    let th = Theme::build(base, false, None, Some(&vars));
    let p = p.with_clip_rect(r);
    p.rect_filled(r, 10.0, th.deep);
    for (i, (x, y)) in [(0.25, 0.3), (0.8, 0.2), (0.6, 0.9)].iter().enumerate() {
        let c = r.min + vec2(r.width() * x, r.height() * y);
        for k in (1..=12).rev() {
            let f = k as f32 / 12.0;
            p.circle_filled(c, r.width() * 0.45 * f, alpha(th.glow[i], 0.05 * (1.0 - f) * th.glow_strength.min(1.5)));
        }
    }
    let g = 4.0;
    let rail = Rect::from_min_size(r.min + vec2(g, g), vec2(14.0, r.height() - 2.0 * g));
    let side = Rect::from_min_size(pos2(rail.max.x + g, r.min.y + g), vec2(34.0, r.height() - 2.0 * g));
    let main = Rect::from_min_max(pos2(side.max.x + g, r.min.y + g), r.max - vec2(g, g));
    for (x, a) in [(rail, th.glass), (side, th.glass), (main, th.glass_strong)] {
        p.rect_filled(x, 5.0, alpha(th.panel, a));
    }
    p.circle_filled(rail.center_top() + vec2(0.0, 8.0), 5.0, th.accent);
    for i in 0..3 {
        p.rect_filled(Rect::from_min_size(side.min + vec2(4.0, 6.0 + i as f32 * 9.0), vec2(24.0, 4.0)), 2.0, alpha(th.text, 0.35));
        p.rect_filled(Rect::from_min_size(main.min + vec2(6.0, 8.0 + i as f32 * 12.0), vec2(main.width() * (0.7 - i as f32 * 0.15), 4.0)), 2.0, alpha(th.text, 0.3));
    }
    p.rect_filled(Rect::from_min_size(pos2(main.min.x + 6.0, main.max.y - 12.0), vec2(main.width() - 12.0, 7.0)), 3.0, alpha(th.accent, 0.8));
}
