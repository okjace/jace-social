//! Message text the way the website shows it (server/components/Markdown.tsx): **bold**, *italics*,
//! __underline__, ~~strike~~, ||spoilers||, `code`, ```blocks```, > quotes, # headings, - lists,
//! [text](links), plain links, <@mentions>, <@&role mentions> and @everyone. Turned into egui text
//! layouts; links and mentions keep their byte ranges so clicks can find them.

use crate::fonts;
use crate::theme::{Theme, alpha};
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextFormat, text::LayoutJob};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Text,
    Code,
    Quote,
}

pub struct Block {
    pub kind: Kind,
    pub job: LayoutJob,
    /// (byte range in job.text, url)
    pub links: Vec<(Range<usize>, String)>,
    /// (byte range, person uuid)
    pub mentions: Vec<(Range<usize>, String)>,
    pub has_spoiler: bool,
}

pub struct Ctx<'a> {
    pub theme: &'a Theme,
    pub size: f32,
    pub me: &'a str,
    pub name_of: &'a dyn Fn(&str) -> Option<String>,
    pub role_of: &'a dyn Fn(&str) -> Option<(String, Option<Color32>)>,
    pub reveal_spoilers: bool,
}

#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    spoiler: bool,
    link: bool,
    heading: u8,
}

struct Builder<'c, 'a> {
    c: &'c Ctx<'a>,
    job: LayoutJob,
    links: Vec<(Range<usize>, String)>,
    mentions: Vec<(Range<usize>, String)>,
    spoiler: bool,
}

impl Builder<'_, '_> {
    fn format(&self, s: Style) -> TextFormat {
        let t = self.c.theme;
        let size = match s.heading {
            1 => self.c.size * 1.4,
            2 => self.c.size * 1.25,
            3 => self.c.size * 1.1,
            _ => self.c.size,
        };
        let mut f = TextFormat { font_id: FontId::new(size, FontFamily::Proportional), color: t.text, ..Default::default() };
        if s.bold || s.heading > 0 {
            f = fonts::bold_format(f);
        }
        f.italics = s.italic;
        if s.underline || s.link {
            f.underline = Stroke::new(1.0, if s.link { alpha(t.accent, 0.6) } else { t.text });
        }
        if s.strike {
            f.strikethrough = Stroke::new(1.0, t.text);
        }
        if s.link {
            f.color = t.accent;
        }
        if s.spoiler && !self.c.reveal_spoilers {
            f.color = t.muted;
            f.background = t.muted;
        }
        f
    }

    fn push(&mut self, text: &str, f: TextFormat) -> Range<usize> {
        let start = self.job.text.len();
        self.job.append(text, 0.0, f);
        start..self.job.text.len()
    }

    fn code(&mut self, text: &str) {
        let t = self.c.theme;
        let f = TextFormat {
            font_id: FontId::new(self.c.size * 0.88, FontFamily::Monospace),
            color: t.text,
            background: alpha(t.deep, 0.85),
            ..Default::default()
        };
        self.push(text, f);
    }

    fn mention(&mut self, label: &str, me: bool, color: Option<Color32>, uuid: Option<&str>) {
        let t = self.c.theme;
        let c = color.unwrap_or(if me { t.yellow } else { t.accent });
        let mut f = fonts::bold_format(TextFormat { font_id: FontId::new(self.c.size, FontFamily::Proportional), ..Default::default() });
        f.color = c;
        f.background = alpha(c, 0.16);
        let r = self.push(label, f);
        if let Some(u) = uuid {
            self.mentions.push((r, u.to_string()));
        }
    }

