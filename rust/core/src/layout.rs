//! Key pages and where every key sits on the screen.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    Letters,
    Symbols,
    /// Second symbols page (= [ ] { } < > and friends).
    More,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Text,
    Shift,
    Delete,
    Enter,
    Space,
    /// Opens the first symbols page.
    Symbols,
    /// Opens the second symbols page.
    More,
    /// Back to letters.
    Letters,
    Emoji,
}

/// How a key is painted: plain key, darker function key, or the red accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Key,
    Special,
    Accent,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Key {
    pub kind: Kind,
    /// Text typed by a text key (lower case), or the label of a page key.
    pub text: String,
    /// Typed when the key is held down.
    pub long_press: Option<String>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(skip)]
    pub weight: f32,
}

impl Key {
    fn new(kind: Kind, text: &str, weight: f32, long_press: Option<&str>) -> Self {
        Key {
            kind,
            text: text.to_string(),
            long_press: long_press.map(str::to_string),
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            weight,
        }
    }

    pub fn repeats(&self) -> bool {
        self.kind == Kind::Delete
    }

    /// Space and enter are drawn as pills.
    pub fn pill(&self) -> bool {
        matches!(self.kind, Kind::Space | Kind::Enter)
    }

    pub fn style(&self) -> Style {
        match self.kind {
            Kind::Enter => Style::Accent,
            Kind::Text | Kind::Space => Style::Key,
            _ => Style::Special,
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    /// Squared distance from a point to the key (0 inside it).
    fn distance2(&self, x: f32, y: f32) -> f32 {
        let dx = if x < self.x {
            self.x - x
        } else if x > self.x + self.w {
            x - (self.x + self.w)
        } else {
            0.0
        };
        let dy = if y < self.y {
            self.y - y
        } else if y > self.y + self.h {
            y - (self.y + self.h)
        } else {
            0.0
        };
        dx * dx + dy * dy
    }
}

/// One key per character. A space in `longs` means "no long-press" for that key.
fn row(chars: &str, longs: Option<&str>) -> Vec<Key> {
    let longs: Vec<char> = longs.map(|l| l.chars().collect()).unwrap_or_default();
    chars
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let long = longs.get(i).filter(|l| **l != ' ').map(|l| l.to_string());
            let mut k = Key::new(Kind::Text, &c.to_string(), 1.0, None);
            k.long_press = long;
            k
        })
        .collect()
}

fn delete() -> Key {
    Key::new(Kind::Delete, "del", 1.5, None)
}

fn bottom(page_key: Key) -> Vec<Key> {
    vec![
        page_key,
        Key::new(Kind::Emoji, "emoji", 1.0, None),
        Key::new(Kind::Text, ",", 1.0, None),
        Key::new(Kind::Space, " ", 4.0, None),
        Key::new(Kind::Text, ".", 1.0, Some("?")),
        Key::new(Kind::Enter, "enter", 1.5, None),
    ]
}

/// The keys of a page, without positions.
pub fn page(page: Page) -> Vec<Vec<Key>> {
    match page {
        Page::Letters => vec![
            row("qwertyuiop", Some("1234567890")),
            row("asdfghjkl", Some("@#$%&-+()")),
            [Key::new(Kind::Shift, "shift", 1.5, None)]
                .into_iter()
                .chain(row("zxcvbnm", Some("*\"':;!?")))
                .chain([delete()])
                .collect(),
            bottom(Key::new(Kind::Symbols, "?123", 1.5, None)),
        ],
        // Hold + for =, hold - for _.
        Page::Symbols => vec![
            row("1234567890", None),
            row("@#$%&-+()/", Some("     _=   ")),
            [Key::new(Kind::More, "=\\<", 1.5, None)]
                .into_iter()
                .chain(row("*\"':;!?", None))
                .chain([delete()])
                .collect(),
            bottom(Key::new(Kind::Letters, "abc", 1.5, None)),
        ],
        Page::More => vec![
            row("~`|•√π÷×{}", None),
            row("£€¥^°=_[]\\", None),
            [Key::new(Kind::Symbols, "?123", 1.5, None)]
                .into_iter()
                .chain(row("<>©®™✓§", None))
                .chain([delete()])
                .collect(),
            bottom(Key::new(Kind::Letters, "abc", 1.5, None)),
        ],
    }
}

