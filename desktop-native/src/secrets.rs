//! The session token lives in the OS keyring: Keychain on macOS, Credential Manager on Windows,
//! the Secret Service (GNOME Keyring, KWallet...) on Linux. Only if there is no keyring at all
//! (some minimal Linux desktops) does it fall back to a file only your user can read.
//! The token is never printed or logged.
//!
//! Several accounts can be signed in at once: the keyring entry holds all of them (as JSON), and
//! which one is in use. An entry from before that (a bare token) reads as one account.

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

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Account {
    pub uuid: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub token: String,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Accounts {
    pub active: String,
    pub accounts: Vec<Account>,
}

impl Accounts {
    pub fn load() -> Accounts {
        let Some(raw) = load() else { return Accounts::default() };
        if raw.trim_start().starts_with('{') {
            if let Ok(a) = serde_json::from_str::<Accounts>(&raw) {
                return a;
            }
        }
        // a bare token from before accounts: one account, filled in once /me answers
        Accounts { active: String::new(), accounts: vec![Account { token: raw, ..Default::default() }] }
    }

    pub fn save(&self) {
        if self.accounts.is_empty() {
            clear();
        } else if let Ok(s) = serde_json::to_string(self) {
            save(&s);
        }
    }

    pub fn current(&self) -> Option<&Account> {
        self.accounts.iter().find(|a| a.uuid == self.active).or(self.accounts.first())
    }

    /// Signed in (again) as someone: add them, or update their token, and use them.
    pub fn put(&mut self, a: Account) {
        self.accounts.retain(|x| x.uuid != a.uuid && !(x.uuid.is_empty() && x.token == a.token));
        self.active = a.uuid.clone();
        self.accounts.push(a);
    }

    pub fn remove(&mut self, uuid: &str) {
        self.accounts.retain(|a| a.uuid != uuid);
        if self.active == uuid {
            self.active = self.accounts.first().map(|a| a.uuid.clone()).unwrap_or_default();
        }
    }
}

fn load() -> Option<String> {
    if test_mode() {
        return std::env::var("JACE_TOKEN").ok().filter(|t| !t.is_empty()).map(|t| {
            let mut a: Vec<Account> = vec![Account { uuid: String::new(), token: t, ..Default::default() }];
            // JACE_TOKEN2: a second test account, for trying the account switcher
            if let Ok(t2) = std::env::var("JACE_TOKEN2") {
                a.push(Account { uuid: "second".into(), name: "Second account".into(), token: t2, avatar_url: None });
            }
            serde_json::to_string(&Accounts { active: String::new(), accounts: a }).unwrap_or_default()
        });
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

fn save(token: &str) {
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

fn clear() {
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
