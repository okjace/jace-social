//! Server settings tabs from the website (server/components/ServerSettings.tsx, DiscoveryListing.tsx,
//! ServerApps.tsx): Onboarding (rules, welcome, questions that give roles), Discovery (list the server
//! in 🧭 Discover), Apps (Minecraft Server Status, Minecraft Chat Bridge) and Bots (add bots).

use crate::api::enc;
use crate::app::App;
use crate::fonts::bold;
use crate::models::ServerDetail;
use crate::theme::Theme;
use crate::ui::avatar_raw;
use crate::ui_more::ServerForm;
use crate::ui_settings::{card, primary, small};
use eframe::egui::{self, RichText, Sense, vec2};
use serde_json::{Value, json};

const DEFAULT_TAGS: &[&str] = &[
    "minecraft", "survival", "creative", "redstone", "building", "pvp", "modded", "smp", "minigames", "gaming", "community", "friends", "chill", "art", "music",
    "anime", "memes", "tech", "coding", "learning", "roleplay", "esports", "events",
];

fn app_name(id: &str) -> (&'static str, String) {
    match id {
        "minecraft-bridge" => ("🌉", "Minecraft Chat Bridge".into()),
        "minecraft-status" => ("📡", "Minecraft Server Status".into()),
        other => ("🧩", other.to_string()),
    }
}

impl App {
    /// Load `path` into the form's `extra` once per tab.
    fn tab_data(&mut self, f: &mut ServerForm, path: String) -> Option<Value> {
        if f.extra_for != path {
            f.extra_for = path.clone();
            f.extra = None;
            let (sid, p) = (f.id.clone(), path.clone());
            self.act("GET", path, None, move |app, v| {
                if let Some(crate::ui_more::Modal::Server(f)) = &mut app.modal {
                    if f.id == sid && f.extra_for == p {
                        f.extra = Some(v);
                    }
                }
            });
        }
        f.extra.clone()
    }

