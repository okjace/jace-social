//! Invite links: `jacesocial://invite/<code>` (from an invite page's "Open in the desktop app"),
//! and https://social.jace.company/<code> or /invite/<code> clicked inside the app.
//!
//! One app at a time: a second start (a clicked link opens a new process on Linux and Windows)
//! hands its link to the running one over a local socket and quits. The running app listens on
//! 127.0.0.1 at a random port, written with a random secret to a file only this user can read;
//! anything that doesn't know the secret is ignored, and links are checked again on arrival.
//!
//! Registering the link scheme: macOS reads CFBundleURLTypes from Info.plist; on Linux and
//! Windows the app registers itself the first time it runs (and from Settings), see `register`.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

pub const SCHEME: &str = "jacesocial";

/// Top-level pages of the website that aren't invite codes (server/app/*).
const PAGES: &[&str] = &[
    "altstore", "api", "app", "bot-blocks", "invite", "legal", "privacy", "server-file", "terms", "u", "_next", "download", "docs",
];

fn valid(code: &str) -> bool {
    (1..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The invite code in a link, if it is one: jacesocial://invite/<code>,
/// https://social.jace.company/invite/<code> or https://social.jace.company/<code>.
pub fn invite_code(link: &str) -> Option<String> {
    let link = link.trim();
    let strip = |s: &str| s.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').to_string();
    if let Some(rest) = strip_prefix_ci(link, &format!("{SCHEME}://")) {
        let rest = strip(rest);
        let code = rest.strip_prefix("invite/")?;
        return valid(code).then(|| code.to_string());
    }
    let rest = strip_prefix_ci(link, "https://").or_else(|| strip_prefix_ci(link, "http://"))?;
    let (host, path) = rest.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let site_host = crate::api::site().split("://").nth(1).unwrap_or("").trim_end_matches('/').to_ascii_lowercase();
    let ours = host == site_host || host == "social.jace.company" || host == "www.social.jace.company";
    if !ours {
        return None;
    }
    let path = strip(path);
    let parts: Vec<&str> = path.split('/').collect();
    let code = match parts.as_slice() {
        ["invite", code] => *code,
        [code] if !PAGES.contains(code) => *code,
        _ => return None,
    };
    valid(code).then(|| code.to_string())
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    (s.len() >= prefix.len() && s.is_char_boundary(prefix.len()) && s[..prefix.len()].eq_ignore_ascii_case(prefix)).then(|| &s[prefix.len()..])
}

/// The link this start was given (Linux and Windows pass it as an argument).
pub fn from_args(args: &[String]) -> Option<String> {
    args.iter().skip(1).find(|a| strip_prefix_ci(a, &format!("{SCHEME}://")).is_some() || a.starts_with("http")).cloned()
}

// ------------------------------------------------------------------------- delivery to the app

static SINK: std::sync::OnceLock<crate::desktop::Sink> = std::sync::OnceLock::new();
static EARLY: parking_lot::Mutex<Vec<Option<String>>> = parking_lot::Mutex::new(Vec::new());

/// A link (an invite code) or just "show the window" for the app; kept until the app is ready.
pub fn deliver(code: Option<String>) {
    match SINK.get() {
        Some(sink) => sink(to_cmd(code)),
        None => EARLY.lock().push(code),
    }
}

fn to_cmd(code: Option<String>) -> crate::desktop::DesktopCmd {
    match code {
        Some(c) => crate::desktop::DesktopCmd::Open(format!("invite:{c}")),
        None => crate::desktop::DesktopCmd::Show,
    }
}

/// The app is ready: what arrived before goes to it now, the rest as it comes.
pub fn connect(sink: crate::desktop::Sink) {
    for code in EARLY.lock().drain(..) {
        sink(to_cmd(code));
    }
    let _ = SINK.set(sink);
}

// ------------------------------------------------------------------------------ one at a time

fn instance_file() -> Option<std::path::PathBuf> {
    // tests against a mock API don't talk to (or replace) the real app
    let name = if std::env::var_os("JACE_API_BASE").is_some() { "instance-test" } else { "instance" };
    crate::config::dir().map(|d| d.join(name))
}

/// The running app is told about this start; returns true if it took over (this start should quit).
pub fn hand_to_running(link: Option<&str>) -> bool {
    let Some(text) = instance_file().and_then(|f| std::fs::read_to_string(f).ok()) else { return false };
    let mut it = text.split_whitespace();
    let (Some(port), Some(secret)) = (it.next().and_then(|p| p.parse::<u16>().ok()), it.next()) else { return false };
    let Ok(mut s) = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(400)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let cmd = match link {
        Some(l) => format!("open {}", l.replace(['\n', '\r'], "")),
        None => "show".into(),
    };
    if writeln!(s, "{secret}\n{cmd}").is_err() {
        return false;
    }
    let mut answer = String::new();
    BufReader::new(s).read_line(&mut answer).is_ok() && answer.trim() == "ok"
}

pub struct Listener(TcpListener, String);

/// Become the app others hand their links to.
pub fn listen() -> Option<Listener> {
    let file = instance_file()?;
    let l = TcpListener::bind("127.0.0.1:0").ok()?;
    let port = l.local_addr().ok()?.port();
    let secret: String = {
        use rand::Rng;
        let mut r = rand::rng();
        (0..32).map(|_| format!("{:x}", r.random::<u8>() & 15)).collect()
    };
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    write_private(&file, format!("{port} {secret}\n").as_bytes()).ok()?;
    Some(Listener(l, secret))
}

fn write_private(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)?.write_all(data)
}

impl Listener {
    /// Answer other starts on a thread: what they bring goes to `deliver`.
    pub fn serve(self) {
        let on = deliver;
        let Listener(l, secret) = self;
        std::thread::Builder::new()
            .name("one-instance".into())
            .spawn(move || {
                for s in l.incoming().flatten() {
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    let Ok(r) = s.try_clone() else { continue };
                    let mut lines = BufReader::new(r).lines();
                    let given = lines.next().and_then(Result::ok).unwrap_or_default();
                    if given.trim() != secret {
                        continue;
                    }
                    let cmd = lines.next().and_then(Result::ok).unwrap_or_default();
                    if cmd == "show" {
                        on(None);
                    } else if let Some(link) = cmd.strip_prefix("open ") {
                        match invite_code(link) {
                            Some(code) => on(Some(code)),
                            None => on(None),
                        }
                    } else {
                        continue;
                    }
                    let mut s = s;
                    let _ = writeln!(s, "ok");
                }
            })
            .ok();
    }
}

// ----------------------------------------------------------------------------- registering

/// Make jacesocial:// links open this app (Linux: a desktop entry + xdg-mime; Windows: the
/// registry under HKCU\Software\Classes). macOS uses Info.plist instead.
pub fn register() -> Result<(), String> {
    let exe = launcher()?;
    register_for(&exe)
}

/// What a link should start: the AppImage when running from one, else this program.
fn launcher() -> Result<std::path::PathBuf, String> {
    if let Some(a) = std::env::var_os("APPIMAGE") {
        return Ok(a.into());
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Where the app is now (to register again if it moves).
pub fn launcher_key() -> String {
    launcher().map(|p| p.display().to_string()).unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn register_for(exe: &std::path::Path) -> Result<(), String> {
    let apps = directories::BaseDirs::new().ok_or("no home folder")?.data_dir().join("applications");
    std::fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
    let name = "jace-social-native-links.desktop";
    let path = exe.display().to_string();
    // quoted only when it has to be (xdg-mime's own check doesn't understand quotes)
    let plain = path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-+".contains(&b));
    let quoted = if plain { path } else { format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$").replace('%', "%%")) };
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Jace Social\nComment=Opens Jace Social invite links\nExec={quoted} %u\nIcon=jace-social\nTerminal=false\nNoDisplay=true\nMimeType=x-scheme-handler/{SCHEME};\n"
    );
    std::fs::write(apps.join(name), entry).map_err(|e| e.to_string())?;
    // xdg-mime writes ~/.config/mimeapps.list but says nothing if that folder is missing
    if let Some(b) = directories::BaseDirs::new() {
        let _ = std::fs::create_dir_all(b.config_dir());
    }
    let quiet = |args: &[&str]| std::process::Command::new("xdg-mime").args(args).stderr(std::process::Stdio::null()).output();
    let _ = quiet(&["default", name, &format!("x-scheme-handler/{SCHEME}")]);
    let _ = std::process::Command::new("update-desktop-database").arg(&apps).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    // it worked if links now go to us
    let now = quiet(&["query", "default", &format!("x-scheme-handler/{SCHEME}")]).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let listed = directories::BaseDirs::new()
        .and_then(|b| std::fs::read_to_string(b.config_dir().join("mimeapps.list")).ok())
        .is_some_and(|l| l.lines().any(|l| l.trim() == format!("x-scheme-handler/{SCHEME}={name}")));
    let ok = now == name || listed;
    if ok { Ok(()) } else { Err("the desktop didn't take it (is xdg-utils installed?)".into()) }
}

#[cfg(windows)]
fn register_for(exe: &std::path::Path) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegSetValueExW};
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn set(path: &str, name: Option<&str>, value: &str) -> Result<(), String> {
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            let p = wide(path);
            let r = RegCreateKeyExW(HKEY_CURRENT_USER, p.as_ptr(), 0, std::ptr::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, std::ptr::null(), &mut key, std::ptr::null_mut());
            if r != 0 {
                return Err(format!("couldn't write the registry ({r})"));
            }
            let n = name.map(wide);
            let v = wide(value);
            let r = RegSetValueExW(key, n.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
            RegCloseKey(key);
            if r != 0 {
                return Err(format!("couldn't write the registry ({r})"));
            }
        }
        Ok(())
    }
    let base = format!("Software\\Classes\\{SCHEME}");
    let exe = exe.display().to_string();
    set(&base, None, "URL:Jace Social")?;
    set(&base, Some("URL Protocol"), "")?;
    set(&format!("{base}\\DefaultIcon"), None, &format!("\"{exe}\",0"))?;
    set(&format!("{base}\\shell\\open\\command"), None, &format!("\"{exe}\" \"%1\""))?;
    Ok(())
}

#[cfg(not(any(target_os = "linux", windows)))]
fn register_for(_exe: &std::path::Path) -> Result<(), String> {
    Ok(()) // macOS: Info.plist's CFBundleURLTypes (registered when the app is installed)
}

// ---------------------------------------------------------------------------------- macOS

/// macOS hands links over as Apple Events, not arguments. Listen for them from the start (the
/// handler is installed when the app is about to finish launching, so the link that started it
/// arrives too); they come to `on` (on the main thread).
#[cfg(target_os = "macos")]
pub fn mac_listen(on: Box<dyn Fn(String)>) {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    use objc2::{AllocAnyThread, define_class, msg_send, sel};
    use objc2_foundation::NSString;

    thread_local! {
        static ON: std::cell::RefCell<Option<Box<dyn Fn(String)>>> = const { std::cell::RefCell::new(None) };
        static KEEP: std::cell::RefCell<Option<Retained<NSObject>>> = const { std::cell::RefCell::new(None) };
    }
    const GURL: u32 = u32::from_be_bytes(*b"GURL");
    const DIRECT: u32 = u32::from_be_bytes(*b"----");

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "JaceSocialLinkHandler"]
        struct Handler;

        impl Handler {
            #[unsafe(method(willFinishLaunching:))]
            fn will_finish(&self, _note: &AnyObject) {
                unsafe {
                    let Some(cls) = AnyClass::get(c"NSAppleEventManager") else { return };
                    let mgr: *mut AnyObject = msg_send![cls, sharedAppleEventManager];
                    if mgr.is_null() {
                        return;
                    }
                    let _: () = msg_send![&*mgr, setEventHandler: self, andSelector: sel!(handleURL:withReply:), forEventClass: GURL, andEventID: GURL];
                }
            }

            #[unsafe(method(handleURL:withReply:))]
            fn handle_url(&self, event: &AnyObject, _reply: &AnyObject) {
                let url: Option<String> = unsafe {
                    let d: *mut AnyObject = msg_send![event, paramDescriptorForKeyword: DIRECT];
                    if d.is_null() {
                        None
                    } else {
                        let s: *mut NSString = msg_send![&*d, stringValue];
                        if s.is_null() { None } else { Some((*s).to_string()) }
                    }
                };
                if let Some(u) = url {
                    ON.with(|on| {
                        if let Some(f) = on.borrow().as_ref() {
                            f(u);
                        }
                    });
                }
            }
        }
    );

    ON.with(|o| *o.borrow_mut() = Some(on));
    unsafe {
        let h: Retained<Handler> = msg_send![Handler::alloc(), init];
        let Some(nc_cls) = AnyClass::get(c"NSNotificationCenter") else { return };
        let nc: *mut AnyObject = msg_send![nc_cls, defaultCenter];
        if nc.is_null() {
            return;
        }
        let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
        let none: *const AnyObject = std::ptr::null();
        let _: () = msg_send![&*nc, addObserver: &*h, selector: sel!(willFinishLaunching:), name: &*name, object: none];
        KEEP.with(|k| *k.borrow_mut() = Some(Retained::into_super(h)));
    }
}

