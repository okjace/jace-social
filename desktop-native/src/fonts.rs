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
    let mut defs = FontDefinitions::default();
    let builtin = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut bold_list = builtin.clone();
    for c in CANDIDATES {
        let Ok(reg) = std::fs::read(c.regular) else { continue };
        defs.font_data.insert("sys".into(), Arc::new(FontData::from_owned(reg)));
        let mut prop = vec!["sys".to_string()];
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
        defs.families.insert(FontFamily::Proportional, prop);
        break;
    }
    defs.families.insert(FontFamily::Name(BOLD.into()), bold_list);
    ctx.set_fonts(defs);
}

/// Bold text: the bold font if there is one, or the variable font at a bold weight.
pub fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).family(FontFamily::Name(BOLD.into())).variation("wght", BOLD_WEIGHT)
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