    pub(crate) fn onboarding_tab(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ServerForm, d: &ServerDetail) {
        let sid = f.id.clone();
        if f.onb.is_none() {
            let s = &d.server;
            let questions: Vec<Value> = s
                .onboarding
                .iter()
                .map(|q| json!({ "question": q.question, "multiple": q.multiple, "options": q.options.iter().map(|o| json!({ "label": o.label, "emoji": o.emoji, "role_ids": o.role_ids })).collect::<Vec<_>>() }))
                .collect();
            f.onb = Some(json!({ "rules": s.rules.clone().unwrap_or_default(), "welcome": s.welcome.clone().unwrap_or(json!({ "message": "", "channels": [] })), "onboarding": questions }));
        }
        let Some(o) = f.onb.as_mut() else { return };
        crate::ui_settings::h2(ui, t, "Onboarding");
        ui.label(small(t, "What new members see when they join: the rules to agree to, a few questions whose answers give them roles, and a welcome screen."));
        let text_field = |ui: &mut egui::Ui, v: &mut Value, hint: &str, rows: usize, limit: usize| {
            let mut s = v.as_str().unwrap_or("").to_string();
            let r = if rows > 1 { ui.add(egui::TextEdit::multiline(&mut s).hint_text(hint).desired_rows(rows).desired_width(f32::INFINITY).char_limit(limit)) } else { ui.add(egui::TextEdit::singleline(&mut s).hint_text(hint).desired_width(f32::INFINITY).char_limit(limit)) };
            if r.changed() {
                *v = json!(s);
            }
        };
        ui.label(bold("Rules"));
        text_field(ui, &mut o["rules"], "1. Be kind\n2. No spam", 5, 2000);
        ui.label(bold("Welcome message"));
        if !o["welcome"].is_object() {
            o["welcome"] = json!({ "message": "", "channels": [] });
        }
        text_field(ui, &mut o["welcome"]["message"], "Welcome! Start in #general.", 2, 300);
        ui.label(bold("Suggested channels"));
        let text_channels: Vec<(String, String)> = d.channels.iter().filter(|c| c.kind() != "category" && c.kind() != "voice").map(|c| (c.id.clone(), c.name.clone())).collect();
        if !o["welcome"]["channels"].is_array() {
            o["welcome"]["channels"] = json!([]);
        }
        let mut remove = None;
        let n = o["welcome"]["channels"].as_array().map_or(0, |a| a.len());
        for i in 0..n {
            let wc = &mut o["welcome"]["channels"][i];
            ui.horizontal(|ui| {
                let mut e = wc["emoji"].as_str().unwrap_or("").to_string();
                if ui.add(egui::TextEdit::singleline(&mut e).hint_text("👋").desired_width(40.0)).changed() {
                    wc["emoji"] = json!(e);
                }
                let cur = wc["id"].as_str().unwrap_or("").to_string();
                egui::ComboBox::from_id_salt(("wc", i)).selected_text(text_channels.iter().find(|c| c.0 == cur).map(|c| format!("#{}", c.1)).unwrap_or_default()).show_ui(ui, |ui| {
                    for (id, name) in &text_channels {
                        if ui.selectable_label(*id == cur, format!("#{name}")).clicked() {
                            wc["id"] = json!(id);
                        }
                    }
                });
                let mut desc = wc["description"].as_str().unwrap_or("").to_string();
                if ui.add(egui::TextEdit::singleline(&mut desc).hint_text("What it's for").char_limit(60).desired_width(200.0)).changed() {
                    wc["description"] = json!(desc);
                }
                if ui.small_button("✕").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let (Some(i), Some(a)) = (remove, o["welcome"]["channels"].as_array_mut()) {
            a.remove(i);
        }
        if n < 5 && !text_channels.is_empty() && ui.small_button("＋ Add channel").clicked() {
            if let Some(a) = o["welcome"]["channels"].as_array_mut() {
                a.push(json!({ "id": text_channels[0].0, "description": "", "emoji": "" }));
            }
        }
        ui.add_space(6.0);
        ui.label(bold("Questions"));
        let mut roles: Vec<&crate::models::Role> = d.roles.iter().filter(|r| r.is_default != Some(true)).collect();
        roles.sort_by_key(|r| -r.position);
        if !o["onboarding"].is_array() {
            o["onboarding"] = json!([]);
        }
        let nq = o["onboarding"].as_array().map_or(0, |a| a.len());
        let mut remove_q = None;
        for i in 0..nq {
            let q = &mut o["onboarding"][i];
            card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    let mut s = q["question"].as_str().unwrap_or("").to_string();
                    if ui.add(egui::TextEdit::singleline(&mut s).hint_text("What do you play?").char_limit(100).desired_width(ui.available_width() - 30.0)).changed() {
                        q["question"] = json!(s);
                    }
                    if ui.small_button("✕").clicked() {
                        remove_q = Some(i);
                    }
                });
                let mut multi = q["multiple"].as_bool() == Some(true);
                if ui.checkbox(&mut multi, "People can pick more than one").changed() {
                    q["multiple"] = json!(multi);
                }
                if !q["options"].is_array() {
                    q["options"] = json!([]);
                }
                let no = q["options"].as_array().map_or(0, |a| a.len());
                let mut remove_o = None;
                for k in 0..no {
                    let op = &mut q["options"][k];
                    ui.horizontal(|ui| {
                        let mut e = op["emoji"].as_str().unwrap_or("").to_string();
                        if ui.add(egui::TextEdit::singleline(&mut e).hint_text("⛏").desired_width(40.0)).changed() {
                            op["emoji"] = json!(e);
                        }
                        let mut l = op["label"].as_str().unwrap_or("").to_string();
                        if ui.add(egui::TextEdit::singleline(&mut l).hint_text("Answer").char_limit(50).desired_width(160.0)).changed() {
                            op["label"] = json!(l);
                        }
                        let picked: Vec<String> = op["role_ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
                        let shown = if picked.is_empty() { "No roles".to_string() } else { roles.iter().filter(|r| picked.contains(&r.id)).map(|r| r.name.clone()).collect::<Vec<_>>().join(", ") };
                        egui::ComboBox::from_id_salt(("opt-roles", i, k)).selected_text(crate::ui::short(&shown, 22)).show_ui(ui, |ui| {
                            for r in &roles {
                                let mut on = picked.contains(&r.id);
                                if ui.checkbox(&mut on, &r.name).changed() {
                                    let mut list = picked.clone();
                                    if on { list.push(r.id.clone()) } else { list.retain(|x| *x != r.id) }
                                    op["role_ids"] = json!(list);
                                }
                            }
                        });
                        if ui.small_button("✕").clicked() {
                            remove_o = Some(k);
                        }
                    });
                }
                if let (Some(k), Some(a)) = (remove_o, q["options"].as_array_mut()) {
                    a.remove(k);
                }
                if no < 10 && ui.small_button("＋ Add answer").clicked() {
                    if let Some(a) = q["options"].as_array_mut() {
                        a.push(json!({ "label": "", "emoji": null, "role_ids": [] }));
                    }
                }
            });
        }
        if let (Some(i), Some(a)) = (remove_q, o["onboarding"].as_array_mut()) {
            a.remove(i);
        }
        if nq < 5 && ui.small_button("＋ Add question").clicked() {
            if let Some(a) = o["onboarding"].as_array_mut() {
                a.push(json!({ "question": "", "multiple": false, "options": [{ "label": "", "emoji": null, "role_ids": [] }] }));
            }
        }
        ui.add_space(8.0);
        if ui.add(primary(t, "Save onboarding")).clicked() {
            let mut questions: Vec<Value> = o["onboarding"].as_array().cloned().unwrap_or_default().into_iter().filter(|q| !q["question"].as_str().unwrap_or("").trim().is_empty()).collect();
            for q in &mut questions {
                if let Some(a) = q["options"].as_array_mut() {
                    a.retain(|op| !op["label"].as_str().unwrap_or("").trim().is_empty());
                }
            }
            let body = json!({ "rules": o["rules"], "welcome": o["welcome"], "onboarding": questions });
            let s = sid.clone();
            self.act("PATCH", format!("/servers/{}", enc(&sid)), Some(body), move |app, _| {
                app.server_changed(&s);
                app.toast("Saved");
            });
        }
    }

