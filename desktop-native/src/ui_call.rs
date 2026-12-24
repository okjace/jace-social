//! The Call tab: the call or voice / stage channel you're in, over the whole main panel (like the
//! website's VoiceRoom in server/components/Voice.tsx). Everyone as a tile (a green ring while
//! they talk), on a stage the speakers and the audience apart, shared screens big, and the call's
//! buttons. Opened from the call bar in the sidebar or the top bar of the call's chat.

use crate::app::{App, Page, View};
use crate::fonts::bold;
use crate::models::Target;
use crate::theme::{Theme, alpha};
use crate::ui::{avatar_raw, short};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};

const GREEN: Color32 = Color32::from_rgb(0x3d, 0xdc, 0x84);

/// One person in the call.
struct Who {
    uuid: String,
    name: String,
    avatar: Option<String>,
    muted: bool,
    deafened: bool,
    streaming: bool,
    /// on a stage: speaking (true) or in the audience (false); None: not a stage
    speaker: Option<bool>,
}

impl App {
    /// Open the Call tab (where you are stays as it is: the sidebar keeps its list).
    pub fn open_call_view(&mut self) {
        if !self.calls.active() {
            return;
        }
        self.open = None;
        self.forum = None;
        self.page = Some(Page::Call);
    }

    /// Whether the call you're in belongs to this chat (its top bar then has 📺 for the Call tab).
    pub fn call_is_here(&self, target: &Target) -> bool {
        let v = self.calls.view.lock();
        match (target, &v.dm, &v.room) {
            (Target::Direct(u), Some(d), _) => d.peer == *u,
            (Target::Channel(c), _, Some(rm)) => rm.channel == *c,
            _ => false,
        }
    }

    /// Back to the call's chat or channel.
    fn open_call_chat(&mut self) {
        let (dm, room) = {
            let v = self.calls.view.lock();
            (v.dm.clone(), v.room.clone())
        };
        self.page = None;
        if let Some(d) = dm {
            self.view = View::Home;
            self.open_chat(Target::Direct(d.peer));
        } else if let Some(rm) = room {
            match rm.server {
                Some(sid) => {
                    self.view = View::Server(sid);
                    self.open_chat(Target::Channel(rm.channel));
                }
                None => {
                    self.view = View::Home;
                    self.open_chat(Target::Channel(rm.channel));
                }
            }
        }
    }