#[cfg(test)]
mod tests {
    use super::invite_code;

    #[test]
    fn invite_links() {
        assert_eq!(invite_code("jacesocial://invite/abc_D-9").as_deref(), Some("abc_D-9"));
        assert_eq!(invite_code("JaceSocial://invite/abc/").as_deref(), Some("abc"));
        assert_eq!(invite_code("https://social.jace.company/invite/xyz?ref=1").as_deref(), Some("xyz"));
        assert_eq!(invite_code("https://social.jace.company/xyz").as_deref(), Some("xyz"));
        assert_eq!(invite_code("http://SOCIAL.jace.company/xyz#top").as_deref(), Some("xyz"));
        assert_eq!(invite_code("https://social.jace.company/app"), None);
        assert_eq!(invite_code("https://social.jace.company/privacy"), None);
        assert_eq!(invite_code("https://social.jace.company/u/steve"), None);
        assert_eq!(invite_code("https://evil.example/xyz"), None);
        assert_eq!(invite_code("https://social.jace.company.evil.example/xyz"), None);
        assert_eq!(invite_code("jacesocial://invite/../../etc"), None);
        assert_eq!(invite_code("jacesocial://invite/a b"), None);
        assert_eq!(invite_code(&format!("jacesocial://invite/{}", "a".repeat(33))), None);
        assert_eq!(invite_code("jacesocial://call/abc"), None);
        assert_eq!(invite_code("https://social.jace.company/"), None);
    }
}