    pub(crate) fn discovery_tab(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ServerForm, d: &ServerDetail) {
        let sid = f.id.clone();
        crate::ui_settings::h2(ui, t, "Discovery");
        ui.label(RichText::new(format!("Let anyone find and join {} from 🧭 Discover.", d.server.name)).color(t.muted));
        let Some(v) = self.tab_data(f, format!("/servers/{}/discovery", enc(&sid))) else {
            ui.spinner();
            return;
        };
        let l = &v["listing"];
        if l["official"].as_bool() == Some(true) {
            ui.label(RichText::new("This is the official Jace Social server: it's always in Discovery, Verified and Featured.").color(t.muted));
            return;
        }
        if f.listing.is_none() {
            let tags: Vec<String> = l["discovery_tags"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            f.listing = Some((l["discovery_summary"].as_str().unwrap_or("").to_string(), tags));
        }
        let status = l["discovery"].as_str().unwrap_or("off").to_string();
        ui.add_space(4.0);
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                let c = match status.as_str() {
                    "listed" => egui::Color32::from_rgb(0x3d, 0xdc, 0x84),
                    "removed" => t.red,
                    _ => t.muted,
                };
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, c);
                ui.label(bold(match status.as_str() {
                    "listed" => "In Discovery",
                    "removed" => "Removed from Discovery by Jace staff",
                    _ => "Not in Discovery",
                }));
                if l["verified"].as_bool() == Some(true) {
                    ui.label(RichText::new("✓ Verified").color(t.accent));
                }
                if l["featured"].as_bool() == Some(true) {
                    ui.label("⭐ Featured");
                }
            });
        });
        if status == "removed" {
            return;
        }
        let Some((summary, tags)) = f.listing.as_mut() else { return };
        ui.label(bold("Summary - what people see in Discovery"));
        ui.add(egui::TextEdit::multiline(summary).hint_text("A friendly survival SMP with weekly events…").desired_rows(3).desired_width(f32::INFINITY).char_limit(200));
        ui.label(small(t, format!("{}/200", summary.chars().count())));
        ui.label(bold("Tags (up to 5)"));
        ui.horizontal_wrapped(|ui| {
            for tag in DEFAULT_TAGS {
                let on = tags.iter().any(|x| x == tag);
                if ui.selectable_label(on, format!("#{tag}")).clicked() {
                    if on {
                        tags.retain(|x| x != tag);
                    } else if tags.len() < 5 {
                        tags.push(tag.to_string());
                    }
                }
            }
        });
        ui.label(small(t, "When you turn it on, Jace's auto moderation checks the name, summary and description. If they pass, it's listed straight away. Jace staff can give it a Verified badge, feature it, or remove it."));
        let body = |on: bool| json!({ "on": on, "summary": summary.clone(), "tags": tags.clone() });
        let mut send: Option<Value> = None;
        ui.horizontal(|ui| {
            if ui.add(primary(t, if status == "listed" { "Save" } else { "Show in Discovery" })).clicked() {
                send = Some(body(true));
            }
            if status == "listed" && ui.button("Take out of Discovery").clicked() {
                send = Some(body(false));
            }
        });
        if let Some(b) = send {
            self.act("POST", format!("/servers/{}/discovery", enc(&sid)), Some(b), |app, v| {
                app.toast(if v["discovery"].as_str() == Some("listed") { "It's in Discovery - anyone can find it now" } else { "It's no longer in Discovery" });
                if let Some(crate::ui_more::Modal::Server(f)) = &mut app.modal {
                    f.extra_for.clear();
                }
            });
        }
    }

    pub(crate) fn apps_tab(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ServerForm, d: &ServerDetail) {
        let sid = f.id.clone();
        crate::ui_settings::h2(ui, t, "Apps");
        ui.horizontal(|ui| {
            ui.label(RichText::new("Add apps from 🧭 Discover → Apps, then set them up here.").color(t.muted));
            if ui.link("Open Discover").clicked() {
                self.modal = None;
                self.go_page(crate::app::Page::Discover("apps".into()));
            }
        });
        let Some(v) = self.tab_data(f, format!("/servers/{}/apps", enc(&sid))) else {
            ui.spinner();
            return;
        };
        let apps = v["apps"].as_array().cloned().unwrap_or_default();
        if apps.is_empty() {
            ui.label(RichText::new("No apps yet.").color(t.muted));
        }
        let text: Vec<(String, String)> = d.channels.iter().filter(|c| matches!(c.kind(), "text" | "announcement")).map(|c| (c.id.clone(), c.name.clone())).collect();
        let reload = |app: &mut App| {
            if let Some(crate::ui_more::Modal::Server(f)) = &mut app.modal {
                f.extra_for.clear();
            }
        };
        for a in apps {
            let id = a["app"].as_str().unwrap_or("").to_string();
            let (icon, name) = app_name(&id);
            card(ui, t, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).size(26.0));
                    ui.vertical(|ui| {
                        ui.label(bold(&name));
                        ui.label(small(t, format!("Added {}", crate::ui_chat::time_label(a["created_at"].as_str().unwrap_or(""), false))));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(crate::ui_settings::danger(t, "Remove")).clicked() {
                            let path = format!("/servers/{}/apps?app={}", enc(&sid), enc(&id));
                            self.ask(&format!("Remove {name} from this server?"), "Its setup is deleted too.", "Remove", move |app| {
                                app.act("DELETE", path, None, move |app, _| reload(app));
                            });
                        }
                    });
                });
                let cfg = a["config"].clone();
                let key = format!("{id}:channel");
                let cur_channel = f.app_cfg.entry(key.clone()).or_insert_with(|| cfg["channel_id"].as_str().unwrap_or("").to_string()).clone();
                if id == "minecraft-status" {
                    let addr = f.app_cfg.entry(format!("{id}:address")).or_insert_with(|| cfg["address"].as_str().unwrap_or("").to_string());
                    ui.label(bold("Minecraft server address"));
                    ui.add(egui::TextEdit::singleline(addr).hint_text("play.example.net").char_limit(100).desired_width(f32::INFINITY));
                    let address = addr.trim().to_string();
                    ui.label(bold("Show it in"));
                    let mut picked = cur_channel.clone();
                    egui::ComboBox::from_id_salt("status-ch").selected_text(text.iter().find(|c| c.0 == picked).map(|c| format!("#{}", c.1)).unwrap_or_else(|| "Every text channel".into())).show_ui(ui, |ui| {
                        ui.selectable_value(&mut picked, String::new(), "Every text channel");
                        for (cid, cname) in &text {
                            ui.selectable_value(&mut picked, cid.clone(), format!("#{cname}"));
                        }
                    });
                    f.app_cfg.insert(key.clone(), picked.clone());
                    if ui.add(primary(t, "Save")).clicked() {
                        let body = json!({ "app": id, "config": { "address": address, "channel_id": if picked.is_empty() { Value::Null } else { json!(picked) } } });
                        self.act("POST", format!("/servers/{}/apps", enc(&sid)), Some(body), move |app, _| {
                            app.toast("Saved");
                            reload(app);
                        });
                    }
                } else if id == "minecraft-bridge" {
                    ui.label(bold("Bridge channel - Minecraft chat shows up here, and messages here go to Minecraft"));
                    let mut picked = cur_channel.clone();
                    egui::ComboBox::from_id_salt("bridge-ch").selected_text(text.iter().find(|c| c.0 == picked).map(|c| format!("#{}", c.1)).unwrap_or_else(|| "Pick a channel…".into())).show_ui(ui, |ui| {
                        for (cid, cname) in &text {
                            ui.selectable_value(&mut picked, cid.clone(), format!("#{cname}"));
                        }
                    });
                    if picked != cur_channel {
                        f.app_cfg.insert(key.clone(), picked.clone());
                        let mut config = cfg.clone();
                        config["channel_id"] = json!(picked);
                        self.act("POST", format!("/servers/{}/apps", enc(&sid)), Some(json!({ "app": id, "config": config })), |app, _| app.toast("Saved"));
                    }
                    ui.label(small(t, "Connect a Minecraft world: in Minecraft with the Jace Social mod, open Host world → Chat bridge and pick this server - chat in the world you host goes to the channel and back. For a server you run, give its bridge plugin this server's bridge key."));
                    ui.horizontal_wrapped(|ui| {
                        let has_key = cfg["has_key"].as_bool() == Some(true);
                        if ui.button(if has_key { "New bridge key" } else { "Make a bridge key" }).clicked() {
                            let s = sid.clone();
                            let make = move |app: &mut App| {
                                app.act("POST", format!("/servers/{}/apps/bridge-key", enc(&s)), Some(json!({})), |app, v| {
                                    if let Some(crate::ui_more::Modal::Server(f)) = &mut app.modal {
                                        f.bridge_key = v["key"].as_str().map(str::to_string);
                                    }
                                });
                            };
                            if has_key {
                                self.ask("Make a new bridge key?", "The old one stops working.", "New key", make);
                            } else {
                                make(self);
                            }
                        }
                        if let Some(k) = f.bridge_key.clone() {
                            if ui.add(egui::Button::new(RichText::new(&k).monospace())).on_hover_text("Click to copy").clicked() {
                                ui.ctx().copy_text(k);
                                self.toast("Copied");
                            }
                            ui.label(small(t, "Copy it now - it isn't shown again."));
                        }
                    });
                }
            });
            ui.add_space(6.0);
        }
    }

    pub(crate) fn bots_tab(&mut self, ui: &mut egui::Ui, t: &Theme, f: &mut ServerForm, d: &ServerDetail) {
        let sid = f.id.clone();
        crate::ui_settings::h2(ui, t, "Bots");
        ui.label(small(t, "Bots join as members. Give them roles to let them do more (like giving roles or deleting messages)."));
        let q = f.q.trim().to_string();
        let data = self.tab_data(f, format!("/bots/directory?q={}", enc(&q)));
        if f.mine_bots.is_none() {
            f.mine_bots = Some(vec![]);
            let s = sid.clone();
            self.act("GET", "/bots", None, move |app, v| {
                if let Some(crate::ui_more::Modal::Server(f)) = &mut app.modal {
                    if f.id == s {
                        f.mine_bots = Some(v["bots"].as_array().cloned().unwrap_or_default());
                    }
                }
            });
        }
        let in_server: std::collections::HashSet<String> = d.members.iter().map(|m| m.uuid.clone()).collect();
        let row = |app: &mut App, ui: &mut egui::Ui, b: &Value| {
            let uuid = b["uuid"].as_str().unwrap_or("").to_string();
            let name = b["name"].as_str().unwrap_or("").to_string();
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                avatar_raw(ui, &mut app.images, t, r, &name, b["avatar_url"].as_str(), &uuid, None);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(bold(&name));
                        crate::ui::bot_tag(ui, t, b["official"].as_bool() == Some(true));
                    });
                    if let Some(bio) = b["bio"].as_str() {
                        ui.label(small(t, crate::ui::short(bio, 80)));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if in_server.contains(&uuid) {
                        ui.label(small(t, "Added"));
                    } else if ui.add(primary(t, "Add")).clicked() {
                        let s = sid.clone();
                        app.act("POST", format!("/servers/{}/bots", enc(&sid)), Some(json!({ "bot": uuid })), move |app, _| {
                            app.server_changed(&s);
                            app.toast("Added");
                        });
                    }
                });
            });
        };
        let mine = f.mine_bots.clone().unwrap_or_default();
        if !mine.is_empty() {
            crate::ui::section_label(ui, t, "Your bots");
            for b in &mine {
                row(self, ui, b);
            }
        }
        crate::ui::section_label(ui, t, "Find bots");
        ui.add(egui::TextEdit::singleline(&mut f.q).hint_text("Search public bots").desired_width(f32::INFINITY));
        match data {
            None => {
                ui.spinner();
            }
            Some(v) => {
                for b in v["bots"].as_array().cloned().unwrap_or_default() {
                    row(self, ui, &b);
                }
            }
        }
    }

    /// Save the server's roles, channels, rules and onboarding to a file (no members or messages).
    pub(crate) fn export_server(&mut self, sid: &str, name: &str) {
        let clean: String = name.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_').collect();
        let file = format!("{}.jaceserver.json", if clean.trim().is_empty() { "server" } else { clean.trim() });
        self.act("GET", format!("/servers/{}/export", enc(sid)), None, move |app, v| {
            let Some(path) = rfd::FileDialog::new().set_file_name(&file).add_filter("Jace server file", &["json"]).save_file() else { return };
            match std::fs::write(&path, serde_json::to_vec_pretty(&v).unwrap_or_default()) {
                Ok(()) => app.toast("Saved the server file"),
                Err(e) => app.toast(&format!("Couldn't save it: {e}")),
            }
        });
    }
}