    pub fn call_page(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Theme) {
        if !self.calls.active() {
            self.page = None;
            return;
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        let (dm, room, screens, connected, my_mute, my_deaf, sharing, no_mic) = {
            let v = self.calls.view.lock();
            (v.dm.clone(), v.room.clone(), v.screens.clone(), v.connected.clone(), v.muted, v.deafened, v.sharing, v.no_mic)
        };
        let me = self.me_uuid();
        let mut people: Vec<Who> = vec![];
        if let Some(d) = &dm {
            let p = self.people.get(&d.peer).cloned().unwrap_or_default();
            people.push(Who { uuid: d.peer.clone(), name: d.name.clone(), avatar: p.avatar_url.clone(), muted: false, deafened: false, streaming: false, speaker: None });
            let m = self.me.clone().unwrap_or_default();
            people.push(Who { uuid: me.clone(), name: m.shown_name().to_string(), avatar: m.avatar_url.clone(), muted: my_mute, deafened: my_deaf, streaming: sharing, speaker: None });
        } else if let Some(rm) = &room {
            for p in &rm.participants {
                let person = p.person.clone().or_else(|| self.people.get(&p.uuid).cloned()).unwrap_or_default();
                people.push(Who { uuid: p.uuid.clone(), name: person.shown_name().to_string(), avatar: person.avatar_url.clone(), muted: p.muted, deafened: p.deafened, streaming: p.streaming, speaker: p.speaker });
            }
        }
        let stage = people.iter().any(|w| w.speaker.is_some());

        // ---- the top bar: what call, its state, back to its chat
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), 56.0));
        let (icon, title, status, color) = if let Some(d) = &dm {
            let time = d.since.map(|s| { let n = s.elapsed().as_secs(); format!(" · {}:{:02}", n / 60, n % 60) }).unwrap_or_default();
            let (st, c) = match d.phase {
                crate::calls::Phase::Calling => ("Calling…".to_string(), t.yellow),
                crate::calls::Phase::Ringing => ("Incoming call".to_string(), t.yellow),
                crate::calls::Phase::InCall if d.connected => (format!("In a call{time}"), GREEN),
                crate::calls::Phase::InCall => ("Connecting…".to_string(), t.yellow),
            };
            ("📞", d.name.clone(), st, c)
        } else if let Some(rm) = &room {
            let others = rm.participants.iter().filter(|p| p.uuid != me).count();
            let ok = !rm.connecting && (others == 0 || rm.participants.iter().any(|p| connected.contains(&p.uuid)));
            let st = if rm.connecting { "Joining…".to_string() } else if ok { format!("Voice connected · {} here", rm.participants.len()) } else { "Connecting…".to_string() };
            (if stage { "🎭" } else { "🔊" }, rm.name.clone(), st, if ok { GREEN } else { t.yellow })
        } else {
            return;
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(head.shrink2(vec2(18.0, 10.0))), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new(icon).size(t.font_size * 1.3));
                ui.label(bold(short(&title, 40)).size(t.font_size * 1.1));
                if stage {
                    ui.label(RichText::new("STAGE").size(10.0).strong().color(t.on_accent).background_color(t.accent));
                }
                ui.label(RichText::new(&status).color(color).size(t.font_size * 0.85));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("💬  Open chat").on_hover_text("The chat this call belongs to").clicked() {
                        self.open_call_chat();
                    }
                });
            });
        });
        ui.painter().hline(rect.x_range(), head.max.y, Stroke::new(1.0, t.glass_line()));

        // ---- the call's buttons, at the bottom
        let bar_h = 76.0;
        let bar = Rect::from_min_max(pos2(rect.min.x, rect.max.y - bar_h), rect.max);
        let body = Rect::from_min_max(pos2(rect.min.x + 18.0, head.max.y + 14.0), pos2(rect.max.x - 18.0, bar.min.y - 6.0));

        // ---- screens big (the picked one, or someone else's first), people below
        let mut keys: Vec<String> = screens.keys().cloned().collect();
        keys.sort();
        let people_area = if keys.is_empty() {
            body
        } else {
            let strip = if stage { 132.0 } else { 112.0 };
            let area = Rect::from_min_max(body.min, pos2(body.max.x, body.max.y - strip - 10.0));
            let main_key = self.focused_screen.clone().filter(|k| screens.contains_key(k)).unwrap_or_else(|| keys.iter().find(|k| !k.starts_with(&format!("{me}/"))).cloned().unwrap_or(keys[0].clone()));
            let thumbs: Vec<String> = keys.iter().filter(|k| **k != main_key).cloned().collect();
            let tw = if thumbs.is_empty() { 0.0 } else { (area.width() * 0.2).min(240.0) };
            let big = Rect::from_min_max(area.min, pos2(area.max.x - if tw > 0.0 { tw + 10.0 } else { 0.0 }, area.max.y));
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
                if ui.interact(tr, egui::Id::new(("call-thumb", &k)), Sense::click()).on_hover_text("Show this one big").clicked() {
                    self.focused_screen = Some(k.clone());
                }
                y = tr.max.y + 10.0;
            }
            Rect::from_min_max(pos2(body.min.x, area.max.y + 10.0), body.max)
        };

        let reachable = |w: &Who| w.uuid == me || dm.is_some() || connected.contains(&w.uuid);
        if stage {
            // On stage (big tiles), then the audience (small ones)
            let (speakers, audience): (Vec<&Who>, Vec<&Who>) = people.iter().partition(|w| w.speaker == Some(true));
            let aud_h = if audience.is_empty() { 0.0 } else if keys.is_empty() { (people_area.height() * 0.32).clamp(90.0, 200.0) } else { 0.0 };
            let top = Rect::from_min_max(people_area.min, pos2(people_area.max.x, people_area.max.y - aud_h));
            let label_h = 22.0;
            ui.painter().text(top.min, Align2::LEFT_TOP, format!("ON STAGE — {}", speakers.len()), FontId::proportional(11.0), t.muted);
            let grid = Rect::from_min_max(pos2(top.min.x, top.min.y + label_h), top.max);
            if speakers.is_empty() {
                ui.painter().text(grid.center(), Align2::CENTER_CENTER, "Nobody's speaking yet", FontId::proportional(t.font_size), t.muted);
            } else {
                self.tiles(ui, t, grid, &speakers, &reachable, keys.is_empty());
            }
            if aud_h > 0.0 {
                let ar = Rect::from_min_max(pos2(people_area.min.x, people_area.max.y - aud_h + 8.0), people_area.max);
                ui.painter().text(ar.min, Align2::LEFT_TOP, format!("AUDIENCE — {}", audience.len()), FontId::proportional(11.0), t.muted);
                let mut x = ar.min.x;
                let mut y = ar.min.y + label_h;
                for w in &audience {
                    if x + 64.0 > ar.max.x {
                        x = ar.min.x;
                        y += 72.0;
                    }
                    if y + 64.0 > ar.max.y {
                        break;
                    }
                    let a = Rect::from_min_size(pos2(x + 12.0, y), vec2(40.0, 40.0));
                    avatar_raw(ui, &mut self.images, t, a, &w.name, w.avatar.as_deref(), &w.uuid, None);
                    ui.painter().text(pos2(a.center().x, a.max.y + 10.0), Align2::CENTER_CENTER, short(&w.name, 9), FontId::proportional(11.0), t.muted);
                    if ui.interact(a, egui::Id::new(("aud", &w.uuid)), Sense::click()).on_hover_text(&w.name).clicked() {
                        self.open_profile(&w.uuid);
                    }
                    x += 64.0;
                }
            }
        } else {
            let all: Vec<&Who> = people.iter().collect();
            self.tiles(ui, t, people_area, &all, &reachable, keys.is_empty());
        }

        // ---- buttons
        let can_speak = room.as_ref().is_none_or(|r| r.can_speak);
        let can_share = dm.as_ref().is_some_and(|d| d.phase == crate::calls::Phase::InCall) || room.as_ref().is_some_and(|r| r.can_stream && !r.connecting);
        let ringing = dm.as_ref().is_some_and(|d| d.phase == crate::calls::Phase::Ringing);
        let mut buttons: Vec<(&str, bool, String, u8)> = vec![];
        if ringing {
            buttons.push(("📞", false, "Answer".into(), 2));
            buttons.push(("✕", false, "Decline".into(), 3));
        } else {
            let mic_tip = if !can_speak { "You're in the audience".to_string() } else if no_mic { "No microphone found".into() } else if my_mute { "Unmute".into() } else { "Mute".into() };
            buttons.push((if my_mute || no_mic || !can_speak { "🔇" } else { "🎤" }, my_mute || no_mic, mic_tip, 0));
            if room.is_some() {
                buttons.push(("🎧", my_deaf, if my_deaf { "Undeafen".into() } else { "Deafen (hear nobody)".into() }, 1));
            }
            if can_share {
                buttons.push(("🖥", sharing, if sharing { "Stop sharing your screen".into() } else { "Share your screen".into() }, 4));
            }
            buttons.push(("📞", false, if room.is_some() { "Leave".into() } else { "Hang up".into() }, 3));
        }
        let size = 52.0;
        let gap = 14.0;
        let total = buttons.len() as f32 * size + (buttons.len() as f32 - 1.0) * gap;
        let mut x = bar.center().x - total / 2.0;
        for (icon, on, tip, kind) in buttons {
            let r = Rect::from_min_size(pos2(x, bar.center().y - size / 2.0), vec2(size, size));
            let resp = ui.interact(r, egui::Id::new(("call-btn", kind, icon)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&tip);
            let hov = crate::motion::fade(ui.ctx(), resp.id, resp.hovered());
            let fill = match kind {
                2 => GREEN,
                3 => t.red,
                _ if on => alpha(t.red, 0.85),
                _ => alpha(t.text, 0.10 + 0.08 * hov),
            };
            let fill = if matches!(kind, 2 | 3) { alpha(fill, 0.85 + 0.15 * hov) } else { fill };
            ui.painter().circle_filled(r.center(), size / 2.0, fill);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, icon, FontId::proportional(20.0), Color32::WHITE);
            if resp.clicked() {
                match (kind, icon) {
                    (2, _) => self.calls.answer(),
                    (3, "✕") => self.calls.decline(),
                    (3, _) => {
                        if room.is_some() { self.calls.leave() } else { self.calls.hang_up() }
                    }
                    (0, _) if can_speak && !no_mic => self.calls.set_muted(!my_mute),
                    (1, _) => self.calls.set_deafened(!my_deaf),
                    (4, _) => self.calls.share(!sharing),
                    _ => {}
                }
            }
            x += size + gap;
        }
    }

    /// People as cards in a grid that fills `area` (small ones in a row when screens are shown).
    fn tiles(&mut self, ui: &mut egui::Ui, t: &Theme, area: Rect, list: &[&Who], reachable: &dyn Fn(&Who) -> bool, roomy: bool) {
        let n = list.len().max(1);
        // pick the column count that gives the biggest cards
        let gap = 12.0;
        let (mut cols, mut cw, mut ch) = (1usize, 0.0f32, 0.0f32);
        for c in 1..=n {
            let rows = n.div_ceil(c);
            let w = ((area.width() - gap * (c as f32 - 1.0)) / c as f32).min(if roomy { 360.0 } else { 150.0 });
            let h = ((area.height() - gap * (rows as f32 - 1.0)) / rows as f32).min(w * 0.75);
            if h >= 60.0 && h * w > ch * cw {
                (cols, cw, ch) = (c, w, h);
            }
        }
        if cw <= 0.0 {
            cols = n;
            cw = ((area.width() - gap * (n as f32 - 1.0)) / n as f32).max(60.0);
            ch = area.height().min(cw * 0.75);
        }
        let rows = n.div_ceil(cols);
        let grid_h = rows as f32 * ch + (rows as f32 - 1.0) * gap;
        let y0 = area.min.y + ((area.height() - grid_h) / 2.0).max(0.0);
        for (i, w) in list.iter().enumerate() {
            let (row, col) = (i / cols, i % cols);
            let in_row = if row == rows - 1 { n - row * cols } else { cols };
            let row_w = in_row as f32 * cw + (in_row as f32 - 1.0) * gap;
            let x0 = area.center().x - row_w / 2.0;
            let r = Rect::from_min_size(pos2(x0 + col as f32 * (cw + gap), y0 + row as f32 * (ch + gap)), vec2(cw, ch));
            let talking = !w.muted && self.calls.level(&w.uuid) > 0.06;
            ui.painter().rect_filled(r, 14.0, alpha(t.panel2, 0.9));
            ui.painter().rect_stroke(r, 14.0, if talking { Stroke::new(2.5, GREEN) } else { Stroke::new(1.0, t.glass_line()) }, egui::StrokeKind::Inside);
            let a = (ch * 0.48).min(cw * 0.5).clamp(32.0, 112.0);
            let ar = Rect::from_center_size(pos2(r.center().x, r.center().y - 8.0), vec2(a, a));
            if talking {
                ui.painter().circle_stroke(ar.center(), a / 2.0 + 4.0, Stroke::new(3.0, GREEN));
            }
            avatar_raw(ui, &mut self.images, t, ar, &w.name, w.avatar.as_deref(), &w.uuid, None);
            if !reachable(w) {
                ui.painter().circle_filled(ar.center(), a / 2.0, alpha(t.deep, 0.55));
            }
            // name, and what they've turned off
            let mut label = short(&w.name, 18);
            if w.uuid == self.me_uuid() {
                label.push_str(" (you)");
            }
            let g = ui.painter().layout_no_wrap(label, FontId::proportional(t.font_size * 0.82), t.text);
            let lr = Rect::from_min_size(pos2(r.min.x + 10.0, r.max.y - g.size().y - 14.0), g.size() + vec2(12.0, 6.0));
            ui.painter().rect_filled(lr, 7.0, alpha(Color32::BLACK, 0.35));
            ui.painter().galley(lr.min + vec2(6.0, 3.0), g, t.text);
            let mut ix = r.max.x - 14.0;
            for (on, icon) in [(w.deafened, "🎧"), (w.muted, "🔇"), (w.streaming, "🖥")] {
                if on {
                    let c = pos2(ix - 10.0, r.max.y - 22.0);
                    ui.painter().circle_filled(c, 12.0, alpha(Color32::BLACK, 0.45));
                    ui.painter().text(c, Align2::CENTER_CENTER, icon, FontId::proportional(12.0), if icon == "🖥" { t.accent } else { t.red });
                    ix -= 28.0;
                }
            }
            if ui.interact(r, egui::Id::new(("call-tile", &w.uuid)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{} - profile", w.name)).clicked() {
                self.open_profile(&w.uuid);
            }
        }
    }
}
