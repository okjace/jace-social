//! Test builds against the mock API (JACE_API_BASE + JACE_SHOTS=<folder>): walk through the main
//! screens and save a screenshot of each, then quit. Used locally and in CI to check the screens.
//! Optional JACE_SHOTS_SCRIPT: comma-separated steps (default: the mock API's fixtures):
//! home, dm:<uuid>, ch:<channel>[@<server>], forum:<channel>@<server>, post:<post>@<forum>@<server>, profile:<uuid>,
//! pins:<channel>, newserver, serversettings:<server>, editprofile, layout:<name>@<server>,
//! settings, signin.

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
            let (b, sid, general, group) = ("b".repeat(32), "22222222-2222-2222-2222-222222222222", "44444444-4444-4444-4444-444444444444", "33333333-3333-3333-3333-333333333333");
            // the forum is in desktop-native/test/mock_more.py's fixtures
            let (forum, post) = ("77777777-7777-7777-7777-777777777777", "88888888-8888-8888-8888-888888888888");
            [
                "home".to_string(),
                format!("dm:{b}"),
                format!("ch:{general}@{sid}"),
                format!("ch:{group}"),
                format!("profile:{b}"),
                format!("pins:{general}"),
                format!("forum:{forum}@{sid}"),
                format!("post:{post}@{forum}@{sid}"),
                "editprofile".into(),
                "newserver".into(),
                format!("serversettings:{sid}"),
                "settings".into(),
                format!("layout:mirror@{sid}"),
                format!("layout:dock@{sid}"),
                format!("layout:top@{sid}"),
                "signin".into(),
            ]
            .join(",")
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
                if let Some(s) = crate::motion::frame_stats() {
                    eprintln!("{s}");
                }
                std::process::exit(0);
            }
            let step = s.steps[s.i].clone();
            let age = s.since.elapsed();
            if age < Duration::from_millis(50) {
                // set the screen up
                self.settings_open = false;
                self.profile = None;
                self.pins = None;
                self.modal = None;
                if let Some(u) = step.strip_prefix("dm:") {
                    self.view = crate::app::View::Home;
                    self.open_chat(Target::Direct(u.to_string()));
                } else if step.starts_with("ch:") {
                    self.handle_open(ctx, &step);
                } else if step == "home" {
                    self.view = crate::app::View::Home;
                    self.open = None;
                } else if let Some(rest) = step.strip_prefix("forum:") {
                    let (f, sid) = rest.split_once('@').unwrap_or((rest, ""));
                    self.open_server(sid);
                    self.open_forum(f);
                } else if let Some(rest) = step.strip_prefix("post:") {
                    // post:<post>@<forum>@<server>
                    let mut it = rest.split('@');
                    let (p, f, sid) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
                    self.open_server(sid);
                    let title = self.forums.get(f).and_then(|x| x.page.as_ref()).and_then(|pg| pg.posts.iter().find(|x| x.id == p)).map(|x| x.title.clone()).unwrap_or_default();
                    self.open_post(f, p, &title);
                } else if let Some(u) = step.strip_prefix("profile:") {
                    self.open_profile(u);
                } else if let Some(c) = step.strip_prefix("pins:") {
                    self.show_pins(c);
                } else if step == "newserver" {
                    self.modal = Some(crate::ui_more::Modal::NewServer { join: false, name: String::new(), code: String::new(), preview: None, busy: false });
                } else if let Some(rest) = step.strip_prefix("channelsettings:") {
                    // channelsettings:<channel>@<server>
                    let (cid, sid) = rest.split_once('@').unwrap_or((rest, ""));
                    let ch = self.details.get(sid).and_then(|d| d.channels.iter().find(|c| c.id == cid).cloned());
                    if let Some(c) = ch {
                        self.edit_channel(sid, &c);
                    }
                } else if let Some(rest) = step.strip_prefix("serversettings:") {
                    // serversettings:<server> or serversettings:<tab>@<server>
                    use crate::ui_more::ServerTab::*;
                    let (tab, sid) = rest.split_once('@').unwrap_or(("roles", rest));
                    let tab = match tab { "overview" => Overview, "channels" => Channels, "members" => Members, "invites" => Invite, "onboarding" => Onboarding, "discovery" => Discovery, "apps" => Apps, "bans" => Bans, "bots" => Bots, _ => Roles };
                    self.server_settings(sid, tab);
                } else if step == "editprofile" {
                    self.edit_profile();
                } else if let Some(rest) = step.strip_prefix("layout:") {
                    let (l, sid) = rest.split_once('@').unwrap_or((rest, ""));
                    self.theme.layout = l.to_string();
                    if !sid.is_empty() {
                        self.open_server(sid);
                    }
                } else if step == "wait" {
                    // leave the screen as it is (an invite link given at start, say)
                } else if step == "settings" {
                    self.open_settings(None);
                } else if let Some(tab) = step.strip_prefix("settings:") {
                    use crate::ui_settings::STab::*;
                    let t = match tab { "appearance" => Appearance, "sounds" => Sounds, "status" => Status, "notifications" => Notifications, "links" => Links, "accounts" => Accounts, "bots" => Bots, "advanced" => Advanced, "computer" => Computer, "voice" => Voice, _ => Profile };
                    self.open_settings(Some(t));
                } else if let Some(p) = step.strip_prefix("page:") {
                    use crate::app::Page;
                    let page = match p { "people" => Page::FindPeople, "reports" => Page::Reports, "appeals" => Page::Appeals(None), "poly" => Page::PolyPlus, "broadcast" => Page::Broadcast, other => Page::Discover(other.to_string()) };
                    self.go_page(page);
                } else if let Some(kind) = step.strip_prefix("callview:") {
                    // callview:voice|stage - a pretend room with the mock's people, in the Call tab
                    let me = self.me_uuid();
                    let mk = |uuid: &str, speaker: Option<bool>, muted: bool| crate::calls::Participant { uuid: uuid.to_string(), muted, deafened: false, streaming: false, person: None, speaker };
                    let stage = kind == "stage";
                    let (b, c) = ("b".repeat(32), "c".repeat(32));
                    let participants = vec![
                        mk(&me, stage.then_some(true), false),
                        mk(&b, stage.then_some(true), true),
                        mk(&c, stage.then_some(false), false),
                        mk("00000000000000000000000000000ace", stage.then_some(false), false),
                    ];
                    {
                        let mut v = self.calls.view.lock();
                        v.room = Some(crate::calls::RoomView { channel: "55555555-5555-5555-5555-555555555555".into(), server: Some("22222222-2222-2222-2222-222222222222".into()), name: if stage { "Town hall".into() } else { "Hangout".into() }, participants, connecting: false, can_speak: true, can_stream: true });
                        v.connected = [b.clone(), c.clone()].into_iter().collect();
                    }
                    self.open_call_view();
                } else if let Some(text) = step.strip_prefix("send:") {
                    // send:<text> in the open chat
                    if let Some(k) = self.open.as_ref().map(|t| t.key()) {
                        // (once: this part of a step runs on every frame of its first 50 ms)
                        if let Some(c) = self.chats.get_mut(&k).filter(|c| !c.messages.iter().any(|m| m.body == text)) {
                            c.draft = text.to_string();
                            self.send();
                        }
                    }
                } else if step == "signin" {
                    self.phase = Phase::SignedOut;
                }
            } else if age > Duration::from_millis(1800) {
                let label = if let Some(l) = step.strip_prefix("layout:") { format!("layout-{}", l.split('@').next().unwrap_or("")) } else { step.split([':', '@']).next().unwrap_or("x").to_string() };
                let name = format!("{}-{}", s.i + 1, label);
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
