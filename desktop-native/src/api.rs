//! The Jace Social API (docs/api.md): blocking HTTP calls, run on worker threads (never the UI
//! thread). One shared agent keeps connections alive, so later calls skip the TLS handshake.

use crate::models::*;
use parking_lot::RwLock;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::time::Duration;

pub const SITE: &str = "https://social.jace.company";

#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub type Res<T> = Result<T, ApiError>;

fn offline() -> ApiError {
    ApiError { status: 0, message: "Can't reach Jace Social - check your internet connection".into() }
}

pub struct Api {
    agent: ureq::Agent,
    base: String,
    token: RwLock<Option<String>>,
}

/// The site (or JACE_API_BASE for testing against a local server / the mock API).
pub fn site() -> String {
    std::env::var("JACE_API_BASE").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| SITE.to_string())
}

pub fn agent() -> ureq::Agent {
    let ua = format!("JaceSocialDesktopNative/{} ({})", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(ua)
        .build()
        .into()
}

impl Api {
    pub fn new() -> Self {
        Api { agent: agent(), base: format!("{}/api/v1", site().trim_end_matches('/')), token: RwLock::new(None) }
    }

    pub fn set_token(&self, t: Option<String>) {
        *self.token.write() = t;
    }
    pub fn token(&self) -> Option<String> {
        self.token.read().clone()
    }
    pub fn has_token(&self) -> bool {
        self.token.read().is_some()
    }

    /// method + path ("/me") + JSON body -> the answer's JSON.
    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Res<Value> {
        let mut b = ureq::http::Request::builder().method(method).uri(format!("{}{}", self.base, path));
        if let Some(t) = self.token.read().as_deref() {
            b = b.header("Authorization", format!("Bearer {t}"));
        }
        let bytes = match body {
            Some(v) => {
                b = b.header("Content-Type", "application/json");
                serde_json::to_vec(v).unwrap_or_default()
            }
            None if method != "GET" && method != "DELETE" => {
                b = b.header("Content-Type", "application/json");
                b"{}".to_vec()
            }
            None => Vec::new(),
        };
        let req = b.body(bytes).map_err(|_| offline())?;
        let mut resp = self.agent.run(req).map_err(|_| offline())?;
        let status = resp.status().as_u16();
        let data = resp.body_mut().with_config().limit(20 << 20).read_to_vec().map_err(|_| offline())?;
        let v: Value = serde_json::from_slice(&data).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            let message = v
                .get("error")
                .and_then(|e| e.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("Jace Social error ({status})"));
            return Err(ApiError { status, message });
        }
        Ok(v)
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Res<T> {
        let v = self.call("GET", path, None)?;
        decode(v)
    }
    pub fn post<T: DeserializeOwned>(&self, path: &str, body: Value) -> Res<T> {
        let v = self.call("POST", path, Some(&body))?;
        decode(v)
    }

    /// Send a picture as the request body (profile pictures, server icons, banners).
    pub fn call_raw(&self, method: &str, path: &str, mime: &str, data: Vec<u8>) -> Res<Value> {
        let mut b = ureq::http::Request::builder().method(method).uri(format!("{}{}", self.base, path)).header("Content-Type", mime);
        if let Some(t) = self.token.read().as_deref() {
            b = b.header("Authorization", format!("Bearer {t}"));
        }
        let req = b.body(data).map_err(|_| offline())?;
        let mut resp = self.agent.run(req).map_err(|_| offline())?;
        let status = resp.status().as_u16();
        let data = resp.body_mut().with_config().limit(1 << 20).read_to_vec().map_err(|_| offline())?;
        let v: Value = serde_json::from_slice(&data).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            let message = v.get("error").and_then(|e| e.as_str()).map(str::to_string).unwrap_or_else(|| format!("Jace Social error ({status})"));
            return Err(ApiError { status, message });
        }
        Ok(v)
    }

    // --- sign-in
    pub fn start_jace(&self) -> Res<JaceStart> {
        self.post("/auth/jace", json!({}))
    }
    /// None while the browser part isn't done yet.
    pub fn poll_jace(&self, s: &JaceStart) -> Res<Option<SignedIn>> {
        let v = self.call("GET", &format!("/auth/jace/poll?state={}&key={}", enc(&s.state), enc(&s.poll_key)), None)?;
        pending_or(v)
    }
    pub fn start_minecraft(&self) -> Res<DeviceCode> {
        self.post("/auth/minecraft", json!({}))
    }
    pub fn poll_minecraft(&self, ticket: &str) -> Res<Option<SignedIn>> {
        let v = self.call("POST", "/auth/minecraft/poll", Some(&json!({ "ticket": ticket })))?;
        pending_or(v)
    }
    pub fn sign_out(&self) {
        let _ = self.call("POST", "/auth/signout", None);
    }

    // --- lists
    pub fn me(&self) -> Res<Me> {
        self.get("/me")
    }
    pub fn friends(&self) -> Res<FriendsData> {
        self.get("/friends")
    }
    pub fn groups(&self) -> Res<Vec<Group>> {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct D {
            groups: Vec<Group>,
        }
        Ok(self.get::<D>("/groups")?.groups)
    }
    pub fn servers(&self) -> Res<Vec<ServerItem>> {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct D {
            servers: Vec<ServerItem>,
        }
        Ok(self.get::<D>("/servers")?.servers)
    }
    pub fn server(&self, id: &str) -> Res<ServerDetail> {
        self.get(&format!("/servers/{}", enc(id)))
    }

    // --- chats (direct messages, group chats and server channels)
    pub fn messages(&self, t: &Target, before: Option<i64>) -> Res<MessagesPage> {
        let path = match t {
            Target::Direct(u) => format!("/messages?with={}{}", enc(u), before.map(|b| format!("&before={b}")).unwrap_or_default()),
            Target::Channel(c) => format!("/channels/{}/messages{}", enc(c), before.map(|b| format!("?before={b}")).unwrap_or_default()),
        };
        let mut page: MessagesPage = self.get(&path)?;
        for m in &mut page.messages {
            if m.body.contains("[[delete-account") {
                m.body = without_bot_marks(&m.body);
            }
        }
        Ok(page)
    }

    pub fn send(&self, t: &Target, body: &str, reply_to: Option<i64>, attachments: &[Attachment], no_embed: bool) -> Res<Message> {
        let mut fields = json!({ "body": body });
        if no_embed {
            fields["no_embed"] = json!(true);
        }
        if let Some(r) = reply_to {
            fields["reply_to"] = json!(r);
        }
        if !attachments.is_empty() {
            fields["attachments"] = serde_json::to_value(attachments).unwrap_or(Value::Null);
        }
        let path = match t {
            Target::Direct(u) => {
                fields["to"] = json!(u);
                "/messages".to_string()
            }
            Target::Channel(c) => format!("/channels/{}/messages", enc(c)),
        };
        let v = self.call("POST", &path, Some(&fields))?;
        decode(v.get("message").cloned().unwrap_or(Value::Null))
    }

    pub fn react(&self, t: &Target, id: i64, emoji: &str, on: bool) -> Res<()> {
        let scope = if matches!(t, Target::Direct(_)) { "d" } else { "c" };
        self.call(if on { "POST" } else { "DELETE" }, "/reactions", Some(&json!({ "scope": scope, "message_id": id, "emoji": emoji })))?;
        Ok(())
    }

    pub fn delete_message(&self, t: &Target, id: i64) -> Res<()> {
        let path = match t {
            Target::Direct(_) => format!("/messages/direct/{id}"),
            Target::Channel(_) => format!("/messages/{id}"),
        };
        self.call("DELETE", &path, None)?;
        Ok(())
    }

    pub fn edit_message(&self, t: &Target, id: i64, body: &str) -> Res<()> {
        let path = match t {
            Target::Direct(_) => format!("/messages/direct/{id}"),
            Target::Channel(_) => format!("/messages/{id}"),
        };
        self.call("PATCH", &path, Some(&json!({ "body": body })))?;
        Ok(())
    }

    pub fn pin(&self, id: i64, on: bool) -> Res<()> {
        self.call(if on { "PUT" } else { "DELETE" }, &format!("/messages/{id}/pin"), None)?;
        Ok(())
    }

    pub fn pins(&self, channel: &str) -> Res<MessagesPage> {
        self.get(&format!("/channels/{}/pins", enc(channel)))
    }

    pub fn commands(&self, channel: &str) -> Res<Vec<Command>> {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct D {
            commands: Vec<Command>,
        }
        Ok(self.get::<D>(&format!("/channels/{}/commands", enc(channel)))?.commands)
    }

    pub fn run_command(&self, channel: &str, bot: &str, name: &str, args: &serde_json::Map<String, Value>) -> Res<()> {
        self.call("POST", &format!("/channels/{}/commands", enc(channel)), Some(&json!({ "bot": bot, "name": name, "args": args })))?;
        Ok(())
    }

    pub fn posts(&self, forum: &str, sort: &str, tag: Option<&str>, q: &str) -> Res<ForumPage> {
        let mut path = format!("/channels/{}/posts?sort={}", enc(forum), enc(sort));
        if let Some(t) = tag {
            path += &format!("&tag={}", enc(t));
        }
        if !q.trim().is_empty() {
            path += &format!("&q={}", enc(q.trim()));
        }
        self.get(&path)
    }

    pub fn profile(&self, uuid: &str) -> Res<Profile> {
        self.get(&format!("/users/{}", enc(uuid)))
    }

    pub fn typing(&self, t: &Target) {
        let _ = match t {
            Target::Direct(u) => self.call("POST", "/messages/typing", Some(&json!({ "to": u }))),
            Target::Channel(c) => self.call("POST", &format!("/channels/{}/typing", enc(c)), None),
        };
    }

    pub fn mark_read(&self, t: &Target) {
        let _ = match t {
            Target::Direct(u) => self.call("POST", "/messages/read", Some(&json!({ "with": u }))),
            Target::Channel(c) => self.call("POST", &format!("/channels/{}/read", enc(c)), None),
        };
    }

    // --- friends
    pub fn add_friend(&self, name: &str) -> Res<String> {
        let v = self.call("POST", "/friends", Some(&json!({ "name": name })))?;
        Ok(v.get("status").and_then(|s| s.as_str()).unwrap_or("pending").to_string())
    }
    pub fn respond_friend(&self, uuid: &str, accept: bool) -> Res<()> {
        self.call("POST", "/friends/respond", Some(&json!({ "uuid": uuid, "accept": accept })))?;
        Ok(())
    }
    pub fn remove_friend(&self, uuid: &str) -> Res<()> {
        self.call("DELETE", &format!("/friends?uuid={}", enc(uuid)), None)?;
        Ok(())
    }

    // --- you
    pub fn presence(&self) {
        let _ = self.call("POST", "/presence", Some(&json!({ "activity": { "type": "app", "app": "jace-social-desktop" } })));
    }
    pub fn offline(&self) {
        let _ = self.call("POST", "/presence", Some(&json!({ "activity": null, "offline": true, "app": true })));
    }
    pub fn set_status(&self, status: &str) -> Res<Me> {
        decode(self.call("PATCH", "/me", Some(&json!({ "status": status })))?)
    }

    /// Upload a file for a message straight to storage (the API hands out a one-time URL).
    /// If storage refuses the file (R2 can), it asks again avoiding that provider (the server then
    /// picks another, e.g. Supabase storage) and tries once more.
    pub fn upload(&self, name: &str, mime: &str, data: Vec<u8>, dims: Option<(u32, u32)>) -> Res<Attachment> {
        let size = data.len() as u64;
        let mut avoid: Vec<String> = vec![];
        loop {
            let mut req = json!({ "name": name, "type": mime, "size": size });
            if !avoid.is_empty() {
                req["avoid"] = json!(avoid);
            }
            let slot: UploadSlot = self.post("/uploads", req)?;
            match self.put_file(&slot, mime, data.clone()) {
                Ok(()) => {
                    return Ok(Attachment {
                        url: slot.url,
                        name: name.to_string(),
                        mime: mime.to_string(),
                        size,
                        width: dims.map(|d| d.0),
                        height: dims.map(|d| d.1),
                        no_preview: None,
                    });
                }
                Err(code) => {
                    let retry = slot.provider.clone().filter(|p| !avoid.contains(p) && avoid.len() < 2);
                    match retry {
                        Some(p) => avoid.push(p),
                        None => {
                            let message = if code == 0 { offline().message } else { format!("Couldn't upload {name} ({code})") };
                            return Err(ApiError { status: code, message });
                        }
                    }
                }
            }
        }
    }

    /// PUT the file to storage's one-time URL; Err(status) (0: no answer).
    fn put_file(&self, slot: &UploadSlot, mime: &str, data: Vec<u8>) -> Result<(), u16> {
        let mut b = ureq::http::Request::builder().method("PUT").uri(&slot.upload_url);
        let headers = slot.headers.clone().unwrap_or_else(|| [("Content-Type".to_string(), mime.to_string())].into());
        for (k, v) in headers {
            b = b.header(k, v);
        }
        if slot.provider.as_deref().is_none_or(|p| p == "supabase") {
            b = b.header("x-upsert", "false");
        }
        let req = b.body(data).map_err(|_| 0u16)?;
        let resp = self.agent.run(req).map_err(|_| 0u16)?;
        let code = resp.status().as_u16();
        if (200..300).contains(&code) { Ok(()) } else { Err(code) }
    }

    /// A picture or other file by URL (no token: attachments and avatars are public links).
    pub fn fetch_bytes(&self, url: &str, limit: u64) -> Option<Vec<u8>> {
        let url = if url.starts_with('/') { format!("{}{}", site(), url) } else { url.to_string() };
        let mut resp = self.agent.get(&url).call().ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.body_mut().with_config().limit(limit).read_to_vec().ok()
    }
}

