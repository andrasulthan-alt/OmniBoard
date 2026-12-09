//! Emoji categories and the "recently used" list.
//!
//! Which emoji a phone can draw is checked on the Android side (`Paint.hasGlyph`);
//! older phones simply hide the newer ones.

use serde::Serialize;

#[derive(Clone, Copy, Debug)]
pub struct Category {
    pub name: &'static str,
    pub icon: &'static str,
    items: &'static str,
}

impl Category {
    pub fn items(&self) -> impl Iterator<Item = &'static str> {
        self.items.split_whitespace()
    }
}

/// Most recent first, at most this many.
pub const RECENT_MAX: usize = 32;

#[derive(Serialize)]
pub struct CategoryOut {
    pub name: &'static str,
    pub icon: &'static str,
    pub items: Vec<&'static str>,
}

pub fn categories() -> Vec<CategoryOut> {
    CATEGORIES
        .iter()
        .map(|c| CategoryOut {
            name: c.name,
            icon: c.icon,
            items: c.items().collect(),
        })
        .collect()
}

/// The recent list after picking `emoji`. In private fields (passwords) nothing
/// is remembered, so the list stays as it was.
pub fn pick(recent: &[String], emoji: &str, private: bool) -> Vec<String> {
    let mut out: Vec<String> = recent
        .iter()
        .filter(|e| !e.trim().is_empty())
        .cloned()
        .collect();
    let emoji = emoji.trim();
    if private || emoji.is_empty() || emoji.chars().count() > 16 {
        out.truncate(RECENT_MAX);
        return out;
    }
    out.retain(|e| e != emoji);
    out.insert(0, emoji.to_string());
    out.truncate(RECENT_MAX);
    out
}