/// Screen size and density the keyboard is laid out for, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Metrics {
    pub width: f32,
    pub density: f32,
    #[serde(default)]
    pub landscape: bool,
    /// Space kept free under the keys for the navigation bar or gesture line.
    #[serde(default)]
    pub bottom_inset: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Metrics {
            width: 1080.0,
            density: 2.75,
            landscape: false,
            bottom_inset: 0.0,
        }
    }
}

impl Metrics {
    pub fn dp(&self, v: f32) -> f32 {
        v * self.density
    }

    /// Lower rows in landscape so the keyboard leaves room for the text.
    pub fn row_height(&self) -> f32 {
        self.dp(if self.landscape { 40.0 } else { 54.0 })
    }

    pub fn gap(&self) -> f32 {
        self.dp(if self.landscape { 4.0 } else { 5.0 })
    }

    fn sane(self) -> Self {
        Metrics {
            width: if self.width.is_finite() && self.width > 1.0 {
                self.width
            } else {
                1080.0
            },
            density: if self.density.is_finite() && self.density > 0.1 {
                self.density
            } else {
                1.0
            },
            landscape: self.landscape,
            bottom_inset: if self.bottom_inset.is_finite() && self.bottom_inset > 0.0 {
                self.bottom_inset
            } else {
                0.0
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub keys: Vec<Key>,
    /// Full height of the keyboard view, including the bottom inset.
    pub height: f32,
    pub metrics: Metrics,
}

impl Layout {
    pub fn new(p: Page, metrics: Metrics) -> Self {
        let m = metrics.sane();
        let rows = page(p);
        let unit = m.width / 10.0;
        let row_h = m.row_height();
        let gap = m.gap();
        let mut keys = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let total: f32 = row.iter().map(|k| k.weight).sum();
            let mut x = (m.width - total * unit) / 2.0;
            let top = gap / 2.0 + r as f32 * row_h;
            for k in row {
                let w = k.weight * unit;
                let mut k = k.clone();
                k.x = x + gap / 2.0;
                k.y = top + gap / 2.0;
                k.w = w - gap;
                k.h = row_h - gap;
                keys.push(k);
                x += w;
            }
        }
        Layout {
            keys,
            height: rows.len() as f32 * row_h + gap + m.bottom_inset,
            metrics: m,
        }
    }

    /// The key under a finger, or the nearest one (so the gaps never swallow a tap).
    /// Touches below the keys (bottom inset) or above them still find a key, but
    /// touches outside the view on the sides are clamped by distance as well.
    pub fn key_at(&self, x: f32, y: f32) -> Option<usize> {
        if let Some(i) = self.keys.iter().position(|k| k.contains(x, y)) {
            return Some(i);
        }
        self.keys
            .iter()
            .enumerate()
            .map(|(i, k)| (i, k.distance2(x, y)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub fn find(&self, kind: Kind) -> Option<usize> {
        self.keys.iter().position(|k| k.kind == kind)
    }

    pub fn find_text(&self, text: &str) -> Option<usize> {
        self.keys
            .iter()
            .position(|k| k.kind == Kind::Text && k.text == text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> Metrics {
        Metrics {
            width: 1080.0,
            density: 2.75,
            landscape: false,
            bottom_inset: 0.0,
        }
    }

    #[test]
    fn rows_fill_the_width() {
        for p in [Page::Letters, Page::Symbols, Page::More] {
            for row in page(p) {
                let total: f32 = row.iter().map(|k| k.weight).sum();
                assert!(total <= 10.0 + 1e-4, "{p:?} row is {total} units wide");
            }
        }
    }

    #[test]
    fn every_page_has_the_bottom_row_and_delete() {
        for p in [Page::Letters, Page::Symbols, Page::More] {
            let l = Layout::new(p, m());
            for kind in [Kind::Space, Kind::Enter, Kind::Emoji, Kind::Delete] {
                assert!(l.find(kind).is_some(), "{p:?} lacks {kind:?}");
            }
        }
    }

    #[test]
    fn equals_sign_is_on_the_second_symbols_page() {
        let more = Layout::new(Page::More, m());
        assert!(more.find_text("=").is_some());
        assert!(more.find_text("\\").is_some());
        let sym = Layout::new(Page::Symbols, m());
        assert!(sym.find(Kind::More).is_some());
        let plus = &sym.keys[sym.find_text("+").unwrap()];
        assert_eq!(plus.long_press.as_deref(), Some("="));
        let minus = &sym.keys[sym.find_text("-").unwrap()];
        assert_eq!(minus.long_press.as_deref(), Some("_"));
        let slash = &sym.keys[sym.find_text("/").unwrap()];
        assert_eq!(slash.long_press, None);
    }

    #[test]
    fn letters_have_number_hints() {
        let l = Layout::new(Page::Letters, m());
        assert_eq!(
            l.keys[l.find_text("q").unwrap()].long_press.as_deref(),
            Some("1")
        );
        assert_eq!(
            l.keys[l.find_text("p").unwrap()].long_press.as_deref(),
            Some("0")
        );
        assert_eq!(
            l.keys[l.find_text("m").unwrap()].long_press.as_deref(),
            Some("?")
        );
    }

    #[test]
    fn keys_do_not_overlap_and_stay_on_screen() {
        for p in [Page::Letters, Page::Symbols, Page::More] {
            let l = Layout::new(p, m());
            for (i, a) in l.keys.iter().enumerate() {
                assert!(a.x >= 0.0 && a.x + a.w <= 1080.0 + 0.01, "{p:?} {i}");
                assert!(a.w > 0.0 && a.h > 0.0);
                for b in l.keys.iter().skip(i + 1) {
                    let apart = a.x + a.w <= b.x + 0.01
                        || b.x + b.w <= a.x + 0.01
                        || a.y + a.h <= b.y + 0.01
                        || b.y + b.h <= a.y + 0.01;
                    assert!(apart, "{p:?}: {} overlaps {}", a.text, b.text);
                }
            }
        }
    }

    #[test]
    fn taps_in_gaps_hit_the_nearest_key() {
        let l = Layout::new(Page::Letters, m());
        let q = &l.keys[l.find_text("q").unwrap()];
        let w = &l.keys[l.find_text("w").unwrap()];
        // In the gap between q and w, a bit closer to q.
        let x = q.x + q.w + (w.x - (q.x + q.w)) * 0.25;
        assert_eq!(l.key_at(x, q.y + 5.0), l.find_text("q"));
        // Below the bottom row (navigation bar area).
        let space = l.find(Kind::Space).unwrap();
        let s = &l.keys[space];
        assert_eq!(l.key_at(s.x + s.w / 2.0, s.y + s.h + 40.0), Some(space));
    }

    #[test]
    fn landscape_is_lower() {
        let p = Layout::new(Page::Letters, m());
        let l = Layout::new(
            Page::Letters,
            Metrics {
                width: 2340.0,
                landscape: true,
                ..m()
            },
        );
        assert!(l.height < p.height);
    }

    #[test]
    fn bottom_inset_adds_height() {
        let a = Layout::new(Page::Letters, m());
        let b = Layout::new(
            Page::Letters,
            Metrics {
                bottom_inset: 66.0,
                ..m()
            },
        );
        assert!((b.height - a.height - 66.0).abs() < 0.01);
    }

    #[test]
    fn bad_metrics_do_not_break_the_layout() {
        let l = Layout::new(
            Page::Letters,
            Metrics {
                width: f32::NAN,
                density: 0.0,
                landscape: false,
                bottom_inset: -5.0,
            },
        );
        assert!(l.height.is_finite() && l.height > 0.0);
        assert!(l.keys.iter().all(|k| k.w.is_finite() && k.w > 0.0));
    }
}
