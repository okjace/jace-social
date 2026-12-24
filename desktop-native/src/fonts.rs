//! Text uses the computer's own UI font (Segoe UI on Windows, San Francisco on macOS, Inter / Noto
//! Sans / DejaVu Sans on Linux) when it has one, with egui's built-in fonts as the fallback for
//! anything missing (emoji too). Nothing is bundled, which keeps the app small.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, RichText};
use std::sync::Arc;

pub const BOLD: &str = "bold";
const BOLD_WEIGHT: f32 = 650.0;

struct Candidate {
    regular: &'static str,
    bold: Option<&'static str>,
}

#[cfg(target_os = "linux")]
const CANDIDATES: &[Candidate] = &[
    Candidate { regular: "/usr/share/fonts/inter/InterVariable.ttf", bold: None },
    Candidate { regular: "/usr/share/fonts/truetype/inter/InterVariable.ttf", bold: None },
    Candidate { regular: "/usr/share/fonts/inter/Inter-Regular.otf", bold: Some("/usr/share/fonts/inter/Inter-Bold.otf") },
    Candidate { regular: "/usr/share/fonts/noto/NotoSans-Regular.ttf", bold: Some("/usr/share/fonts/noto/NotoSans-Bold.ttf") },
    Candidate {
        regular: "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        bold: Some("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"),
    },
    Candidate { regular: "/usr/share/fonts/google-noto/NotoSans-Regular.ttf", bold: Some("/usr/share/fonts/google-noto/NotoSans-Bold.ttf") },
    Candidate { regular: "/usr/share/fonts/TTF/DejaVuSans.ttf", bold: Some("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf") },
    Candidate {
        regular: "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        bold: Some("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
    },
];

#[cfg(windows)]
const CANDIDATES: &[Candidate] = &[
    Candidate { regular: "C:\\Windows\\Fonts\\segoeui.ttf", bold: Some("C:\\Windows\\Fonts\\segoeuib.ttf") },
    Candidate { regular: "C:\\Windows\\Fonts\\arial.ttf", bold: Some("C:\\Windows\\Fonts\\arialbd.ttf") },
];

#[cfg(target_os = "macos")]
const CANDIDATES: &[Candidate] = &[
    Candidate { regular: "/System/Library/Fonts/SFNS.ttf", bold: None },
    Candidate { regular: "/System/Library/Fonts/Supplemental/Arial.ttf", bold: Some("/System/Library/Fonts/Supplemental/Arial Bold.ttf") },
];

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
const CANDIDATES: &[Candidate] = &[];

/// Extra fallbacks for symbols the main font lacks (only small fonts: no CJK megafonts).
#[cfg(windows)]
const FALLBACKS: &[&str] = &["C:\\Windows\\Fonts\\seguisym.ttf"];
#[cfg(not(windows))]
const FALLBACKS: &[&str] = &[];

pub fn install(ctx: &egui::Context) {
    install_with(ctx, None);
}

/// A theme's own font (a Google font the website would load, or "mono"): its regular and bold.
pub enum ThemeFont {
    Mono,
    Files(Vec<u8>, Option<Vec<u8>>),
}