/// Registering in a throwaway home (XDG_DATA_HOME / XDG_CONFIG_HOME): `cargo test register -- --ignored`
#[cfg(all(test, target_os = "linux"))]
mod register_tests {
    #[test]
    #[ignore]
    fn register_in_a_temp_home() {
        let home = std::env::temp_dir().join(format!("jace-links-{}", std::process::id()));
        unsafe {
            std::env::set_var("XDG_DATA_HOME", home.join("data"));
            std::env::set_var("XDG_CONFIG_HOME", home.join("config"));
        }
        super::register().unwrap();
        let entry = std::fs::read_to_string(home.join("data/applications/jace-social-native-links.desktop")).unwrap();
        println!("{entry}");
        assert!(entry.contains("MimeType=x-scheme-handler/jacesocial;"));
        let q = std::process::Command::new("xdg-mime").args(["query", "default", "x-scheme-handler/jacesocial"]).output().unwrap();
        let q = String::from_utf8_lossy(&q.stdout).trim().to_string();
        println!("handler: {q}");
        let list = std::fs::read_to_string(home.join("config/mimeapps.list")).unwrap_or_default();
        println!("mimeapps.list: {list}");
        let _ = std::fs::remove_dir_all(&home);
        assert!(list.contains("x-scheme-handler/jacesocial=jace-social-native-links.desktop"));
        assert_eq!(q, "jace-social-native-links.desktop");
    }
}

/// A link's host, lower case, without "www." ("" when it isn't a web link).
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map(|x| x.1).unwrap_or(host);
    let host = host.split(':').next().unwrap_or("");
    host.to_lowercase().trim_start_matches("www.").to_string()
}

/// Jace Social's own sites: links to them never warn.
pub const OWN_HOSTS: &[&str] = &["social.jace.company", "jace-social.vercel.app", "okjace.github.io", "jace-store-deb.vercel.app"];

#[cfg(test)]
mod host_tests {
    #[test]
    fn hosts() {
        assert_eq!(super::host_of("https://www.Example.com/a?b"), "example.com");
        assert_eq!(super::host_of("http://user@x.org:8080/"), "x.org");
        assert_eq!(super::host_of("mailto:a@b"), "");
    }
}
