//! Your look, from your account's settings (`theme`, `accent`, `theme_vars`), built the same way as
//! the website (server/lib/theme.ts + server/lib/themeVars.ts + app/globals.css): the Glass dark
//! defaults, then the built-in theme's palette, then your accent, then your own theme's variables.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub light: bool,
    pub bg: Color32,
    pub bg2: Color32,
    pub panel: Color32,
    pub panel2: Color32,
    pub deep: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub red: Color32,
    pub yellow: Color32,
    pub blue: Color32,
    pub btn: Color32,
    pub hover: Color32,
    pub glow: [Color32; 3],
    pub glow_strength: f32,
    /// how solid panels / the chat panel / buttons and cards are (0..1)
    pub glass: f32,
    pub glass_strong: f32,
    pub glass_soft: f32,
    pub panel_radius: f32,
    pub panel_gap: f32,
    pub radius: f32,
    pub control_radius: f32,
    pub rail_radius: f32,
    pub font_size: f32,
    pub msg_gap: f32,
    pub rail_w: f32,
    pub side_w: f32,
    pub right_w: f32,
    /// "classic" | "focus" (no member list) | "mirror" | "dock" | "top" | "wide" ...
    pub layout: String,
    /// the theme's --font (a CSS font list, or "mono")
    pub font: String,
}

/// The defaults in globals.css (the Glass dark look).
const BASE: &[(&str, &str)] = &[
    ("--bg", "#111317"), ("--bg2", "#16181d"), ("--panel", "#1c1f26"), ("--panel2", "#22262e"), ("--line", "#2a2f38"),
    ("--text", "#e6e8eb"), ("--muted", "#8b919c"), ("--green", "#3ddc84"), ("--accent-hover", "#5ae69a"),
    ("--on-accent", "#0c1410"), ("--red", "#e0605a"), ("--yellow", "#e0b44a"), ("--purple", "#b07cf0"), ("--blue", "#4f8fd6"),
    ("--btn", "#2a2f39"), ("--hover", "#1f2229"), ("--deep", "#0d0f12"),
    ("--glass-alpha", "46%"), ("--glass-strong-alpha", "64%"), ("--glass-soft-alpha", "45%"),
    ("--glow-strength", "100%"), ("--panel-radius", "20px"), ("--panel-gap", "10px"), ("--radius", "16px"),
    ("--control-radius", "11px"), ("--rail-item-radius", "24px"), ("--font-size", "15px"), ("--msg-gap", "2px"),
    ("--rail-w", "72px"), ("--side-w", "248px"), ("--right-w", "260px"), ("--layout", "classic"),
];

