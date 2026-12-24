//! A conversation: the message list and the message box.
//!
//! The list is virtualised: every message's layout (text galleys, picture and reaction boxes) is
//! made once per width and cached, so the list knows its full height up front, but only the rows
//! on screen are painted. Scrolling stays smooth with thousands of messages, and loading older
//! history keeps your place.

use crate::app::App;
use crate::markdown::{self, Kind};
use crate::models::*;
use crate::theme::alpha;
use crate::ui::avatar;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Galley, Rect, Sense, Stroke, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::sync::Arc;

const GUTTER: f32 = 68.0;
const RIGHT_PAD: f32 = 18.0;
const QUICK: [&str; 10] = ["👍", "❤", "😂", "😮", "😢", "🔥", "🎉", "👀", "✅", "💯"];

pub struct Piece {
    pub galley: Arc<Galley>,
    pub at: Vec2,
    pub kind: Kind,
    pub links: Vec<(std::ops::Range<usize>, String)>,
    pub mentions: Vec<(std::ops::Range<usize>, String)>,
    pub spoiler: bool,
}

pub struct ImageBox {
    pub url: String,
    pub rect: Rect,
    pub name: String,
}

pub struct FileBox {
    pub url: String,
    pub rect: Rect,
    pub name: Arc<Galley>,
    pub size: Arc<Galley>,
}

pub struct ChipBox {
    pub emoji: String,
    pub me: bool,
    pub rect: Rect,
    pub galley: Arc<Galley>,
}

pub struct RowLayout {
    pub width: f32,
    pub sig: u64,
    pub height: f32,
    pub header: bool,
    pub divider: Option<Arc<Galley>>,
    pub divider_y: f32,
    pub name: Option<(Arc<Galley>, Vec2)>,
    pub time: Option<(Arc<Galley>, Vec2)>,
    pub reply: Option<(Arc<Galley>, Vec2, i64)>,
    pub pieces: Vec<Piece>,
    pub images: Vec<ImageBox>,
    pub files: Vec<FileBox>,
    pub chips: Vec<ChipBox>,
    pub mention: bool,
    pub system: bool,
    pub top: f32,
    pub accessible: String,
}

fn sig(m: &Message, header: bool, divider: bool, revealed: bool, generation: u64, extra: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    m.body.hash(&mut h);
    m.edited_at.hash(&mut h);
    m.pinned_at.is_some().hash(&mut h);
    header.hash(&mut h);
    divider.hash(&mut h);
    revealed.hash(&mut h);
    generation.hash(&mut h);
    extra.hash(&mut h);
    m.reply_to.hash(&mut h);
    m.sender.hash(&mut h);
    for r in m.reactions.iter().flatten() {
        (&r.emoji, r.count, r.me).hash(&mut h);
    }
    for a in m.attachments.iter().flatten() {
        a.url.hash(&mut h);
    }
    for e in m.embeds.iter().flatten() {
        (&e.url, &e.title).hash(&mut h);
    }
    h.finish()
}

fn local(iso: &str) -> Option<chrono::DateTime<chrono::Local>> {
    chrono::DateTime::parse_from_rfc3339(iso).ok().map(|d| d.with_timezone(&chrono::Local))
}

pub fn time_label(iso: &str, h24: bool) -> String {
    let Some(d) = local(iso) else { return String::new() };
    let t = if h24 { d.format("%H:%M").to_string() } else { d.format("%-I:%M %p").to_string() };
    let today = chrono::Local::now().date_naive();
    let day = d.date_naive();
    if day == today {
        format!("Today at {t}")
    } else if Some(day) == today.pred_opt() {
        format!("Yesterday at {t}")
    } else {
        format!("{} {t}", d.format("%d/%m/%Y"))
    }
}

fn day_label(iso: &str) -> String {
    local(iso).map(|d| d.format("%A, %-d %B %Y").to_string()).unwrap_or_default()
}

fn same_day(a: &str, b: &str) -> bool {
    match (local(a), local(b)) {
        (Some(x), Some(y)) => x.date_naive() == y.date_naive(),
        _ => true,
    }
}

fn minutes_between(a: &str, b: &str) -> i64 {
    match (local(a), local(b)) {
        (Some(x), Some(y)) => (y - x).num_minutes().abs(),
        _ => 0,
    }
}

/// One line of text for notifications and reply previews.
pub fn plain_preview(m: &Message, names: &HashMap<String, String>, max: usize) -> String {
    let mut s = m.body.replace('\n', " ");
    // <@uuid> -> @name
    while let Some(i) = s.find("<@") {
        let id = s.get(i + 2..i + 34).unwrap_or("");
        if s.as_bytes().get(i + 34) == Some(&b'>') && id.len() == 32 {
            let n = names.get(id).cloned().unwrap_or_else(|| "someone".into());
            s.replace_range(i..i + 35, &format!("@{n}"));
        } else {
            break;
        }
    }
    let s: String = s.replace("**", "").replace("__", "").replace("~~", "").replace("||", "");
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.push('…');
    }
    if out.trim().is_empty() {
        let n = m.attachments.as_ref().map_or(0, |a| a.len());
        out = match n {
            0 => "Sent a message".into(),
            1 => "Sent a picture or file".into(),
            n => format!("Sent {n} files"),
        };
    }
    out
}