/// The computer's font, or a theme's font first with the computer's after it (for anything it lacks).
pub fn install_with(ctx: &egui::Context, theme: Option<&ThemeFont>) {
    let mut defs = FontDefinitions::default();
    let builtin = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mono = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mut prop = builtin.clone();
    let mut bold_list = builtin.clone();
    for c in CANDIDATES {
        let Ok(reg) = std::fs::read(c.regular) else { continue };
        defs.font_data.insert("sys".into(), Arc::new(FontData::from_owned(reg)));
        prop = vec!["sys".to_string()];
        bold_list = vec![];
        if let Some(b) = c.bold.and_then(|p| std::fs::read(p).ok()) {
            defs.font_data.insert("sys-bold".into(), Arc::new(FontData::from_owned(b)));
            bold_list.push("sys-bold".to_string());
        }
        bold_list.push("sys".to_string());
        for (i, f) in FALLBACKS.iter().enumerate() {
            if let Ok(d) = std::fs::read(f) {
                let name = format!("fallback{i}");
                defs.font_data.insert(name.clone(), Arc::new(FontData::from_owned(d)));
                prop.push(name.clone());
                bold_list.push(name);
            }
        }
        prop.extend(builtin.iter().cloned());
        bold_list.extend(builtin.iter().cloned());
        break;
    }
    match theme {
        Some(ThemeFont::Mono) => {
            prop = mono.iter().cloned().chain(prop).collect();
            bold_list = mono.iter().cloned().chain(bold_list).collect();
        }
        Some(ThemeFont::Files(reg, bold)) => {
            defs.font_data.insert("theme".into(), Arc::new(FontData::from_owned(reg.clone())));
            prop.insert(0, "theme".into());
            if let Some(b) = bold {
                defs.font_data.insert("theme-bold".into(), Arc::new(FontData::from_owned(b.clone())));
                bold_list.insert(0, "theme-bold".into());
            } else {
                bold_list.insert(0, "theme".into());
            }
        }
        None => {}
    }
    defs.families.insert(FontFamily::Proportional, prop);
    defs.families.insert(FontFamily::Name(BOLD.into()), bold_list);
    ctx.set_fonts(defs);
}

/// The first family in a CSS font list, if it's one to download (not the computer's own or generic).
pub fn google_family(css: &str) -> Option<String> {
    let first = css.split(',').next()?.trim().trim_matches(['"', '\'']).trim();
    let generic = ["inter", "system-ui", "-apple-system", "segoe ui", "sans-serif", "serif", "monospace", "ui-monospace", "georgia", "times new roman", "cursive", "comic sans ms", "arial", "helvetica", ""];
    if generic.contains(&first.to_lowercase().as_str()) || first.len() > 40 || !first.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') {
        return None;
    }
    Some(first.to_string())
}

/// A Google font's regular and bold TTF (downloaded once, then kept in the config folder's fonts/).
pub fn fetch_google(family: &str) -> Option<ThemeFont> {
    let dir = crate::config::dir()?.join("fonts");
    let file = |w: u32| dir.join(format!("{}-{w}.ttf", family.replace(' ', "_")));
    if let Ok(r) = std::fs::read(file(400)) {
        return Some(ThemeFont::Files(r, std::fs::read(file(700)).ok()));
    }
    let _ = std::fs::create_dir_all(&dir);
    let get = |w: u32| -> Option<Vec<u8>> {
        // an old browser's name: Google Fonts then answers with TTF files (which egui reads), not WOFF2
        let url = format!("https://fonts.googleapis.com/css2?family={}:wght@{w}&display=swap", family.replace(' ', "+"));
        let mut resp = crate::api::agent().get(&url).header("User-Agent", "Mozilla/4.0").call().ok()?;
        let css = resp.body_mut().read_to_string().ok()?;
        let src = css.split("url(").nth(1)?.split(')').next()?.trim_matches(['"', '\'']).to_string();
        if !src.starts_with("https://fonts.gstatic.com/") {
            return None;
        }
        let bytes = crate::api::fetch_bytes(&src, 4 << 20)?;
        let _ = std::fs::write(file(w), &bytes);
        Some(bytes)
    };
    let reg = get(400)?;
    let bold = get(700);
    Some(ThemeFont::Files(reg, bold))
}

/// Bold text: the bold font if there is one, or the variable font at a bold weight.
pub fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).family(FontFamily::Name(BOLD.into())).variation("wght", BOLD_WEIGHT)
}

/// A bold FontId for painting text directly.
pub fn bold_font_id(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// The same as a TextFormat (for Markdown).
pub fn bold_format(mut f: egui::TextFormat) -> egui::TextFormat {
    f.font_id.family = FontFamily::Name(BOLD.into());
    f.coords.push("wght", BOLD_WEIGHT);
    f
}

/// Bold text laid out for painting.
pub fn bold_galley(p: &egui::Painter, text: String, size: f32, color: egui::Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.append(&text, 0.0, bold_format(egui::TextFormat { font_id: egui::FontId::proportional(size), color, ..Default::default() }));
    p.layout_job(job)
}
