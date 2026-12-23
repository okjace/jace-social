//! Test builds against the mock API (JACE_API_BASE + JACE_SHOTS=<folder>): walk through the main
//! screens and save a screenshot of each, then quit. Used locally and in CI to check the screens.
//! Optional JACE_SHOTS_SCRIPT: "dm:<uuid>,server:<id>,ch:<channel>,settings,signin" (default: the
//! mock API's fixtures).

use crate::app::{App, Phase};
use crate::models::Target;
use eframe::egui;
use std::time::{Duration, Instant};

pub struct Shots {
    dir: std::path::PathBuf,
    steps: Vec<String>,
    i: usize,
    since: Instant,
    waiting: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl Shots {
    pub fn from_env() -> Option<Shots> {
        std::env::var_os("JACE_API_BASE")?;
        let dir = std::path::PathBuf::from(std::env::var_os("JACE_SHOTS")?);
        let _ = std::fs::create_dir_all(&dir);
        let script = std::env::var("JACE_SHOTS_SCRIPT").unwrap_or_else(|_| {
            format!(
                "home,dm:{},ch:{}@{},ch:{},settings,signin",
                "b".repeat(32),
                "44444444-4444-4444-4444-444444444444",
                "22222222-2222-2222-2222-222222222222",
                "33333333-3333-3333-3333-333333333333"
            )
        });
        Some(Shots { dir, steps: script.split(',').map(str::to_string).collect(), i: 0, since: Instant::now(), waiting: None })
    }
}

impl App {
    pub fn drive_shots(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.shots.take() else { return };
        // the last screenshot was saved: next step
        if s.waiting.as_ref().is_some_and(|w| w.load(std::sync::atomic::Ordering::Relaxed)) {
            s.waiting = None;
            s.i += 1;
            s.since = Instant::now();
        }
        if s.waiting.is_none() && self.phase != Phase::Starting {
            if s.i >= s.steps.len() {
                std::process::exit(0);
            }
            let step = s.steps[s.i].clone();
            let age = s.since.elapsed();
            if age < Duration::from_millis(50) {
                // set the screen up
                self.settings_open = false;
                if let Some(u) = step.strip_prefix("dm:") {
                    self.view = crate::app::View::Home;
                    self.open_chat(Target::Direct(u.to_string()));
                } else if step.starts_with("ch:") {
                    self.handle_open(ctx, &step);
                } else if step == "home" {
                    self.view = crate::app::View::Home;
                    self.open = None;
                } else if step == "settings" {
                    self.settings_open = true;
                } else if step == "signin" {
                    self.phase = Phase::SignedOut;
                }
            } else if age > Duration::from_millis(1800) {
                let name = format!("{}-{}", s.i + 1, step.split([':', '@']).next().unwrap_or("x"));
                let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                let (d, path, c) = (done.clone(), s.dir.join(format!("{name}.png")), ctx.clone());
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let [w, h] = [img.width(), img.height()];
                    let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                    if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                        let _ = buf.save(&path);
                        eprintln!("screenshot {}", path.display());
                    }
                    d.store(true, std::sync::atomic::Ordering::Relaxed);
                    c.request_repaint();
                })));
                s.waiting = Some(done);
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.shots = Some(s);
    }
}