    /// Inline formatting (Markdown.tsx `inline`).
    fn inline(&mut self, text: &str, s: Style) {
        let mut buf = String::new();
        let mut i = 0;
        let b = text.as_bytes();
        macro_rules! flush {
            () => {
                if !buf.is_empty() {
                    let f = self.format(s);
                    let t = std::mem::take(&mut buf);
                    self.push(&t, f);
                }
            };
        }
        while i < text.len() {
            let rest = &text[i..];
            let prev = if i == 0 { None } else { text[..i].chars().next_back() };
            // `code`
            if rest.starts_with('`') {
                if let Some(end) = rest[1..].find('`').filter(|e| *e > 0) {
                    flush!();
                    self.code(&rest[1..1 + end]);
                    i += end + 2;
                    continue;
                }
            }
            // <@uuid> person mention
            if let Some(id) = rest.strip_prefix("<@").and_then(|r| r.get(..32)).filter(|id| is_hex(id)) {
                if rest.as_bytes().get(34) == Some(&b'>') {
                    flush!();
                    let name = (self.c.name_of)(id).unwrap_or_else(|| "someone".into());
                    self.mention(&format!("@{name}"), id == self.c.me, None, Some(id));
                    i += 35;
                    continue;
                }
            }
            // <@&role-id>
            if let Some(id) = rest.strip_prefix("<@&").and_then(|r| r.get(..36)) {
                if rest.as_bytes().get(39) == Some(&b'>') && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
                    flush!();
                    let (name, color) = (self.c.role_of)(id).unwrap_or_else(|| ("deleted role".into(), None));
                    self.mention(&format!("@{name}"), false, color, None);
                    i += 40;
                    continue;
                }
            }
            // @everyone / @here
            if prev.is_none_or(char::is_whitespace) {
                let word = ["@everyone", "@here"]
                    .into_iter()
                    .find(|w| rest.starts_with(w) && !rest[w.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
                if let Some(w) = word {
                    flush!();
                    self.mention(w, true, None, None);
                    i += w.len();
                    continue;
                }
            }
            // <https://no-preview>
            if !s.link && rest.starts_with("<http") {
                if let Some(end) = rest.find('>') {
                    let url = &rest[1..end];
                    if is_url(url) && !url.contains(char::is_whitespace) {
                        flush!();
                        self.link(url, url, s);
                        i += end + 1;
                        continue;
                    }
                }
            }
            // plain links
            if !s.link
                && (rest.starts_with("http://") || rest.starts_with("https://"))
                && prev.is_none_or(|c| c.is_whitespace() || "(*_~|>".contains(c))
            {
                let mut end = rest.find(|c: char| c.is_whitespace() || "<>()".contains(c)).unwrap_or(rest.len());
                while end > 0 && ".,;:!?'\"]".contains(rest[..end].chars().last().unwrap_or(' ')) {
                    end -= 1;
                }
                let url = &rest[..end];
                if url.len() > 8 {
                    flush!();
                    self.link(url, url, s);
                    i += end;
                    continue;
                }
            }
            // [text](https://link)
            if !s.link && rest.starts_with('[') {
                if let Some(close) = rest.find("](") {
                    let label = &rest[1..close];
                    let after = &rest[close + 2..];
                    if !label.is_empty() && label.len() <= 200 && !label.contains('\n') && (after.starts_with("http://") || after.starts_with("https://")) {
                        if let Some(end) = after.find(')') {
                            let url = &after[..end];
                            if !url.contains(char::is_whitespace) {
                                flush!();
                                self.link(label, url, s);
                                i += close + 2 + end + 1;
                                continue;
                            }
                        }
                    }
                }
            }
            // ||spoiler|| **bold** __underline__ ~~strike~~ *italic* _italic_
            let wraps: [(&str, fn(&mut Style)); 4] = [
                ("||", |s| s.spoiler = true),
                ("**", |s| s.bold = true),
                ("__", |s| s.underline = true),
                ("~~", |s| s.strike = true),
            ];
            let mut wrapped = false;
            for (m, set) in wraps {
                if let Some(inner) = rest.strip_prefix(m) {
                    if let Some(end) = inner.find(m).filter(|e| *e > 0) {
                        flush!();
                        let mut s2 = s;
                        set(&mut s2);
                        if m == "||" {
                            self.spoiler = true;
                        }
                        self.inline(&inner[..end], s2);
                        i += m.len() * 2 + end;
                        wrapped = true;
                        break;
                    }
                }
            }
            if wrapped {
                continue;
            }
            if (b[i] == b'*' || b[i] == b'_') && b.get(i + 1).is_some_and(|c| *c != b' ') {
                let m = &rest[..1];
                if let Some(end) = rest[1..].find(m).filter(|e| *e > 0) {
                    flush!();
                    let mut s2 = s;
                    s2.italic = true;
                    self.inline(&rest[1..1 + end], s2);
                    i += end + 2;
                    continue;
                }
            }
            // \* escapes
            if b[i] == b'\\' && b.get(i + 1).is_some_and(|c| b"*_~`|<\\[".contains(c)) {
                buf.push(b[i + 1] as char);
                i += 2;
                continue;
            }
            let ch = rest.chars().next().unwrap_or(' ');
            buf.push(ch);
            i += ch.len_utf8();
        }
        flush!();
    }

    fn link(&mut self, label: &str, url: &str, s: Style) {
        let mut s2 = s;
        s2.link = true;
        let start = self.job.text.len();
        self.inline(label, s2);
        let end = self.job.text.len();
        self.links.push((start..end, url.to_string()));
    }
}

fn is_hex(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn is_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

fn new_job(width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width.max(40.0);
    job
}

/// The message as blocks: text runs, code blocks and quotes.
pub fn render(text: &str, c: &Ctx, width: f32) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut cur: Option<Builder> = None;
    let finish = |b: Option<Builder>, kind: Kind, blocks: &mut Vec<Block>| {
        if let Some(mut b) = b {
            while b.job.text.ends_with('\n') {
                b.job.text.pop();
                let len = b.job.text.len();
                for sec in &mut b.job.sections {
                    sec.byte_range.end = egui::text::ByteIndex(usize::from(sec.byte_range.end).min(len));
                    sec.byte_range.start = egui::text::ByteIndex(usize::from(sec.byte_range.start).min(len));
                }
            }
            b.job.sections.retain(|s| s.byte_range.start != s.byte_range.end);
            if !b.job.text.is_empty() {
                blocks.push(Block { kind, job: b.job, links: b.links, mentions: b.mentions, has_spoiler: b.spoiler });
            }
        }
    };
    let builder = |w: f32| Builder { c, job: new_job(w), links: vec![], mentions: vec![], spoiler: false };
    for (pi, part) in text.split("```").enumerate() {
        if pi % 2 == 1 {
            finish(cur.take(), Kind::Text, &mut blocks);
            let nl = part.find('\n');
            let code = match nl {
                Some(n) if n > 0 && part[..n].trim().len() <= 16 && part[..n].trim().chars().all(|c| c.is_alphanumeric() || "+#-".contains(c)) => &part[n + 1..],
                _ => part.trim_start_matches('\n'),
            };
            let mut b = builder(width - 20.0);
            b.code(code.trim_end_matches('\n'));
            if let Some(s) = b.job.sections.last_mut() {
                s.format.background = Color32::TRANSPARENT;
            }
            finish(Some(b), Kind::Code, &mut blocks);
            continue;
        }
        let lines: Vec<&str> = part.split('\n').collect();
        let mut li = 0;
        while li < lines.len() {
            let line = lines[li];
            let last = li == lines.len() - 1;
            if let Some(rest) = line.strip_prefix(">>> ") {
                finish(cur.take(), Kind::Text, &mut blocks);
                let mut b = builder(width - 16.0);
                let all = std::iter::once(rest).chain(lines[li + 1..].iter().copied()).collect::<Vec<_>>().join("\n");
                b.inline(&all, Style::default());
                finish(Some(b), Kind::Quote, &mut blocks);
                break;
            }
            if let Some(rest) = line.strip_prefix('>') {
                finish(cur.take(), Kind::Text, &mut blocks);
                let mut b = builder(width - 16.0);
                b.inline(rest.strip_prefix(' ').unwrap_or(rest), Style::default());
                finish(Some(b), Kind::Quote, &mut blocks);
                li += 1;
                continue;
            }
            let b = cur.get_or_insert_with(|| builder(width));
            let hashes = line.bytes().take_while(|c| *c == b'#').count();
            if (1..=3).contains(&hashes) && line[hashes..].starts_with(' ') && line.len() > hashes + 1 {
                b.inline(&line[hashes + 1..], Style { heading: hashes as u8, ..Default::default() });
            } else if let Some(item) = line.trim_start().strip_prefix("- ").or_else(|| line.trim_start().strip_prefix("* ")) {
                let f = b.format(Style::default());
                b.push("  •  ", f);
                b.inline(item, Style::default());
            } else {
                b.inline(line, Style::default());
            }
            if !last {
                let f = b.format(Style::default());
                b.push("\n", f);
            }
            li += 1;
        }
    }
    finish(cur, Kind::Text, &mut blocks);
    blocks
}

/// Only emoji (a few)? Then they're shown bigger, like the website.
pub fn jumbo(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty()
        && t.chars().count() <= 27
        && t.chars().all(|c| {
            c.is_whitespace() || c == '\u{200d}' || c == '\u{fe0f}' || (c as u32) >= 0x2190 && !c.is_alphanumeric()
        })
}

pub fn galley_link_at(galley: &egui::Galley, links: &[(Range<usize>, String)], pos: egui::Vec2) -> Option<String> {
    let idx = byte_at(galley, pos)?;
    links.iter().find(|(r, _)| r.contains(&idx)).map(|(_, u)| u.clone())
}

pub fn galley_mention_at(galley: &egui::Galley, mentions: &[(Range<usize>, String)], pos: egui::Vec2) -> Option<String> {
    let idx = byte_at(galley, pos)?;
    mentions.iter().find(|(r, _)| r.contains(&idx)).map(|(_, u)| u.clone())
}

/// The byte index of the character under `pos` (relative to the galley), if it's really on text.
fn byte_at(galley: &egui::Galley, pos: egui::Vec2) -> Option<usize> {
    if pos.x < 0.0 || pos.y < 0.0 || pos.y > galley.rect.height() {
        return None;
    }
    let cursor = galley.cursor_from_pos(pos);
    let text = galley.text();
    let ci = usize::from(cursor.index);
    // the character to the right of the cursor if the click is on its left half, else the left one
    let byte = text.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(text.len());
    let before = text.char_indices().nth(ci.saturating_sub(1)).map(|(b, _)| b).unwrap_or(0);
    let r = galley.pos_from_cursor(cursor);
    if (pos.x - r.min.x).abs() > 40.0 {
        return None;
    }
    Some(if pos.x < r.min.x { before } else { byte.min(text.len().saturating_sub(1)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(src: &str) -> (String, Vec<String>) {
        let theme = crate::theme::Theme::build("dark", false, None, None);
        let name_of = |id: &str| (id == "b".repeat(32)).then(|| "Steve".to_string());
        let role_of = |_: &str| None;
        let cx = Ctx { theme: &theme, size: 15.0, me: "", name_of: &name_of, role_of: &role_of, reveal_spoilers: false };
        let blocks = render(src, &cx, 400.0);
        let text = blocks.iter().map(|b| b.job.text.clone()).collect::<Vec<_>>().join("|");
        let links = blocks.iter().flat_map(|b| b.links.iter().map(|(_, u)| u.clone())).collect();
        (text, links)
    }

    #[test]
    fn links_and_formatting() {
        assert_eq!(text_of("see https://social.jace.company."), ("see https://social.jace.company.".into(), vec!["https://social.jace.company".into()]));
        assert_eq!(text_of("[docs](https://x.dev/a) and **bold** *it* ~~no~~").0, "docs and bold it no");
        assert_eq!(text_of("[docs](https://x.dev/a)").1, vec!["https://x.dev/a".to_string()]);
        assert_eq!(text_of(&format!("hi <@{}>!", "b".repeat(32))).0, "hi @Steve!");
        assert_eq!(text_of("> quoted\nplain").0, "quoted|plain");
        assert_eq!(text_of("a ```rust\nfn x() {}\n``` b").0, "a |fn x() {}| b");
        assert_eq!(text_of("@everyone look").0, "@everyone look");
        assert_eq!(text_of("\\*not italic\\*").0, "*not italic*");
    }

    #[test]
    fn jumbo_emoji() {
        assert!(jumbo("🎉🎉"));
        assert!(!jumbo("hi 🎉"));
    }
}