fn human_size(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{:.0} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

impl App {
    fn role_color(&self, uuid: &str) -> Option<Color32> {
        let crate::app::View::Server(sid) = &self.view else { return None };
        let d = self.details.get(sid)?;
        let member = d.members.iter().find(|m| m.uuid == uuid)?;
        let mine = member.roles.as_ref()?;
        let mut roles: Vec<&Role> = d.roles.iter().filter(|r| mine.contains(&r.id) && r.color.is_some()).collect();
        roles.sort_by_key(|r| -r.position);
        roles.first().and_then(|r| crate::theme::hex(r.color.as_deref()?))
    }

    fn server_nick(&self, uuid: &str) -> Option<String> {
        let crate::app::View::Server(sid) = &self.view else { return None };
        let d = self.details.get(sid)?;
        d.members.iter().find(|m| m.uuid == uuid).map(|m| m.shown_name().to_string())
    }

    fn display_name(&self, uuid: &str) -> String {
        self.server_nick(uuid).unwrap_or_else(|| self.name_of(uuid))
    }

    /// Lay out one message (cached by the caller).
    fn layout_row(&self, ui: &egui::Ui, m: &Message, header: bool, divider: bool, revealed: bool, replies: &HashMap<i64, ReplyPreview>, width: f32) -> RowLayout {
        let t = &self.theme;
        let size = t.font_size;
        let painter = ui.painter();
        let me = self.me.as_ref().map(|m| m.uuid.clone()).unwrap_or_default();
        let h24 = self.me.as_ref().and_then(|m| m.settings.time_format.as_deref()) == Some("24h");
        let content_w = (width - GUTTER - RIGHT_PAD).max(80.0);
        let system = m.kind.as_deref() == Some("system");
        let mut y = 0.0;
        let mut out = RowLayout {
            width,
            sig: 0,
            height: 0.0,
            header,
            divider: None,
            divider_y: 0.0,
            name: None,
            time: None,
            reply: None,
            pieces: vec![],
            images: vec![],
            files: vec![],
            chips: vec![],
            mention: false,
            system,
            top: 0.0,
            accessible: String::new(),
        };
        if divider {
            let g = painter.layout_no_wrap(day_label(&m.created_at), FontId::proportional(size * 0.8), t.muted);
            out.divider = Some(g);
            out.divider_y = y + 6.0;
            y += 32.0;
        }
        let compact = self.me.as_ref().is_some_and(|m| m.settings.compact == Some(true));
        y += if header { if compact { 4.0 } else { 10.0 } } else { 0.0 } + if compact { 0.0 } else { t.msg_gap };
        out.top = y;
        let sender = m.sender.clone().unwrap_or_default();
        let sender_name = if m.sender.is_some() { self.display_name(&sender) } else { "Jace Social".into() };
        // replying to...
        if let Some(rid) = m.reply_to {
            let text = match replies.get(&rid) {
                Some(r) => {
                    let who = r.sender.as_deref().map(|s| self.display_name(s)).unwrap_or_else(|| "Someone".into());
                    let names: HashMap<String, String> = HashMap::new();
                    let fake = Message { body: r.body.clone(), attachments: None, ..Default::default() };
                    let body = if r.body.trim().is_empty() && r.attachments.unwrap_or(0) > 0 { "Picture or file".into() } else { plain_preview(&fake, &names, 90) };
                    format!("↪  @{who}  {body}")
                }
                None => "↪  Original message was deleted".into(),
            };
            let g = painter.layout(text, FontId::proportional(size * 0.82), t.muted, content_w);
            out.reply = Some((g.clone(), vec2(GUTTER, y), rid));
            y += g.size().y + 3.0;
            out.header = true;
        }
        let header = out.header;
        if system {
            let g = painter.layout(format!("→  {}", plain_preview(m, &HashMap::new(), 400)), FontId::proportional(size * 0.9), t.muted, content_w);
            out.pieces.push(Piece { galley: g.clone(), at: vec2(GUTTER, y + 2.0), kind: Kind::Text, links: vec![], mentions: vec![], spoiler: false });
            y += g.size().y + 6.0;
            out.height = y + t.msg_gap;
            out.accessible = plain_preview(m, &HashMap::new(), 400);
            return out;
        }
        if header {
            let color = self.role_color(&sender).unwrap_or(t.text);
            let name = painter.layout_job(name_job(&sender_name, size, color));
            let time = painter.layout_no_wrap(time_label(&m.created_at, h24), FontId::proportional(size * 0.75), t.muted);
            let line_h = name.size().y;
            out.time = Some((time.clone(), vec2(GUTTER + name.size().x + 8.0, y + (line_h - time.size().y) / 2.0 + 1.0)));
            out.name = Some((name, vec2(GUTTER, y)));
            y += line_h + 2.0;
        }
        // the text
        let mut body = m.body.clone();
        if body.contains("[[delete-account") {
            body = without_bot_marks(&body);
        }
        if !body.trim().is_empty() {
            let jumbo = markdown::jumbo(&body);
            let name_of = |id: &str| Some(self.display_name(id));
            let role_of = |id: &str| {
                let crate::app::View::Server(sid) = &self.view else { return None };
                let r = self.details.get(sid)?.roles.iter().find(|r| r.id == id)?;
                Some((r.name.clone(), r.color.as_deref().and_then(crate::theme::hex)))
            };
            let cx = markdown::Ctx { theme: t, size: if jumbo { size * 2.2 } else { size }, me: &me, name_of: &name_of, role_of: &role_of, reveal_spoilers: revealed };
            let mut blocks = markdown::render(&body, &cx, content_w);
            if m.edited_at.is_some() {
                if let Some(b) = blocks.iter_mut().rev().find(|b| b.kind == Kind::Text) {
                    b.job.append(" (edited)", 0.0, egui::TextFormat { font_id: FontId::proportional(size * 0.72), color: t.muted, ..Default::default() });
                }
            }
            for b in blocks {
                let (inset, pad) = match b.kind {
                    Kind::Code => (10.0, 8.0),
                    Kind::Quote => (14.0, 1.0),
                    Kind::Text => (0.0, 0.0),
                };
                let g = painter.layout_job(b.job);
                out.pieces.push(Piece { galley: g.clone(), at: vec2(GUTTER + inset, y + pad), kind: b.kind, links: b.links, mentions: b.mentions, spoiler: b.has_spoiler });
                y += g.size().y + pad * 2.0 + 2.0;
            }
        } else if m.edited_at.is_some() {
            // nothing
        }
        // pictures and files
        let max_w = content_w.min(420.0);
        for a in m.attachments.iter().flatten() {
            if a.is_image() {
                let (w, h) = match (a.width, a.height) {
                    (Some(w), Some(h)) if w > 0 && h > 0 => (w as f32, h as f32),
                    _ => (320.0, 220.0),
                };
                let scale = (max_w / w).min(320.0 / h).min(1.0);
                let r = Rect::from_min_size(pos2(GUTTER, y + 4.0), vec2((w * scale).max(40.0), (h * scale).max(40.0)));
                out.images.push(ImageBox { url: a.url.clone(), rect: r, name: a.name.clone() });
                y += r.height() + 8.0;
            } else {
                let name = painter.layout(a.name.clone(), FontId::proportional(size * 0.95), t.accent, max_w - 60.0);
                let sz = painter.layout_no_wrap(human_size(a.size), FontId::proportional(size * 0.75), t.muted);
                let h = name.size().y + sz.size().y + 20.0;
                let r = Rect::from_min_size(pos2(GUTTER, y + 4.0), vec2(max_w.min(360.0), h));
                out.files.push(FileBox { url: a.url.clone(), rect: r, name, size: sz });
                y += h + 8.0;
            }
        }
        // link previews: a card with the site and title
        let show_embeds = self.me.as_ref().is_none_or(|me| me.settings.show_embeds != Some(false));
        for e in m.embeds.iter().flatten().filter(|_| show_embeds).take(3) {
            let Some(title) = e.title.as_deref().filter(|s| !s.is_empty()) else { continue };
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = max_w - 28.0;
            if let Some(s) = &e.site {
                job.append(&format!("{s}\n"), 0.0, egui::TextFormat { font_id: FontId::proportional(size * 0.75), color: t.muted, ..Default::default() });
            }
            job.append(title, 0.0, crate::fonts::bold_format(egui::TextFormat { font_id: FontId::proportional(size * 0.95), color: t.accent, ..Default::default() }));
            if let Some(d) = e.description.as_deref().filter(|d| !d.is_empty()) {
                let d: String = d.chars().take(220).collect();
                job.append(&format!("\n{d}"), 0.0, egui::TextFormat { font_id: FontId::proportional(size * 0.85), color: t.text, ..Default::default() });
            }
            let g = painter.layout_job(job);
            let r = Rect::from_min_size(pos2(GUTTER, y + 4.0), vec2(max_w, g.size().y + 20.0));
            out.pieces.push(Piece {
                galley: g.clone(),
                at: vec2(GUTTER + 14.0, y + 14.0),
                kind: Kind::Quote,
                links: vec![(0..g.text().len(), e.url.clone())],
                mentions: vec![],
                spoiler: false,
            });
            y += r.height() + 8.0;
        }
        // reactions
        let mut x = GUTTER;
        let mut row_y = y + 4.0;
        let mut any = false;
        for r in m.reactions.iter().flatten().filter(|r| r.count > 0) {
            let g = painter.layout_no_wrap(format!("{} {}", r.emoji, r.count), FontId::proportional(size * 0.85), if r.me { t.accent } else { t.text });
            let w = g.size().x + 18.0;
            if x + w > GUTTER + content_w && x > GUTTER {
                x = GUTTER;
                row_y += 30.0;
            }
            out.chips.push(ChipBox { emoji: r.emoji.clone(), me: r.me, rect: Rect::from_min_size(pos2(x, row_y), vec2(w, 26.0)), galley: g });
            x += w + 6.0;
            any = true;
        }
        if any {
            y = row_y + 30.0;
        }
        out.mention = m.mention_everyone == Some(true)
            || m.mentions.iter().flatten().any(|u| *u == me)
            || m.mention_roles.as_ref().is_some_and(|rs| {
                let crate::app::View::Server(sid) = &self.view else { return false };
                self.details
                    .get(sid)
                    .and_then(|d| d.members.iter().find(|p| p.uuid == me))
                    .and_then(|p| p.roles.as_ref())
                    .is_some_and(|mine| rs.iter().any(|r| mine.contains(r)))
            });
        out.height = y + t.msg_gap + 2.0;
        out.accessible = format!("{sender_name}, {}: {}", time_label(&m.created_at, h24), plain_preview(m, &HashMap::new(), 2000));
        out
    }

    /// The whole conversation view (header is drawn by the caller).
    pub fn chat_view(&mut self, ui: &mut egui::Ui, t: &Target) {
        let key = t.key();
        if !self.chats.contains_key(&key) {
            return;
        }
        let composer_h = self.composer_height(&key);
        let full = ui.available_rect_before_wrap();
        let list_rect = Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - composer_h));
        let comp_rect = Rect::from_min_max(pos2(full.min.x, full.max.y - composer_h), full.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| self.message_list(ui, t));
        ui.scope_builder(egui::UiBuilder::new().max_rect(comp_rect), |ui| self.composer(ui, t));
        ui.advance_cursor_after_rect(full);
    }

    fn message_list(&mut self, ui: &mut egui::Ui, t: &Target) {
        let key = t.key();
        let width = ui.available_width();
        let generation = self.theme_gen;
        // layouts for every message (cached; only new or changed ones are laid out again)
        let (msgs, revealed, replies, loaded, loading_older, has_more) = {
            let c = &self.chats[&key];
            (c.messages.clone(), c.revealed.clone(), c.replies.clone(), c.loaded, c.loading_older, c.has_more)
        };
        let compact = self.me.as_ref().is_some_and(|m| m.settings.compact == Some(true));
        let show_avatars = self.me.as_ref().is_none_or(|m| m.settings.show_avatars != Some(false));
        let embeds_off = self.me.as_ref().is_some_and(|me| me.settings.show_embeds == Some(false));
        let extra = self.details.len() as u64 + self.people.len() as u64 + if compact { 1 << 40 } else { 0 } + if embeds_off { 1 << 41 } else { 0 };
        let mut heights = Vec::with_capacity(msgs.len());
        let mut fresh: Vec<(i64, RowLayout)> = vec![];
        {
            let chat = &self.chats[&key];
            for (i, m) in msgs.iter().enumerate() {
                let prev = i.checked_sub(1).map(|p| &msgs[p]);
                let divider = prev.is_none_or(|p| !same_day(&p.created_at, &m.created_at));
                let header = divider
                    || m.reply_to.is_some()
                    || prev.is_none_or(|p| p.sender != m.sender || p.kind.as_deref() == Some("system") || minutes_between(&p.created_at, &m.created_at) > 7);
                let rv = revealed.contains(&m.id);
                let s = sig(m, header, divider, rv, generation, extra);
                match chat.layouts.get(&m.id) {
                    Some(l) if l.sig == s && (l.width - width).abs() < 0.5 => heights.push(l.height),
                    _ => {
                        let mut l = self.layout_row(ui, m, header, divider, rv, &replies, width);
                        l.sig = s;
                        heights.push(l.height);
                        fresh.push((m.id, l));
                    }
                }
            }
        }
        let chat = self.chats.get_mut(&key).unwrap();
        for (id, l) in fresh {
            chat.layouts.insert(id, l);
        }
        if chat.layouts.len() > msgs.len() + 200 {
            let ids: std::collections::HashSet<i64> = msgs.iter().map(|m| m.id).collect();
            chat.layouts.retain(|k, _| ids.contains(k));
        }
        let top_pad = 56.0;
        let total: f32 = top_pad + heights.iter().sum::<f32>() + 12.0;
        // older messages arrived above: move down by their height, so what you were reading stays put
        if let Some(old) = chat.prepend_height {
            if !chat.loading_older {
                if total > old + 0.5 {
                    chat.pending_offset = Some(chat.last_offset + total - old);
                }
                chat.prepend_height = None;
            }
        }
        let motion = crate::motion::on(ui.ctx());
        let mut scroll = egui::ScrollArea::vertical().id_salt(("chat", &key)).auto_shrink(false).stick_to_bottom(true).animated(motion);
        // after sending: glide down to it (unless it's far: then jump)
        let mut glide_to_bottom = false;
        if std::mem::take(&mut chat.smooth_bottom) {
            let bottom = (total - ui.available_height()).max(0.0);
            if motion && bottom - chat.last_offset < ui.available_height() * 3.0 {
                glide_to_bottom = true;
            } else {
                chat.pending_offset = Some(f32::MAX);
            }
        }
        if let Some(o) = chat.pending_offset.take() {
            // f32::MAX means "the bottom"
            let bottom = (total - ui.available_height()).max(0.0);
            scroll = scroll.vertical_scroll_offset(o.clamp(0.0, bottom));
        }
        let theme = self.theme.clone();
        let mut actions: Vec<RowAction> = vec![];
        let me = self.me.as_ref().map(|m| m.uuid.clone()).unwrap_or_default();
        let can_react = true;
        let can_pin = self.can_pin(t);
        let can_manage = matches!(t, Target::Channel(_)) && self.chats[&key].perms.is_some_and(|p| crate::models::perm::has(p, crate::models::perm::MANAGE_MESSAGES));
        let highlight = self.chats[&key].highlight.filter(|(_, at)| at.elapsed().as_secs_f32() < 2.0).map(|(id, at)| (id, at.elapsed().as_secs_f32()));
        if highlight.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
        let developer = self.developer();
        let recent = self.prefs.recent_emoji.clone();
        let tools = Tools { me: &me, developer, compact, show_avatars, recent: &recent, can_react, can_pin, can_manage, highlight };
        let out = scroll.show_viewport(ui, |ui, vp| {
            ui.set_min_height(total);
            ui.set_min_width(width);
            let origin = ui.min_rect().min;
            if !loaded {
                ui.painter().text(origin + vec2(width / 2.0, vp.min.y + 80.0), Align2::CENTER_CENTER, "Loading messages…", FontId::proportional(theme.font_size), theme.muted);
                return;
            }
            // the top: older messages loading, or the start of the conversation
            let top_text = if loading_older {
                "Loading older messages…"
            } else if has_more {
                ""
            } else if msgs.is_empty() {
                "No messages yet - say hi!"
            } else {
                "This is the start of the conversation"
            };
            if vp.min.y < top_pad {
                ui.painter().text(origin + vec2(GUTTER, 28.0), Align2::LEFT_CENTER, top_text, FontId::proportional(theme.font_size * 0.9), theme.muted);
            }
            if glide_to_bottom {
                ui.scroll_to_rect(Rect::from_min_size(origin + vec2(0.0, total - 1.0), vec2(1.0, 1.0)), Some(egui::Align::BOTTOM));
            }
            let mut y = top_pad;
            let chat = self.chats.get(&key).unwrap();
            for (i, m) in msgs.iter().enumerate() {
                let h = heights[i];
                if y + h >= vp.min.y - 200.0 && y <= vp.max.y + 200.0 {
                    if let Some(l) = chat.layouts.get(&m.id) {
                        let rect = Rect::from_min_size(origin + vec2(0.0, y), vec2(width, h));
                        // a message that just came slides up 10 px and fades in
                        let p = chat.arrived.get(&m.id).map_or(1.0, |at| crate::motion::since(ui.ctx(), *at, crate::motion::NORMAL));
                        if m.id < 0 {
                            // still sending: dimmed until the server has it
                            let r = rect.translate(vec2(0.0, (1.0 - p) * 10.0));
                            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                                ui.multiply_opacity(0.55 * p);
                                paint_row(ui, &theme, &mut self.images, l, m, r, &tools, &mut actions);
                            });
                        } else if p < 1.0 {
                            let r = rect.translate(vec2(0.0, (1.0 - p) * 10.0));
                            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                                ui.multiply_opacity(p);
                                paint_row(ui, &theme, &mut self.images, l, m, r, &tools, &mut actions);
                            });
                        } else {
                            paint_row(ui, &theme, &mut self.images, l, m, rect, &tools, &mut actions);
                        }
                    }
                }
                y += h;
            }
        });
        let chat = self.chats.get_mut(&key).unwrap();
        chat.last_offset = out.state.offset().y;
        let near_top = out.state.offset().y < 400.0;
        if near_top && loaded && has_more && !loading_older && !msgs.is_empty() && chat.prepend_height.is_none() {
            chat.prepend_height = Some(total);
            self.load_chat(t, true);
        }
        for a in actions {
            self.row_action(ui.ctx(), t, a);
        }
    }

    fn row_action(&mut self, ctx: &egui::Context, t: &Target, a: RowAction) {
        let key = t.key();
        // a message still sending has no id yet: wait for it
        if let RowAction::Report(id, _) | RowAction::CopyId(id) | RowAction::Edit(id) | RowAction::Pin(id) | RowAction::Reply(id) | RowAction::React(id, _) | RowAction::Delete(id) = &a {
            if *id < 0 {
                return;
            }
        }
        match a {
            RowAction::Reply(id) => {
                if let Some(c) = self.chats.get_mut(&key) {
                    c.reply_to = Some(id);
                }
                ctx.memory_mut(|m| m.request_focus(composer_id(&key)));
            }
            RowAction::React(id, e) => {
                if !QUICK.contains(&e.as_str()) {
                    crate::emoji_picker::remember(&mut self.prefs.recent_emoji, &e);
                    self.prefs.save();
                }
                self.react(t, id, &e);
            }
            RowAction::Copy(text) => ctx.copy_text(text),
            RowAction::Delete(id) => {
                let t2 = t.clone();
                if ctx.input(|i| i.modifiers.shift) {
                    self.delete_message(&t2, id);
                } else {
                    self.ask("Delete this message?", "It's deleted for everyone. (Hold Shift to skip this question.)", "Delete", move |app| app.delete_message(&t2, id));
                }
            }
            // an invite link joins that server here; anything else opens in the browser
            RowAction::Link(url) => self.open_link(&url),
            RowAction::CopyId(id) => ctx.copy_text(id.to_string()),
            RowAction::Report(id, sender) => {
                let scope = if matches!(t, Target::Direct(_)) { "d" } else { "c" };
                let name = self.name_of(&sender);
                self.report(serde_json::json!({ "scope": scope, "message_id": id }), format!("Report {name}'s message"), "Jace Social's staff see this report and the message. They won't be told who sent it.".into());
            }
            RowAction::Image(url) => self.lightbox = Some(url),
            RowAction::Reveal(id) => {
                if let Some(c) = self.chats.get_mut(&key) {
                    c.revealed.insert(id);
                }
            }
            RowAction::Person(uuid) => self.open_profile(&uuid),
            RowAction::JumpTo(id) => self.jump_to(t, id),
            RowAction::Edit(id) => self.start_edit(t, id),
            RowAction::Pin(id) => self.toggle_pin(t, id),
        }
    }

    fn composer_height(&self, key: &str) -> f32 {
        let c = &self.chats[key];
        let lines = c.draft.lines().count().clamp(1, 8) as f32;
        let mut h = 24.0 + lines * (self.theme.font_size * 1.3) + 22.0;
        if c.reply_to.is_some() || c.editing.is_some() {
            h += 30.0;
        }
        if !c.files.is_empty() {
            h += 92.0;
        }
        h + 22.0 // typing line
    }

    fn composer(&mut self, ui: &mut egui::Ui, t: &Target) {
        let key = t.key();
        let theme = self.theme.clone();
        let rect = ui.max_rect();
        // who's typing
        let typing: Vec<String> = self.typing.get(&key).map(|v| v.iter().map(|(n, _)| n.clone()).collect()).unwrap_or_default();
        let typing_text = match typing.len() {
            0 => String::new(),
            1 => format!("{} is typing…", typing[0]),
            2 => format!("{} and {} are typing…", typing[0], typing[1]),
            _ => "Several people are typing…".into(),
        };
        let inner = rect.shrink2(vec2(16.0, 0.0));
        ui.painter().text(pos2(inner.min.x + 4.0, rect.max.y - 10.0), Align2::LEFT_CENTER, typing_text, FontId::proportional(theme.font_size * 0.78), theme.muted);
        let box_rect = Rect::from_min_max(inner.min, pos2(inner.max.x, rect.max.y - 22.0));
        // the message box (globals.css .composer form): a rounded field that lights up when you type in it
        let typing_here = ui.memory(|m| m.has_focus(composer_id(&key)));
        let lit = crate::motion::fade(ui.ctx(), egui::Id::new(("composer-lit", &key)), typing_here);
        let line: Color32 = egui::lerp(egui::Rgba::from(theme.glass_line())..=egui::Rgba::from(alpha(theme.accent, 0.55)), lit).into();
        ui.painter().rect(box_rect, CornerRadius::same(theme.radius.max(14.0) as u8), theme.glass_soft_fill(), Stroke::new(1.0, line), egui::StrokeKind::Inside);
        let placeholder = match t {
            Target::Direct(u) => format!("Message @{}", self.name_of(u)),
            Target::Channel(c) => {
                if let Some(g) = self.groups.iter().find(|g| g.id == *c) {
                    format!("Message {}", g.name)
                } else if self.posts.contains_key(c) {
                    "Reply to the post".to_string()
                } else {
                    let name = self.details.values().flat_map(|d| d.channels.iter()).find(|ch| ch.id == *c).map(|ch| ch.name.clone()).unwrap_or_default();
                    format!("Message #{name}")
                }
            }
        };
        // muted on Jace Social by its staff: you can read, but not send
        let modm = self.me.as_ref().and_then(|m| m.moderation.clone()).unwrap_or(serde_json::Value::Null);
        let mod_muted = modm["muted"].as_bool() == Some(true);
        let muted_note = if mod_muted {
            format!(
                "You're muted on Jace Social {}{} - you can read, but not send",
                modm["mute_until"].as_str().map(|u| format!("until {}", time_label(u, false))).unwrap_or_else(|| "for good".into()),
                modm["mute_reason"].as_str().map(|r| format!(" ({r})")).unwrap_or_default()
            )
        } else {
            "You can't send messages here".into()
        };
        let can_send = !mod_muted && self.chats[&key].perms.is_none_or(|p| p & 2 == 2 || p & 1073741824 != 0);
        let reply_name = self.chats[&key].reply_to.and_then(|id| {
            let c = &self.chats[&key];
            c.messages.iter().find(|m| m.id == id).map(|m| m.sender.as_deref().map(|s| self.display_name(s)).unwrap_or_default())
        });
        let send_on_enter = self.me.as_ref().and_then(|m| m.settings.send_on_enter).unwrap_or(true);
        // slash commands: suggestions while the draft is "/name…" with no space yet
        let channel = match t {
            Target::Channel(c) => Some(c.clone()),
            _ => None,
        };
        let draft = self.chats[&key].draft.clone();
        let slash = channel.is_some() && draft.starts_with('/') && !draft.contains(char::is_whitespace);
        if slash {
            if let Some(c) = &channel {
                self.want_commands(c);
            }
        }
        let suggestions: Vec<Command> = if slash {
            let q = draft[1..].to_lowercase();
            channel.as_ref().and_then(|c| self.commands.get(c)).map(|v| v.iter().filter(|c| c.name.to_lowercase().starts_with(&q)).take(8).cloned().collect()).unwrap_or_default()
        } else {
            vec![]
        };
        let last_own = self.last_own(&key);
        let mut edit_last = false;
        let mut cancel_edit = false;
        let mut pick_cmd: Option<String> = None;
        let mut do_send = false;
        let mut pick = false;
        let mut paste = false;
        let mut remove_file: Option<usize> = None;
        let mut typed = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(box_rect.shrink2(vec2(10.0, 8.0))), |ui| {
            let chat = self.chats.get_mut(&key).unwrap();
            if chat.editing.is_some() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("✏ Editing your message - Enter saves, Esc cancels").color(theme.accent).size(theme.font_size * 0.85));
                    if ui.small_button("✕").on_hover_text("Cancel editing").clicked() {
                        cancel_edit = true;
                    }
                });
            } else if let Some(name) = reply_name {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Replying to {name}")).color(theme.muted).size(theme.font_size * 0.85));
                    if ui.small_button("✕").on_hover_text("Cancel reply").clicked() {
                        chat.reply_to = None;
                    }
                });
            } else if chat.reply_to.is_some() {
                chat.reply_to = None;
            }
            if !chat.files.is_empty() {
                ui.horizontal(|ui| {
                    for (i, f) in chat.files.iter().enumerate() {
                        let (r, _) = ui.allocate_exact_size(vec2(80.0, 80.0), Sense::hover());
                        ui.painter().rect_filled(r, 8.0, alpha(theme.deep, 0.6));
                        if f.mime.starts_with("image/") {
                            if let Some((tex, sz)) = self.images.get_bytes(&format!("{}", f.id), &f.data, 160) {
                                let fit = fit_in(sz, r.shrink(4.0));
                                egui::Image::new((tex, fit.size())).corner_radius(6.0).paint_at(ui, fit);
                            }
                        } else {
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, short(&f.name, 10), FontId::proportional(11.0), theme.text);
                        }
                        let x = Rect::from_min_size(pos2(r.max.x - 22.0, r.min.y + 2.0), vec2(20.0, 20.0));
                        let xr = ui.interact(x, ui.id().with(("rm", f.id)), Sense::click());
                        ui.painter().circle_filled(x.center(), 9.0, if xr.hovered() { theme.red } else { alpha(theme.deep, 0.9) });
                        ui.painter().text(x.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(10.0), Color32::WHITE);
                        if xr.on_hover_text("Remove").clicked() {
                            remove_file = Some(i);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.add_enabled_ui(can_send, |ui| crate::ui::icon_btn(ui, &theme, "＋", false)).inner.on_hover_text("Attach pictures or files").clicked() {
                    pick = true;
                }
                let id = composer_id(&key);
                let focused = ui.memory(|m| m.has_focus(id));
                if focused && !suggestions.is_empty() {
                    let n = suggestions.len();
                    ui.input_mut(|i| {
                        if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                            chat.cmd_sel = (chat.cmd_sel + 1) % n;
                        }
                        if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                            chat.cmd_sel = (chat.cmd_sel + n - 1) % n;
                        }
                        if i.consume_key(egui::Modifiers::NONE, egui::Key::Tab) || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                            pick_cmd = Some(suggestions[chat.cmd_sel.min(n - 1)].name.clone());
                        }
                    });
                } else {
                    chat.cmd_sel = 0;
                }
                if focused && send_on_enter && pick_cmd.is_none() {
                    let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                    if enter {
                        do_send = true;
                    }
                }
                if focused && chat.draft.is_empty() && chat.editing.is_none() && last_own.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                    edit_last = true;
                }
                if focused {
                    paste = ui.input(|i| {
                        i.events.iter().any(|e| matches!(e, egui::Event::Paste(s) if s.is_empty()) || matches!(e, egui::Event::Key { key: egui::Key::V, pressed: true, modifiers, .. } if modifiers.command))
                    });
                }
                let w = ui.available_width() - 110.0;
                let te = egui::TextEdit::multiline(&mut chat.draft)
                    .id(id)
                    .hint_text(if can_send { placeholder.as_str() } else { muted_note.as_str() })
                    .desired_rows(1)
                    .desired_width(w)
                    .frame(egui::Frame::NONE)
                    .margin(vec2(4.0, 6.0))
                    .lock_focus(true);
                let r = ui.add_enabled(can_send && !chat.sending, te);
                if r.changed() && !chat.draft.trim().is_empty() {
                    typed = true;
                }
                // Escape cancels a reply or an edit
                if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    chat.reply_to = None;
                    if chat.editing.is_some() {
                        cancel_edit = true;
                    }
                }
                // 😀 the emoji picker (recently used first); the emoji goes in at the end
                let eb = ui.add_enabled_ui(can_send, |ui| crate::ui::icon_btn(ui, &theme, "😀", false)).inner.on_hover_text("Emoji");
                egui::Popup::menu(&eb).id(egui::Id::new(("emoji-picker", &key))).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    let mut tab: usize = ui.ctx().data(|d| d.get_temp(egui::Id::new("emoji-tab"))).unwrap_or(0);
                    if let Some(e) = crate::emoji_picker::picker(ui, &theme, &self.prefs.recent_emoji, &mut tab) {
                        chat.draft.push_str(&e);
                        crate::emoji_picker::remember(&mut self.prefs.recent_emoji, &e);
                        self.prefs.save();
                        ui.ctx().memory_mut(|m| m.request_focus(id));
                    }
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("emoji-tab"), tab));
                });
                let label = if chat.sending { "…" } else if chat.editing.is_some() { "Save" } else { "Send" };
                let send_btn = egui::Button::new(crate::fonts::bold(label).color(theme.on_accent)).fill(theme.accent).stroke(Stroke::NONE).corner_radius(16.0).min_size(vec2(64.0, 32.0));
                if ui.add_enabled(can_send && !chat.sending, send_btn).clicked() {
                    do_send = true;
                }
            });
        });
        // the slash command list, above the message box
        if !suggestions.is_empty() {
            let sel = self.chats[&key].cmd_sel.min(suggestions.len() - 1);
            let h = suggestions.len() as f32 * 44.0 + 12.0;
            let area = Rect::from_min_size(pos2(box_rect.min.x, box_rect.min.y - h - 6.0), vec2(box_rect.width().min(520.0), h));
            egui::Area::new(egui::Id::new(("slash", &key))).order(egui::Order::Foreground).fixed_pos(area.min).show(ui.ctx(), |ui| {
                egui::Frame::new().fill(theme.panel2).corner_radius(12.0).stroke(Stroke::new(1.0, theme.glass_line())).inner_margin(6.0).show(ui, |ui| {
                    ui.set_width(area.width() - 12.0);
                    for (i, c) in suggestions.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
                        if i == sel || resp.hovered() {
                            ui.painter().rect_filled(r, 8.0, alpha(theme.text, 0.08));
                        }
                        let ar = Rect::from_min_size(r.min + vec2(6.0, 7.0), vec2(28.0, 28.0));
                        crate::ui::avatar_raw(ui, &mut self.images, &theme, ar, &c.bot_name, c.avatar_url.as_deref(), &c.bot, None);
                        let opts: String = c.options.iter().map(|o| if o.required == Some(true) { format!(" <{}>", o.name) } else { format!(" [{}]", o.name) }).collect();
                        ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 13.0), Align2::LEFT_CENTER, format!("/{}{}", c.name, opts), FontId::proportional(theme.font_size * 0.95), theme.text);
                        ui.painter().text(pos2(ar.max.x + 10.0, r.min.y + 30.0), Align2::LEFT_CENTER, short(&format!("{} - {}", c.bot_name, c.description), 70), FontId::proportional(theme.font_size * 0.75), theme.muted);
                        if resp.clicked() {
                            pick_cmd = Some(c.name.clone());
                        }
                    }
                });
            });
        }
        if let Some(name) = pick_cmd {
            if let Some(c) = self.chats.get_mut(&key) {
                c.draft = format!("/{name} ");
                c.cmd_sel = 0;
            }
            let id = composer_id(&key);
            ui.ctx().memory_mut(|m| m.request_focus(id));
            if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
                let n = self.chats[&key].draft.chars().count();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(n))));
                st.store(ui.ctx(), id);
            }
        }
        if cancel_edit {
            self.cancel_edit(&key);
        }
        if edit_last {
            if let Some(id) = last_own {
                self.start_edit(t, id);
            }
        }
        if let Some(i) = remove_file {
            if let Some(c) = self.chats.get_mut(&key) {
                c.files.remove(i);
            }
        }
        if typed {
            self.typed();
        }
        if pick {
            self.pick_files();
        }
        if paste {
            self.paste_image();
        }
        if do_send {
            self.send();
            ui.memory_mut(|m| m.request_focus(composer_id(&key)));
        }
    }
}

