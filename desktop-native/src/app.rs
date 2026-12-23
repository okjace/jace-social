//! App state and everything that isn't drawing: loading lists, live events, notifications, the
//! tray, presence. Network work runs on a small worker pool; results come back as `Msg`s and wake
//! the UI with `request_repaint` (nothing redraws on a timer).

use crate::api::{Api, ApiError};
use crate::config::Prefs;
use crate::desktop::{self, DesktopCmd, Sink, Tray};
use crate::images::Images;
use crate::live::{Live, LiveEvent};
use crate::models::*;
use crate::theme::Theme;
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub enum Msg {
    Token(Option<String>),
    Me(Result<Me, ApiError>),
    Friends(FriendsData),
    Groups(Vec<Group>),
    Servers(Vec<ServerItem>),
    Server(ServerDetail),
    Page { key: String, page: MessagesPage, older: bool, before: Option<i64> },
    PageFailed { key: String, older: bool },
    Sent { key: String, result: Result<Message, ApiError> },
    Picked { key: String, files: Vec<PendingFile> },
    SignedIn(Result<String, ApiError>),
    DeviceCode(DeviceCode),
    Live(LiveEvent),
    Desktop(DesktopCmd),
    Toast(String),
    Expired,
    StatusSet(Me),
}

#[derive(Clone)]
pub struct PendingFile {
    pub name: String,
    pub mime: String,
    pub data: Arc<Vec<u8>>,
    pub dims: Option<(u32, u32)>,
    pub id: u64,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Phase {
    Starting,
    SignedOut,
    Ready,
}

#[derive(PartialEq, Clone, Debug)]
pub enum View {
    Home,
    Server(String),
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum FriendsTab {
    Online,
    All,
    Pending,
    Add,
}

#[derive(Default)]
pub struct SignIn {
    pub busy: bool,
    pub jace_url: Option<String>,
    pub code: Option<DeviceCode>,
    pub error: Option<String>,
    pub cancel: Arc<AtomicBool>,
}

/// One open (or recently opened) conversation.
#[allow(dead_code)]
pub struct Chat {
    pub target: Target,
    pub messages: Vec<Message>,
    pub replies: HashMap<i64, ReplyPreview>,
    pub loaded: bool,
    pub loading: bool,
    pub has_more: bool,
    pub loading_older: bool,
    pub draft: String,
    pub reply_to: Option<i64>,
    pub files: Vec<PendingFile>,
    pub sending: bool,
    pub last_typing: Option<Instant>,
    pub revealed: HashSet<i64>,
    pub perms: Option<i64>,
    // scrolling (ui_chat.rs)
    pub layouts: HashMap<i64, crate::ui_chat::RowLayout>,
    pub pending_offset: Option<f32>,
    pub last_offset: f32,
    pub prepend_height: Option<f32>,
}

impl Chat {
    fn new(target: Target) -> Chat {
        Chat {
            target,
            messages: vec![],
            replies: HashMap::new(),
            loaded: false,
            loading: false,
            has_more: true,
            loading_older: false,
            draft: String::new(),
            reply_to: None,
            files: vec![],
            sending: false,
            last_typing: None,
            revealed: HashSet::new(),
            perms: None,
            layouts: HashMap::new(),
            pending_offset: None,
            last_offset: 0.0,
            prepend_height: None,
        }
    }
}

type Job = Box<dyn FnOnce(&Api) -> Option<Msg> + Send>;

pub struct App {
    pub api: Arc<Api>,
    pub ctx: egui::Context,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    jobs: Sender<Job>,
    pub images: Images,
    pub prefs: Prefs,
    pub phase: Phase,
    pub signin: SignIn,
    pub me: Option<Me>,
    pub friends: FriendsData,
    pub groups: Vec<Group>,
    pub servers: Vec<ServerItem>,
    pub details: HashMap<String, ServerDetail>,
    pub people: HashMap<String, Person>,
    pub view: View,
    pub tab: FriendsTab,
    pub open: Option<Target>,
    pub last_channel: HashMap<String, String>,
    pub chats: HashMap<String, Chat>,
    pub typing: HashMap<String, Vec<(String, Instant)>>,
    pub toast: Option<(String, Instant)>,
    pub lightbox: Option<String>,
    pub settings_open: bool,
    pub add_friend: String,
    pub start_at_login: bool,
    pub theme: Theme,
    pub theme_gen: u64,
    theme_key: String,
    live: Option<Live>,
    tray: Option<Tray>,
    tray_tried: bool,
    sink: Sink,
    pub focused: bool,
    hidden: bool,
    quitting: bool,
    start_hidden: bool,
    last_presence: Option<Instant>,
    /// coalesced refreshes: what -> when it may run
    due: HashMap<&'static str, Instant>,
    pub file_seq: u64,
    pub started: Instant,
    pub first_frame: Option<Duration>,
    pub first_ready: Option<Duration>,
    pub window_title: String,
    pub shots: Option<crate::shots::Shots>,
}

pub fn wayland() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some()
}

impl App {
    pub fn new(cc: &eframe::CreationContext, start_hidden: bool, started: Instant) -> App {
        let ctx = cc.egui_ctx.clone();
        crate::fonts::install(&ctx);
        let api = Arc::new(Api::new());
        let (tx, rx) = unbounded::<Msg>();
        let (jobs, job_rx) = unbounded::<Job>();
        for i in 0..4 {
            let (rx, tx, api, ctx) = (job_rx.clone(), tx.clone(), api.clone(), ctx.clone());
            std::thread::Builder::new()
                .name(format!("api-{i}"))
                .spawn(move || {
                    for job in rx {
                        if let Some(m) = job(&api) {
                            let _ = tx.send(m);
                            ctx.request_repaint();
                        }
                    }
                })
                .ok();
        }
        let sink: Sink = {
            let (tx, ctx) = (tx.clone(), ctx.clone());
            Arc::new(move |c| {
                let _ = tx.send(Msg::Desktop(c));
                ctx.request_repaint();
            })
        };
        let prefs = Prefs::load();
        let theme = Theme::build("dark", false, None, None);
        let images = Images::new(api.clone(), ctx.clone());
        let mut app = App {
            api,
            ctx: ctx.clone(),
            tx,
            rx,
            jobs,
            images,
            prefs,
            phase: Phase::Starting,
            signin: SignIn::default(),
            me: None,
            friends: FriendsData::default(),
            groups: vec![],
            servers: vec![],
            details: HashMap::new(),
            people: HashMap::new(),
            view: View::Home,
            tab: FriendsTab::Online,
            open: None,
            last_channel: HashMap::new(),
            chats: HashMap::new(),
            typing: HashMap::new(),
            toast: None,
            lightbox: None,
            settings_open: false,
            add_friend: String::new(),
            start_at_login: false,
            theme,
            theme_gen: 0,
            theme_key: String::new(),
            live: None,
            tray: None,
            tray_tried: false,
            sink,
            focused: true,
            hidden: false,
            quitting: false,
            start_hidden,
            last_presence: None,
            due: HashMap::new(),
            file_seq: 0,
            started,
            first_frame: None,
            first_ready: None,
            window_title: desktop::APP_NAME.to_string(),
            shots: crate::shots::Shots::from_env(),
        };
        app.refresh_theme(&ctx);
        // the keyring can take a moment (D-Bus): read it off the UI thread
        app.spawn(|_| Some(Msg::Token(crate::secrets::load())));
        app.start_at_login = false;
        let tx = app.tx.clone();
        let c2 = ctx.clone();
        std::thread::spawn(move || {
            let on = desktop::start_at_login();
            let _ = tx.send(Msg::Desktop(DesktopCmd::Open(format!("autostart:{on}"))));
            c2.request_repaint();
        });
        app
    }

