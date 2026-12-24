//! App state and everything that isn't drawing: loading lists, live events, notifications, the
//! tray, presence. Network work runs on a small worker pool; results come back as `Msg`s and wake
//! the UI with `request_repaint` (nothing redraws on a timer).

use crate::api::{Api, ApiError};
use crate::config::Prefs;
use crate::desktop::{self, DesktopCmd, Sink, Tray};
use crate::images::Images;
use crate::live::{Live, LiveEvent};
use crate::models::*;
use crate::secrets::{Account, Accounts};
use crate::theme::Theme;
use serde_json::Value;
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub enum Msg {
    Token(Option<String>),
    /// POST /invites/{code}: joined (the server) or not
    InviteJoined(String, Result<Value, ApiError>),
    Me(Result<Me, ApiError>),
    Friends(FriendsData),
    Groups(Vec<Group>),
    Servers(Vec<ServerItem>),
    Server(ServerDetail),
    Page { key: String, page: MessagesPage, older: bool, before: Option<i64> },
    PageFailed { key: String, older: bool },
    /// `local`: the id of the message shown while it was sending (0 for a slash command)
    Sent { key: String, local: i64, result: Result<Message, ApiError> },
    Picked { key: String, files: Vec<PendingFile> },
    SignedIn(Result<String, ApiError>),
    DeviceCode(DeviceCode),
    Live(LiveEvent),
    Desktop(DesktopCmd),
    Toast(String),
    Expired,
    StatusSet(Me),
    /// an API action finished (`App::act`): what to do next
    Acted(Result<Value, ApiError>, Option<After>),
    Profile(String, Result<Profile, ApiError>),
    Commands(String, Vec<Command>),
    Pins(String, MessagesPage),
    Forum(String, ForumPage),
    Edited { key: String, id: i64, body: String, result: Result<(), ApiError> },
    Update(Option<crate::update::Release>),
    Updated(Result<(), String>),
    Call(crate::calls::CallEvent),
}

pub type After = Box<dyn FnOnce(&mut App, Value) + Send>;

/// A forum's posts as last loaded, and the filters.
#[derive(Default)]
pub struct ForumState {
    pub page: Option<ForumPage>,
    pub loading: bool,
    pub sort: String,
    pub tag: Option<String>,
    pub query: String,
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

/// The official Jace bot's account.
pub const JACE_BOT: &str = "00000000000000000000000000000ace";

/// Pages beside your chats (the website's other views): shown in the main panel until you open a chat.
#[derive(PartialEq, Clone, Debug)]
pub enum Page {
    /// servers, bots, apps or themes
    Discover(String),
    FindPeople,
    Reports,
    Appeals(Option<String>),
    PolyPlus,
    Broadcast,
    /// the call or voice / stage channel you're in, big (src/ui_call.rs)
    Call,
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
    /// your messages still on their way (shown at once, with ids below 0)
    pub outbox: Vec<Message>,
    /// something new came while the newest page was loading: load it again after
    pub load_again: bool,
    /// the files going with each of them (back in the box if sending fails)
    pub outbox_files: Vec<(i64, Vec<PendingFile>)>,
    pub replies: HashMap<i64, ReplyPreview>,
    pub loaded: bool,
    pub loading: bool,
    pub has_more: bool,
    pub loading_older: bool,
    pub draft: String,
    pub reply_to: Option<i64>,
    pub files: Vec<PendingFile>,
    pub sending: bool,
    /// the answer to "Show previews?" for the message being sent: (link previews, file previews)
    pub previews: Option<(bool, bool)>,
    pub last_typing: Option<Instant>,
    pub revealed: HashSet<i64>,
    pub perms: Option<i64>,
    /// editing one of your messages in the message box (what you were writing is kept)
    pub editing: Option<i64>,
    pub saved_draft: String,
    pub cmd_sel: usize,
    /// a message jumped to: highlighted for a moment
    pub highlight: Option<(i64, Instant)>,
    pub jump_after_load: Option<i64>,
    // scrolling (ui_chat.rs)
    pub layouts: HashMap<i64, crate::ui_chat::RowLayout>,
    pub pending_offset: Option<f32>,
    pub last_offset: f32,
    pub prepend_height: Option<f32>,
    /// scroll to the newest message smoothly (after you send one)
    pub smooth_bottom: bool,
    /// messages that just arrived (egui time): they slide and fade in
    pub arrived: HashMap<i64, f64>,
}

impl Chat {
    /// These messages just came: animate them in.
    fn mark_arrived(&mut self, ids: impl IntoIterator<Item = i64>, now: f64) {
        self.arrived.retain(|_, at| now - *at < 1.0);
        for id in ids {
            self.arrived.insert(id, now);
        }
    }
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
            previews: None,
            outbox: Vec::new(),
            load_again: false,
            outbox_files: Vec::new(),
            last_typing: None,
            revealed: HashSet::new(),
            perms: None,
            editing: None,
            saved_draft: String::new(),
            cmd_sel: 0,
            highlight: None,
            jump_after_load: None,
            layouts: HashMap::new(),
            pending_offset: None,
            last_offset: 0.0,
            prepend_height: None,
            smooth_bottom: false,
            arrived: HashMap::new(),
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
    /// chat traffic gets its own workers, so it never waits behind pictures and page loads:
    /// loading the open chat (two workers) and sending (one, so messages keep their order)
    chat_jobs: Sender<Job>,
    send_jobs: Sender<Job>,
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
    pub settings_ui: crate::ui_settings::SettingsUi,
    pub page: Option<Page>,
    font_key: String,
    /// Poly+ (GET /polyplus: {linked, available, name}), its unread count; staff: appeals and reports
    pub poly: Option<Value>,
    pub poly_unread: u32,
    pub appeals_unread: u32,
    pub reports_open: u32,
    pub page_state: crate::ui_pages::PageState,
    /// a theme you're trying on or editing (base, vars, css): shown until you stop
    pub theme_try: Option<Value>,
    pub modp: crate::ui_side::ModPanel,
    /// the Jace bot's chat: its tabs (chat, announcements, docs, broadcast), their data, AI or a person
    pub jace_tab: String,
    pub jace: crate::ui_pages::PageState,
    pub jace_mode: Option<String>,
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
    pub(crate) quitting: bool,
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
    pub accounts: Accounts,
    /// signing in to one more account (the others stay signed in)
    pub adding_account: bool,
    pub profile: Option<(String, Option<Profile>)>,
    pub modal: Option<crate::ui_more::Modal>,
    pub commands: HashMap<String, Vec<Command>>,
    commands_asked: HashSet<String>,
    pub pins: Option<(String, Option<MessagesPage>)>,
    /// the forum shown in the main panel (its posts open as chats)
    pub forum: Option<String>,
    pub forums: HashMap<String, ForumState>,
    /// forum posts you opened: post id -> (forum id, title)
    pub posts: HashMap<String, (String, String)>,
    pub update: Option<crate::update::Release>,
    pub updating: bool,
    last_update_check: Option<Instant>,
    pub update_dismissed: Option<String>,
    /// calls: the call stage shown above a voice channel, the screen picked to show big, one
    /// shown over the whole window, and the shared screens' textures
    pub stage_open: bool,
    pub focused_screen: Option<String>,
    pub full_screen: Option<String>,
    pub screen_tex: HashMap<String, (u64, egui::TextureHandle)>,
    pub calls: crate::calls::Calls,
    pub pending_confirm: Option<crate::ui_more::Confirmed>,
    /// send the message box once the "Show previews?" box closes
    pub pending_send: bool,
    /// an invite link that came before you were signed in (joined once you are)
    pub pending_invite: Option<String>,
    /// the computer asks for less motion
    pub os_reduce_motion: bool,
    /// when the open chat or view last changed (egui time), for its fade-in; and which it was
    pub switched: (String, f64),
    /// server onboarding answers being picked: server -> (picks per question, agreed to the rules)
    pub onboarding: HashMap<String, (Vec<HashSet<usize>>, bool)>,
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
        let (chat_jobs, chat_rx) = unbounded::<Job>();
        let (send_jobs, send_rx) = unbounded::<Job>();
        let lanes = (0..6).map(|i| (format!("api-{i}"), job_rx.clone())).chain((0..2).map(|i| (format!("chat-{i}"), chat_rx.clone()))).chain(std::iter::once(("send".to_string(), send_rx)));
        for (name, job_rx) in lanes {
            let (rx, tx, api, ctx) = (job_rx, tx.clone(), api.clone(), ctx.clone());
            std::thread::Builder::new()
                .name(name)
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
        let calls = {
            let (tx, ctx) = (tx.clone(), ctx.clone());
            crate::calls::Calls::new(api.clone(), move |e| {
                let _ = tx.send(Msg::Call(e));
                ctx.request_repaint();
            })
        };
        let mut app = App {
            api,
            ctx: ctx.clone(),
            tx,
            rx,
            jobs,
            chat_jobs,
            send_jobs,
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
            settings_ui: Default::default(),
            page: None,
            font_key: String::new(),
            poly: None,
            poly_unread: 0,
            appeals_unread: 0,
            reports_open: 0,
            page_state: Default::default(),
            theme_try: None,
            modp: Default::default(),
            jace_tab: "chat".into(),
            jace: Default::default(),
            jace_mode: None,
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
            accounts: Accounts::default(),
            adding_account: false,
            profile: None,
            modal: None,
            commands: HashMap::new(),
            commands_asked: HashSet::new(),
            pins: None,
            forum: None,
            forums: HashMap::new(),
            posts: HashMap::new(),
            update: None,
            updating: false,
            last_update_check: None,
            update_dismissed: None,
            stage_open: true,
            focused_screen: None,
            full_screen: None,
            screen_tex: HashMap::new(),
            calls,
            pending_confirm: None,
            pending_send: false,
            onboarding: HashMap::new(),
            pending_invite: None,
            os_reduce_motion: false,
            switched: (String::new(), f64::MIN),
        };
        app.refresh_theme(&ctx);
        let (mic, speakers) = (app.prefs.mic.clone(), app.prefs.speakers.clone());
        app.calls.set_devices(&mic, &speakers);
        // the keyring can take a moment (D-Bus): read it off the UI thread
        app.spawn(|_| {
            let a = Accounts::load();
            Some(Msg::Token(serde_json::to_string(&a).ok()))
        });
        // links handed over by other starts (and the one this start was given) come here now
        crate::links::connect(app.sink.clone());
        // the computer's "reduce motion" (gsettings can take a moment)
        {
            let (tx, c2) = (app.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let reduce = crate::motion::os_reduces_motion();
                let after: After = Box::new(move |app, _| app.os_reduce_motion = reduce);
                let _ = tx.send(Msg::Acted(Ok(Value::Null), Some(after)));
                c2.request_repaint();
            });
        }
        // jacesocial:// links open this app: registered the first time it runs here (Settings can
        // do it again), never while testing against a mock API
        if cfg!(any(target_os = "linux", windows)) && std::env::var_os("JACE_API_BASE").is_none() {
            let key = crate::links::launcher_key();
            if !key.is_empty() && app.prefs.links_for != key {
                app.register_links(false);
            }
        }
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