/// The built-in themes (server/lib/theme.ts THEMES).
fn builtin(name: &str) -> &'static [(&'static str, &'static str)] {
    match name {
        "sunset" => &[
            ("--bg", "#17110f"), ("--bg2", "#1d1512"), ("--panel", "#241a16"), ("--panel2", "#2d211c"), ("--line", "#3a2a23"),
            ("--deep", "#0e0907"), ("--hover", "#2a1f1a"), ("--btn", "#33251f"), ("--muted", "#b39a8e"), ("--green", "#ff8a4c"),
            ("--accent-hover", "#ffa673"), ("--on-accent", "#1a0d06"),
            ("--glow-a-color", "#ff6b3d"), ("--glow-b-color", "#ff3d8b"), ("--glow-c-color", "#ffc23d"),
        ],
        "ocean" => &[
            ("--bg", "#0b1419"), ("--bg2", "#0e1a20"), ("--panel", "#122129"), ("--panel2", "#172a33"), ("--line", "#1f3641"),
            ("--deep", "#060d11"), ("--hover", "#15262f"), ("--btn", "#1a303b"), ("--muted", "#8fa9b5"), ("--green", "#3cc8d8"),
            ("--accent-hover", "#68d9e6"), ("--on-accent", "#04161a"),
            ("--glow-a-color", "#2fa8ff"), ("--glow-b-color", "#3cf0d0"), ("--glow-c-color", "#4a5bff"),
        ],
        "neon" => &[
            ("--bg", "#0a0812"), ("--bg2", "#0e0b18"), ("--panel", "#141024"), ("--panel2", "#1b1630"), ("--line", "#2a2148"),
            ("--deep", "#05040a"), ("--hover", "#191430"), ("--btn", "#221b3d"), ("--muted", "#a39cc4"), ("--green", "#ff3df2"),
            ("--accent-hover", "#ff70f5"), ("--on-accent", "#16021a"),
            ("--glow-a-color", "#ff2bd6"), ("--glow-b-color", "#2bf3ff"), ("--glow-c-color", "#7a2bff"), ("--glow-strength", "160%"),
        ],
        "aurora" => &[
            ("--bg", "#0a1016"), ("--bg2", "#0d141b"), ("--panel", "#111b24"), ("--panel2", "#16232e"), ("--line", "#1e2f3c"),
            ("--deep", "#05090d"), ("--hover", "#142029"), ("--btn", "#192a36"), ("--muted", "#8fa6b6"), ("--green", "#5cf2c2"),
            ("--accent-hover", "#86f6d4"), ("--on-accent", "#03140e"),
            ("--glow-a-color", "#2cf0b4"), ("--glow-b-color", "#8a5cff"), ("--glow-c-color", "#2c9bff"), ("--glow-strength", "140%"),
            ("--layout", "dock"), ("--panel-radius", "24px"), ("--panel-gap", "12px"),
        ],
        "studio" => &[
            ("--bg", "#14110e"), ("--bg2", "#19150f"), ("--panel", "#201b15"), ("--panel2", "#28221a"), ("--line", "#352d23"),
            ("--deep", "#0c0a07"), ("--hover", "#251f18"), ("--btn", "#2e271e"), ("--muted", "#b3a48f"), ("--green", "#f0b44a"),
            ("--accent-hover", "#f5c876"), ("--on-accent", "#1a1205"),
            ("--glow-a-color", "#f0a23c"), ("--glow-b-color", "#e0605a"), ("--glow-c-color", "#f0d23c"), ("--layout", "mirror"),
            ("--font", "\"Nunito\", \"Varela Round\", \"Segoe UI\", system-ui, sans-serif"),
        ],
        "zen" => &[
            ("--bg", "#0f1211"), ("--bg2", "#121615"), ("--panel", "#171c1a"), ("--panel2", "#1d2321"), ("--line", "#262e2b"),
            ("--deep", "#0a0d0c"), ("--hover", "#1a201e"), ("--btn", "#212826"), ("--muted", "#96a39e"), ("--green", "#9fd8b5"),
            ("--accent-hover", "#bde6cc"), ("--on-accent", "#0b1510"), ("--glow-strength", "55%"), ("--layout", "focus"),
            ("--panel-radius", "28px"), ("--panel-gap", "16px"), ("--font-size", "16px"), ("--msg-gap", "5px"),
        ],
        "terminal" => &[
            ("--bg", "#050805"), ("--bg2", "#060a06"), ("--panel", "#081008"), ("--panel2", "#0c160c"), ("--line", "#143214"),
            ("--deep", "#020402"), ("--hover", "#0c180c"), ("--btn", "#0f1f0f"), ("--text", "#b6ffb6"), ("--muted", "#5fbf5f"),
            ("--green", "#39ff6a"), ("--accent-hover", "#7dff9c"), ("--on-accent", "#021004"), ("--glow-strength", "40%"),
            ("--glow-b-color", "#39ff6a"), ("--glow-c-color", "#0aa82e"), ("--layout", "wide"), ("--control-radius", "2px"),
            ("--radius", "4px"), ("--rail-item-radius", "6px"), ("--font", "\"JetBrains Mono\", ui-monospace, monospace"),
        ],
        "arcade" => &[
            ("--bg", "#120b2a"), ("--bg2", "#160d33"), ("--panel", "#1c1240"), ("--panel2", "#24184f"), ("--line", "#33246b"),
            ("--deep", "#0a0619"), ("--hover", "#22174b"), ("--btn", "#2a1c5c"), ("--muted", "#a99ad6"), ("--green", "#ffd23f"),
            ("--accent-hover", "#ffe27a"), ("--on-accent", "#1a1200"),
            ("--glow-a-color", "#ff3fa4"), ("--glow-b-color", "#3fd8ff"), ("--glow-c-color", "#ffd23f"), ("--glow-strength", "170%"),
            ("--layout", "top"), ("--rail-item-radius", "10px"), ("--font", "\"Rubik\", system-ui, sans-serif"),
        ],
        "mono" => &[
            ("--bg", "#101010"), ("--bg2", "#141414"), ("--panel", "#1a1a1a"), ("--panel2", "#222222"), ("--line", "#2c2c2c"),
            ("--deep", "#0a0a0a"), ("--hover", "#1e1e1e"), ("--btn", "#262626"), ("--muted", "#9a9a9a"), ("--green", "#f2f2f2"),
            ("--accent-hover", "#ffffff"), ("--on-accent", "#111111"), ("--glow-strength", "0%"),
        ],
        "sakura" => &[
            ("--bg", "#fbeff3"), ("--bg2", "#fdf4f7"), ("--panel", "#ffffff"), ("--panel2", "#f8e7ee"), ("--line", "#efd3de"),
            ("--text", "#3a2630"), ("--muted", "#8c6676"), ("--hover", "#fbeef3"), ("--deep", "#f3dde6"), ("--btn", "#f6e3eb"),
            ("--green", "#e0559a"), ("--accent-hover", "#ea78b0"), ("--on-accent", "#ffffff"),
            ("--glow-a-color", "#ff9cc8"), ("--glow-b-color", "#c9a2ff"), ("--glow-c-color", "#ffd29c"),
        ],
        "midnight" => &[
            ("--bg", "#000000"), ("--bg2", "#07080a"), ("--panel", "#0e1013"), ("--panel2", "#16191e"), ("--line", "#20242b"),
            ("--hover", "#121418"), ("--deep", "#000000"), ("--btn", "#1a1e24"),
        ],
        "forest" => &[
            ("--bg", "#0e1512"), ("--bg2", "#121b17"), ("--panel", "#17221d"), ("--panel2", "#1d2a24"), ("--line", "#26362e"),
            ("--hover", "#1a2620"), ("--deep", "#0a100d"), ("--btn", "#22322a"), ("--muted", "#8ea398"),
        ],
        "light" => &[
            ("--bg", "#e9ebef"), ("--bg2", "#f2f3f5"), ("--panel", "#ffffff"), ("--panel2", "#ebedf0"), ("--line", "#d5d9df"),
            ("--text", "#1d2127"), ("--muted", "#5e6672"), ("--hover", "#f4f5f7"), ("--deep", "#d8dbe0"), ("--btn", "#e3e6ea"),
        ],
        _ => &[], // dark: the defaults
    }
}