    pub fn spawn(&self, f: impl FnOnce(&Api) -> Option<Msg> + Send + 'static) {
        let _ = self.jobs.send(Box::new(f));
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    fn api_err(&mut self, e: ApiError) {
        if e.status == 401 {
            self.expired();
        } else {
            self.toast(e.message);
        }
    }

    // ------------------------------------------------------------------------- theme

    pub fn refresh_theme(&mut self, ctx: &egui::Context) {
        let system_light = matches!(ctx.system_theme(), Some(egui::Theme::Light));
        let s = self.me.as_ref().map(|m| m.settings.clone()).unwrap_or_default();
        let (name, accent, vars) = match self.prefs.appearance.as_str() {
            "glass" => ("dark".to_string(), None, None),
            "light" => ("light".to_string(), None, None),
            "dark" => ("midnight".to_string(), None, None),
            _ => (s.theme.clone().unwrap_or_else(|| "dark".into()), s.accent.clone(), s.theme_vars.clone()),
        };
        let mut vars_sorted: Vec<_> = vars.iter().flatten().collect();
        vars_sorted.sort();
        let key = format!("{name}|{accent:?}|{vars_sorted:?}|{system_light}|{}|{:?}", self.prefs.zoom, s.font_scale);
        if key == self.theme_key {
            return;
        }
        self.theme_key = key;
        let mut t = Theme::build(&name, system_light, accent.as_deref(), vars.as_ref());
        if let Some(fs) = s.font_scale.filter(|f| *f > 0.5 && *f < 2.0) {
            t.font_size *= fs;
        }
        t.apply(ctx, self.prefs.zoom);
        self.theme = t;
        self.theme_gen += 1;
        for c in self.chats.values_mut() {
            c.layouts.clear();
        }
    }

    // ------------------------------------------------------------------- signing in

    fn signed_in(&mut self, token: String) {
        crate::secrets::save(&token);
        self.api.set_token(Some(token));
        self.signin = SignIn::default();
        self.phase = Phase::Starting;
        self.spawn(|api| Some(Msg::Me(api.me())));
    }

    pub fn sign_in_jace(&mut self) {
        self.signin.cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.signin = SignIn { busy: true, cancel: cancel.clone(), ..Default::default() };
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new();
            let send = |m| {
                let _ = tx.send(m);
                ctx.request_repaint();
            };
            let start = match api.start_jace() {
                Ok(s) => s,
                Err(e) => return send(Msg::SignedIn(Err(e))),
            };
            desktop::open_url(&start.url);
            send(Msg::Desktop(DesktopCmd::Open(format!("jace-url:{}", start.url))));
            let until = Instant::now() + Duration::from_secs(600);
            while Instant::now() < until && !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(2));
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match api.poll_jace(&start) {
                    Ok(Some(s)) => return send(Msg::SignedIn(Ok(s.token))),
                    Ok(None) => {}
                    Err(e) if e.status == 0 => {} // offline for a moment: keep trying
                    Err(e) => return send(Msg::SignedIn(Err(e))),
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                send(Msg::SignedIn(Err(ApiError { status: 0, message: "Sign-in timed out - try again".into() })));
            }
        });
    }

    pub fn sign_in_minecraft(&mut self) {
        self.signin.cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.signin = SignIn { busy: true, cancel: cancel.clone(), ..Default::default() };
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new();
            let send = |m| {
                let _ = tx.send(m);
                ctx.request_repaint();
            };
            let code = match api.start_minecraft() {
                Ok(c) => c,
                Err(e) => return send(Msg::SignedIn(Err(e))),
            };
            let every = Duration::from_secs(code.interval.unwrap_or(5).clamp(2, 30));
            let ticket = code.ticket.clone();
            send(Msg::DeviceCode(code));
            let until = Instant::now() + Duration::from_secs(900);
            while Instant::now() < until && !cancel.load(Ordering::Relaxed) {
                std::thread::sleep(every);
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match api.poll_minecraft(&ticket) {
                    Ok(Some(s)) => return send(Msg::SignedIn(Ok(s.token))),
                    Ok(None) => {}
                    Err(e) if e.status == 0 => {}
                    Err(e) => return send(Msg::SignedIn(Err(e))),
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                send(Msg::SignedIn(Err(ApiError { status: 0, message: "The code expired - try again".into() })));
            }
        });
    }

    pub fn cancel_sign_in(&mut self) {
        self.signin.cancel.store(true, Ordering::Relaxed);
        self.signin = SignIn::default();
    }

    pub fn sign_out(&mut self) {
        let api = self.api.clone();
        std::thread::spawn(move || {
            api.offline();
            api.sign_out();
            api.set_token(None);
        });
        crate::secrets::clear();
        self.reset();
        self.phase = Phase::SignedOut;
    }

    fn expired(&mut self) {
        crate::secrets::clear();
        self.api.set_token(None);
        self.reset();
        self.phase = Phase::SignedOut;
        self.signin.error = Some("You were signed out - sign in again".into());
    }

    fn reset(&mut self) {
        self.live = None;
        self.me = None;
        self.friends = FriendsData::default();
        self.groups.clear();
        self.servers.clear();
        self.details.clear();
        self.people.clear();
        self.chats.clear();
        self.open = None;
        self.view = View::Home;
        self.images.clear();
        self.settings_open = false;
        if let Some(t) = &mut self.tray {
            t.set_unread(0);
        }
    }

    // ----------------------------------------------------------------------- loading

    pub fn refresh_friends(&self) {
        self.spawn(|api| match api.friends() {
            Ok(f) => Some(Msg::Friends(f)),
            Err(e) if e.status == 401 => Some(Msg::Expired),
            Err(_) => None,
        });
    }
    pub fn refresh_groups(&self) {
        self.spawn(|api| api.groups().ok().map(Msg::Groups));
    }
    pub fn refresh_servers(&self) {
        self.spawn(|api| api.servers().ok().map(Msg::Servers));
    }
    pub fn refresh_server(&self, id: &str) {
        let id = id.to_string();
        self.spawn(move |api| match api.server(&id) {
            Ok(d) => Some(Msg::Server(d)),
            Err(e) if e.status == 401 => Some(Msg::Expired),
            Err(_) => None,
        });
    }
    fn refresh_all(&self) {
        self.refresh_friends();
        self.refresh_groups();
        self.refresh_servers();
        if let View::Server(id) = &self.view {
            self.refresh_server(id);
        }
    }

    /// Run a refresh at most once a second, however many events ask for it.
    fn soon(&mut self, what: &'static str) {
        self.due.entry(what).or_insert_with(|| Instant::now() + Duration::from_millis(250));
    }

    pub fn load_chat(&mut self, t: &Target, older: bool) {
        let key = t.key();
        let chat = self.chats.entry(key.clone()).or_insert_with(|| Chat::new(t.clone()));
        let before = if older {
            if chat.loading_older || !chat.has_more {
                return;
            }
            chat.loading_older = true;
            chat.messages.first().map(|m| m.id)
        } else {
            chat.loading = true;
            None
        };
        if older && before.is_none() {
            chat.loading_older = false;
            return;
        }
        let t = t.clone();
        self.spawn(move |api| match api.messages(&t, before) {
            Ok(page) => Some(Msg::Page { key, page, older, before }),
            Err(e) if e.status == 401 => Some(Msg::Expired),
            Err(_) => Some(Msg::PageFailed { key, older }),
        });
    }

    pub fn open_chat(&mut self, t: Target) {
        let key = t.key();
        let fresh = !self.chats.get(&key).is_some_and(|c| c.loaded);
        self.chats.entry(key.clone()).or_insert_with(|| Chat::new(t.clone()));
        self.open = Some(t.clone());
        if fresh {
            self.load_chat(&t, false);
        } else {
            self.load_chat(&t, false); // catch up (cheap: one page)
        }
        self.mark_read(&t);
    }

    pub fn open_server(&mut self, id: &str) {
        self.view = View::Server(id.to_string());
        self.open = None;
        if let Some(c) = self.last_channel.get(id).cloned() {
            self.open_chat(Target::Channel(c));
        } else if let Some(d) = self.details.get(id) {
            if let Some(c) = first_text_channel(d) {
                self.open_chat(Target::Channel(c));
            }
        }
        self.refresh_server(id);
    }

    pub fn mark_read(&mut self, t: &Target) {
        let mut changed = false;
        match t {
            Target::Direct(u) => {
                for p in self.all_dm_people_mut() {
                    if p.uuid == *u && p.unread.unwrap_or(0) > 0 {
                        p.unread = Some(0);
                        changed = true;
                    }
                }
            }
            Target::Channel(c) => {
                if let Some(g) = self.groups.iter_mut().find(|g| g.id == *c) {
                    changed |= g.unread > 0;
                    g.unread = 0;
                }
                for d in self.details.values_mut() {
                    if let Some(ch) = d.channels.iter_mut().find(|ch| ch.id == *c) {
                        changed |= ch.unread.unwrap_or(0) > 0;
                        ch.unread = Some(0);
                        let total: u32 = d.channels.iter().map(|c| c.unread.unwrap_or(0)).sum();
                        if let Some(s) = self.servers.iter_mut().find(|s| s.id == d.server.id) {
                            s.unread = total;
                        }
                    }
                }
            }
        }
        let _ = changed;
        let t = t.clone();
        self.spawn(move |api| {
            api.mark_read(&t);
            None
        });
    }

    fn all_dm_people_mut(&mut self) -> impl Iterator<Item = &mut Person> {
        self.friends
            .friends
            .iter_mut()
            .chain(self.friends.jace.iter_mut())
            .chain(self.friends.others.iter_mut().flatten())
    }

    pub fn unread_total(&self) -> u32 {
        let dms: u32 = self
            .friends
            .friends
            .iter()
            .chain(self.friends.jace.iter())
            .chain(self.friends.others.iter().flatten())
            .map(|p| p.unread.unwrap_or(0))
            .sum();
        dms + self.groups.iter().map(|g| g.unread).sum::<u32>() + self.servers.iter().map(|s| s.unread).sum::<u32>()
    }

    pub fn send(&mut self) {
        let Some(t) = self.open.clone() else { return };
        let key = t.key();
        let Some(chat) = self.chats.get_mut(&key) else { return };
        let body = chat.draft.trim().to_string();
        if (body.is_empty() && chat.files.is_empty()) || chat.sending {
            return;
        }
        chat.sending = true;
        let reply = chat.reply_to;
        let files = chat.files.clone();
        self.spawn(move |api| {
            let mut atts = vec![];
            for f in files {
                match api.upload(&f.name, &f.mime, (*f.data).clone(), f.dims) {
                    Ok(a) => atts.push(a),
                    Err(e) => return Some(Msg::Sent { key, result: Err(e) }),
                }
            }
            Some(Msg::Sent { key, result: api.send(&t, &body, reply, &atts) })
        });
    }

    pub fn react(&mut self, t: &Target, id: i64, emoji: &str) {
        let key = t.key();
        let mut on = true;
        if let Some(chat) = self.chats.get_mut(&key) {
            if let Some(m) = chat.messages.iter_mut().find(|m| m.id == id) {
                let rs = m.reactions.get_or_insert_with(Vec::new);
                if let Some(r) = rs.iter_mut().find(|r| r.emoji == emoji) {
                    on = !r.me;
                    r.me = on;
                    if on { r.count += 1 } else { r.count = r.count.saturating_sub(1) }
                } else {
                    rs.push(Reaction { emoji: emoji.to_string(), count: 1, me: true });
                }
                rs.retain(|r| r.count > 0);
                chat.layouts.remove(&id);
            }
        }
        let (t, e) = (t.clone(), emoji.to_string());
        self.spawn(move |api| match api.react(&t, id, &e, on) {
            Ok(()) => None,
            Err(e) => Some(Msg::Toast(e.message)),
        });
    }

    pub fn delete_message(&mut self, t: &Target, id: i64) {
        if let Some(chat) = self.chats.get_mut(&t.key()) {
            chat.messages.retain(|m| m.id != id);
        }
        let t = t.clone();
        self.spawn(move |api| api.delete_message(&t, id).err().map(|e| Msg::Toast(e.message)));
    }

    pub fn typed(&mut self) {
        let Some(t) = self.open.clone() else { return };
        let Some(chat) = self.chats.get_mut(&t.key()) else { return };
        if chat.last_typing.is_some_and(|l| l.elapsed() < Duration::from_secs(5)) {
            return;
        }
        chat.last_typing = Some(Instant::now());
        self.spawn(move |api| {
            api.typing(&t);
            None
        });
    }

    pub fn pick_files(&mut self) {
        let Some(t) = self.open.clone() else { return };
        let key = t.key();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let base = self.file_seq;
        self.file_seq += 100;
        let pick = move || {
            let paths = rfd::FileDialog::new()
                .set_title("Attach pictures or files")
                .add_filter("Pictures", &["png", "jpg", "jpeg", "gif", "webp"])
                .add_filter("All files", &["*"])
                .pick_files()
                .unwrap_or_default();
            let files = read_files(paths, base);
            if !files.is_empty() {
                let _ = tx.send(Msg::Picked { key, files });
                ctx.request_repaint();
            }
        };
        if cfg!(target_os = "macos") { pick() } else { std::thread::spawn(pick); }
    }

    pub fn add_dropped(&mut self, paths: Vec<std::path::PathBuf>) {
        let Some(t) = self.open.clone() else { return };
        let key = t.key();
        let base = self.file_seq;
        self.file_seq += 100;
        self.spawn(move |_| Some(Msg::Picked { key, files: read_files(paths, base) }));
    }

    pub fn paste_image(&mut self) {
        let Some(t) = self.open.clone() else { return };
        let key = t.key();
        let id = self.file_seq;
        self.file_seq += 1;
        self.spawn(move |_| {
            let mut cb = arboard::Clipboard::new().ok()?;
            let img = cb.get_image().ok()?;
            let rgba = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())?;
            let mut png = Vec::new();
            image::DynamicImage::ImageRgba8(rgba).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
            Some(Msg::Picked {
                key,
                files: vec![PendingFile {
                    name: "pasted.png".into(),
                    mime: "image/png".into(),
                    dims: Some((img.width as u32, img.height as u32)),
                    data: Arc::new(png),
                    id,
                }],
            })
        });
    }

    pub fn set_status(&mut self, status: &str) {
        if let Some(m) = &mut self.me {
            m.status = status.to_string();
        }
        let s = status.to_string();
        self.spawn(move |api| match api.set_status(&s) {
            Ok(m) => Some(Msg::StatusSet(m)),
            Err(e) => Some(Msg::Toast(e.message)),
        });
    }

    pub fn friend_action(&mut self, f: impl FnOnce(&Api) -> Result<(), ApiError> + Send + 'static) {
        self.spawn(move |api| match f(api) {
            Ok(()) => api.friends().ok().map(Msg::Friends),
            Err(e) => Some(Msg::Toast(e.message)),
        });
    }

    pub fn add_friend_now(&mut self) {
        let name = self.add_friend.trim().to_string();
        if name.is_empty() {
            return;
        }
        self.add_friend.clear();
        self.spawn(move |api| match api.add_friend(&name) {
            Ok(s) => {
                Some(Msg::Toast(if s == "accepted" { format!("You and {name} are now friends") } else { format!("Friend request sent to {name}") }))
            }
            Err(e) => Some(Msg::Toast(e.message)),
        });
        self.soon("friends");
    }

    pub fn set_start_at_login(&mut self, on: bool) {
        match desktop::set_start_at_login(on) {
            Ok(()) => self.start_at_login = on,
            Err(e) => self.toast(format!("Couldn't change start at login: {e}")),
        }
    }

    pub fn name_of(&self, uuid: &str) -> String {
        if let Some(m) = &self.me {
            if m.uuid == uuid {
                return m.shown_name().to_string();
            }
        }
        self.people.get(uuid).map(|p| p.shown_name().to_string()).unwrap_or_else(|| "Someone".into())
    }

    fn learn(&mut self, people: impl IntoIterator<Item = Person>) {
        for p in people {
            if p.uuid.is_empty() {
                continue;
            }
            match self.people.get_mut(&p.uuid) {
                // a server member's nickname only applies in that server: keep the plain name here
                Some(old) => {
                    let nick = old.nickname.take();
                    *old = Person { nickname: p.nickname.clone().or(nick), ..p };
                }
                None => {
                    self.people.insert(p.uuid.clone(), p);
                }
            }
        }
    }

    // -------------------------------------------------------------- per-frame logic

    /// Everything that isn't drawing. Runs every frame, and also while the window is hidden.
    pub fn logic(&mut self, ctx: &egui::Context) {
        if !self.tray_tried && self.phase != Phase::Starting {
            self.tray_tried = true;
            self.tray = Tray::new(self.sink.clone());
            if self.start_hidden && self.tray.is_some() {
                self.hide(ctx);
            }
        }
        while let Ok(m) = self.rx.try_recv() {
            self.handle(ctx, m);
        }
        self.images.poll(ctx);
        let now = Instant::now();
        let due: Vec<&'static str> = self.due.iter().filter(|(_, t)| **t <= now).map(|(k, _)| *k).collect();
        for d in due {
            self.due.remove(d);
            match d {
                "friends" => self.refresh_friends(),
                "groups" => self.refresh_groups(),
                "servers" => self.refresh_servers(),
                "server" => {
                    if let View::Server(id) = &self.view {
                        self.refresh_server(id);
                    }
                }
                "open" => {
                    if let Some(t) = self.open.clone() {
                        self.load_chat(&t, false);
                    }
                }
                _ => {}
            }
        }
        if let Some(next) = self.due.values().min() {
            ctx.request_repaint_after(next.saturating_duration_since(now));
        }
        if self.phase == Phase::Ready && self.last_presence.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) {
            self.last_presence = Some(now);
            self.spawn(|api| {
                api.presence();
                None
            });
            ctx.request_repaint_after(Duration::from_secs(121));
        }
        // typing indicators fade after 8 s
        let mut next_typing: Option<Duration> = None;
        for v in self.typing.values_mut() {
            v.retain(|(_, t)| t.elapsed() < Duration::from_secs(8));
            for (_, t) in v.iter() {
                let left = Duration::from_secs(8).saturating_sub(t.elapsed());
                next_typing = Some(next_typing.map_or(left, |n: Duration| n.min(left)));
            }
        }
        if let Some(n) = next_typing {
            ctx.request_repaint_after(n + Duration::from_millis(50));
        }
        if let Some((_, t)) = &self.toast {
            let left = Duration::from_secs(4).saturating_sub(t.elapsed());
            if left.is_zero() {
                self.toast = None;
            } else {
                ctx.request_repaint_after(left);
            }
        }
        let unread = self.unread_total();
        if let Some(t) = &mut self.tray {
            t.set_unread(unread);
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused && !self.focused {
            if let Some(t) = self.open.clone() {
                self.mark_read(&t);
            }
        }
        self.focused = focused;
        // closing the window keeps the app in the tray
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.tray.is_some() && self.prefs.close_to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide(ctx);
        }
    }

    fn hide(&mut self, ctx: &egui::Context) {
        self.hidden = true;
        if wayland() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn show(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    fn handle(&mut self, ctx: &egui::Context, m: Msg) {
        match m {
            Msg::Token(t) => match t {
                Some(t) => {
                    self.api.set_token(Some(t));
                    self.spawn(|api| Some(Msg::Me(api.me())));
                }
                None => self.phase = Phase::SignedOut,
            },
            Msg::Me(r) => match r {
                Ok(me) => {
                    let first = self.me.is_none();
                    if first || self.live.is_none() {
                        let (tx, c) = (self.tx.clone(), ctx.clone());
                        self.live = Some(Live::start(&me.realtime.url, &me.realtime.key, &me.inbox, move |e| {
                            let _ = tx.send(Msg::Live(e));
                            c.request_repaint();
                        }));
                    }
                    self.learn([me.as_person()]);
                    self.me = Some(me);
                    self.phase = Phase::Ready;
                    self.refresh_theme(ctx);
                    if first {
                        self.refresh_all();
                    }
                }
                Err(e) if e.status == 401 => self.expired(),
                Err(e) => {
                    // offline at start: try again shortly (keep the session)
                    self.toast(e.message);
                    if self.phase == Phase::Starting {
                        let api = self.api.clone();
                        let (tx, c) = (self.tx.clone(), ctx.clone());
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_secs(5));
                            let _ = tx.send(Msg::Me(api.me()));
                            c.request_repaint();
                        });
                    }
                }
            },
            Msg::Friends(f) => {
                let ps: Vec<Person> =
                    f.friends.iter().chain(f.incoming.iter()).chain(f.outgoing.iter()).chain(f.jace.iter()).chain(f.others.iter().flatten()).cloned().collect();
                self.learn(ps);
                self.friends = f;
                if let Some(Target::Direct(u)) = &self.open {
                    if self.focused {
                        let u = u.clone();
                        for p in self.all_dm_people_mut() {
                            if p.uuid == u {
                                p.unread = Some(0);
                            }
                        }
                    }
                }
            }
            Msg::Groups(g) => {
                let ps: Vec<Person> = g.iter().flat_map(|g| g.members.iter().cloned()).collect();
                self.learn(ps);
                self.groups = g;
                self.groups.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at));
                if let Some(Target::Channel(c)) = &self.open {
                    if self.focused {
                        if let Some(g) = self.groups.iter_mut().find(|g| g.id == *c) {
                            g.unread = 0;
                        }
                    }
                }
            }
            Msg::Servers(s) => self.servers = s,
            Msg::Server(d) => {
                let id = d.server.id.clone();
                let ps: Vec<Person> = d.members.iter().map(|p| Person { nickname: None, ..p.clone() }).collect();
                self.learn(ps);
                let first_open = self.view == View::Server(id.clone()) && self.open.is_none();
                let total: u32 = d.channels.iter().map(|c| c.unread.unwrap_or(0)).sum();
                if let Some(s) = self.servers.iter_mut().find(|s| s.id == id) {
                    s.unread = total;
                }
                let first = first_text_channel(&d);
                self.details.insert(id.clone(), d);
                if first_open {
                    if let Some(c) = first {
                        self.open_chat(Target::Channel(c));
                    }
                }
                // what's open was read just now
                if let Some(Target::Channel(c)) = self.open.clone() {
                    if self.focused {
                        if let Some(d) = self.details.get_mut(&id) {
                            if let Some(ch) = d.channels.iter_mut().find(|ch| ch.id == c) {
                                ch.unread = Some(0);
                            }
                        }
                    }
                }
            }
            Msg::Page { key, page, older, before } => {
                let ps: Vec<Person> = page.people.clone().unwrap_or_default().into_values().collect();
                self.learn(ps);
                let Some(chat) = self.chats.get_mut(&key) else { return };
                for (k, r) in page.replies.unwrap_or_default() {
                    if let Ok(id) = k.parse() {
                        chat.replies.insert(id, r);
                    }
                }
                if page.perms.is_some() {
                    chat.perms = page.perms;
                }
                let n = page.messages.len();
                if older {
                    chat.loading_older = false;
                    if before.is_some() && chat.messages.first().map(|m| m.id) == before {
                        let mut msgs = page.messages;
                        msgs.retain(|m| !chat.messages.iter().any(|x| x.id == m.id));
                        msgs.append(&mut chat.messages);
                        chat.messages = msgs;
                    }
                    chat.has_more = n >= 50;
                } else {
                    chat.loading = false;
                    let newest = page.messages;
                    if !chat.loaded {
                        chat.has_more = n >= 50;
                        chat.messages = newest;
                        chat.pending_offset = Some(f32::MAX);
                    } else if let Some(first) = newest.first() {
                        // the newest page replaces what it covers (edits, deletions, reactions), older stays
                        let cut = (first.created_at.clone(), first.id);
                        chat.messages.retain(|m| (m.created_at.clone(), m.id) < cut);
                        chat.messages.extend(newest);
                    } else {
                        chat.messages.clear();
                    }
                    chat.loaded = true;
                }
            }
            Msg::PageFailed { key, older } => {
                if let Some(chat) = self.chats.get_mut(&key) {
                    if older { chat.loading_older = false } else { chat.loading = false }
                }
                self.toast("Couldn't load messages - check your connection");
            }
            Msg::Sent { key, result } => {
                let Some(chat) = self.chats.get_mut(&key) else { return };
                chat.sending = false;
                match result {
                    Ok(m) => {
                        chat.draft.clear();
                        chat.files.clear();
                        chat.reply_to = None;
                        chat.last_typing = None;
                        if !chat.messages.iter().any(|x| x.id == m.id) {
                            chat.messages.push(m);
                        }
                        chat.pending_offset = Some(f32::MAX);
                    }
                    Err(e) => self.api_err(e),
                }
            }
            Msg::Picked { key, files } => {
                if let Some(chat) = self.chats.get_mut(&key) {
                    for f in files {
                        if f.data.len() > 50 << 20 {
                            self.toast = Some((format!("{} is too big (50 MB at most)", f.name), Instant::now()));
                            continue;
                        }
                        if chat.files.len() < 10 {
                            chat.files.push(f);
                        }
                    }
                }
            }
            Msg::SignedIn(r) => match r {
                Ok(token) => self.signed_in(token),
                Err(e) => {
                    self.signin.busy = false;
                    self.signin.code = None;
                    self.signin.error = Some(e.message);
                }
            },
            Msg::DeviceCode(c) => self.signin.code = Some(c),
            Msg::Live(e) => self.on_live(ctx, e),
            Msg::Desktop(c) => match c {
                DesktopCmd::Show => self.show(ctx),
                DesktopCmd::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                DesktopCmd::Open(what) => self.handle_open(ctx, &what),
            },
            Msg::Toast(s) => {
                if !s.is_empty() {
                    self.toast(s)
                }
            }
            Msg::Expired => self.expired(),
            Msg::StatusSet(me) => {
                if let Some(m) = &mut self.me {
                    m.status = me.status;
                }
            }
        }
    }

    pub fn handle_open(&mut self, ctx: &egui::Context, what: &str) {
        if let Some(on) = what.strip_prefix("autostart:") {
            self.start_at_login = on == "true";
        } else if let Some(u) = what.strip_prefix("jace-url:") {
            self.signin.jace_url = Some(u.to_string());
        } else {
            self.show(ctx);
            if let Some(u) = what.strip_prefix("dm:") {
                self.view = View::Home;
                self.open_chat(Target::Direct(u.to_string()));
            } else if let Some(rest) = what.strip_prefix("ch:") {
                let (c, server) = rest.split_once('@').map(|(a, b)| (a, Some(b))).unwrap_or((rest, None));
                self.view = server.map(|s| View::Server(s.to_string())).unwrap_or(View::Home);
                if let Some(s) = server {
                    self.last_channel.insert(s.to_string(), c.to_string());
                    self.refresh_server(s);
                }
                self.open_chat(Target::Channel(c.to_string()));
            }
        }
    }

    fn is_open_and_seen(&self, t: &Target) -> bool {
        self.focused && !self.hidden && self.open.as_ref() == Some(t)
    }

    fn on_live(&mut self, _ctx: &egui::Context, e: LiveEvent) {
        let me = self.me.as_ref().map(|m| m.uuid.clone()).unwrap_or_default();
        match e.event.as_str() {
            "friends" => {
                self.soon("friends");
                if e.str("kind") == Some("request") {
                    let name = e.str("name").unwrap_or("Someone").to_string();
                    self.notify("Friend request", &format!("{name} wants to be friends"), true, &[], None, None);
                }
            }
            "presence" => self.soon("friends"),
            "dm_update" => {
                self.soon("friends");
                let other = e.str("with").filter(|w| *w != me).or(e.str("from")).map(str::to_string);
                if let Some(o) = other {
                    let t = Target::Direct(o);
                    if self.open.as_ref() == Some(&t) {
                        self.soon("open");
                    }
                }
            }
            "message" => {
                self.soon("friends");
                let Some(from) = e.str("from").map(str::to_string) else { return };
                let t = Target::Direct(from.clone());
                self.clear_typing(&t.key(), e.str("name"));
                if self.open.as_ref() == Some(&t) {
                    self.load_chat(&t, false);
                    if self.is_open_and_seen(&t) {
                        self.mark_read(&t);
                    }
                }
                if !self.is_open_and_seen(&t) {
                    let name = e.str("name").unwrap_or("A friend").to_string();
                    let id = e.payload.get("id").and_then(|v| v.as_i64());
                    self.notify(&name, "Sent you a message", true, &[from.clone()], Some((t, id)), Some(format!("dm:{from}")));
                }
            }
            "groups" => self.soon("groups"),
            "servers" => {
                self.soon("servers");
                self.soon("server");
            }
            "channel" => {
                let Some(cid) = e.str("channel_id").map(str::to_string) else { return };
                let server = e.str("server_id").map(str::to_string);
                if server.is_none() { self.soon("groups") } else { self.soon("servers") }
                if server.is_some() && self.view == View::Server(server.clone().unwrap_or_default()) {
                    self.soon("server");
                }
                let t = Target::Channel(cid.clone());
                self.clear_typing(&t.key(), e.str("name"));
                if self.open.as_ref() == Some(&t) {
                    self.soon("open");
                    if self.is_open_and_seen(&t) && !e.bool("edited") && !e.bool("deleted") && !e.bool("reacted") {
                        self.mark_read(&t);
                    }
                }
                let is_new = !e.bool("edited") && !e.bool("deleted") && !e.bool("reacted");
                if is_new && e.str("from") != Some(me.as_str()) && !self.is_open_and_seen(&t) {
                    if let Some(name) = e.str("name").map(str::to_string) {
                        let mentioned = e.bool("mentioned");
                        let place = match &server {
                            Some(s) => {
                                let ch = self.details.get(s).and_then(|d| d.channels.iter().find(|c| c.id == cid)).map(|c| format!(" in #{}", c.name));
                                let sv = self.servers.iter().find(|x| x.id == *s).map(|x| format!(" ({})", x.name));
                                format!("{}{}", ch.unwrap_or_default(), sv.unwrap_or_default())
                            }
                            None => self.groups.iter().find(|g| g.id == cid).map(|g| format!(" in {}", g.name)).unwrap_or_default(),
                        };
                        let fallback = if mentioned { "Mentioned you" } else { "New message" };
                        let id = e.payload.get("id").and_then(|v| v.as_i64());
                        let open = match &server {
                            Some(s) => format!("ch:{cid}@{s}"),
                            None => format!("ch:{cid}"),
                        };
                        let mute: Vec<String> = [Some(cid.clone()), server.clone()].into_iter().flatten().collect();
                        self.notify(&format!("{name}{place}"), fallback, mentioned || server.is_none(), &mute, Some((t, id)), Some(open));
                    }
                }
            }
            "typing" => {
                let Some(name) = e.str("name").map(str::to_string) else { return };
                let key = match (e.str("channel_id"), e.str("from")) {
                    (Some(c), _) => format!("ch:{c}"),
                    (None, Some(f)) => format!("dm:{f}"),
                    _ => return,
                };
                let v = self.typing.entry(key).or_default();
                v.retain(|(n, _)| *n != name);
                v.push((name, Instant::now()));
            }
            "reconnected" => {
                self.refresh_all();
                if let Some(t) = self.open.clone() {
                    self.load_chat(&t, false);
                }
            }
            _ => {}
        }
    }

    fn clear_typing(&mut self, key: &str, name: Option<&str>) {
        if let (Some(v), Some(n)) = (self.typing.get_mut(key), name) {
            v.retain(|(x, _)| x != n);
        }
    }

    /// A native notification, following your settings like the website: this computer's switch,
    /// Do Not Disturb, "only mentions", muted chats. The message text is fetched for it (live
    /// events never carry it).
    fn notify(&mut self, title: &str, fallback: &str, important: bool, mute: &[String], msg: Option<(Target, Option<i64>)>, open: Option<String>) {
        if !self.prefs.notifications {
            return;
        }
        let Some(me) = &self.me else { return };
        let s = &me.settings;
        if me.status == "dnd" || s.notify.as_deref() == Some("none") || s.desktop_notifications == Some(false) {
            return;
        }
        if s.notify.as_deref() == Some("mentions") && !important {
            return;
        }
        if !important && mute.iter().any(|m| s.muted.iter().flatten().any(|x| x == m)) {
            return;
        }
        let (title, fallback) = (title.to_string(), fallback.to_string());
        let sink = self.sink.clone();
        let names: HashMap<String, String> = self.people.iter().map(|(k, p)| (k.clone(), p.shown_name().to_string())).collect();
        self.spawn(move |api| {
            let mut body = fallback;
            if let Some((t, Some(id))) = msg {
                if let Ok(page) = api.messages(&t, None) {
                    if let Some(m) = page.messages.iter().find(|m| m.id == id) {
                        body = crate::ui_chat::plain_preview(m, &names, 180);
                    }
                }
            }
            desktop::notify(&title, &body, open, sink);
            None
        });
    }

    pub fn on_exit(&mut self) {
        // tell friends you went offline (briefly: don't hold up quitting)
        if self.api.has_token() {
            let api = self.api.clone();
            let h = std::thread::spawn(move || api.offline());
            let until = Instant::now() + Duration::from_millis(1500);
            while !h.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        self.prefs.save();
    }
}

pub fn first_text_channel(d: &ServerDetail) -> Option<String> {
    let mut chans: Vec<&Channel> = d.channels.iter().filter(|c| c.is_chat()).collect();
    chans.sort_by_key(|c| (c.parent_id.is_some(), c.position.unwrap_or(0)));
    chans.first().map(|c| c.id.clone())
}

fn read_files(paths: Vec<std::path::PathBuf>, base: u64) -> Vec<PendingFile> {
    let mut out = vec![];
    for (i, p) in paths.into_iter().enumerate() {
        let Ok(data) = std::fs::read(&p) else { continue };
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mime = match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "mp4" => "video/mp4",
            "webm" => "video/webm",
            "mp3" => "audio/mpeg",
            "ogg" => "audio/ogg",
            "pdf" => "application/pdf",
            "txt" | "log" => "text/plain",
            "zip" => "application/zip",
            "json" => "application/json",
            _ => "application/octet-stream",
        }
        .to_string();
        let dims = if mime.starts_with("image/") { crate::images::dimensions(&data) } else { None };
        out.push(PendingFile { name, mime, data: Arc::new(data), dims, id: base + i as u64 });
    }
    out
}
