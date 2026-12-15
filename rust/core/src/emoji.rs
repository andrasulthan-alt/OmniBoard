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

/// Most search results returned at once.
pub const SEARCH_MAX: usize = 120;

/// Lowercase letters and digits only, everything else becomes a space.
fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à'..='å' => 'a',
            'è'..='ë' => 'e',
            'ì'..='ï' => 'i',
            'ò'..='ö' => 'o',
            'ù'..='ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

/// How well one search word matches an emoji's words (0 = not at all).
fn score_token(token: &str, words: &str) -> u32 {
    let mut best = 0;
    for (i, phrase) in words.split('|').enumerate() {
        // The first two phrases are the emoji's names (English, Indonesian).
        let name = i < 2;
        for term in phrase.split(' ') {
            let s = if term == token {
                6
            } else if term.starts_with(token) {
                4
            } else if token.len() >= 3 && term.contains(token) {
                1
            } else {
                0
            };
            if s > 0 {
                best = best.max(s + if name { 2 } else { 0 });
            }
        }
    }
    best
}

/// Emoji whose English or Indonesian words match `query` ("cat", "kucing",
/// "bendera indo"...), best matches first. Every word of the query must match.
pub fn search(query: &str) -> Vec<&'static str> {
    let q = fold(query);
    let tokens: Vec<&str> = q.split(' ').filter(|t| !t.is_empty()).collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u32, usize, &'static str)> = Vec::new();
    for (order, (emoji, words)) in crate::emoji_words::WORDS.iter().enumerate() {
        let mut total = 0;
        for t in &tokens {
            let s = score_token(t, words);
            if s == 0 {
                total = 0;
                break;
            }
            total += s;
        }
        if total > 0 {
            hits.push((total, order, emoji));
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().take(SEARCH_MAX).map(|h| h.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emoji_has_search_words() {
        let words: std::collections::HashSet<&str> =
            crate::emoji_words::WORDS.iter().map(|w| w.0).collect();
        for c in CATEGORIES {
            for e in c.items() {
                assert!(words.contains(e), "{e} has no search words");
            }
        }
    }

    #[test]
    fn search_in_english_and_indonesian() {
        assert_eq!(search("cat face").first(), Some(&"🐱"));
        assert!(search("kucing").contains(&"🐱"));
        assert!(
            search("Kucing ").contains(&"🐱"),
            "case and spaces do not matter"
        );
        assert_eq!(search("bendera indonesia").first(), Some(&"🇮🇩"));
        assert!(search("indo").contains(&"🇮🇩"), "word starts work");
        assert!(search("pizza").contains(&"🍕"));
        assert!(search("senyum").contains(&"😀"));
        assert!(search("love").contains(&"❤️"));
    }

    #[test]
    fn search_ranks_names_first() {
        let r = search("fire");
        assert_eq!(r.first(), Some(&"🔥"));
        let r = search("api");
        assert!(r.iter().take(3).any(|e| *e == "🔥"), "{r:?}");
    }

    #[test]
    fn search_needs_every_word_and_ignores_junk() {
        assert!(search("").is_empty());
        assert!(search("   ").is_empty());
        assert!(search("!!!").is_empty());
        assert!(search("zzzqqq").is_empty());
        assert!(search("cat zzzqqq").is_empty());
        assert!(search("a").len() <= SEARCH_MAX);
    }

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