/// The custom properties set in a stylesheet's `:root` / `html` rules (`--panel: #1a1b2e;`), which
/// is how themes and custom CSS change colours, sizes and the layout.
pub fn css_vars(css: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let sel = rest[..open].rsplit('}').next().unwrap_or("").trim().to_lowercase();
        let Some(close) = rest[open..].find('}') else { break };
        let body = &rest[open + 1..open + close];
        if sel.split(',').any(|x| matches!(x.trim(), ":root" | "html" | "body")) {
            for decl in body.split(';') {
                if let Some((k, v)) = decl.split_once(':') {
                    let (k, v) = (k.trim(), v.trim().trim_end_matches("!important").trim());
                    if k.starts_with("--") && k.len() < 40 && !v.is_empty() && v.len() < 200 {
                        out.insert(k.to_string(), v.to_string());
                    }
                }
            }
        }
        rest = &rest[open + close + 1..];
    }
    out
}

pub fn hex(s: &str) -> Option<Color32> {
    let h = s.trim().strip_prefix('#')?;
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some(Color32::from_rgb(v(0)?, v(2)?, v(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(v(0)?, v(2)?, v(4)?, v(6)?)),
        3 => {
            let d = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|x| x * 17);
            Some(Color32::from_rgb(d(0)?, d(1)?, d(2)?))
        }
        _ => None,
    }
}

