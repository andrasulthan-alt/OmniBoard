//! The keyboard itself: touches in, things to do out.
//!
//! The Android side passes touch events, timer ticks and what the text field
//! reports. It gets back a list of actions to carry out (type text, delete, move
//! the cursor...), timers to start, and whether to vibrate or redraw. It never
//! decides anything on its own.

use crate::field::{EnterIcon, FieldInfo};
use crate::layout::{Kind, Layout, Metrics, Page, Style};
use crate::trackpad::{Arrow, Move, Trackpad};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Hold a key this long for its second character.
pub const LONG_PRESS_MS: u64 = 350;
/// Hold the space bar this long to start the trackpad.
pub const SPACE_HOLD_MS: u64 = 250;
/// Delete starts repeating after this...
pub const REPEAT_DELAY_MS: u64 = 400;
/// ...and then repeats this often.
pub const REPEAT_EVERY_MS: u64 = 50;
/// Two taps on shift within this time lock capitals.
pub const DOUBLE_TAP_MS: u64 = 400;
/// Sliding this far sideways on the space bar starts the trackpad at once (dp).
pub const SWIPE_DP: f32 = 12.0;
/// One cursor step per this much finger movement (dp).
pub const STEP_X_DP: f32 = 8.0;
pub const STEP_Y_DP: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shift {
    Off,
    Once,
    Locked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// `commitText(text, 1)`
    Commit {
        text: String,
    },
    /// Replace the selected text with nothing.
    DeleteSelection,
    /// A delete key press (removes one character, or a whole emoji).
    Backspace,
    /// `performEditorAction(action)`: search, send, go...
    Editor {
        action: i32,
    },
    /// Enter in a field without an action: a new line.
    Newline,
    /// `setSelection(pos, pos)`
    Select {
        pos: i64,
    },
    /// Arrow key presses.
    Arrow {
        key: Arrow,
        times: u32,
    },
    ShowEmoji,
    /// The system list of keyboards.
    Picker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Haptic {
    Tap,
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Timer {
    pub name: &'static str,
    pub ms: u64,
    /// Passed back with the tick; ticks from older generations are ignored.
    pub gen: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Output {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub timers: Vec<Timer>,
    /// Drop all timers started before.
    #[serde(skip_serializing_if = "is_false")]
    pub cancel_timers: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub haptic: Option<Haptic>,
    /// Ask the field whether a capital is due (`getCursorCapsMode`) and report it
    /// back with `kb.caps`.
    #[serde(skip_serializing_if = "is_false")]
    pub caps: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub redraw: bool,
    /// Key positions or the keyboard height changed.
    #[serde(skip_serializing_if = "is_false")]
    pub layout: bool,
    /// The trackpad started (true) or ended (false): fade the labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trackpad: Option<bool>,
    /// Emoji search opened, changed or closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<SearchState>,
}

/// Emoji search: while it is open, the letters typed go into the search box
/// instead of the text field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SearchState {
    pub active: bool,
    pub query: String,
    pub results: Vec<&'static str>,
}

/// Longest search text kept (characters).
pub const SEARCH_LEN_MAX: usize = 40;

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchAction {
    Down,
    PointerDown,
    Move,
    PointerUp,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Touch {
    pub action: TouchAction,
    #[serde(default)]
    pub id: i32,
    pub x: f32,
    pub y: f32,
    /// Milliseconds, any steady clock (`SystemClock.uptimeMillis`).
    pub t: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Settings {
    #[serde(default = "yes")]
    pub haptics: bool,
    #[serde(default = "yes")]
    pub auto_cap: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            haptics: true,
            auto_cap: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Pointer {
    id: i32,
    key: usize,
    down_x: f32,
    last_x: f32,
    last_y: f32,
    long_fired: bool,
}

/// Cursor/selection as reported by the field; -1 means unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Selection {
    start: i64,
    end: i64,
}

impl Selection {
    const UNKNOWN: Selection = Selection { start: -1, end: -1 };

    fn known(&self) -> bool {
        self.start >= 0 && self.end >= 0
    }

    fn has_text(&self) -> bool {
        self.known() && self.start != self.end
    }

    fn low(&self) -> i64 {
        self.start.min(self.end)
    }

    fn collapsed_at(pos: i64) -> Selection {
        Selection {
            start: pos,
            end: pos,
        }
    }
}

fn utf16_len(s: &str) -> i64 {
    s.encode_utf16().count() as i64
}

#[derive(Clone, Debug, Serialize)]
pub struct FrameKey {
    pub kind: Kind,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub style: Style,
    pub pill: bool,
}

/// Everything needed to draw the keyboard.
#[derive(Clone, Debug, Serialize)]
pub struct Frame {
    pub height: f32,
    pub page: Page,
    pub shift: Shift,
    pub incognito: bool,
    pub trackpad: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed: Option<usize>,
    pub enter: EnterIcon,
    pub keys: Vec<FrameKey>,
}

pub struct Keyboard {
    metrics: Metrics,
    page: Page,
    layout: Layout,
    shift: Shift,
    last_shift_tap: Option<u64>,
    field: FieldInfo,
    settings: Settings,
    pointer: Option<Pointer>,
    trackpad: Option<Trackpad>,
    sel: Selection,
    /// Where our own recent actions should leave the cursor, oldest first. The
    /// field reports them later (sometimes several at once when typing fast); a
    /// report that matches one needs no new capital check.
    expected: VecDeque<Selection>,
    gen: u32,
    /// The emoji search text while the search is open.
    search: Option<String>,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Keyboard {
    pub fn new() -> Self {
        let metrics = Metrics::default();
        Keyboard {
            metrics,
            page: Page::Letters,
            layout: Layout::new(Page::Letters, metrics),
            shift: Shift::Off,
            last_shift_tap: None,
            field: FieldInfo::default(),
            settings: Settings::default(),
            pointer: None,
            trackpad: None,
            sel: Selection::UNKNOWN,
            expected: VecDeque::new(),
            gen: 0,
            search: None,
        }
    }

    // ---------- set-up ----------

    pub fn set_metrics(&mut self, m: Metrics) -> Output {
        self.metrics = m;
        let mut out = self.stop_touch();
        self.relayout(&mut out);
        out
    }

    pub fn set_settings(&mut self, s: Settings) -> Output {
        self.settings = s;
        Output {
            caps: true,
            redraw: true,
            ..Default::default()
        }
    }

    /// A text field got the keyboard.
    pub fn start(&mut self, field: FieldInfo, sel_start: i64, sel_end: i64) -> Output {
        let mut out = self.stop_touch();
        self.field = field;
        self.sel = Selection {
            start: sel_start,
            end: sel_end,
        };
        self.expected.clear();
        self.search = None;
        self.shift = Shift::Off;
        self.last_shift_tap = None;
        self.page = if field.numeric {
            Page::Symbols
        } else {
            Page::Letters
        };
        self.relayout(&mut out);
        out.caps = true;
        out
    }

    /// The keyboard was hidden.
    pub fn finish(&mut self) -> Output {
        self.search = None;
        self.stop_touch()
    }

    /// Opens (true) or closes (false) the emoji search. While it is open the
    /// letter keys fill the search box; nothing reaches the text field.
    pub fn set_search(&mut self, on: bool) -> Output {
        let mut out = self.stop_touch();
        self.search = if on { Some(String::new()) } else { None };
        self.page = Page::Letters;
        self.shift = Shift::Off;
        self.relayout(&mut out);
        if !on {
            out.caps = true;
        }
        out.search = Some(self.search_state());
        out
    }

    fn search_state(&self) -> SearchState {
        let query = self.search.clone().unwrap_or_default();
        SearchState {
            active: self.search.is_some(),
            results: crate::emoji::search(&query),
            query,
        }
    }

    /// Closes the search and goes back to the emoji panel.
    fn end_search(&mut self, out: &mut Output) {
        self.search = None;
        out.actions.push(Action::ShowEmoji);
        out.search = Some(self.search_state());
        out.redraw = true;
    }

    pub fn searching(&self) -> bool {
        self.search.is_some()
    }

    // ---------- reports from the field ----------

    /// Answer to `Output::caps`: does the field want a capital here?
    pub fn caps(&mut self, on: bool) -> Output {
        let before = self.shift;
        if self.search.is_some() {
            // Search words need no capitals.
            if self.shift != Shift::Locked {
                self.shift = Shift::Off;
            }
        } else if self.page != Page::Letters {
            self.shift = Shift::Off;
        } else if self.shift != Shift::Locked {
            self.shift = if on && self.settings.auto_cap {
                Shift::Once
            } else {
                Shift::Off
            };
        }
        Output {
            redraw: self.shift != before,
            ..Default::default()
        }
    }

    pub fn selection(&mut self, start: i64, end: i64, t: u64) -> Output {
        let sel = Selection { start, end };
        if let Some(tp) = self.trackpad.as_mut() {
            self.sel = sel;
            self.expected.clear();
            tp.selection(end, t);
            return Output::default();
        }
        if let Some(i) = self.expected.iter().position(|e| *e == sel) {
            // One of ours. Later ones are still on their way: keep predicting.
            self.expected.drain(..=i);
            if self.expected.is_empty() {
                self.sel = sel;
            }
            return Output::default();
        }
        let same = sel == self.sel;
        self.expected.clear();
        self.sel = sel;
        Output {
            // The user moved the cursor (or something else changed the text).
            caps: !same,
            ..Default::default()
        }
    }

    // ---------- touches ----------

    pub fn touch(&mut self, e: Touch) -> Output {
        let mut out = Output::default();
        match e.action {
            TouchAction::Down | TouchAction::PointerDown => {
                // A second finger finishes the first key (fast typing).
                self.release(true, e.t, &mut out);
                self.down(e, &mut out);
            }
            TouchAction::Move => {
                if self.pointer.is_some_and(|p| p.id == e.id) {
                    self.slide(e, &mut out);
                }
            }
            TouchAction::PointerUp => {
                if self.pointer.is_some_and(|p| p.id == e.id) {
                    self.release(true, e.t, &mut out);
                }
            }
            TouchAction::Up => self.release(true, e.t, &mut out),
            TouchAction::Cancel => self.release(false, e.t, &mut out),
        }
        out
    }

    pub fn timer(&mut self, name: &str, gen: u32, t: u64) -> Output {
        let mut out = Output::default();
        if gen != self.gen {
            return out;
        }
        let Some(p) = self.pointer else {
            return out;
        };
        match name {
            "long" if !p.long_fired => {
                let kind = self.layout.keys[p.key].kind;
                if kind == Kind::Space {
                    self.start_trackpad(p.last_x, p.last_y, &mut out);
                } else if kind == Kind::Emoji {
                    self.set_long_fired();
                    out.actions.push(Action::Picker);
                    self.haptic(Haptic::Long, &mut out);
                    out.redraw = true;
                } else if let Some(alt) = self.layout.keys[p.key].long_press.clone() {
                    self.set_long_fired();
                    self.commit(alt, &mut out);
                    self.haptic(Haptic::Long, &mut out);
                    out.redraw = true;
                }
            }
            "repeat" if self.layout.keys[p.key].repeats() => {
                self.on_key(p.key, t, &mut out);
                out.timers.push(Timer {
                    name: "repeat",
                    ms: REPEAT_EVERY_MS,
                    gen: self.gen,
                });
            }
            _ => {}
        }
        out
    }

    /// Buttons of the emoji panel, which has its own views.
    pub fn press(&mut self, kind: &str) -> Output {
        let mut out = Output::default();
        match kind {
            "space" => self.commit(" ".to_string(), &mut out),
            "delete" => self.delete(&mut out),
            "letters" => {
                self.page = Page::Letters;
                self.relayout(&mut out);
                out.caps = true;
            }
            _ => {}
        }
        out
    }

    fn down(&mut self, e: Touch, out: &mut Output) {
        let Some(key) = self.layout.key_at(e.x, e.y) else {
            return;
        };
        self.pointer = Some(Pointer {
            id: e.id,
            key,
            down_x: e.x,
            last_x: e.x,
            last_y: e.y,
            long_fired: false,
        });
        self.new_timers(out);
        self.haptic(Haptic::Tap, out);
        if self.layout.keys[key].repeats() {
            self.on_key(key, e.t, out);
            out.timers.push(Timer {
                name: "repeat",
                ms: REPEAT_DELAY_MS,
                gen: self.gen,
            });
        } else {
            let ms = if self.layout.keys[key].kind == Kind::Space {
                SPACE_HOLD_MS
            } else {
                LONG_PRESS_MS
            };
            out.timers.push(Timer {
                name: "long",
                ms,
                gen: self.gen,
            });
        }
        out.redraw = true;
    }

    fn slide(&mut self, e: Touch, out: &mut Output) {
        let Some(mut p) = self.pointer else {
            return;
        };
        p.last_x = e.x;
        p.last_y = e.y;
        self.pointer = Some(p);

        if let Some(tp) = self.trackpad.as_mut() {
            for m in tp.moved(e.x, e.y, e.t) {
                out.actions.push(match m {
                    Move::Select(pos) => Action::Select { pos },
                    Move::Arrow(key, times) => Action::Arrow { key, times },
                });
            }
            return;
        }
        let key = self.layout.keys[p.key].kind;
        if key == Kind::Space && !p.long_fired && (e.x - p.down_x).abs() > self.metrics.dp(SWIPE_DP)
        {
            self.start_trackpad(e.x, e.y, out);
            return;
        }
        if self.layout.keys[p.key].repeats() || p.long_fired {
            return;
        }
        if let Some(k) = self.layout.key_at(e.x, e.y) {
            if k != p.key {
                // Finger slid onto another key: that key counts, from here.
                self.pointer = Some(Pointer {
                    key: k,
                    down_x: e.x,
                    ..p
                });
                self.new_timers(out);
                out.timers.push(Timer {
                    name: "long",
                    ms: LONG_PRESS_MS,
                    gen: self.gen,
                });
                out.redraw = true;
            }
        }
    }

    fn release(&mut self, commit: bool, t: u64, out: &mut Output) {
        let Some(p) = self.pointer.take() else {
            return;
        };
        self.new_timers(out);
        out.redraw = true;
        if self.trackpad.take().is_some() {
            out.trackpad = Some(false);
            out.caps = true;
            return;
        }
        if commit && !p.long_fired && !self.layout.keys[p.key].repeats() {
            self.on_key(p.key, t, out);
        }
    }

    /// Ends any touch without typing (keyboard hidden, layout changed).
    fn stop_touch(&mut self) -> Output {
        let mut out = Output::default();
        self.new_timers(&mut out);
        self.pointer = None;
        if self.trackpad.take().is_some() {
            out.trackpad = Some(false);
        }
        out.redraw = true;
        out
    }

    fn start_trackpad(&mut self, x: f32, y: f32, out: &mut Output) {
        if self.search.is_some() {
            // The cursor lives in the text field; the search box has none.
            return;
        }
        self.set_long_fired();
        self.new_timers(out);
        let cursor = if self.sel.known() {
            Some(self.sel.end)
        } else {
            None
        };
        self.trackpad = Some(Trackpad::new(
            x,
            y,
            self.metrics.dp(STEP_X_DP),
            self.metrics.dp(STEP_Y_DP),
            self.field.multi_line,
            cursor,
        ));
        self.expected.clear();
        self.haptic(Haptic::Long, out);
        out.trackpad = Some(true);
        out.redraw = true;
    }

    fn set_long_fired(&mut self) {
        if let Some(p) = self.pointer.as_mut() {
            p.long_fired = true;
        }
    }

    // ---------- keys ----------

    fn on_key(&mut self, i: usize, t: u64, out: &mut Output) {
        let key = &self.layout.keys[i];
        match key.kind {
            Kind::Text => {
                let text = if self.shift == Shift::Off {
                    key.text.clone()
                } else {
                    key.text.to_uppercase()
                };
                if self.shift == Shift::Once {
                    self.shift = Shift::Off;
                }
                self.commit(text, out);
            }
            Kind::Space => self.commit(" ".to_string(), out),
            Kind::Delete => self.delete(out),
            Kind::Enter if self.search.is_some() => self.end_search(out),
            Kind::Enter => {
                match self.field.enter_action {
                    Some(action) => {
                        out.actions.push(Action::Editor { action });
                        self.expected.clear();
                    }
                    None => {
                        out.actions.push(Action::Newline);
                        self.expect_after_insert(1);
                    }
                }
                out.caps = true;
            }
            Kind::Shift => {
                let double = self.shift == Shift::Once
                    && self
                        .last_shift_tap
                        .is_some_and(|l| t.saturating_sub(l) < DOUBLE_TAP_MS);
                self.shift = match self.shift {
                    Shift::Locked => Shift::Off,
                    Shift::Once if double => Shift::Locked,
                    Shift::Once => Shift::Off,
                    Shift::Off => Shift::Once,
                };
                self.last_shift_tap = Some(t);
                out.redraw = true;
            }
            Kind::Symbols => self.go_to(Page::Symbols, out),
            Kind::More => self.go_to(Page::More, out),
            Kind::Letters => {
                self.go_to(Page::Letters, out);
                out.caps = true;
            }
            Kind::Emoji if self.search.is_some() => self.end_search(out),
            Kind::Emoji => out.actions.push(Action::ShowEmoji),
        }
    }

    fn go_to(&mut self, page: Page, out: &mut Output) {
        self.page = page;
        if page != Page::Letters {
            self.shift = Shift::Off;
        }
        self.relayout(out);
    }

    fn commit(&mut self, text: String, out: &mut Output) {
        if let Some(q) = self.search.as_mut() {
            if q.chars().count() + text.chars().count() <= SEARCH_LEN_MAX {
                q.push_str(&text);
            }
            out.search = Some(self.search_state());
            out.redraw = true;
            return;
        }
        let len = utf16_len(&text);
        out.actions.push(Action::Commit { text });
        self.expect_after_insert(len);
        out.caps = true;
    }

    fn delete(&mut self, out: &mut Output) {
        if let Some(q) = self.search.as_mut() {
            q.pop();
            out.search = Some(self.search_state());
            return;
        }
        if self.sel.has_text() {
            out.actions.push(Action::DeleteSelection);
            let at = self.sel.low();
            self.expect(Selection::collapsed_at(at));
        } else {
            out.actions.push(Action::Backspace);
            if self.sel.known() && self.sel.end > 0 {
                self.expect(Selection::collapsed_at(self.sel.end - 1));
            } else {
                self.expected.clear();
            }
        }
        out.caps = true;
    }

    /// Typing replaces the selection and leaves the cursor after the new text.
    fn expect_after_insert(&mut self, len: i64) {
        if self.sel.known() {
            let at = self.sel.low() + len;
            self.expect(Selection::collapsed_at(at));
        } else {
            self.expected.clear();
        }
    }

    fn expect(&mut self, sel: Selection) {
        self.sel = sel;
        if self.expected.len() >= 16 {
            self.expected.pop_front();
        }
        self.expected.push_back(sel);
    }

    // ---------- helpers ----------

    fn relayout(&mut self, out: &mut Output) {
        self.layout = Layout::new(self.page, self.metrics);
        // Indices into the old layout are meaningless now.
        self.pointer = None;
        if self.trackpad.take().is_some() {
            out.trackpad = Some(false);
        }
        out.layout = true;
        out.redraw = true;
    }

    fn new_timers(&mut self, out: &mut Output) {
        self.gen = self.gen.wrapping_add(1);
        out.cancel_timers = true;
    }

    fn haptic(&self, h: Haptic, out: &mut Output) {
        if self.settings.haptics {
            out.haptic = Some(h);
        }
    }

    pub fn frame(&self) -> Frame {
        let upper = self.shift != Shift::Off;
        let keys = self
            .layout
            .keys
            .iter()
            .map(|k| FrameKey {
                kind: k.kind,
                label: if k.kind == Kind::Text && upper {
                    k.text.to_uppercase()
                } else {
                    k.text.clone()
                },
                hint: k.long_press.clone(),
                x: k.x,
                y: k.y,
                w: k.w,
                h: k.h,
                style: k.style(),
                pill: k.pill(),
            })
            .collect();
        Frame {
            height: self.layout.height,
            page: self.page,
            shift: self.shift,
            incognito: self.field.private,
            trackpad: self.trackpad.is_some(),
            pressed: if self.trackpad.is_some() {
                None
            } else {
                self.pointer.map(|p| p.key)
            },
            enter: if self.search.is_some() {
                EnterIcon::Done
            } else {
                self.field.enter_icon
            },
            keys,
        }
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn field(&self) -> FieldInfo {
        self.field
    }

    pub fn shift(&self) -> Shift {
        self.shift
    }

    pub fn page(&self) -> Page {
        self.page
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field;

    const TEXT: i32 = 1;
    const CAP_SENTENCES: i32 = 0x4000;
    const MULTI_LINE: i32 = 0x20000;
    const PASSWORD: i32 = 0x80;
    const NUMBER: i32 = 2;
    const SEARCH: i32 = 3;

    struct Kb {
        kb: Keyboard,
        t: u64,
        typed: String,
        cursor: i64,
        reported: i64,
        cap_sentences: bool,
    }

    impl Kb {
        fn new(input_type: i32, ime_options: i32) -> Self {
            let mut kb = Keyboard::new();
            kb.set_metrics(Metrics::default());
            let out = kb.start(field::info(input_type, ime_options), 0, 0);
            let mut k = Kb {
                kb,
                t: 1_000,
                typed: String::new(),
                cursor: 0,
                reported: 0,
                cap_sentences: input_type & CAP_SENTENCES != 0,
            };
            k.apply(&out);
            k
        }

        fn center(&self, i: usize) -> (f32, f32) {
            let k = &self.kb.layout().keys[i];
            (k.x + k.w / 2.0, k.y + k.h / 2.0)
        }

        fn idx(&self, label: &str) -> usize {
            let l = self.kb.layout();
            l.find_text(label)
                .or_else(|| l.keys.iter().position(|k| k.text == label))
                .unwrap_or_else(|| panic!("no key {label} on {:?}", self.kb.page()))
        }

        fn ev(&mut self, action: TouchAction, x: f32, y: f32) -> Output {
            let out = self.kb.touch(Touch {
                action,
                id: 0,
                x,
                y,
                t: self.t,
            });
            self.apply(&out);
            out
        }

        /// Simulates a simple text field and answers capital checks like
        /// TYPE_TEXT_FLAG_CAP_SENTENCES does.
        fn apply(&mut self, out: &Output) {
            for a in &out.actions {
                match a {
                    Action::Commit { text } => {
                        self.typed.insert_str(self.byte(self.cursor), text);
                        self.cursor += utf16_len(text);
                    }
                    Action::Backspace if self.cursor > 0 => {
                        let b = self.byte(self.cursor - 1);
                        self.typed.remove(b);
                        self.cursor -= 1;
                    }
                    Action::Newline => {
                        self.typed.insert(self.byte(self.cursor), '\n');
                        self.cursor += 1;
                    }
                    Action::Select { pos } => self.cursor = *pos,
                    _ => {}
                }
            }
            // Android only reports the selection when it changed.
            let mut again = false;
            if self.cursor != self.reported {
                self.reported = self.cursor;
                let sel = self.cursor;
                again = self.kb.selection(sel, sel, self.t).caps;
            }
            if out.caps || again {
                let before: String = self.typed.chars().take(self.cursor as usize).collect();
                let t = before.trim_end_matches(' ');
                let on = self.cap_sentences && (t.is_empty() || t.ends_with(['.', '!', '?', '\n']));
                self.kb.caps(on);
            }
        }

        fn byte(&self, pos: i64) -> usize {
            self.typed
                .char_indices()
                .nth(pos as usize)
                .map(|(b, _)| b)
                .unwrap_or(self.typed.len())
        }

        fn tap(&mut self, label: &str) -> Output {
            let (x, y) = self.center(self.idx(label));
            let mut out = self.ev(TouchAction::Down, x, y);
            self.t += 40;
            let up = self.ev(TouchAction::Up, x, y);
            self.t += 60;
            out.actions.extend(up.actions.clone());
            out.caps |= up.caps;
            out.layout |= up.layout;
            if up.search.is_some() {
                out.search = up.search.clone();
            }
            out
        }

        fn hold(&mut self, label: &str) -> Output {
            let (x, y) = self.center(self.idx(label));
            self.ev(TouchAction::Down, x, y);
            let gen = self.kb.gen;
            self.t += 400;
            let out = self.kb.timer("long", gen, self.t);
            self.apply(&out);
            self.ev(TouchAction::Up, x, y);
            self.t += 50;
            out
        }

        fn type_str(&mut self, s: &str) {
            for c in s.chars() {
                let lower = c.to_lowercase().to_string();
                if c.is_uppercase() && self.kb.shift() == Shift::Off {
                    self.tap("shift");
                }
                if c == ' ' {
                    self.tap(" ");
                } else {
                    self.tap(&lower);
                }
            }
        }
    }

    #[test]
    fn typing_with_automatic_capitals() {
        let mut k = Kb::new(TEXT | CAP_SENTENCES, 0);
        assert_eq!(k.kb.shift(), Shift::Once);
        k.type_str("hello. world");
        assert_eq!(k.typed, "Hello. World");
    }

    #[test]
    fn auto_capitals_can_be_turned_off() {
        let mut k = Kb::new(TEXT | CAP_SENTENCES, 0);
        let o = k.kb.set_settings(Settings {
            haptics: true,
            auto_cap: false,
        });
        k.apply(&o);
        k.type_str("hi. there");
        assert_eq!(k.typed, "hi. there");
    }

    #[test]
    fn shift_once_then_double_tap_locks() {
        let mut k = Kb::new(TEXT, 0);
        k.kb.caps(false);
        k.tap("shift");
        assert_eq!(k.kb.shift(), Shift::Once);
        k.tap("a");
        k.tap("a");
        assert_eq!(k.typed, "Aa");
        k.tap("shift");
        k.tap("shift");
        assert_eq!(k.kb.shift(), Shift::Locked);
        k.tap("b");
        k.tap("c");
        assert_eq!(k.typed, "AaBC");
        k.tap("shift");
        assert_eq!(k.kb.shift(), Shift::Off);
    }

    #[test]
    fn slow_second_shift_tap_turns_it_off() {
        let mut k = Kb::new(TEXT, 0);
        k.tap("shift");
        k.t += 1_000;
        k.tap("shift");
        assert_eq!(k.kb.shift(), Shift::Off);
    }

    #[test]
    fn labels_follow_shift() {
        let mut k = Kb::new(TEXT, 0);
        let f = k.kb.frame();
        assert!(f.keys.iter().any(|x| x.label == "q"));
        k.tap("shift");
        let f = k.kb.frame();
        assert!(f.keys.iter().any(|x| x.label == "Q"));
    }

    #[test]
    fn long_press_types_the_hint() {
        let mut k = Kb::new(TEXT, 0);
        let o = k.hold("q");
        assert_eq!(o.actions, vec![Action::Commit { text: "1".into() }]);
        assert_eq!(o.haptic, Some(Haptic::Long));
        // Releasing after a long press types nothing more.
        assert_eq!(k.typed, "1");
    }

    #[test]
    fn symbols_pages_and_equals() {
        let mut k = Kb::new(TEXT, 0);
        let o = k.tap("?123");
        assert!(o.layout);
        assert_eq!(k.kb.page(), Page::Symbols);
        k.tap("1");
        k.hold("+");
        k.tap("=\\<");
        assert_eq!(k.kb.page(), Page::More);
        k.tap("=");
        k.tap("[");
        k.tap("?123");
        assert_eq!(k.kb.page(), Page::Symbols);
        k.tap("abc");
        assert_eq!(k.kb.page(), Page::Letters);
        assert_eq!(k.typed, "1==[");
    }

    #[test]
    fn number_fields_open_on_symbols() {
        let k = Kb::new(NUMBER, 0);
        assert_eq!(k.kb.page(), Page::Symbols);
        assert_eq!(k.kb.shift(), Shift::Off);
    }

    #[test]
    fn delete_removes_characters_then_the_selection() {
        let mut k = Kb::new(TEXT, 0);
        k.type_str("abc");
        k.tap("del");
        assert_eq!(k.typed, "ab");
        // Select "ab": delete must remove the selection, not one character.
        k.kb.selection(0, 2, k.t);
        let (x, y) = k.center(k.idx("del"));
        let o = k.kb.touch(Touch {
            action: TouchAction::Down,
            id: 0,
            x,
            y,
            t: k.t,
        });
        assert_eq!(o.actions, vec![Action::DeleteSelection]);
        // A second press right away (before the field reports back) is a normal delete.
        k.kb.touch(Touch {
            action: TouchAction::Up,
            id: 0,
            x,
            y,
            t: k.t,
        });
        let o = k.kb.touch(Touch {
            action: TouchAction::Down,
            id: 0,
            x,
            y,
            t: k.t + 10,
        });
        assert_eq!(o.actions, vec![Action::Backspace]);
    }

    #[test]
    fn holding_delete_repeats() {
        let mut k = Kb::new(TEXT, 0);
        k.type_str("abcdef");
        let (x, y) = k.center(k.idx("del"));
        let o = k.ev(TouchAction::Down, x, y);
        assert_eq!(o.timers[0].name, "repeat");
        assert_eq!(o.timers[0].ms, REPEAT_DELAY_MS);
        let gen = o.timers[0].gen;
        for _ in 0..3 {
            k.t += 50;
            let o = k.kb.timer("repeat", gen, k.t);
            k.apply(&o);
            assert_eq!(o.timers[0].ms, REPEAT_EVERY_MS);
        }
        k.ev(TouchAction::Up, x, y);
        assert_eq!(k.typed, "ab");
        // A tick that was already on its way does nothing after release.
        let o = k.kb.timer("repeat", gen, k.t + 50);
        assert!(o.actions.is_empty());
    }

    #[test]
    fn enter_follows_the_field() {
        let mut k = Kb::new(TEXT, SEARCH);
        assert_eq!(k.kb.frame().enter, EnterIcon::Search);
        let o = k.tap("enter");
        assert_eq!(o.actions, vec![Action::Editor { action: SEARCH }]);

        let mut k = Kb::new(TEXT | MULTI_LINE, 0);
        k.tap("enter");
        assert_eq!(k.typed, "\n");
    }

    #[test]
    fn emoji_key_opens_the_panel_and_holding_it_opens_the_picker() {
        let mut k = Kb::new(TEXT, 0);
        let o = k.tap("emoji");
        assert!(o.actions.contains(&Action::ShowEmoji));
        let o = k.hold("emoji");
        assert_eq!(o.actions, vec![Action::Picker]);
    }

    #[test]
    fn holding_space_starts_the_trackpad_and_moves_the_cursor() {
        let mut k = Kb::new(TEXT, 0);
        k.type_str("abcdef");
        let (x, y) = k.center(k.idx(" "));
        k.ev(TouchAction::Down, x, y);
        let gen = k.kb.gen;
        k.t += SPACE_HOLD_MS;
        let o = k.kb.timer("long", gen, k.t);
        assert_eq!(o.trackpad, Some(true));
        assert!(k.kb.frame().trackpad);
        let step = Metrics::default().dp(STEP_X_DP);
        k.t += 16;
        let o = k.ev(TouchAction::Move, x - step * 3.5, y);
        assert_eq!(o.actions, vec![Action::Select { pos: 3 }]);
        k.t += 16;
        let o = k.ev(TouchAction::Up, x - step * 3.5, y);
        assert_eq!(o.trackpad, Some(false));
        assert!(o.actions.is_empty(), "lifting the finger types nothing");
        k.tap("x");
        assert_eq!(k.typed, "abcxdef");
    }

    #[test]
    fn swiping_the_space_bar_starts_the_trackpad_at_once() {
        let mut k = Kb::new(TEXT, 0);
        k.type_str("abcdef");
        let (x, y) = k.center(k.idx(" "));
        let dp = Metrics::default().density;
        k.ev(TouchAction::Down, x, y);
        k.t += 30;
        let o = k.ev(TouchAction::Move, x - 14.0 * dp, y);
        assert_eq!(o.trackpad, Some(true));
        k.ev(TouchAction::Up, x - 14.0 * dp, y);
        assert_eq!(k.typed, "abcdef", "no space typed");
    }

    #[test]
    fn sliding_from_a_letter_onto_space_does_not_start_the_trackpad() {
        let mut k = Kb::new(TEXT, 0);
        let (bx, by) = k.center(k.idx("b"));
        let (sx, sy) = k.center(k.idx(" "));
        k.ev(TouchAction::Down, bx, by);
        k.t += 20;
        k.ev(TouchAction::Move, sx, sy);
        k.t += 20;
        let o = k.ev(TouchAction::Move, sx + 3.0, sy);
        assert_eq!(o.trackpad, None);
        k.ev(TouchAction::Up, sx + 3.0, sy);
        assert_eq!(k.typed, " ");
    }

    #[test]
    fn second_finger_finishes_the_first_key() {
        let mut k = Kb::new(TEXT, 0);
        let (ax, ay) = k.center(k.idx("a"));
        let (sx, sy) = k.center(k.idx("s"));
        k.ev(TouchAction::Down, ax, ay);
        let out = k.kb.touch(Touch {
            action: TouchAction::PointerDown,
            id: 1,
            x: sx,
            y: sy,
            t: k.t + 30,
        });
        k.apply(&out);
        // The first finger lifting is not the active one anymore.
        let out = k.kb.touch(Touch {
            action: TouchAction::PointerUp,
            id: 0,
            x: ax,
            y: ay,
            t: k.t + 40,
        });
        assert!(out.actions.is_empty());
        let out = k.kb.touch(Touch {
            action: TouchAction::Up,
            id: 1,
            x: sx,
            y: sy,
            t: k.t + 60,
        });
        k.apply(&out);
        assert_eq!(k.typed, "as");
    }

    #[test]
    fn cancel_types_nothing() {
        let mut k = Kb::new(TEXT, 0);
        let (x, y) = k.center(k.idx("a"));
        k.ev(TouchAction::Down, x, y);
        k.ev(TouchAction::Cancel, x, y);
        assert_eq!(k.typed, "");
    }

    #[test]
    fn password_fields_show_the_hollow_dot() {
        let k = Kb::new(TEXT | PASSWORD, 0);
        assert!(k.kb.frame().incognito);
    }

    #[test]
    fn own_typing_does_not_trigger_extra_capital_checks() {
        let mut k = Kb::new(TEXT, 0);
        k.kb.selection(0, 0, 0);
        let o = k.tap("a");
        assert!(o.caps);
        // The field confirms what we expected.
        let o = k.kb.selection(1, 1, k.t);
        assert!(!o.caps);
        // The user taps somewhere else in the text.
        let o = k.kb.selection(0, 0, k.t);
        assert!(o.caps);
    }

    #[test]
    fn manual_shift_survives_a_late_report_of_our_own_typing() {
        let mut k = Kb::new(TEXT, 0);
        k.kb.selection(0, 0, 0);
        let (x, y) = k.center(k.idx("a"));
        let o = k.kb.touch(Touch {
            action: TouchAction::Down,
            id: 0,
            x,
            y,
            t: k.t,
        });
        let _ = o;
        k.kb.touch(Touch {
            action: TouchAction::Up,
            id: 0,
            x,
            y,
            t: k.t + 10,
        });
        k.kb.caps(false);
        k.tap("shift");
        // The report for "a" arrives late.
        let o = k.kb.selection(1, 1, k.t);
        assert!(!o.caps);
        assert_eq!(k.kb.shift(), Shift::Once);
    }

    #[test]
    fn late_reports_while_typing_fast_keep_a_manual_shift() {
        let mut k = Kb::new(TEXT, 0);
        k.kb.selection(0, 0, 0);
        for label in ["a", "b"] {
            let (x, y) = k.center(k.idx(label));
            for action in [TouchAction::Down, TouchAction::Up] {
                k.kb.touch(Touch {
                    action,
                    id: 0,
                    x,
                    y,
                    t: k.t,
                });
                k.t += 30;
            }
        }
        k.kb.caps(false);
        k.tap("shift");
        // The field reports "a" and then "b" only now.
        assert!(!k.kb.selection(1, 1, k.t).caps);
        assert!(!k.kb.selection(2, 2, k.t).caps);
        assert_eq!(k.kb.shift(), Shift::Once);
        // Typing goes on from the right place.
        let (x, y) = k.center(k.idx("c"));
        k.kb.touch(Touch {
            action: TouchAction::Down,
            id: 0,
            x,
            y,
            t: k.t,
        });
        let o = k.kb.touch(Touch {
            action: TouchAction::Up,
            id: 0,
            x,
            y,
            t: k.t + 20,
        });
        assert_eq!(o.actions, vec![Action::Commit { text: "C".into() }]);
        assert!(!k.kb.selection(3, 3, k.t).caps);
    }

    #[test]
    fn emoji_search_types_into_the_search_box() {
        let mut k = Kb::new(TEXT | CAP_SENTENCES, 0);
        let o = k.kb.set_search(true);
        assert_eq!(o.search.as_ref().map(|s| s.active), Some(true));
        assert!(k.kb.searching());
        assert_eq!(k.kb.shift(), Shift::Off, "no capital in the search box");
        let mut last = None;
        for c in ["k", "u", "c", "i", "n", "g"] {
            let o = k.tap(c);
            assert!(
                !o.actions.iter().any(|a| matches!(a, Action::Commit { .. })),
                "nothing reaches the text field"
            );
            if o.search.is_some() {
                last = o.search;
            }
        }
        let s = last.expect("search updates");
        assert_eq!(s.query, "kucing");
        assert!(s.results.contains(&"🐱"));
        assert_eq!(k.typed, "", "the text field stays empty");

        let o = k.tap("del");
        assert_eq!(o.search.unwrap().query, "kucin");
        assert!(!o.actions.contains(&Action::Backspace));
    }

    #[test]
    fn enter_or_the_emoji_key_closes_the_search() {
        let mut k = Kb::new(TEXT, 3);
        k.kb.set_search(true);
        k.tap("a");
        let o = k.tap("enter");
        assert!(o.actions.contains(&Action::ShowEmoji));
        assert!(!o.actions.iter().any(|a| matches!(a, Action::Editor { .. })));
        assert_eq!(o.search.map(|s| s.active), Some(false));
        assert!(!k.kb.searching());

        k.kb.set_search(true);
        let o = k.tap("emoji");
        assert!(o.actions.contains(&Action::ShowEmoji));
        assert!(!k.kb.searching());
        // Typing goes to the field again.
        k.tap("b");
        assert_eq!(k.typed, "b");
    }

    #[test]
    fn search_has_no_trackpad_and_a_length_limit() {
        let mut k = Kb::new(TEXT, 0);
        k.kb.set_search(true);
        let (x, y) = k.center(k.idx(" "));
        k.ev(TouchAction::Down, x, y);
        let gen = k.kb.gen;
        k.t += SPACE_HOLD_MS;
        let o = k.kb.timer("long", gen, k.t);
        assert_eq!(o.trackpad, None);
        k.ev(TouchAction::Up, x, y);
        for _ in 0..60 {
            k.tap("a");
        }
        let o = k.tap("a");
        assert!(o.search.unwrap().query.chars().count() <= SEARCH_LEN_MAX);
    }

    #[test]
    fn a_new_field_closes_the_search() {
        let mut k = Kb::new(TEXT, 0);
        k.kb.set_search(true);
        k.kb.start(field::info(TEXT, 0), 0, 0);
        assert!(!k.kb.searching());
        k.kb.set_search(true);
        k.kb.finish();
        assert!(!k.kb.searching());
    }

    #[test]
    fn timers_from_an_old_touch_are_ignored() {
        let mut k = Kb::new(TEXT, 0);
        let (x, y) = k.center(k.idx("q"));
        let o = k.ev(TouchAction::Down, x, y);
        let old = o.timers[0].gen;
        k.ev(TouchAction::Up, x, y);
        let o = k.kb.timer("long", old, k.t + 500);
        assert!(o.actions.is_empty());
        assert_eq!(k.typed, "q");
    }

    #[test]
    fn haptics_off_means_no_vibration() {
        let mut k = Kb::new(TEXT, 0);
        k.kb.set_settings(Settings {
            haptics: false,
            auto_cap: true,
        });
        let o = k.tap("a");
        assert_eq!(o.haptic, None);
    }

    #[test]
    fn emoji_panel_buttons() {
        let mut k = Kb::new(TEXT, 0);
        k.type_str("ab");
        let o = k.kb.press("space");
        k.apply(&o);
        let o = k.kb.press("delete");
        k.apply(&o);
        let o = k.kb.press("delete");
        k.apply(&o);
        assert_eq!(k.typed, "a");
        k.kb.go_to(Page::Symbols, &mut Output::default());
        let o = k.kb.press("letters");
        assert!(o.layout);
        assert_eq!(k.kb.page(), Page::Letters);
    }

    #[test]
    fn a_new_field_resets_everything() {
        let mut k = Kb::new(TEXT, 0);
        k.tap("shift");
        k.tap("shift");
        k.tap("?123");
        let (x, y) = k.center(k.idx("1"));
        k.ev(TouchAction::Down, x, y);
        let o = k.kb.start(field::info(TEXT, 0), 0, 0);
        assert!(o.cancel_timers);
        assert_eq!(k.kb.page(), Page::Letters);
        assert_eq!(k.kb.shift(), Shift::Off);
        assert_eq!(k.kb.frame().pressed, None);
    }
}