pub const CATEGORIES: &[Category] = &[
    Category {
        name: "smileys",
        icon: "😀",
        items: "\
        😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😗 😚 😙 😋 😛 😜 🤪 😝 🤑 🤗 🤭 🤫 🤔 \
        🤐 🤨 😐 😑 😶 😏 😒 🙄 😬 😌 😔 😪 🤤 😴 😷 🤒 🤕 🤢 🤮 🤧 🥵 🥶 🥴 😵 🤯 🤠 🥳 😎 🤓 🧐 \
        😕 😟 🙁 😮 😯 😲 😳 🥺 😦 😧 😨 😰 😥 😢 😭 😱 😖 😣 😞 😓 😩 😫 🥱 😤 😡 😠 🤬 😈 👿 💀 \
        💩 🤡 👻 👽 🤖 😺 😸 😹 😻 😼 😽 🙀 😿 😾 🙈 🙉 🙊 👋 🤚 ✋ 🖖 👌 🤏 ✌️ 🤞 🤟 🤘 🤙 👈 \
        👉 👆 👇 ☝️ 👍 👎 ✊ 👊 🤛 🤜 👏 🙌 👐 🤲 🤝 🙏 ✍️ 💅 💪 👀 👅 👄 💋 👶 🧒 👦 👧 🧑 👨 \
        👩 🧓 👴 👵 \
        ",
    },
    Category {
        name: "nature",
        icon: "🐶",
        items: "\
        🐶 🐱 🐭 🐹 🐰 🦊 🐻 🐼 🐨 🐯 🦁 🐮 🐷 🐸 🐵 🐔 🐧 🐦 🐤 🦆 🦅 🦉 🦇 🐺 🐗 🐴 🦄 🐝 🐛 🦋 \
        🐌 🐞 🐜 🐢 🐍 🦎 🐙 🦑 🦐 🦀 🐡 🐠 🐟 🐬 🐳 🐋 🦈 🐊 🐅 🐆 🦓 🦍 🐘 🦏 🐪 🐫 🦒 🐄 🐎 🐖 \
        🐑 🐐 🦌 🐕 🐈 🐓 🦃 🦚 🦜 🕊️ 🐇 🐿️ 🦔 🐾 🌵 🎄 🌲 🌳 🌴 🌱 🌿 ☘️ 🍀 🍁 🍂 🍃 🌷 🌹 \
        🥀 🌺 🌸 🌼 🌻 🌞 🌝 🌚 🌙 ⭐ 🌟 ✨ ⚡ 🔥 🌈 ☀️ ⛅ ☁️ 🌧️ ⛈️ ❄️ ☃️ 🌊 💧 \
        ",
    },
    Category {
        name: "food",
        icon: "🍎",
        items: "\
        🍏 🍎 🍐 🍊 🍋 🍌 🍉 🍇 🍓 🍈 🍒 🍑 🥭 🍍 🥥 🥝 🍅 🍆 🥑 🥦 🥬 🥒 🌶️ 🌽 🥕 🧄 🧅 🥔 🍠 \
        🥐 🍞 🥖 🥨 🧀 🥚 🍳 🥞 🥓 🥩 🍗 🍖 🌭 🍔 🍟 🍕 🥪 🌮 🌯 🥗 🍝 🍜 🍲 🍛 🍣 🍱 🥟 🍤 🍙 🍚 \
        🍘 🍥 🍢 🍡 🍧 🍨 🍦 🥧 🧁 🍰 🎂 🍮 🍭 🍬 🍫 🍿 🍩 🍪 🥜 🍯 🥛 ☕ 🍵 🧃 🥤 🧋 🍶 🍺 🍻 🥂 \
        🍷 🍹 🧊 🥢 🍽️ 🍴 🥄 \
        ",
    },
    Category {
        name: "activity",
        icon: "⚽",
        items: "\
        ⚽ 🏀 🏈 ⚾ 🥎 🎾 🏐 🏉 🎱 🏓 🏸 🥅 🏒 🏏 ⛳ 🏹 🎣 🥊 🥋 🛹 ⛸️ 🎿 🏂 🏋️ 🤸 ⛹️ 🤺 🏌️ \
        🏇 🧘 🏄 🏊 🚴 🚵 🏆 🥇 🥈 🥉 🏅 🎖️ 🎫 🎪 🎭 🎨 🎬 🎤 🎧 🎼 🎹 🥁 🎷 🎺 🎸 🎻 🎲 🎯 🎳 \
        🎮 🧩 \
        ",
    },
    Category {
        name: "travel",
        icon: "✈️",
        items: "\
        🚗 🚕 🚙 🚌 🚎 🏎️ 🚓 🚑 🚒 🚐 🚚 🚛 🚜 🛴 🚲 🛵 🏍️ 🚨 🚃 🚄 🚅 🚂 🚆 🚇 🚉 ✈️ 🛫 🛬 \
        🚀 🛸 🚁 🛶 ⛵ 🚤 🛳️ 🚢 ⚓ ⛽ 🚧 🚦 🗺️ 🗿 🗽 🗼 🏰 🏯 🏟️ 🎡 🎢 🎠 ⛲ ⛱️ 🏖️ 🏝️ \
        🏜️ 🌋 ⛰️ 🏔️ 🗻 🏕️ ⛺ 🏠 🏡 🏢 🏬 🏥 🏦 🏨 🏪 🏫 💒 🏛️ ⛪ 🕌 🕍 🕋 🌅 🌄 🌠 🎇 🎆 \
        🌇 🌆 🏙️ 🌃 🌌 🌉 \
        ",
    },
    Category {
        name: "objects",
        icon: "💡",
        items: "\
        ⌚ 📱 💻 ⌨️ 🖥️ 🖨️ 🖱️ 💾 💿 📷 📸 📹 🎥 📞 ☎️ 📺 📻 🎙️ ⏰ ⏳ 📡 🔋 🔌 💡 🔦 🕯️ \
        💸 💵 💰 💳 💎 ⚖️ 🔧 🔨 🛠️ 🔩 ⚙️ 🧱 🔮 🔭 🔬 💊 💉 🧬 🧹 🧺 🧻 🚿 🛁 🧼 🔑 🗝️ 🚪 \
        🛋️ 🛏️ 🧸 🖼️ 🛍️ 🛒 🎁 🎈 🎀 🎊 🎉 🏮 ✉️ 📩 📧 💌 📦 📜 📄 📊 📈 📉 📅 📆 📋 📁 📂 \
        📰 📓 📒 📕 📗 📘 📙 📚 📖 🔖 🔗 📎 📐 📏 📌 📍 ✂️ 🖊️ ✒️ 🖌️ 🖍️ 📝 ✏️ 🔍 🔒 🔓 \
        ",
    },
    Category {
        name: "symbols",
        icon: "❤️",
        items: "\
        ❤️ 🧡 💛 💚 💙 💜 🖤 🤍 🤎 💔 ❣️ 💕 💞 💓 💗 💖 💘 💝 💟 ☮️ ☯️ ♈ ♉ ♊ ♋ ♌ ♍ ♎ \
        ♏ ♐ ♑ ♒ ♓ ❌ ⭕ 🛑 ⛔ 🚫 💯 💢 ♨️ ❗ ❓ ‼️ ⁉️ ⚠️ ♻️ ✅ ❎ 🌀 💤 ♿ 🅿️ 🆗 🆙 \
        🆒 🆕 🆓 🆘 0️⃣ 1️⃣ 2️⃣ 3️⃣ 4️⃣ 5️⃣ 6️⃣ 7️⃣ 8️⃣ 9️⃣ 🔟 #️⃣ *️⃣ \
        ▶️ ⏸️ ⏹️ ⏭️ ⏮️ ⏩ ⏪ 🔀 🔁 🔂 ◀️ 🔼 🔽 ➡️ ⬅️ ⬆️ ⬇️ ↗️ ↘️ ↙️ ↖️ ↕️ \
        ↔️ ↪️ ↩️ 🔄 🎵 🎶 ➕ ➖ ➗ ✖️ 💲 ™️ ©️ ®️ ✔️ ☑️ 🔘 🔴 🟠 🟡 🟢 🔵 🟣 ⚫ ⚪ \
        🟤 🔺 🔻 🔸 🔹 🔶 🔷 ⬛ ⬜ \
        ",
    },
    Category {
        name: "flags",
        icon: "🏁",
        items: "\
        🏁 🚩 🎌 🏴 🏳️ 🏳️‍🌈 🇮🇩 🇲🇾 🇸🇬 🇧🇳 🇹🇭 🇵🇭 🇻🇳 🇯🇵 🇰🇷 🇨🇳 🇮🇳 🇸🇦 🇦🇪 🇹🇷 \
        🇪🇬 🇬🇧 🇺🇸 🇨🇦 🇦🇺 🇳🇿 🇩🇪 🇫🇷 🇮🇹 🇪🇸 🇳🇱 🇧🇷 🇦🇷 🇲🇽 🇷🇺 🇿🇦 🇳🇬 \
        ",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_are_filled_and_have_no_duplicates() {
        let cats = categories();
        assert_eq!(cats.len(), 8);
        for c in &cats {
            assert!(c.items.len() >= 30, "{} has {}", c.name, c.items.len());
            let mut seen = std::collections::HashSet::new();
            for e in &c.items {
                assert!(seen.insert(*e), "{} twice in {}", e, c.name);
            }
        }
        assert!(cats.iter().any(|c| c.items.contains(&"🇮🇩")));
    }

    #[test]
    fn pick_puts_the_emoji_first_once() {
        let r = pick(&["😀".into(), "🔥".into()], "🔥", false);
        assert_eq!(r, vec!["🔥".to_string(), "😀".to_string()]);
    }

    #[test]
    fn pick_keeps_at_most_32() {
        let many: Vec<String> = CATEGORIES[0].items().take(40).map(String::from).collect();
        let r = pick(&many, "🇮🇩", false);
        assert_eq!(r.len(), RECENT_MAX);
        assert_eq!(r[0], "🇮🇩");
    }

    #[test]
    fn private_fields_remember_nothing() {
        let r = pick(&["😀".into()], "🔥", true);
        assert_eq!(r, vec!["😀".to_string()]);
    }

    #[test]
    fn junk_is_not_stored() {
        assert!(pick(&[], "", false).is_empty());
        assert!(pick(&["  ".into()], "   ", false).is_empty());
    }
}
