//! A small emoji picker for reactions and the message box, recently used first
//! (server/components/EmojiPicker.tsx). Recent ones are kept on this computer.

use crate::theme::{Theme, alpha};
use eframe::egui::{self, RichText};

pub const GROUPS: &[(&str, &str)] = &[
    ("Smileys", "😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😋 😛 😜 🤪 😝 🤑 🤗 🤭 🤫 🤔 🤐 🤨 😐 😑 😶 😏 😒 🙄 😬 😌 😔 😪 🤤 😴 😷 🤒 🤕 🤢 🤮 🥵 🥶 🥴 😵 🤯 🤠 🥳 😎 🤓 🧐 😕 😟 🙁 😮 😯 😲 😳 🥺 😦 😧 😨 😰 😥 😢 😭 😱 😖 😣 😞 😓 😩 😫 🥱 😤 😡 😠 🤬 😈 👿 💀 ☠️ 💩 🤡 👻 👽 🤖"),
    ("People", "👋 🤚 ✋ 🖖 👌 🤌 🤏 ✌️ 🤞 🤟 🤘 🤙 👈 👉 👆 👇 ☝️ 👍 👎 ✊ 👊 🤛 🤜 👏 🙌 👐 🤲 🤝 🙏 ✍️ 💪 🦾 🧠 👀 👁️ 👅 👄 🫶 🙋 🤷 🤦 🙇 💁 🙆 🙅"),
    ("Hearts", "❤️ 🧡 💛 💚 💙 💜 🖤 🤍 🤎 💔 ❣️ 💕 💞 💓 💗 💖 💘 💝 💯 💢 💥 💫 💦 💨 🕳️ 💬 💭 💤"),
    ("Nature", "🐶 🐱 🐭 🐹 🐰 🦊 🐻 🐼 🐨 🐯 🦁 🐮 🐷 🐸 🐵 🐔 🐧 🐦 🐤 🦆 🦅 🦉 🐺 🐗 🐴 🦄 🐝 🐛 🦋 🐌 🐞 🐢 🐍 🦎 🐙 🦑 🦀 🐠 🐟 🐬 🐳 🦈 🐊 🌵 🌲 🌳 🌴 🌱 🌿 🍀 🍁 🍂 🍃 🌸 🌺 🌻 🌹 🌷 🌍 🌙 ⭐ 🌟 ✨ ⚡ 🔥 🌈 ☀️ ⛅ ☁️ 🌧️ ⛈️ ❄️ ☃️ 💧 🌊"),
    ("Food", "🍏 🍎 🍐 🍊 🍋 🍌 🍉 🍇 🍓 🫐 🍒 🍑 🥭 🍍 🥥 🥝 🍅 🥑 🥦 🥕 🌽 🌶️ 🥔 🍞 🥐 🧀 🥚 🍳 🥓 🍔 🍟 🍕 🌭 🥪 🌮 🌯 🍝 🍜 🍣 🍱 🍩 🍪 🎂 🍰 🧁 🍫 🍬 🍭 🍿 ☕ 🍵 🧃 🥤 🍺 🍻 🥂 🍷"),
    ("Activities", "⚽ 🏀 🏈 ⚾ 🎾 🏐 🎱 🏓 🏸 🥅 ⛳ 🏹 🎣 🥊 🛹 ⛸️ 🎿 🏆 🥇 🥈 🥉 🏅 🎮 🕹️ 🎲 ♟️ 🎯 🎳 🧩 🎨 🎬 🎤 🎧 🎼 🎹 🥁 🎸 🎺 🎻 🎉 🎊 🎈 🎁 🎀"),
    ("Things", "⛏️ ⚔️ 🗡️ 🛡️ 🏹 🪓 🔨 🧱 🪵 💎 🧭 🗺️ 🏰 🏠 🏡 🏕️ ⛺ 🚀 🛸 ✈️ 🚗 🚲 ⛵ ⌚ 📱 💻 ⌨️ 🖥️ 🖱️ 💾 📷 🎥 📺 📻 🔋 🔌 💡 🔦 🕯️ 📚 📖 📝 ✏️ 📌 📎 🔑 🔒 🔓 🔔 🔕 📣 💰 💵 🎟️ 🧪 🧲 ⚙️ 🔧 🪛 🧰"),
    ("Symbols", "✅ ☑️ ✔️ ❌ ❎ ➕ ➖ ➗ ✖️ ❓ ❔ ❕ ❗ ‼️ ⁉️ ⚠️ 🚫 ⛔ 🔞 ♻️ 🔴 🟠 🟡 🟢 🔵 🟣 ⚫ ⚪ 🟥 🟧 🟨 🟩 🟦 🟪 ⬛ ⬜ ▶️ ⏸️ ⏹️ ⏺️ ⏭️ ⏮️ 🔁 🔀 🆗 🆕 🆒 🆓 🆙 🔝 🔜 1️⃣ 2️⃣ 3️⃣ 4️⃣ 5️⃣ 6️⃣ 7️⃣ 8️⃣ 9️⃣ 🔟 👑 🎯 📊"),
];

/// The picker's contents (inside a popup). Returns the emoji picked, if one was.
pub fn picker(ui: &mut egui::Ui, t: &Theme, recent: &[String], tab: &mut usize) -> Option<String> {
    let mut picked = None;
    ui.set_width(300.0);
    let has_recent = !recent.is_empty();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let names: Vec<&str> = if has_recent { std::iter::once("Recent").chain(GROUPS.iter().map(|g| g.0)).collect() } else { GROUPS.iter().map(|g| g.0).collect() };
        let icons = ["🕘", "😀", "👋", "❤️", "🐶", "🍕", "⚽", "⛏️", "✅"];
        for (i, name) in names.iter().enumerate() {
            let icon = if has_recent { icons[i] } else { icons[i + 1] };
            let on = *tab == i;
            let b = egui::Button::new(RichText::new(icon).size(16.0)).fill(if on { alpha(t.accent, 0.2) } else { egui::Color32::TRANSPARENT }).frame(on);
            if ui.add(b).on_hover_text(*name).clicked() {
                *tab = i;
            }
        }
    });
    ui.separator();
    let list: Vec<String> = if has_recent && *tab == 0 {
        recent.to_vec()
    } else {
        let g = if has_recent { tab.saturating_sub(1) } else { *tab };
        GROUPS.get(g).map(|x| x.1.split(' ').map(str::to_string).collect()).unwrap_or_default()
    };
    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
            for e in list {
                if ui.add(egui::Button::new(RichText::new(&e).size(20.0)).frame(false).min_size(egui::vec2(32.0, 32.0))).clicked() {
                    picked = Some(e.clone());
                }
            }
        });
    });
    picked
}

/// Put `e` first in the recent list (24 at most).
pub fn remember(recent: &mut Vec<String>, e: &str) {
    recent.retain(|x| x != e);
    recent.insert(0, e.to_string());
    recent.truncate(24);
}