fn num(s: &str) -> Option<f32> {
    s.trim().trim_end_matches("px").trim_end_matches('%').parse().ok()
}

fn lighten(c: Color32, a: f32) -> Color32 {
    let f = |v: u8| (v as f32 + (255.0 - v as f32) * a).round() as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// Readable text on the accent colour (theme.ts onColor).
fn on_color(c: Color32) -> Color32 {
    let l = (c.r() as f32 * 299.0 + c.g() as f32 * 587.0 + c.b() as f32 * 114.0) / 1000.0;
    if l > 140.0 { Color32::from_rgb(0x0c, 0x14, 0x10) } else { Color32::WHITE }
}

/// Mix `a` over transparent at `alpha` (CSS color-mix(in srgb, a x%, transparent)).
pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

impl Theme {
    /// `name`: dark, light, midnight, ...; "system" picks light or dark from the OS.
    pub fn build(name: &str, system_light: bool, accent: Option<&str>, vars: Option<&HashMap<String, String>>) -> Theme {
        let name = if name == "system" { if system_light { "light" } else { "dark" } } else { name };
        let mut v: HashMap<&str, String> = BASE.iter().map(|(k, x)| (*k, x.to_string())).collect();
        for (k, x) in builtin(name) {
            v.insert(k, x.to_string());
        }
        if let Some(a) = accent.and_then(hex) {
            let h = |c: Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
            v.insert("--green", h(a));
            v.insert("--accent-hover", h(lighten(a, 0.2)));
            v.insert("--on-accent", h(on_color(a)));
        }
        let mut own: Vec<(String, String)> = vars.map(|m| m.iter().map(|(k, x)| (k.clone(), x.clone())).collect()).unwrap_or_default();
        own.sort();
        let mut extra: HashMap<String, String> = HashMap::new();
        for (k, x) in own {
            extra.insert(k, x);
        }
        let get = |k: &str| extra.get(k).cloned().or_else(|| v.get(k).cloned()).unwrap_or_default();
        let col = |k: &str, def: Color32| hex(&get(k)).unwrap_or(def);
        let n = |k: &str, def: f32| num(&get(k)).unwrap_or(def);
        let accent_c = col("--green", Color32::from_rgb(0x3d, 0xdc, 0x84));
        let text = col("--text", Color32::from_rgb(0xe6, 0xe8, 0xeb));
        let light = (text.r() as u32 + text.g() as u32 + text.b() as u32) < 300;
        Theme {
            light,
            bg: col("--bg", Color32::from_rgb(0x11, 0x13, 0x17)),
            bg2: col("--bg2", Color32::from_rgb(0x16, 0x18, 0x1d)),
            panel: col("--panel", Color32::from_rgb(0x1c, 0x1f, 0x26)),
            panel2: col("--panel2", Color32::from_rgb(0x22, 0x26, 0x2e)),
            deep: col("--deep", Color32::from_rgb(0x0d, 0x0f, 0x12)),
            line: col("--line", Color32::from_rgb(0x2a, 0x2f, 0x38)),
            text,
            muted: col("--muted", Color32::from_rgb(0x8b, 0x91, 0x9c)),
            accent: accent_c,
            accent_hover: col("--accent-hover", lighten(accent_c, 0.2)),
            on_accent: col("--on-accent", on_color(accent_c)),
            red: col("--red", Color32::from_rgb(0xe0, 0x60, 0x5a)),
            yellow: col("--yellow", Color32::from_rgb(0xe0, 0xb4, 0x4a)),
            blue: col("--blue", Color32::from_rgb(0x4f, 0x8f, 0xd6)),
            btn: col("--btn", Color32::from_rgb(0x2a, 0x2f, 0x39)),
            hover: col("--hover", Color32::from_rgb(0x1f, 0x22, 0x29)),
            glow: [
                col("--glow-a-color", accent_c),
                col("--glow-b-color", col("--purple", Color32::from_rgb(0xb0, 0x7c, 0xf0))),
                col("--glow-c-color", col("--blue", Color32::from_rgb(0x4f, 0x8f, 0xd6))),
            ],
            glow_strength: n("--glow-strength", 100.0) / 100.0,
            glass: n("--glass-alpha", 46.0) / 100.0,
            glass_strong: n("--glass-strong-alpha", 64.0) / 100.0,
            glass_soft: n("--glass-soft-alpha", 45.0) / 100.0,
            panel_radius: n("--panel-radius", 20.0),
            panel_gap: n("--panel-gap", 10.0),
            radius: n("--radius", 16.0),
            control_radius: n("--control-radius", 11.0),
            rail_radius: n("--rail-item-radius", 24.0),
            font_size: n("--font-size", 15.0).clamp(11.0, 22.0),
            msg_gap: n("--msg-gap", 2.0),
            rail_w: n("--rail-w", 72.0).clamp(56.0, 120.0),
            side_w: n("--side-w", 248.0).clamp(180.0, 420.0),
            right_w: n("--right-w", 260.0).clamp(180.0, 420.0),
            layout: get("--layout"),
            font: get("--font"),
        }
    }

    pub fn glass_fill(&self) -> Color32 {
        alpha(self.panel, self.glass)
    }
    pub fn glass_strong_fill(&self) -> Color32 {
        alpha(self.panel, self.glass_strong)
    }
    pub fn glass_soft_fill(&self) -> Color32 {
        alpha(self.panel2, self.glass_soft)
    }
    /// Windows and popups: the website blurs what's behind them (backdrop-filter), which egui
    /// can't, so they're the panel colour laid solid over the backdrop instead of see-through.
    pub fn window_fill(&self) -> Color32 {
        let a = self.glass_strong.max(0.9);
        let mix = |p: u8, d: u8| (p as f32 * a + d as f32 * (1.0 - a)).round() as u8;
        Color32::from_rgb(mix(self.panel.r(), self.deep.r()), mix(self.panel.g(), self.deep.g()), mix(self.panel.b(), self.deep.b()))
    }
    pub fn glass_line(&self) -> Color32 {
        alpha(self.text, 0.09)
    }
    pub fn mention_bg(&self) -> Color32 {
        alpha(self.yellow, if self.light { 0.18 } else { 0.10 })
    }

    /// egui's look from the theme (widgets, text, selection).
    pub fn apply(&self, ctx: &egui::Context, zoom: f32) {
        let mut vis = if self.light { Visuals::light() } else { Visuals::dark() };
        let cr = CornerRadius::same(self.control_radius.round() as u8);
        vis.override_text_color = Some(self.text);
        vis.panel_fill = Color32::TRANSPARENT;
        vis.window_fill = self.window_fill();
        vis.window_stroke = Stroke::new(1.0, self.glass_line());
        vis.window_corner_radius = CornerRadius::same(self.radius.round() as u8);
        vis.extreme_bg_color = alpha(self.deep, 0.75);
        vis.faint_bg_color = self.hover;
        vis.hyperlink_color = self.accent;
        vis.warn_fg_color = self.yellow;
        vis.error_fg_color = self.red;
        vis.selection.bg_fill = alpha(self.accent, 0.35);
        vis.selection.stroke = Stroke::new(1.0, self.accent);
        vis.text_cursor.stroke = Stroke::new(2.0, self.accent);
        vis.menu_corner_radius = CornerRadius::same(12);
        // soft, deep shadows under windows and menus (the website's box-shadow: 0 30px 80px)
        let shadow = Color32::from_black_alpha(if self.light { 40 } else { 120 });
        vis.window_shadow = egui::epaint::Shadow { offset: [0, 18], blur: 48, spread: 0, color: shadow };
        vis.popup_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: shadow };
        vis.interact_cursor = Some(egui::CursorIcon::PointingHand);
        let w = &mut vis.widgets;
        for (s, fill) in [
            (&mut w.noninteractive, Color32::TRANSPARENT),
            (&mut w.inactive, self.glass_soft_fill()),
            (&mut w.hovered, alpha(self.btn, 0.95)),
            (&mut w.active, alpha(self.btn, 1.0)),
            (&mut w.open, alpha(self.btn, 0.9)),
        ] {
            s.bg_fill = fill;
            s.weak_bg_fill = fill;
            s.corner_radius = cr;
            s.fg_stroke = Stroke::new(1.0, self.text);
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, self.glass_line());
        w.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        // flat buttons with a hairline, lit on hover (globals.css .btn)
        w.inactive.bg_stroke = Stroke::new(1.0, alpha(self.text, 0.10));
        w.hovered.bg_stroke = Stroke::new(1.0, alpha(self.text, 0.16));
        w.open.bg_stroke = Stroke::new(1.0, alpha(self.text, 0.16));
        w.hovered.expansion = 0.0;
        w.active.expansion = 0.0;
        w.active.bg_stroke = Stroke::new(1.0, self.accent);
        // the slider's rail is drawn with the inactive fill: the accent up to the knob shows it
        vis.slider_trailing_fill = true;
        ctx.set_visuals(vis);
        let size = self.font_size;
        ctx.all_styles_mut(|s| {
            use egui::{FontFamily, FontId, TextStyle};
            s.text_styles = [
                (TextStyle::Small, FontId::new(size * 0.82, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(size, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(size * 0.95, FontFamily::Proportional)),
                (TextStyle::Heading, FontId::new(size * 1.35, FontFamily::Proportional)),
                (TextStyle::Monospace, FontId::new(size * 0.9, FontFamily::Monospace)),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(14.0, 7.0);
            s.spacing.menu_margin = egui::Margin::same(6);
            s.spacing.interact_size.y = size + 14.0;
            s.spacing.scroll.floating = true;
            s.spacing.scroll.bar_width = 8.0;
            s.animation_time = 0.12;
        });
        ctx.set_zoom_factor(zoom.clamp(0.6, 2.5));
    }

    /// The soft glows behind everything (globals.css body::before): three radial gradients.
    pub fn paint_backdrop(&self, painter: &egui::Painter, rect: egui::Rect) {
        painter.rect_filled(rect, 0.0, self.deep);
        if self.glow_strength <= 0.0 {
            return;
        }
        let (w, h) = (rect.width(), rect.height());
        let spots = [(0.18, 0.22, 0.38, 0.32, 0.42), (0.82, 0.18, 0.34, 0.30, 0.38), (0.62, 0.88, 0.40, 0.36, 0.26)];
        for (i, (x, y, rx, ry, a)) in spots.iter().enumerate() {
            let center = rect.min + egui::vec2(w * x, h * y);
            let radius = egui::vec2(w * rx * 1.25, h * ry * 1.25);
            let c = alpha(self.glow[i], (a * self.glow_strength).min(1.0));
            radial(painter, center, radius, c);
        }
    }
}

/// A soft ellipse fading from `c` in the middle to transparent at the edge (a triangle fan with
/// a few rings, so the fall-off looks smooth).
fn radial(painter: &egui::Painter, center: egui::Pos2, r: egui::Vec2, c: Color32) {
    use egui::epaint::{Mesh, Vertex, WHITE_UV};
    const SEG: usize = 64;
    const N: usize = 16;
    // smoothstep fall-off over many rings: no visible banding
    let rings: Vec<(f32, f32)> = (0..=N).map(|i| {
        let t = i as f32 / N as f32;
        let k = 1.0 - t * t * (3.0 - 2.0 * t);
        (t, k * k)
    }).collect();
    let mut mesh = Mesh::default();
    let fade = |k: f32| {
        let a = c.a() as f32 / 255.0 * k;
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
    };
    for (ri, (t, k)) in rings.iter().enumerate() {
        for s in 0..SEG {
            let ang = s as f32 / SEG as f32 * std::f32::consts::TAU;
            let p = center + egui::vec2(ang.cos() * r.x * t, ang.sin() * r.y * t);
            mesh.vertices.push(Vertex { pos: p, uv: WHITE_UV, color: fade(*k) });
        }
        if ri > 0 {
            let (a0, b0) = (((ri - 1) * SEG) as u32, (ri * SEG) as u32);
            for s in 0..SEG as u32 {
                let n = (s + 1) % SEG as u32;
                mesh.add_triangle(a0 + s, b0 + s, b0 + n);
                mesh.add_triangle(a0 + s, b0 + n, a0 + n);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}
