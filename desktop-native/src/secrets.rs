//! The session token lives in the OS keyring: Keychain on macOS, Credential Manager on Windows,
//! the Secret Service (GNOME Keyring, KWallet...) on Linux. Only if there is no keyring at all
//! (some minimal Linux desktops) does it fall back to a file only your user can read.
//! The token is never printed or logged.

use std::path::PathBuf;

const SERVICE: &str = "Jace Social";
const USER: &str = "session";

fn entry() -> Option<keyring::Entry> {
    keyring::Entry::new(SERVICE, USER).ok()
}

fn fallback_path() -> Option<PathBuf> {
    crate::config::dir().map(|d| d.join("session"))
}

/// Testing against a local or mock API (JACE_API_BASE): the session comes from JACE_TOKEN and the
/// OS keyring is never touched.
fn test_mode() -> bool {
    std::env::var_os("JACE_API_BASE").is_some()
}

pub fn load() -> Option<String> {
    if test_mode() {
        return std::env::var("JACE_TOKEN").ok().filter(|t| !t.is_empty());
    }
    if let Some(e) = entry() {
        match e.get_password() {
            Ok(t) if !t.is_empty() => return Some(t),
            Ok(_) | Err(keyring::Error::NoEntry) => {}
            Err(e) => eprintln!("keyring unavailable ({e}); using the fallback file"),
        }
    }
    let t = std::fs::read_to_string(fallback_path()?).ok()?;
    let t = t.trim().to_string();
    (!t.is_empty()).then_some(t)
}

pub fn save(token: &str) {
    if test_mode() {
        return;
    }
    if let Some(e) = entry() {
        if e.set_password(token).is_ok() {
            if let Some(p) = fallback_path() {
                let _ = std::fs::remove_file(p);
            }
            return;
        }
    }
    eprintln!("no OS keyring: keeping the session in a private file");
    if let Some(p) = fallback_path() {
        write_private(&p, token);
    }
}

pub fn clear() {
    if test_mode() {
        return;
    }
    if let Some(e) = entry() {
        let _ = e.delete_credential();
    }
    if let Some(p) = fallback_path() {
        let _ = std::fs::remove_file(p);
    }
}

fn write_private(path: &PathBuf, data: &str) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path) {
            let _ = f.write_all(data.as_bytes());
        }
    }
    #[cfg(not(unix))]
    {
        let _ = std::fs::write(path, data);
    }
}