pub fn composer_id(key: &str) -> egui::Id {
    egui::Id::new(("composer", key))
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

fn name_job(name: &str, size: f32, color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let f = crate::fonts::bold_format(egui::TextFormat { font_id: FontId::new(size, FontFamily::Proportional), color, ..Default::default() });
    job.append(name, 0.0, f);
    job
}

pub fn fit_in(size: Vec2, r: Rect) -> Rect {
    let s = (r.width() / size.x).min(r.height() / size.y).min(1.0);
    Rect::from_center_size(r.center(), size * s)
}

pub struct Tools<'a> {
    me: &'a str,
    developer: bool,
    compact: bool,
    show_avatars: bool,
    recent: &'a [String],
    can_react: bool,
    can_pin: bool,
    can_manage: bool,
    /// a message jumped to, and how long ago (it fades)
    highlight: Option<(i64, f32)>,
}

pub enum RowAction {
    Report(i64, String),
    CopyId(i64),
    Edit(i64),
    Pin(i64),
    Reply(i64),
    React(i64, String),
    Copy(String),
    Delete(i64),
    Link(String),
    Image(String),
    Reveal(i64),
    Person(String),
    JumpTo(i64),
}

#[allow(clippy::too_many_arguments)]
fn paint_row(
    ui: &mut egui::Ui,
    t: &crate::theme::Theme,
    images: &mut crate::images::Images,
    l: &RowLayout,
    m: &Message,
    rect: Rect,
    tools: &Tools,
    actions: &mut Vec<RowAction>,
) {
    let (me, can_react, recent) = (tools.me, tools.can_react, tools.recent);
    let o = rect.min.to_vec2();
    let row_rect = Rect::from_min_max(pos2(rect.min.x, rect.min.y + l.top - 2.0), rect.max);
    let id = ui.id().with(("msg", m.id));
    let resp = ui.interact(row_rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &l.accessible));
    if !l.system {
        let mine = m.sender.as_deref() == Some(me);
        resp.context_menu(|ui| {
            ui.set_min_width(180.0);
            if ui.button("↩  Reply").clicked() {
                actions.push(RowAction::Reply(m.id));
                ui.close();
            }
            if can_react {
                ui.horizontal(|ui| {
                    for e in QUICK.iter().take(6) {
                        if ui.add(egui::Button::new(egui::RichText::new(*e).size(17.0)).frame(false)).clicked() {
                            actions.push(RowAction::React(m.id, e.to_string()));
                            ui.close();
                        }
                    }
                });
            }
            if mine && m.persona.is_none() && ui.button("✏  Edit").clicked() {
                actions.push(RowAction::Edit(m.id));
                ui.close();
            }
            if tools.can_pin && ui.button(if m.pinned_at.is_some() { "📌  Unpin" } else { "📌  Pin" }).clicked() {
                actions.push(RowAction::Pin(m.id));
                ui.close();
            }
            if ui.button("⧉  Copy text").clicked() {
                actions.push(RowAction::Copy(m.body.clone()));
                ui.close();
            }
            if let Some(s) = m.sender.as_deref().filter(|s| *s != me) {
                if ui.button("👤  Profile").clicked() {
                    actions.push(RowAction::Person(s.to_string()));
                    ui.close();
                }
            }
            if tools.developer && ui.button("#  Copy message ID").clicked() {
                actions.push(RowAction::CopyId(m.id));
                ui.close();
            }
            if !mine && m.sender.as_deref().is_some_and(|s| s != crate::app::JACE_BOT) && ui.button("🚩  Report message").clicked() {
                actions.push(RowAction::Report(m.id, m.sender.clone().unwrap_or_default()));
                ui.close();
            }
            if (mine || tools.can_manage) && ui.button(egui::RichText::new("🗑  Delete").color(t.red)).clicked() {
                actions.push(RowAction::Delete(m.id));
                ui.close();
            }
        });
    }
    let hovered = ui.rect_contains_pointer(row_rect);
    let p = ui.painter();
    if let Some(g) = &l.divider {
        let y = rect.min.y + l.divider_y + 10.0;
        let cx = rect.center().x;
        let half = g.size().x / 2.0 + 12.0;
        p.line_segment([pos2(rect.min.x + 16.0, y), pos2(cx - half, y)], Stroke::new(1.0, t.glass_line()));
        p.line_segment([pos2(cx + half, y), pos2(rect.max.x - 16.0, y)], Stroke::new(1.0, t.glass_line()));
        p.galley(pos2(cx - g.size().x / 2.0, y - g.size().y / 2.0), g.clone(), t.muted);
    }
    if l.mention {
        p.rect_filled(row_rect, 0.0, t.mention_bg());
        p.rect_filled(Rect::from_min_size(row_rect.min, vec2(2.0, row_rect.height())), 0.0, t.yellow);
    } else {
        let hv = crate::motion::fade(ui.ctx(), id.with("hover"), hovered);
        if hv > 0.01 {
            p.rect_filled(row_rect, 0.0, alpha(t.text, 0.035 * hv));
        }
    }
    if let Some((hid, age)) = tools.highlight {
        if hid == m.id {
            p.rect_filled(row_rect, 0.0, alpha(t.accent, 0.25 * (1.0 - age / 2.0).max(0.0)));
        }
    }
    if m.pinned_at.is_some() {
        p.text(pos2(rect.max.x - RIGHT_PAD + 2.0, rect.min.y + l.top + 10.0), Align2::LEFT_CENTER, "📌", FontId::proportional(11.0), t.muted);
    }
    // avatar on the first message of a group
    if l.name.is_some() {
        // compact mode: small pictures; "Show pictures" off: none (the space stays, like the website)
        let side = if tools.compact { 24.0 } else { 40.0 };
        let ar = Rect::from_min_size(rect.min + vec2(16.0 + (40.0 - side) / 2.0, l.top + if l.reply.is_some() { l.reply.as_ref().unwrap().0.size().y + 3.0 } else { 0.0 }), vec2(side, side));
        if tools.show_avatars {
            avatar(ui, images, t, ar, m.sender.as_deref(), None);
        }
        let r = ui.interact(ar, id.with("av"), Sense::click());
        if r.clicked() {
            if let Some(s) = &m.sender {
                actions.push(RowAction::Person(s.clone()));
            }
        }
    } else if hovered && !l.system {
        // the time on hover for grouped messages
        if let Some(d) = local(&m.created_at) {
            let p = ui.painter();
            p.text(rect.min + vec2(GUTTER - 10.0, l.top + t.font_size * 0.7), Align2::RIGHT_CENTER, d.format("%H:%M").to_string(), FontId::proportional(t.font_size * 0.68), t.muted);
        }
    }
    let p = ui.painter();
    if let Some((g, at, rid)) = &l.reply {
        let pos = rect.min + *at;
        p.galley(pos, g.clone(), t.muted);
        let r = ui.interact(Rect::from_min_size(pos, g.size()), id.with("reply"), Sense::click());
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            actions.push(RowAction::JumpTo(*rid));
        }
    }
    let p = ui.painter();
    if let Some((g, at)) = &l.name {
        p.galley(rect.min + *at, g.clone(), t.text);
    }
    if let Some((g, at)) = &l.time {
        p.galley(rect.min + *at, g.clone(), t.muted);
    }
    for (pi, piece) in l.pieces.iter().enumerate() {
        let pos = rect.min + piece.at;
        let gr = Rect::from_min_size(pos, piece.galley.size());
        match piece.kind {
            Kind::Code => {
                let r = Rect::from_min_max(pos - vec2(10.0, 8.0), pos2(rect.min.x + l.width - RIGHT_PAD, gr.max.y + 8.0));
                ui.painter().rect(r, 8.0, alpha(t.deep, 0.75), Stroke::new(1.0, t.glass_line()), egui::StrokeKind::Inside);
            }
            Kind::Quote if !piece.links.is_empty() && piece.links[0].0.start == 0 && piece.links[0].0.end == piece.galley.text().len() => {
                // a link preview card
                let r = Rect::from_min_max(pos - vec2(14.0, 10.0), pos2(pos.x - 14.0 + (gr.width() + 28.0).max(200.0), gr.max.y + 10.0));
                ui.painter().rect(r, 10.0, t.glass_soft_fill(), Stroke::new(1.0, t.glass_line()), egui::StrokeKind::Inside);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 2.0, t.accent);
            }
            Kind::Quote => {
                ui.painter().rect_filled(Rect::from_min_size(pos - vec2(12.0, 0.0), vec2(3.0, gr.height())), 2.0, alpha(t.muted, 0.6));
            }
            Kind::Text => {}
        }
        ui.painter().galley(pos, piece.galley.clone(), t.text);
        if !piece.links.is_empty() || !piece.mentions.is_empty() || piece.spoiler {
            let r = ui.interact(gr, id.with(("txt", pi)), Sense::click());
            if let Some(hp) = r.hover_pos() {
                let rel = hp - pos;
                let link = markdown::galley_link_at(&piece.galley, &piece.links, rel);
                let mention = markdown::galley_mention_at(&piece.galley, &piece.mentions, rel);
                if link.is_some() || mention.is_some() || piece.spoiler {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if let Some(u) = &link {
                    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id.with(("tip", pi)), egui::PopupAnchor::Pointer).show(|ui| {
                        ui.label(u.as_str());
                    });
                }
                if r.clicked() {
                    if let Some(u) = link {
                        actions.push(RowAction::Link(u));
                    } else if let Some(u) = mention {
                        actions.push(RowAction::Person(u));
                    } else if piece.spoiler {
                        actions.push(RowAction::Reveal(m.id));
                    }
                }
            }
        }
    }
    for b in &l.images {
        let r = b.rect.translate(o);
        if !ui.is_rect_visible(r) {
            continue;
        }
        match images.get(&b.url, 720) {
            Some((tex, _)) => {
                egui::Image::new((tex, r.size())).corner_radius(10.0).paint_at(ui, r);
            }
            None => {
                let failed = images.failed(&b.url, 720);
                ui.painter().rect_filled(r, 10.0, alpha(t.deep, 0.6));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, if failed { "Couldn't load the picture" } else { "Loading…" }, FontId::proportional(12.0), t.muted);
            }
        }
        let ir = ui.interact(r, id.with(("img", &b.url)), Sense::click()).on_hover_cursor(egui::CursorIcon::ZoomIn).on_hover_text(&b.name);
        if ir.clicked() {
            actions.push(RowAction::Image(b.url.clone()));
        }
    }
    for f in &l.files {
        let r = f.rect.translate(o);
        let fr = ui.interact(r, id.with(("file", &f.url)), Sense::click());
        ui.painter().rect(r, 10.0, if fr.hovered() { t.glass_soft_fill() } else { alpha(t.deep, 0.5) }, Stroke::new(1.0, t.glass_line()), egui::StrokeKind::Inside);
        ui.painter().text(r.min + vec2(20.0, r.height() / 2.0), Align2::CENTER_CENTER, "📄", FontId::proportional(18.0), t.muted);
        ui.painter().galley(r.min + vec2(40.0, 10.0), f.name.clone(), t.accent);
        ui.painter().galley(r.min + vec2(40.0, 10.0 + f.name.size().y), f.size.clone(), t.muted);
        if fr.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Open in the browser").clicked() {
            actions.push(RowAction::Link(f.url.clone()));
        }
    }
    for c in &l.chips {
        let r = c.rect.translate(o);
        let cr = ui.interact(r, id.with(("chip", &c.emoji)), Sense::click());
        let fill = if c.me { alpha(t.accent, 0.18) } else { t.glass_soft_fill() };
        let stroke = if c.me { Stroke::new(1.0, alpha(t.accent, 0.7)) } else { Stroke::new(1.0, if cr.hovered() { alpha(t.text, 0.25) } else { t.glass_line() }) };
        ui.painter().rect(r, 13.0, fill, stroke, egui::StrokeKind::Inside);
        ui.painter().galley(r.center() - c.galley.size() / 2.0, c.galley.clone(), t.text);
        if can_react && cr.on_hover_text(if c.me { "Remove your reaction" } else { "React" }).clicked() {
            actions.push(RowAction::React(m.id, c.emoji.clone()));
        }
    }
    // hover tools: reply, react, copy, delete
    if hovered && !l.system {
        let mut x = rect.max.x - RIGHT_PAD - 6.0;
        let y = rect.min.y + l.top - 14.0;
        let mine = m.sender.as_deref() == Some(me);
        let mut list: Vec<(&str, &str)> = vec![("↩", "Reply"), ("☺", "React")];
        if mine && m.persona.is_none() {
            list.push(("✏", "Edit"));
        }
        if tools.can_pin {
            list.push(("📌", if m.pinned_at.is_some() { "Unpin" } else { "Pin" }));
        }
        list.push(("⧉", "Copy text"));
        let reportable = !mine && m.sender.as_deref().is_some_and(|s| s != crate::app::JACE_BOT);
        if reportable {
            list.push(("🚩", "Report"));
        }
        if tools.developer {
            list.push(("#", "Copy message ID"));
        }
        if mine || tools.can_manage {
            list.push(("🗑", "Delete"));
        }
        let tools = list;
        let w = tools.len() as f32 * 30.0 + 8.0;
        let bar = Rect::from_min_size(pos2(x - w, y.max(rect.min.y)), vec2(w, 30.0));
        let layer = egui::LayerId::new(egui::Order::Foreground, id.with("tools"));
        let fp = ui.ctx().layer_painter(layer).with_clip_rect(ui.clip_rect());
        fp.rect(bar, 8.0, t.panel2, Stroke::new(1.0, t.glass_line()), egui::StrokeKind::Inside);
        x = bar.min.x + 4.0;
        for (icon, tip) in tools {
            let br = Rect::from_min_size(pos2(x, bar.min.y + 3.0), vec2(28.0, 24.0));
            let r = ui.interact(br, id.with(("tool", tip)), Sense::click()).on_hover_text(tip);
            if r.hovered() {
                fp.rect_filled(br, 6.0, alpha(t.text, 0.1));
            }
            fp.text(br.center(), Align2::CENTER_CENTER, icon, FontId::proportional(15.0), if tip == "Delete" && r.hovered() { t.red } else { t.text });
            if r.clicked() {
                match tip {
                    "Reply" => actions.push(RowAction::Reply(m.id)),
                    "Copy text" => actions.push(RowAction::Copy(m.body.clone())),
                    "Delete" => actions.push(RowAction::Delete(m.id)),
                    "Edit" => actions.push(RowAction::Edit(m.id)),
                    "Pin" | "Unpin" => actions.push(RowAction::Pin(m.id)),
                    "Report" => actions.push(RowAction::Report(m.id, m.sender.clone().unwrap_or_default())),
                    "Copy message ID" => actions.push(RowAction::CopyId(m.id)),
                    _ => {}
                }
            }
            if tip == "React" {
                egui::Popup::menu(&r).id(id.with("react")).show(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(300.0);
                        for e in QUICK {
                            if ui.add(egui::Button::new(egui::RichText::new(e).size(18.0)).frame(false)).clicked() {
                                actions.push(RowAction::React(m.id, e.to_string()));
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    let mut tab: usize = ui.ctx().data(|d| d.get_temp(egui::Id::new("emoji-tab"))).unwrap_or(0);
                    if let Some(e) = crate::emoji_picker::picker(ui, t, recent, &mut tab) {
                        actions.push(RowAction::React(m.id, e));
                        ui.close();
                    }
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("emoji-tab"), tab));
                });
            }
            x += 30.0;
        }
    }
}
