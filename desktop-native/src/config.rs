//! This computer's own settings for the app (the rest follow your account, in GET /me settings).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Closing the window keeps the app in the tray (notifications keep coming).
    pub close_to_tray: bool,
    /// Native notifications for new messages (on top of your account's notification settings).
    pub notifications: bool,
    /// "account" (your Jace Social theme), "glass" (the built-in Glass dark), "light", "dark"
    pub appearance: String,
    /// Zoom on top of your account's text size.
    pub zoom: f32,
    /// Look for a new version (a few seconds after starting, then every 6 hours).
    pub check_updates: bool,
    /// Calls: the microphone and speakers to use (empty: the computer's default).
    pub mic: String,
    pub speakers: String,
    /// Animations: "" (follow your account and the computer), "on" or "off".
    pub motion: String,
    /// Where the app was when it last registered jacesocial:// links (registered again if it moves).
    pub links_for: String,
    /// Server categories you folded up (like the website's, kept on this computer).
    pub collapsed: Vec<String>,
    /// The member list beside server channels and group chats (👥 in the chat's top bar).
    pub show_members: bool,
    /// Emoji you used lately (the picker shows them first).
    pub recent_emoji: Vec<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            close_to_tray: true,
            notifications: true,
            appearance: "account".into(),
            zoom: 1.0,
            check_updates: true,
            mic: String::new(),
            speakers: String::new(),
            motion: String::new(),
            links_for: String::new(),
            collapsed: Vec::new(),
            show_members: true,
            recent_emoji: Vec::new(),
        }
    }
}

pub fn dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("company", "Jace", "Jace Social Native").map(|d| d.config_dir().to_path_buf())
}

impl Prefs {
    pub fn load() -> Prefs {
        dir()
            .and_then(|d| std::fs::read(d.join("prefs.json")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(d) = dir() {
            let _ = std::fs::create_dir_all(&d);
            if let Ok(b) = serde_json::to_vec_pretty(self) {
                let _ = std::fs::write(d.join("prefs.json"), b);
            }
        }
    }
}