    /// Make jacesocial:// links open this app (`tell`: say how it went).
    pub fn register_links(&self, tell: bool) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = crate::links::register();
            let key = crate::links::launcher_key();
            let after: After = Box::new(move |app, _| match r {
                Ok(()) => {
                    app.prefs.links_for = key;
                    app.prefs.save();
                    if tell {
                        app.toast("Invite links now open in this app");
                    }
                }
                Err(e) if tell => app.toast(format!("Couldn't set that up: {e}")),
                Err(_) => {}
            });
            let _ = tx.send(Msg::Acted(Ok(Value::Null), Some(after)));
            ctx.request_repaint();
        });
    }

    /// An invite link: join that server straight away and open it (like the website); if that
    /// fails, say why and show the join box. Before sign-in, it waits.
    pub fn join_invite(&mut self, code: String) {
        if self.phase != Phase::Ready || self.me.is_none() {
            self.pending_invite = Some(code);
            return;
        }
        let c = code.clone();
        self.spawn(move |api| Some(Msg::InviteJoined(c.clone(), api.call("POST", &format!("/invites/{}", crate::api::enc(&c)), Some(&serde_json::json!({}))))));
    }

    pub fn spawn(&self, f: impl FnOnce(&Api) -> Option<Msg> + Send + 'static) {
        let _ = self.jobs.send(Box::new(f));
    }

    /// The same on the chat lane (loading messages).
    pub fn spawn_chat(&self, f: impl FnOnce(&Api) -> Option<Msg> + Send + 'static) {
        let _ = self.chat_jobs.send(Box::new(f));
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    /// Run an API call off the UI thread; `after` gets the answer (errors become a toast).
    pub fn act(&self, method: &'static str, path: impl Into<String>, body: Option<Value>, after: impl FnOnce(&mut App, Value) + Send + 'static) {
        let path = path.into();
        let after: After = Box::new(after);
        self.spawn(move |api| Some(Msg::Acted(api.call(method, &path, body.as_ref()), Some(after))));
    }

    /// The same with a picture as the body (POST /me/avatar, /servers/{id}/icon...).
    pub fn act_raw(&self, method: &'static str, path: impl Into<String>, mime: String, data: Vec<u8>, after: impl FnOnce(&mut App, Value) + Send + 'static) {
        let path = path.into();
        let after: After = Box::new(after);
        self.spawn(move |api| Some(Msg::Acted(api.call_raw(method, &path, &mime, data), Some(after))));
    }

    /// Pick one picture file (for a profile picture, icon or banner), then do something with it.
    pub fn pick_picture(&self, then: impl FnOnce(&mut App, PendingFile) + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let then: Box<dyn FnOnce(&mut App, PendingFile) + Send> = Box::new(then);
        let pick = move || {
            let Some(p) = rfd::FileDialog::new().set_title("Choose a picture").add_filter("Pictures", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file() else { return };
            let Some(f) = read_files(vec![p], 0).into_iter().next() else { return };
            if f.data.len() > 4 << 20 {
                let _ = tx.send(Msg::Toast("That picture is too big (4 MB at most)".into()));
            } else {
                let after: After = Box::new(move |app, _| then(app, f));
                let _ = tx.send(Msg::Acted(Ok(Value::Null), Some(after)));
            }
            ctx.request_repaint();
        };
        if cfg!(target_os = "macos") { pick() } else { std::thread::spawn(pick); }
    }

    /// Pick any one file of some kinds (sounds, themes...), up to `max` bytes.
    pub fn pick_file(&self, title: &'static str, kind: &'static str, exts: &'static [&'static str], max: usize, then: impl FnOnce(&mut App, PendingFile) + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let then: Box<dyn FnOnce(&mut App, PendingFile) + Send> = Box::new(then);
        let pick = move || {
            let Some(p) = rfd::FileDialog::new().set_title(title).add_filter(kind, exts).pick_file() else { return };
            let Some(f) = read_files(vec![p], 0).into_iter().next() else { return };
            if f.data.len() > max {
                let _ = tx.send(Msg::Toast(format!("That file is too big ({} MB at most)", max >> 20)));
            } else {
                let after: After = Box::new(move |app, _| then(app, f));
                let _ = tx.send(Msg::Acted(Ok(Value::Null), Some(after)));
            }
            ctx.request_repaint();
        };
        if cfg!(target_os = "macos") { pick() } else { std::thread::spawn(pick); }
    }

    fn api_err(&mut self, e: ApiError) {
        if e.status == 401 {
            self.expired();
        } else {
            self.toast(e.message);
        }
    }

    // ---------------------------------------------------------------------- settings

    /// Change settings that follow you (PATCH /me {settings}, like the website's useSettings):
    /// shown right away, saved in the background.
    pub fn set_setting(&mut self, patch: Value) {
        // picking a theme, accent, text size or background means you want to see it here, so this
        // computer stops forcing its own look (This computer -> Look)
        const LOOK: [&str; 6] = ["theme", "theme_vars", "accent", "theme_css", "background", "font_scale"];
        if self.prefs.appearance != "account" && patch.as_object().is_some_and(|p| p.keys().any(|k| LOOK.contains(&k.as_str()))) {
            self.prefs.appearance = "account".into();
            self.prefs.save();
        }
        let Some(me) = &mut self.me else { return };
        if let (Ok(mut cur), Some(p)) = (serde_json::to_value(&me.settings), patch.as_object()) {
            for (k, v) in p {
                cur[k] = v.clone();
            }
            if let Ok(s) = serde_json::from_value(cur) {
                me.settings = s;
            }
        }
        self.sync_sounds();
        self.act("PATCH", "/me", Some(serde_json::json!({ "settings": patch })), |_, _| {});
    }

    /// Your ringtone, calling sound and speakers, for the call engine.
    pub fn sync_sounds(&self) {
        if let Some(me) = &self.me {
            crate::sounds::set_call_sounds(me.settings.ringtone.as_deref(), me.settings.calling_sound.as_deref());
        }
        crate::sounds::set_speakers(&self.prefs.speakers);
    }

    /// A new message's sound, following your settings like the website's messageSound: Sounds off,
    /// Do Not Disturb, "notify me about", muted chats, and "Play it" (always / except in the chat
    /// you're looking at / only when away / never).
    pub fn message_sound(&self, in_open_chat: bool, important: bool, mute: &[String]) {
        let Some(me) = &self.me else { return };
        let s = &me.settings;
        if s.sounds == Some(false) || me.status == "dnd" || s.notify.as_deref() == Some("none") {
            return;
        }
        if s.notify.as_deref() == Some("mentions") && !important {
            return;
        }
        if !important && mute.iter().any(|m| s.muted.iter().flatten().any(|x| x == m)) {
            return;
        }
        let here = !self.hidden && self.ctx.input(|i| i.focused);
        match s.message_sound_when.as_deref().unwrap_or("always") {
            "never" => return,
            "away" if here => return,
            "other_chats" if here && in_open_chat => return,
            _ => {}
        }
        crate::sounds::play_once(s.message_sound.as_deref(), crate::sounds::Kind::Message);
    }

    // ------------------------------------------------------------------------- theme

    pub fn refresh_theme(&mut self, ctx: &egui::Context) {
        let system_light = matches!(ctx.system_theme(), Some(egui::Theme::Light));
        let s = self.me.as_ref().map(|m| m.settings.clone()).unwrap_or_default();
        // a theme you're trying on always shows, whatever this computer's look is
        let look = if self.theme_try.is_some() { "account" } else { self.prefs.appearance.as_str() };
        let (name, accent, vars) = match look {
            "glass" => ("dark".to_string(), None, None),
            "light" => ("light".to_string(), None, None),
            "dark" => ("midnight".to_string(), None, None),
            _ => {
                // your theme's variables, then the :root variables in its CSS and in your custom CSS
                // (the website applies them in that order, so later ones win)
                // a theme you're trying on (Theme Store "Try", the Theme editor) shows instead of yours
                let (base, mut v, css) = match &self.theme_try {
                    Some(tr) => (
                        tr["base"].as_str().map(str::to_string),
                        serde_json::from_value::<HashMap<String, String>>(tr["vars"].clone()).unwrap_or_default(),
                        tr["css"].as_str().map(str::to_string),
                    ),
                    None => (s.theme.clone(), s.theme_vars.clone().unwrap_or_default(), s.theme_css.clone()),
                };
                for css in [css.as_deref(), s.custom_css.as_deref()].into_iter().flatten() {
                    v.extend(crate::theme::css_vars(css));
                }
                (base.unwrap_or_else(|| "dark".into()), s.accent.clone(), Some(v))
            }
        };
        let mut vars_sorted: Vec<_> = vars.iter().flatten().collect();
        vars_sorted.sort();
        let key = format!("{name}|{accent:?}|{vars_sorted:?}|{system_light}|{}|{:?}|{:?}|{:?}", self.prefs.zoom, s.font_scale, s.background, s.background_opacity);
        if key == self.theme_key {
            return;
        }
        self.theme_key = key;
        let mut t = Theme::build(&name, system_light, accent.as_deref(), vars.as_ref());
        if let Some(fs) = s.font_scale.filter(|f| *f > 0.5 && *f < 2.0) {
            t.font_size *= fs;
        }
        // a background picture: the panels go see-through (background_opacity is how solid they stay)
        if self.prefs.appearance == "account" && s.background.as_deref().is_some_and(|b| !b.is_empty()) {
            let a = s.background_opacity.unwrap_or(0.8).clamp(0.2, 1.0);
            t.glass = a;
            t.glass_strong = (a + 0.1).min(1.0);
            t.glass_soft = (a * 0.8).max(0.15);
        }
        t.apply(ctx, self.prefs.zoom);
        if t.font != self.font_key {
            self.font_key = t.font.clone();
            let css = t.font.clone();
            if let Some(family) = crate::fonts::google_family(&css) {
                self.spawn(move |_| {
                    let f = crate::fonts::fetch_google(&family);
                    let after: After = Box::new(move |app, _| {
                        if app.font_key == css {
                            crate::fonts::install_with(&app.ctx, f.as_ref());
                        }
                    });
                    Some(Msg::Acted(Ok(Value::Null), Some(after)))
                });
            } else if css.contains("monospace") {
                crate::fonts::install_with(ctx, Some(&crate::fonts::ThemeFont::Mono));
            } else {
                crate::fonts::install_with(ctx, None);
            }
        }
        self.theme = t;
        self.theme_gen += 1;
        for c in self.chats.values_mut() {
            c.layouts.clear();
        }
    }

    // ------------------------------------------------------------------- signing in

    fn signed_in(&mut self, token: String) {
        // saved with the account's id once /me answers (Msg::Me)
        self.reset();
        self.adding_account = false;
        self.api.set_token(Some(token));
        self.signin = SignIn::default();
        self.phase = Phase::Starting;
        self.spawn(|api| Some(Msg::Me(api.me())));
    }

    /// Use another signed-in account.
    pub fn switch_account(&mut self, uuid: &str) {
        let Some(a) = self.accounts.accounts.iter().find(|a| a.uuid == uuid).cloned() else { return };
        let api = self.api.clone();
        std::thread::spawn(move || api.offline());
        self.calls.hang_up_all();
        self.reset();
        self.accounts.active = a.uuid.clone();
        self.accounts.save();
        self.api.set_token(Some(a.token));
        self.phase = Phase::Starting;
        self.spawn(|api| Some(Msg::Me(api.me())));
    }

    /// Sign in to one more account (the others stay signed in).
    pub fn add_account(&mut self) {
        self.adding_account = true;
        self.settings_open = false;
        self.signin = SignIn::default();
        self.phase = Phase::SignedOut;
    }

    pub fn cancel_add_account(&mut self) {
        self.cancel_sign_in();
        self.adding_account = false;
        if self.me.is_some() {
            self.phase = Phase::Ready;
        } else if let Some(a) = self.accounts.current().cloned() {
            self.switch_account(&a.uuid);
        }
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

    /// Sign this account out; another signed-in account takes over, if there is one.
    pub fn sign_out(&mut self) {
        let token = self.api.token();
        let me = self.me.as_ref().map(|m| m.uuid.clone()).unwrap_or_default();
        std::thread::spawn(move || {
            let api = Api::new();
            api.set_token(token);
            api.offline();
            api.sign_out();
        });
        self.calls.hang_up_all();
        self.accounts.remove(&me);
        self.accounts.save();
        self.api.set_token(None);
        self.reset();
        match self.accounts.current().map(|a| a.uuid.clone()) {
            Some(next) => self.switch_account(&next),
            None => self.phase = Phase::SignedOut,
        }
    }

    fn expired(&mut self) {
        let me = self.me.as_ref().map(|m| m.uuid.clone()).or_else(|| self.accounts.current().map(|a| a.uuid.clone())).unwrap_or_default();
        self.accounts.remove(&me);
        self.accounts.save();
        self.api.set_token(None);
        self.calls.hang_up_all();
        self.reset();
        self.phase = Phase::SignedOut;
        self.adding_account = !self.accounts.accounts.is_empty();
        self.signin.error = Some("You were signed out - sign in again".into());
    }

    fn reset(&mut self) {
        self.calls.hang_up_all();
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
        self.profile = None;
        self.modal = None;
        self.commands.clear();
        self.commands_asked.clear();
        self.pins = None;
        self.forum = None;
        self.forums.clear();
        self.page = None;
        self.page_state = Default::default();
        self.theme_try = None;
        self.jace_tab = "chat".into();
        self.jace = Default::default();
        self.jace_mode = None;
        self.poly = None;
        self.poly_unread = 0;
        self.appeals_unread = 0;
        self.reports_open = 0;
        self.posts.clear();
        self.typing.clear();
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
    /// The website's extra sidebar entries: Poly+ (if it's on for you), and for Jace staff the open
    /// reports and unread appeals. Quietly nothing when the server doesn't offer them.
    pub fn refresh_extras(&mut self) {
        let Some(me) = self.me.clone() else { return };
        if me.is_bot != Some(true) {
            self.spawn(|api| {
                let r = api.call("GET", "/polyplus", None);
                let after: After = Box::new(move |app, _| {
                    if let Ok(v) = r {
                        if v["linked"].as_bool() == Some(true) {
                            app.act("GET", "/polyplus/chats", None, |app, c| {
                                app.poly_unread = c["chats"].as_array().map(|a| a.iter().filter(|x| x["unread"].as_bool() == Some(true)).count() as u32).unwrap_or(0);
                            });
                        }
                        app.poly = Some(v);
                    }
                });
                Some(Msg::Acted(Ok(Value::Null), Some(after)))
            });
        }
        if me.jace_staff == Some(true) {
            self.spawn(|api| {
                let r = api.call("GET", "/reports?status=open", None);
                let after: After = Box::new(move |app, _| {
                    if let Ok(v) = r {
                        app.reports_open = v["open"].as_u64().unwrap_or(0) as u32;
                    }
                });
                Some(Msg::Acted(Ok(Value::Null), Some(after)))
            });
        }
        if me.appeals.as_deref().is_some_and(|a| a != "none") {
            self.spawn(|api| {
                let r = api.call("GET", "/appeals", None);
                let after: After = Box::new(move |app, _| {
                    if let Ok(v) = r {
                        app.appeals_unread = v["appeals"].as_array().map(|a| a.iter().filter(|x| x["unread"].as_bool() == Some(true)).count() as u32).unwrap_or(0);
                    }
                });
                Some(Msg::Acted(Ok(Value::Null), Some(after)))
            });
        }
    }

    /// GET something without a toast when it fails (things an older server may not have).
    pub fn get_quiet(&self, path: impl Into<String>, then: impl FnOnce(&mut App, Value) + Send + 'static) {
        let path = path.into();
        self.spawn(move |api| {
            let r = api.call("GET", &path, None);
            let after: After = Box::new(move |app, _| {
                if let Ok(v) = r {
                    then(app, v);
                }
            });
            Some(Msg::Acted(Ok(Value::Null), Some(after)))
        });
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
            if chat.loading {
                chat.load_again = true;
                return;
            }
            chat.loading = true;
            None
        };
        if older && before.is_none() {
            chat.loading_older = false;
            return;
        }
        let t = t.clone();
        self.spawn_chat(move |api| match api.messages(&t, before) {
            Ok(page) => Some(Msg::Page { key, page, older, before }),
            Err(e) if e.status == 401 => Some(Msg::Expired),
            Err(_) => Some(Msg::PageFailed { key, older }),
        });
    }

    pub fn open_chat(&mut self, t: Target) {
        self.forum = None;
        self.page = None;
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
        self.forum = None;
        self.page = None;
        if let Some(c) = self.last_channel.get(id).cloned() {
            match c.strip_prefix("forum:") {
                Some(f) => self.open_forum(f),
                None => self.open_chat(Target::Channel(c)),
            }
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

    /// Unread messages for the tray and taskbar: muted chats and servers don't count (like the website).
    pub fn unread_total(&self) -> u32 {
        let dms: u32 = self
            .friends
            .friends
            .iter()
            .chain(self.friends.jace.iter())
            .chain(self.friends.others.iter().flatten())
            .filter(|p| !self.is_muted(&p.uuid))
            .map(|p| p.unread.unwrap_or(0))
            .sum();
        dms + self.friends.incoming.len() as u32
            + self.groups.iter().filter(|g| !self.is_muted(&g.id)).map(|g| g.unread).sum::<u32>()
            + self.servers.iter().map(|s| self.server_unread(s)).sum::<u32>()
    }

    /// A server's unread count without its muted channels (like the website). The server list's
    /// own count includes every channel, so once the server's channels are loaded they decide.
    pub fn server_unread(&self, s: &ServerItem) -> u32 {
        if self.is_muted(&s.id) {
            return 0;
        }
        match self.details.get(&s.id) {
            Some(d) => d.channels.iter().filter(|c| !self.is_muted(&c.id)).map(|c| c.unread.unwrap_or(0)).sum(),
            None => s.unread,
        }
    }

    /// A chat, channel or server you muted (your account's "muted" setting).
    pub fn is_muted(&self, id: &str) -> bool {
        self.me.as_ref().is_some_and(|m| m.settings.muted.iter().flatten().any(|x| x == id))
    }

    pub fn send(&mut self) {
        let Some(t) = self.open.clone() else { return };
        let key = t.key();
        let Some(chat) = self.chats.get_mut(&key) else { return };
        let body = chat.draft.trim().to_string();
        if (body.is_empty() && chat.files.is_empty()) || chat.sending {
            return;
        }
        // saving an edit
        if let Some(id) = chat.editing {
            if body.is_empty() {
                return;
            }
            chat.sending = true;
            let b = body.clone();
            self.spawn(move |api| Some(Msg::Edited { key, id, body: b.clone(), result: api.edit_message(&t, id, &b) }));
            return;
        }
        // a bot's slash command
        if let (Target::Channel(c), Some(rest)) = (&t, body.strip_prefix('/')) {
            let name = rest.split_whitespace().next().unwrap_or("");
            if let Some(cmd) = self.commands.get(c).and_then(|cs| cs.iter().find(|x| x.name == name)).cloned() {
                let args = command_args(&cmd, rest[name.len()..].trim());
                let missing: Vec<&str> = cmd.options.iter().filter(|o| o.required == Some(true) && !args.contains_key(&o.name)).map(|o| o.name.as_str()).collect();
                if !missing.is_empty() {
                    self.toast(format!("/{} needs {}", cmd.name, missing.join(", ")));
                    return;
                }
                let chat = self.chats.get_mut(&key).unwrap();
                chat.sending = true;
                let c = c.clone();
                self.spawn(move |api| {
                    let r = api.run_command(&c, &cmd.bot, &cmd.name, &args);
                    Some(Msg::Sent { key, local: 0, result: r.map(|_| Message::default()) })
                });
                return;
            }
        }
        // a link or a picture/video/sound in it: ask whether to show previews (Settings -> Links & privacy)
        let s = self.me.as_ref().map(|m| m.settings.clone()).unwrap_or_default();
        let has_link = body.split_whitespace().any(|w| (w.starts_with("http://") || w.starts_with("https://")) && w.contains('.'));
        let previewable = |m: &str| m.starts_with("image/") || m.starts_with("video/") || m.starts_with("audio/");
        let has_media = self.chats[&key].files.iter().any(|f| previewable(&f.mime));
        let chat = self.chats.get_mut(&key).unwrap();
        let (links, media) = match chat.previews.take() {
            Some(choice) => choice,
            None if s.preview_ask != Some(false) && (has_link || has_media) => {
                self.modal = Some(crate::ui_more::Modal::Previews { has_link, has_media, links: s.preview_links != Some(false), media: s.preview_files != Some(false), remember: false });
                return;
            }
            None => (s.preview_links != Some(false), s.preview_files != Some(false)),
        };
        let me_uuid = self.me.as_ref().map(|m| m.uuid.clone()).unwrap_or_default();
        let chat = self.chats.get_mut(&key).unwrap();
        // it shows straight away (dimmed until the server has it); the box is free for the next one
        let reply = chat.reply_to;
        let files = std::mem::take(&mut chat.files);
        let local = -(chat.outbox.len() as i64 + 1) - (self.started.elapsed().as_millis() as i64 % 1_000_000) * 100;
        let shown = Message {
            id: local,
            sender: Some(me_uuid.clone()),
            body: body.clone(),
            created_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            reply_to: reply,
            ..Default::default()
        };
        chat.outbox.push(shown.clone());
        chat.outbox_files.push((local, files.clone()));
        chat.messages.push(shown);
        chat.mark_arrived([local], self.ctx.input(|i| i.time));
        chat.smooth_bottom = true;
        chat.draft.clear();
        chat.reply_to = None;
        chat.last_typing = None;
        let tx = self.send_jobs.clone();
        let _ = tx.send(Box::new(move |api: &Api| {
            let mut atts = vec![];
            for f in files {
                match api.upload(&f.name, &f.mime, (*f.data).clone(), f.dims) {
                    Ok(mut a) => {
                        if !media && previewable(&a.mime) {
                            a.no_preview = Some(true);
                        }
                        atts.push(a)
                    }
                    Err(e) => return Some(Msg::Sent { key, local, result: Err(e) }),
                }
            }
            Some(Msg::Sent { key, local, result: api.send(&t, &body, reply, &atts, !links) })
        }));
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

    /// Edit one of your messages in the message box.
    pub fn start_edit(&mut self, t: &Target, id: i64) {
        let Some(c) = self.chats.get_mut(&t.key()) else { return };
        let Some(m) = c.messages.iter().find(|m| m.id == id) else { return };
        if c.editing.is_none() {
            c.saved_draft = std::mem::take(&mut c.draft);
        }
        c.draft = m.body.clone();
        c.editing = Some(id);
        c.reply_to = None;
        self.ctx.memory_mut(|mem| mem.request_focus(crate::ui_chat::composer_id(&t.key())));
    }

    pub fn cancel_edit(&mut self, key: &str) {
        if let Some(c) = self.chats.get_mut(key) {
            if c.editing.take().is_some() {
                c.draft = std::mem::take(&mut c.saved_draft);
            }
        }
    }

    /// Your last message here (the up arrow in an empty message box edits it).
    pub fn last_own(&self, key: &str) -> Option<i64> {
        let me = self.me.as_ref()?.uuid.as_str();
        self.chats.get(key)?.messages.iter().rev().find(|m| m.id > 0 && m.sender.as_deref() == Some(me) && m.kind.as_deref() != Some("system")).map(|m| m.id)
    }

    pub fn toggle_pin(&mut self, t: &Target, id: i64) {
        let Target::Channel(c) = t else { return };
        let on = self.chats.get(&t.key()).and_then(|ch| ch.messages.iter().find(|m| m.id == id)).is_none_or(|m| m.pinned_at.is_none());
        if let Some(ch) = self.chats.get_mut(&t.key()) {
            if let Some(m) = ch.messages.iter_mut().find(|m| m.id == id) {
                m.pinned_at = if on { Some(chrono::Utc::now().to_rfc3339()) } else { None };
            }
        }
        let c = c.clone();
        self.spawn(move |api| match api.pin(id, on) {
            Ok(()) => api.pins(&c).ok().map(|p| Msg::Pins(c, p)).or(Some(Msg::Toast(String::new()))),
            Err(e) => Some(Msg::Toast(e.message)),
        });
        self.toast(if on { "Pinned" } else { "Unpinned" });
    }

    pub fn show_pins(&mut self, channel: &str) {
        self.pins = Some((channel.to_string(), None));
        let c = channel.to_string();
        self.spawn(move |api| match api.pins(&c) {
            Ok(p) => Some(Msg::Pins(c, p)),
            Err(e) => Some(Msg::Toast(e.message)),
        });
    }

    /// The bots' slash commands in a channel (asked for once, when you first type "/").
    pub fn want_commands(&mut self, channel: &str) {
        if self.commands_asked.insert(channel.to_string()) {
            let c = channel.to_string();
            self.spawn(move |api| Some(Msg::Commands(c.clone(), api.commands(&c).unwrap_or_default())));
        }
    }

    pub fn open_profile(&mut self, uuid: &str) {
        if uuid.is_empty() {
            return;
        }
        self.profile = Some((uuid.to_string(), None));
        let u = uuid.to_string();
        self.spawn(move |api| Some(Msg::Profile(u.clone(), api.profile(&u))));
    }

    pub fn open_forum(&mut self, id: &str) {
        self.open = None;
        self.forum = Some(id.to_string());
        if let View::Server(s) = &self.view {
            self.last_channel.insert(s.clone(), format!("forum:{id}"));
        }
        self.load_forum(id);
    }

    pub fn load_forum(&mut self, id: &str) {
        let f = self.forums.entry(id.to_string()).or_insert_with(|| ForumState { sort: "active".into(), ..Default::default() });
        f.loading = true;
        let (sort, tag, q, id) = (f.sort.clone(), f.tag.clone(), f.query.clone(), id.to_string());
        self.spawn(move |api| match api.posts(&id, &sort, tag.as_deref(), &q) {
            Ok(p) => Some(Msg::Forum(id, p)),
            Err(e) => Some(Msg::Toast(e.message)),
        });
    }

    /// Scroll to a message (loading older pages until it's there, up to a point).
    pub fn jump_to(&mut self, t: &Target, id: i64) {
        let Some(c) = self.chats.get_mut(&t.key()) else { return };
        let mut y: f32 = 56.0;
        for m in &c.messages {
            if m.id == id {
                c.pending_offset = Some((y - 80.0).max(0.0));
                c.highlight = Some((id, Instant::now()));
                return;
            }
            y += c.layouts.get(&m.id).map(|l| l.height).unwrap_or(0.0);
        }
        if c.has_more && c.messages.first().is_some_and(|m| m.id > id) {
            c.jump_after_load = Some(id);
            self.load_chat(t, true);
        } else {
            self.toast("Couldn't find that message");
        }
    }

    /// Your own profile changed (PATCH /me answers with it).
    pub fn learn_me(&mut self, me: Me) {
        self.learn([me.as_person()]);
        if let Some(m) = &mut self.me {
            let (inbox, realtime) = (m.inbox.clone(), m.realtime.clone());
            *m = Me { inbox: if me.inbox.is_empty() { inbox } else { me.inbox.clone() }, realtime: if me.realtime.url.is_empty() { realtime } else { me.realtime.clone() }, ..me };
        }
    }

    pub fn apply_update(&mut self) {
        let Some(r) = self.update.clone() else { return };
        self.updating = true;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Updated(crate::update::apply(&r)));
            ctx.request_repaint();
        });
    }

    pub fn check_for_update(&mut self, tell: bool) {
        self.last_update_check = Some(Instant::now());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = crate::update::check();
            if tell && r.is_none() {
                let _ = tx.send(Msg::Toast("You have the newest version".into()));
            }
            let _ = tx.send(Msg::Update(r));
            ctx.request_repaint();
        });
    }

    pub fn open_post(&mut self, forum: &str, post: &str, title: &str) {
        self.posts.insert(post.to_string(), (forum.to_string(), title.to_string()));
        self.open_chat(Target::Channel(post.to_string()));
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

    pub fn learn(&mut self, people: impl IntoIterator<Item = Person>) {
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
        // motion: this computer's choice, else your account's "reduce motion" and the computer's
        let account_reduce = self.me.as_ref().and_then(|m| m.settings.reduce_motion).unwrap_or(false);
        let forced = std::env::var("JACE_MOTION").ok();
        let motion = match forced.as_deref().unwrap_or(self.prefs.motion.as_str()) {
            "on" => true,
            "off" => false,
            _ => !account_reduce && !self.os_reduce_motion,
        };
        crate::motion::set(ctx, motion);
        self.images.still = !motion;
        if self.phase == Phase::Ready && self.me.is_some() {
            if let Some(code) = self.pending_invite.take() {
                self.join_invite(code);
            }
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
        // updates: a few seconds after starting, then every 6 hours
        if self.phase == Phase::Ready && self.prefs.check_updates {
            let due = match self.last_update_check {
                None => self.started.elapsed() > Duration::from_secs(8),
                Some(t) => t.elapsed() > Duration::from_secs(6 * 3600),
            };
            if due {
                self.check_for_update(false);
            } else if self.last_update_check.is_none() {
                ctx.request_repaint_after(Duration::from_secs(9).saturating_sub(self.started.elapsed()));
            }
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
            Msg::Token(t) => {
                self.accounts = t.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
                match self.accounts.current().cloned() {
                    Some(a) => {
                        self.api.set_token(Some(a.token));
                        self.spawn(|api| Some(Msg::Me(api.me())));
                    }
                    None => self.phase = Phase::SignedOut,
                }
            }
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
                    self.calls.set_me(&me.uuid);
                    // remember this account (its token, name and picture for the account switcher)
                    if let Some(token) = self.api.token() {
                        let a = Account { uuid: me.uuid.clone(), name: me.shown_name().to_string(), avatar_url: me.avatar_url.clone(), token };
                        let known = self.accounts.accounts.iter().any(|x| x.uuid == a.uuid && x.name == a.name && x.avatar_url == a.avatar_url && x.token == a.token);
                        if !known || self.accounts.active != a.uuid {
                            self.accounts.put(a);
                            self.accounts.save();
                        }
                    }
                    self.me = Some(me);
                    self.sync_sounds();
                    self.phase = Phase::Ready;
                    self.refresh_theme(ctx);
                    if first {
                        self.refresh_all();
                        self.refresh_extras();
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
            Msg::Servers(s) => {
                let muting = self.me.as_ref().is_some_and(|m| m.settings.muted.as_ref().is_some_and(|x| !x.is_empty()));
                if muting {
                    for srv in s.iter().filter(|x| x.unread > 0 && !self.details.contains_key(&x.id)) {
                        self.refresh_server(&srv.id);
                    }
                }
                self.servers = s;
            }
            Msg::Server(d) => {
                let id = d.server.id.clone();
                let ps: Vec<Person> = d.members.iter().map(|p| Person { nickname: None, ..p.clone() }).collect();
                self.learn(ps);
                let first_open = self.view == View::Server(id.clone()) && self.open.is_none() && self.forum.is_none();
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
                    if let Some(id) = chat.jump_after_load.take() {
                        let t = chat.target.clone();
                        if chat.messages.iter().any(|m| m.id == id) {
                            // after it's laid out (the next frame)
                            let c = self.ctx.clone();
                            let tx = self.tx.clone();
                            let after: After = Box::new(move |app, _| app.jump_to(&t, id));
                            let _ = tx.send(Msg::Acted(Ok(Value::Null), Some(after)));
                            c.request_repaint();
                        } else if chat.has_more {
                            chat.jump_after_load = Some(id);
                            chat.prepend_height = None;
                            self.load_chat(&t, true);
                        }
                    }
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
                        let known: HashSet<i64> = chat.messages.iter().map(|m| m.id).collect();
                        let fresh: Vec<i64> = newest.iter().map(|m| m.id).filter(|id| !known.contains(id)).collect();
                        chat.mark_arrived(fresh, self.ctx.input(|i| i.time));
                        chat.messages.retain(|m| m.id > 0 && (m.created_at.clone(), m.id) < cut);
                        chat.messages.extend(newest);
                    } else {
                        chat.messages.clear();
                    }
                    if std::mem::take(&mut chat.load_again) {
                        let t = chat.target.clone();
                        self.load_chat(&t, false);
                        let Some(chat) = self.chats.get_mut(&key) else { return };
                        let still: Vec<Message> = chat.outbox.iter().filter(|o| !chat.messages.iter().any(|m| m.id == o.id)).cloned().collect();
                        chat.messages.extend(still);
                        chat.loaded = true;
                        return;
                    }
                    // your messages still sending stay at the end
                    let still: Vec<Message> = chat.outbox.iter().filter(|o| !chat.messages.iter().any(|m| m.id == o.id)).cloned().collect();
                    chat.messages.extend(still);
                    chat.loaded = true;
                }
            }
            Msg::PageFailed { key, older } => {
                if let Some(chat) = self.chats.get_mut(&key) {
                    if older { chat.loading_older = false } else { chat.loading = false; chat.load_again = false }
                }
                self.toast("Couldn't load messages - check your connection");
            }
            Msg::Sent { key, local, result } => {
                let Some(chat) = self.chats.get_mut(&key) else { return };
                if local == 0 {
                    chat.sending = false;
                }
                let mine = chat.outbox.iter().position(|m| m.id == local).map(|i| chat.outbox.remove(i));
                if local != 0 {
                    chat.messages.retain(|m| m.id != local);
                }
                match result {
                    Ok(m) => {
                        if local == 0 {
                            chat.draft.clear();
                            chat.files.clear();
                            chat.reply_to = None;
                            chat.last_typing = None;
                        }
                        // (a slash command answers with no message: the bot's reply comes live)
                        chat.outbox_files.retain(|(id, _)| *id != local);
                        if m.id != 0 && !chat.messages.iter().any(|x| x.id == m.id) {
                            if local == 0 {
                                chat.mark_arrived([m.id], self.ctx.input(|i| i.time));
                            }
                            // in its place among the others (newer ones may have come in meanwhile)
                            let at = chat.messages.iter().position(|x| x.id > 0 && x.id > m.id).unwrap_or(chat.messages.len());
                            chat.messages.insert(at, m);
                            // what's still sending stays last
                            let still: Vec<Message> = chat.outbox.clone();
                            chat.messages.retain(|x| x.id >= 0);
                            chat.messages.extend(still);
                        }
                        chat.smooth_bottom = true;
                    }
                    Err(e) => {
                        // not sent: the text (and files) go back in the box
                        if let Some(m) = mine {
                            if chat.draft.trim().is_empty() {
                                chat.draft = m.body;
                                chat.reply_to = m.reply_to;
                            }
                        }
                        if let Some(i) = chat.outbox_files.iter().position(|(id, _)| *id == local) {
                            let (_, f) = chat.outbox_files.remove(i);
                            if chat.files.is_empty() {
                                chat.files = f;
                            }
                        }
                        self.api_err(e)
                    }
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
            Msg::Acted(r, after) => match r {
                Ok(v) => {
                    if let Some(f) = after {
                        f(self, v);
                    }
                }
                Err(e) => self.api_err(e),
            },
            Msg::Profile(u, r) => match r {
                Ok(p) => {
                    if self.profile.as_ref().is_some_and(|(x, _)| *x == u) {
                        self.learn([p.person.clone()]);
                        self.profile = Some((u, Some(p)));
                    }
                }
                Err(e) => {
                    self.profile = None;
                    self.api_err(e);
                }
            },
            Msg::Commands(c, cmds) => {
                self.commands.insert(c, cmds);
            }
            Msg::Pins(c, page) => {
                self.learn(page.people.clone().unwrap_or_default().into_values());
                if self.pins.as_ref().is_some_and(|(x, _)| *x == c) {
                    self.pins = Some((c, Some(page)));
                }
            }
            Msg::Forum(id, page) => {
                let ps: Vec<Person> = page.posts.iter().filter_map(|p| p.author.clone()).collect();
                self.learn(ps);
                let f = self.forums.entry(id).or_default();
                f.loading = false;
                f.page = Some(page);
            }
            Msg::Edited { key, id, body, result } => {
                if let Some(c) = self.chats.get_mut(&key) {
                    c.sending = false;
                    match result {
                        Ok(()) => {
                            if let Some(m) = c.messages.iter_mut().find(|m| m.id == id) {
                                m.body = body;
                                m.edited_at = Some(chrono::Utc::now().to_rfc3339());
                            }
                            c.editing = None;
                            c.draft = std::mem::take(&mut c.saved_draft);
                        }
                        Err(e) => self.api_err(e),
                    }
                }
            }
            Msg::Update(r) => {
                if let Some(r) = r {
                    self.update = Some(r);
                }
            }
            Msg::Updated(r) => {
                self.updating = false;
                match r {
                    Ok(()) => {
                        self.quitting = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => self.toast(format!("Couldn't update: {e}")),
                }
            }
            Msg::Call(ev) => self.on_call_event(ev),
            Msg::InviteJoined(code, r) => match r {
                Ok(v) => {
                    let sid = v["server"]["id"].as_str().unwrap_or_default().to_string();
                    let name = v["server"]["name"].as_str().unwrap_or("the server").to_string();
                    self.refresh_servers();
                    if !sid.is_empty() {
                        self.modal = None;
                        self.open_server(&sid);
                        if v["already"].as_bool() != Some(true) {
                            self.toast(format!("Joined {name}"));
                        }
                    }
                }
                Err(e) if e.status == 401 => self.expired(),
                Err(e) => {
                    self.toast(e.message);
                    self.modal = Some(crate::ui_more::Modal::NewServer { join: true, name: String::new(), code, preview: None, busy: false });
                }
            },
        }
    }

    pub fn handle_open(&mut self, ctx: &egui::Context, what: &str) {
        if let Some(on) = what.strip_prefix("autostart:") {
            self.start_at_login = on == "true";
        } else if let Some(u) = what.strip_prefix("jace-url:") {
            self.signin.jace_url = Some(u.to_string());
        } else {
            self.show(ctx);
            if let Some(code) = what.strip_prefix("invite:") {
                self.join_invite(code.to_string());
            } else if let Some(u) = what.strip_prefix("dm:") {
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
                if from != me {
                    self.message_sound(self.open.as_ref() == Some(&t), true, &[from.clone()]);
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
                    // the open chat loads at once (the lists can wait a moment)
                    self.load_chat(&t, false);
                    if self.is_open_and_seen(&t) && !e.bool("edited") && !e.bool("deleted") && !e.bool("reacted") {
                        self.mark_read(&t);
                    }
                }
                let is_new = !e.bool("edited") && !e.bool("deleted") && !e.bool("reacted");
                if is_new && e.str("name").is_some() && e.str("from").is_some_and(|f| f != me) {
                    let mute: Vec<String> = [Some(cid.clone()), server.clone()].into_iter().flatten().collect();
                    self.message_sound(self.open.as_ref() == Some(&t), e.bool("mentioned") || server.is_none(), &mute);
                }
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
            "call" | "voice_signal" => self.calls.live(&e.event, &e.payload),
            "voice" => {
                self.calls.live(&e.event, &e.payload);
                if let Some(sid) = e.str("server_id").map(str::to_string) {
                    if self.details.contains_key(&sid) {
                        self.refresh_server(&sid);
                    }
                }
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

    fn on_call_event(&mut self, ev: crate::calls::CallEvent) {
        use crate::calls::CallEvent;
        match ev {
            CallEvent::Changed => {}
            CallEvent::Ended(reason) => {
                self.toast(&reason);
                self.screen_tex.clear();
                self.full_screen = None;
                self.focused_screen = None;
            }
            CallEvent::Error(e) => self.toast(&e),
            CallEvent::Incoming(name) => {
                self.notify("Incoming call", &format!("{name} is calling you"), true, &[], None, None);
                // a hidden window comes back for a call
                if self.hidden {
                    let ctx = self.ctx.clone();
                    self.show(&ctx);
                }
            }
            CallEvent::Room(channel) => {
                self.stage_open = true;
                let sid = self.details.iter().find(|(_, d)| d.channels.iter().any(|c| c.id == channel)).map(|(k, _)| k.clone());
                if let Some(sid) = sid {
                    self.refresh_server(&sid);
                }
            }
        }
    }

    pub fn start_call(&mut self, uuid: &str) {
        if self.calls.active() {
            self.toast("You're already in a call");
            return;
        }
        let name = self.name_of(uuid);
        self.calls.call(uuid, &name);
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

/// A slash command's arguments from what was typed after its name: `option:value` pairs, or
/// values in the options' order (the last option takes the rest of the line).
pub fn command_args(cmd: &Command, rest: &str) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    let names: Vec<&str> = cmd.options.iter().map(|o| o.name.as_str()).collect();
    let mut positional: Vec<&str> = vec![];
    let words: Vec<&str> = rest.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        if let Some((k, v)) = w.split_once(':').or_else(|| w.split_once('=')) {
            if names.contains(&k) {
                // the value runs until the next "name:"
                let mut val = vec![v];
                while i + 1 < words.len() && !words[i + 1].split_once(':').or_else(|| words[i + 1].split_once('=')).is_some_and(|(k2, _)| names.contains(&k2)) {
                    i += 1;
                    val.push(words[i]);
                }
                out.insert(k.to_string(), Value::String(val.join(" ")));
                i += 1;
                continue;
            }
        }
        positional.push(w);
        i += 1;
    }
    let free: Vec<&str> = names.iter().copied().filter(|n| !out.contains_key(*n)).collect();
    for (j, n) in free.iter().enumerate() {
        if positional.is_empty() {
            break;
        }
        let v = if j + 1 == free.len() { positional.drain(..).collect::<Vec<_>>().join(" ") } else { positional.remove(0).to_string() };
        out.insert(n.to_string(), Value::String(v));
    }
    out
}

pub fn first_text_channel(d: &ServerDetail) -> Option<String> {
    let mut chans: Vec<&Channel> = d.channels.iter().filter(|c| c.is_chat()).collect();
    chans.sort_by_key(|c| (c.parent_id.is_some(), c.position.unwrap_or(0)));
    chans.first().map(|c| c.id.clone())
}

pub fn read_files(paths: Vec<std::path::PathBuf>, base: u64) -> Vec<PendingFile> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_command_args() {
        let cmd = Command {
            name: "say".into(),
            options: vec![
                CommandOption { name: "to".into(), ..Default::default() },
                CommandOption { name: "text".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        let a = command_args(&cmd, "steve hello there");
        assert_eq!(a["to"], "steve");
        assert_eq!(a["text"], "hello there");
        let b = command_args(&cmd, "text:hi you to:alex");
        assert_eq!(b["to"], "alex");
        assert_eq!(b["text"], "hi you");
        assert!(command_args(&cmd, "").is_empty());
    }
}