/// A public file by URL, without an Api (sounds).
pub fn fetch_bytes(url: &str, limit: u64) -> Option<Vec<u8>> {
    let url = if url.starts_with('/') { format!("{}{}", site(), url) } else { url.to_string() };
    let mut resp = agent().get(&url).call().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.body_mut().with_config().limit(limit).read_to_vec().ok()
}

fn decode<T: DeserializeOwned>(v: Value) -> Res<T> {
    serde_json::from_value(v).map_err(|e| ApiError { status: 0, message: format!("Unexpected answer from Jace Social ({e})") })
}

fn pending_or(v: Value) -> Res<Option<SignedIn>> {
    if v.get("pending").is_some() {
        return Ok(None);
    }
    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
        return Err(ApiError { status: 400, message: e.to_string() });
    }
    decode(v).map(Some)
}

/// Percent-encode a query or path piece.
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the real API (needs the internet, so not part of the normal test run):
    /// `cargo test -- --ignored real_api`. Starts both sign-in flows and polls each once.
    #[test]
    #[ignore]
    fn real_api_sign_in_flows() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let api = Api::new();
        let start = api.start_jace().expect("POST /auth/jace");
        assert!(start.url.starts_with("https://"), "sign-in page: {}", start.url);
        assert!(api.poll_jace(&start).expect("GET /auth/jace/poll").is_none(), "nobody signed in yet: pending");
        let code = api.start_minecraft().expect("POST /auth/minecraft");
        assert!(!code.user_code.is_empty() && code.verification_uri.starts_with("https://"));
        assert!(api.poll_minecraft(&code.ticket).expect("POST /auth/minecraft/poll").is_none());
        let e = api.me().expect_err("GET /me without a session");
        assert_eq!(e.status, 401);
        println!("jace sign-in page host: {}", start.url.split('/').nth(2).unwrap_or(""));
        println!("minecraft: code {} chars at {}", code.user_code.len(), code.verification_uri);
    }

    #[test]
    fn percent_encoding() {
        assert_eq!(enc("a b/c?d=é"), "a%20b%2Fc%3Fd%3D%C3%A9");
    }
}
