//! What the API sends, mirroring `server/lib/client.ts`. Everything the server might leave out has a
//! default, and unknown fields are ignored, so a newer server never breaks an older app.

use serde_json::Value;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Activity {
    #[serde(rename = "type")]
    pub kind: String,
    pub version: Option<String>,
    pub loader: Option<String>,
    pub server: Option<String>,
    pub world: Option<String>,
    pub modpack: Option<String>,
    pub instance: Option<String>,
    pub details: Option<String>,
    pub state: Option<String>,
    pub started_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Person {
    pub uuid: String,
    pub name: String,
    pub online: bool,
    pub status: String,
    pub activity: Option<Activity>,
    pub last_seen: Option<String>,
    pub custom_status: Option<String>,
    pub status_emoji: Option<String>,
    pub minecraft_name: Option<String>,
    pub jace_name: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub display_name: Option<String>,
    pub nickname: Option<String>,
    pub unread: Option<u32>,
    pub is_bot: Option<bool>,
    pub official: Option<bool>,
    pub roles: Option<Vec<String>>,
    pub accent_color: Option<String>,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub banner_url: Option<String>,
    pub links: Option<Vec<Link>>,
    pub bot_owner: Option<String>,
    pub role: Option<String>,
    pub joined_at: Option<String>,
    pub timeout_until: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Link {
    pub label: String,
    pub url: String,
}

/// GET /users/{id}: someone's profile, and what you can do with them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Profile {
    #[serde(flatten)]
    pub person: Person,
    pub is_friend: bool,
    pub is_you: bool,
    pub can_message: bool,
    pub mutual_servers: Vec<ServerItem>,
}

impl Person {
    pub fn shown_name(&self) -> &str {
        for n in [&self.nickname, &self.display_name].into_iter().flatten() {
            if !n.is_empty() {
                return n;
            }
        }
        &self.name
    }

    /// The coloured dot: online / idle / dnd / offline.
    pub fn presence(&self) -> &str {
        if !self.online || self.status == "invisible" || self.status == "offline" {
            "offline"
        } else if self.status.is_empty() {
            "online"
        } else {
            &self.status
        }
    }

    /// One line under the name, like the website's `shortActivity`.
    pub fn short_activity(&self) -> String {
        if let Some(c) = self.custom_status.as_deref().filter(|c| !c.is_empty()) {
            return match self.status_emoji.as_deref().filter(|e| !e.is_empty()) {
                Some(e) => format!("{e} {c}"),
                None => c.to_string(),
            };
        }
        if !self.online {
            return "Offline".into();
        }
        match &self.activity {
            Some(a) if a.kind == "hosting" => match &a.world {
                Some(w) => format!("Hosting \"{w}\""),
                None => "Hosting a world".into(),
            },
            Some(a) if a.kind == "playing" => {
                let mut s = "Playing Minecraft".to_string();
                if let Some(v) = &a.version {
                    s += &format!(" {v}");
                }
                if let Some(sv) = &a.server {
                    s += &format!(" on {sv}");
                }
                s
            }
            Some(a) if a.kind == "launcher" => "In Jace Launcher".into(),
            _ => match self.presence() {
                "idle" => "Idle".into(),
                "dnd" => "Do Not Disturb".into(),
                _ => "Online".into(),
            },
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Realtime {
    pub url: String,
    pub key: String,
}

/// Settings that follow you to every device (server/lib/client.ts Settings).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Option<String>,
    pub theme_vars: Option<HashMap<String, String>>,
    pub accent: Option<String>,
    pub font_scale: Option<f32>,
    pub compact: Option<bool>,
    pub reduce_motion: Option<bool>,
    pub sounds: Option<bool>,
    pub desktop_notifications: Option<bool>,
    pub notify: Option<String>,
    pub muted: Option<Vec<String>>,
    pub time_format: Option<String>,
    pub send_on_enter: Option<bool>,
    pub link_warning: Option<bool>,
    pub trusted_domains: Option<Vec<String>>,
    pub ringtone: Option<String>,
    pub calling_sound: Option<String>,
    pub show_embeds: Option<bool>,
    pub show_avatars: Option<bool>,
    pub message_sound: Option<String>,
    pub message_sound_when: Option<String>,
    pub developer: Option<bool>,
    pub background: Option<String>,
    pub background_opacity: Option<f32>,
    pub custom_css: Option<String>,
    pub theme_css: Option<String>,
    pub theme_id: Option<String>,
    pub theme_name: Option<String>,
    pub open_dms: Option<bool>,
    pub public_profile: Option<bool>,
    pub preview_ask: Option<bool>,
    pub preview_links: Option<bool>,
    pub preview_files: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Me {
    pub uuid: String,
    pub name: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status: String,
    pub custom_status: Option<String>,
    pub status_emoji: Option<String>,
    pub handle: Option<String>,
    pub minecraft_name: Option<String>,
    pub jace_name: Option<String>,
    pub inbox: String,
    pub realtime: Realtime,
    pub settings: Settings,
    pub is_bot: Option<bool>,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub banner_url: Option<String>,
    pub accent_color: Option<String>,
    pub links: Option<Vec<Link>>,
    pub handle_change_at: Option<String>,
    pub minecraft_linked: bool,
    pub jace_linked: bool,
    pub cape_url: Option<String>,
    pub jace_staff: Option<bool>,
    pub appeals: Option<String>,
    pub bot_owner: Option<String>,
    pub onboarded: bool,
    pub moderation: Option<Value>,
}

impl Me {
    pub fn shown_name(&self) -> &str {
        self.display_name.as_deref().filter(|n| !n.is_empty()).unwrap_or(&self.name)
    }
    pub fn as_person(&self) -> Person {
        Person {
            uuid: self.uuid.clone(),
            name: self.name.clone(),
            online: self.status != "invisible",
            status: self.status.clone(),
            custom_status: self.custom_status.clone(),
            status_emoji: self.status_emoji.clone(),
            avatar_url: self.avatar_url.clone(),
            display_name: self.display_name.clone(),
            handle: self.handle.clone(),
            bio: self.bio.clone(),
            pronouns: self.pronouns.clone(),
            banner_url: self.banner_url.clone(),
            accent_color: self.accent_color.clone(),
            links: self.links.clone(),
            minecraft_name: self.minecraft_name.clone(),
            jace_name: self.jace_name.clone(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FriendsData {
    pub friends: Vec<Person>,
    pub incoming: Vec<Person>,
    pub outgoing: Vec<Person>,
    /// the official Jace bot (always first in direct messages)
    pub jace: Option<Person>,
    /// people you chat with who aren't friends
    pub others: Option<Vec<Person>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Attachment {
    pub url: String,
    pub name: String,
    #[serde(rename = "type")]
    pub mime: String,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// sent as a file to download, without a preview in the chat (Settings -> Links & privacy)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_preview: Option<bool>,
}

impl Attachment {
    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/") && self.no_preview != Some(true)
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Embed {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub image: Option<String>,
    pub site: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Reaction {
    pub emoji: String,
    pub count: u32,
    pub me: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Message {
    pub id: i64,
    pub sender: Option<String>,
    pub body: String,
    pub created_at: String,
    pub edited_at: Option<String>,
    pub kind: Option<String>,
    pub reply_to: Option<i64>,
    pub attachments: Option<Vec<Attachment>>,
    pub embeds: Option<Vec<Embed>>,
    pub reactions: Option<Vec<Reaction>>,
    pub mentions: Option<Vec<String>>,
    pub mention_roles: Option<Vec<String>>,
    pub mention_everyone: Option<bool>,
    pub pinned_at: Option<String>,
    pub persona: Option<Persona>,
}

/// Posted for someone without an account here (the Minecraft Chat Bridge).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Persona {
    pub name: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ReplyPreview {
    pub id: i64,
    pub sender: Option<String>,
    pub body: String,
    pub attachments: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MessagesPage {
    pub messages: Vec<Message>,
    pub replies: Option<HashMap<String, ReplyPreview>>,
    pub people: Option<HashMap<String, Person>>,
    pub perms: Option<i64>,
}

/// A slash command from a bot in this chat.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Command {
    pub bot: String,
    pub bot_name: String,
    pub avatar_url: Option<String>,
    pub name: String,
    pub description: String,
    pub options: Vec<CommandOption>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CommandOption {
    pub name: String,
    pub description: Option<String>,
    pub required: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct ForumTag {
    pub id: String,
    pub name: String,
    pub emoji: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ForumPost {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub author: Option<Person>,
    pub preview: Option<String>,
    pub image: Option<String>,
    pub locked: bool,
    pub pinned: bool,
    pub messages: u32,
    pub created_at: String,
    pub last_activity: String,
    pub new: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ForumInfo {
    pub id: String,
    pub name: String,
    pub kind: Option<String>,
    pub topic: Option<String>,
    pub available_tags: Vec<ForumTag>,
    pub server_id: Option<String>,
}

/// GET /channels/{forum}/posts
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ForumPage {
    pub forum: ForumInfo,
    pub can_post: bool,
    pub can_moderate: bool,
    pub posts: Vec<ForumPost>,
}

/// Someone in a voice room (a server voice channel or a group call).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct VoiceState {
    pub channel_id: String,
    pub uuid: String,
    pub muted: bool,
    pub deafened: bool,
    pub streaming: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Ban {
    pub uuid: String,
    pub reason: Option<String>,
    pub person: Option<Person>,
}

/// GET /invites/{code}
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct InvitePreview {
    pub server: InviteServer,
    pub joined: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct InviteServer {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub description: Option<String>,
    pub members: u32,
    pub online: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub owner: Option<String>,
    pub members: Vec<Person>,
    pub unread: u32,
    pub last_message_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ServerItem {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub unread: u32,
    /// "owner" | "admin" | "member"
    pub role: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub topic: Option<String>,
    pub kind: Option<String>,
    pub parent_id: Option<String>,
    pub position: Option<i64>,
    pub unread: Option<u32>,
    pub perms: Option<i64>,
    pub slowmode: Option<u32>,
    pub user_limit: Option<u32>,
    pub available_tags: Option<Vec<ForumTag>>,
    pub server_id: Option<String>,
}

impl Channel {
    pub fn kind(&self) -> &str {
        self.kind.as_deref().unwrap_or("text")
    }
    /// Text and announcement channels (and forum posts) are chats.
    pub fn is_chat(&self) -> bool {
        matches!(self.kind(), "text" | "announcement" | "post")
    }
    pub fn is_voice(&self) -> bool {
        matches!(self.kind(), "voice" | "stage")
    }
    pub fn is_forum(&self) -> bool {
        matches!(self.kind(), "forum" | "media")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Role {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub position: i64,
    pub hoist: Option<bool>,
    pub is_default: Option<bool>,
    pub permissions: i64,
    pub mentionable: Option<bool>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ServerInfo {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub description: Option<String>,
    pub owner: Option<String>,
    pub invite_code: Option<String>,
    pub vanity: Option<String>,
    pub banner_url: Option<String>,
    pub accent_color: Option<String>,
    pub rules: Option<String>,
    pub system_channel: Option<String>,
    pub invites_paused: bool,
    pub onboarding: Vec<OnboardingQuestion>,
    /// {message, channels: [{id, description, emoji}]}
    pub welcome: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct OnboardingQuestion {
    pub question: String,
    pub multiple: bool,
    pub options: Vec<OnboardingOption>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct OnboardingOption {
    pub label: String,
    pub emoji: Option<String>,
    pub role_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ServerDetail {
    pub server: ServerInfo,
    pub perms: Option<i64>,
    pub owner: bool,
    pub top: Option<f64>,
    pub roles: Vec<Role>,
    pub channels: Vec<Channel>,
    pub members: Vec<Person>,
    pub voice: Vec<VoiceState>,
    pub onboarded: Option<bool>,
    /// channel permission overrides (a role's or member's allow / deny bits in one channel)
    pub overrides: Vec<Override>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Override {
    pub channel_id: String,
    pub target_type: String,
    pub target_id: String,
    pub allow: i64,
    pub deny: i64,
}

/// Permission bits (server/lib/permbits.ts).
pub mod perm {
    pub const VIEW: i64 = 1;
    pub const SEND: i64 = 2;
    pub const ATTACH: i64 = 4;
    pub const REACT: i64 = 8;
    pub const MANAGE_MESSAGES: i64 = 32;
    pub const MANAGE_CHANNELS: i64 = 64;
    pub const MANAGE_ROLES: i64 = 128;
    pub const MANAGE_SERVER: i64 = 256;
    pub const KICK: i64 = 512;
    pub const BAN: i64 = 1024;
    pub const INVITE: i64 = 2048;
    pub const CHANGE_NICK: i64 = 4096;
    pub const CONNECT: i64 = 16384;
    pub const SPEAK: i64 = 32768;
    pub const STREAM: i64 = 65536;
    pub const ADMIN: i64 = 1073741824;
    /// What a set of permissions allows (administrators: everything).
    pub fn has(perms: i64, p: i64) -> bool {
        perms & ADMIN != 0 || perms & p == p
    }
    /// Editable in role settings: (bit, name).
    pub const NAMED: [(i64, &str); 20] = [
        (VIEW, "See channels"),
        (MANAGE_CHANNELS, "Manage channels"),
        (MANAGE_ROLES, "Manage roles"),
        (MANAGE_SERVER, "Manage server"),
        (262144, "Add bots"),
        (INVITE, "Create invites"),
        (CHANGE_NICK, "Change nickname"),
        (8192, "Manage nicknames"),
        (KICK, "Kick members"),
        (BAN, "Ban members"),
        (131072, "Time out members"),
        (SEND, "Send messages"),
        (ATTACH, "Attach files"),
        (REACT, "Add reactions"),
        (16, "Mention @everyone"),
        (MANAGE_MESSAGES, "Manage messages"),
        (CONNECT, "Join voice"),
        (SPEAK, "Speak"),
        (STREAM, "Share screen"),
        (ADMIN, "Administrator"),
    ];
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignedIn {
    pub token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JaceStart {
    pub url: String,
    pub state: String,
    pub poll_key: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub interval: Option<u64>,
    pub ticket: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UploadSlot {
    #[serde(default)]
    pub provider: Option<String>,
    pub url: String,
    pub upload_url: String,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
}

/// Where messages go: a friend (direct messages) or a channel (group chat or server channel).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    Direct(String),
    Channel(String),
}

impl Target {
    pub fn key(&self) -> String {
        match self {
            Target::Direct(u) => format!("dm:{u}"),
            Target::Channel(c) => format!("ch:{c}"),
        }
    }
}

/// The Jace bot's "delete my account" answers carry a marker the website turns into a button.
pub fn without_bot_marks(text: &str) -> String {
    text.replace("[[delete-account-now]]", "").replace("[[delete-account]]", "").trim().to_string()
}
