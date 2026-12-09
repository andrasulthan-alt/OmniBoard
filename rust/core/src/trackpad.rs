//! Space-bar trackpad: turns finger movement into cursor movement.
//!
//! The cursor is placed with `setSelection`, so it follows the finger and moving
//! back is exact. The keyboard never reads the text to do this: it only knows the
//! cursor position the app reports (`onUpdateSelection`). The end of the text is
//! found by noticing that the app stopped confirming new positions.
//!
//! Up and down send arrow keys, and only in fields with several lines: in a
//! one-line field an arrow key would move the focus to another field.

use serde::Serialize;

/// How long the app may take to confirm a new cursor position before the
/// keyboard decides it asked for a spot past the end of the text.
pub const END_WAIT_MS: u64 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Put the cursor here (`InputConnection.setSelection(pos, pos)`).
    Select(i64),
    /// Press an arrow key this many times.
    Arrow(Arrow, u32),
}

#[derive(Clone, Debug)]
pub struct Trackpad {
    start_x: f32,
    start_y: f32,
    step_x: f32,
    step_y: f32,
    multi_line: bool,
    last_sx: i32,
    last_sy: i32,
    /// Horizontal step count that corresponds to `anchor`.
    base_sx: i32,
    /// Cursor position at `base_sx`; `None` until the app has told us where it is.
    anchor: Option<i64>,
    /// End of the text, once found.
    max: Option<i64>,
    /// Last position asked for.
    target: Option<i64>,
    /// Last position the app reported.
    confirmed: Option<i64>,
    /// Since when `target` has been waiting for the app to confirm it.
    waiting_since: Option<u64>,
    /// After an up/down arrow the cursor is somewhere new: wait for the app to say where.
    reanchor: bool,
}

/// Steps from the start point; truncated toward zero so a small wobble is no step.
fn steps(delta: f32, step: f32) -> i32 {
    let s = delta / step;
    if s.is_finite() {
        s.trunc().clamp(i32::MIN as f32, i32::MAX as f32) as i32
    } else {
        0
    }
}

impl Trackpad {
    /// `cursor` is where the app last said the cursor is (`None` or negative if unknown).
    pub fn new(
        x: f32,
        y: f32,
        step_x: f32,
        step_y: f32,
        multi_line: bool,
        cursor: Option<i64>,
    ) -> Self {
        let cursor = cursor.filter(|c| *c >= 0);
        Trackpad {
            start_x: x,
            start_y: y,
            step_x: step_x.max(1.0),
            step_y: step_y.max(1.0),
            multi_line,
            last_sx: 0,
            last_sy: 0,
            base_sx: 0,
            anchor: cursor,
            max: None,
            target: None,
            confirmed: cursor,
            waiting_since: None,
            reanchor: false,
        }
    }

    pub fn moved(&mut self, x: f32, y: f32, t: u64) -> Vec<Move> {
        let sx = steps(x - self.start_x, self.step_x);
        let sy = steps(y - self.start_y, self.step_y);
        let mut out = Vec::new();

        if sy != self.last_sy {
            let d = sy - self.last_sy;
            self.last_sy = sy;
            if self.multi_line {
                let key = if d > 0 { Arrow::Down } else { Arrow::Up };
                out.push(Move::Arrow(key, d.unsigned_abs()));
                self.base_sx = sx;
                self.last_sx = sx;
                self.reanchor = true;
                self.target = None;
                self.waiting_since = None;
                return out;
            }
        }
        if sx == self.last_sx {
            return out;
        }

        match self.anchor {
            Some(anchor) if !self.reanchor => {
                self.find_end(t);
                let raw = anchor.saturating_add(i64::from(sx - self.base_sx));
                let pos = raw.clamp(0, self.max.unwrap_or(i64::MAX));
                if pos != raw {
                    // Clamped at the start or end: moving back works right away.
                    self.base_sx = self.base_sx.saturating_add((raw - pos) as i32);
                }
                if self.target != Some(pos) {
                    self.target = Some(pos);
                    if self.confirmed == Some(pos) {
                        self.waiting_since = None;
                    } else if self.waiting_since.is_none() {
                        self.waiting_since = Some(t);
                    }
                    out.push(Move::Select(pos));
                }
            }
            _ => {
                // Cursor position unknown (or just moved a line): arrow keys.
                let d = sx - self.last_sx;
                let key = if d > 0 { Arrow::Right } else { Arrow::Left };
                out.push(Move::Arrow(key, d.unsigned_abs()));
            }
        }
        self.last_sx = sx;
        out
    }

    /// The app reported a new cursor position.
    pub fn selection(&mut self, end: i64, t: u64) {
        if end < 0 {
            return;
        }
        self.confirmed = Some(end);
        if self.reanchor || self.anchor.is_none() {
            self.anchor = Some(end);
            self.base_sx = self.last_sx;
            self.reanchor = false;
            self.max = None;
            self.target = None;
            self.waiting_since = None;
            return;
        }
        if self.max.is_some_and(|m| end > m) {
            self.max = None;
        }
        if self.target == Some(end) {
            self.waiting_since = None;
        } else if self.target.is_some() {
            // Updates are still coming in: we are inside the text, just behind.
            self.waiting_since = Some(t);
        }
    }

    /// The app has not confirmed the last position for a while and it was past
    /// the last confirmed one: that is the end of the text.
    fn find_end(&mut self, t: u64) {
        if let (Some(target), Some(since), Some(confirmed)) =
            (self.target, self.waiting_since, self.confirmed)
        {
            if target > confirmed && t.saturating_sub(since) >= END_WAIT_MS {
                self.max = Some(confirmed.max(0));
                self.waiting_since = None;
            }
        }
    }

    #[cfg(test)]
    pub fn max(&self) -> Option<i64> {
        self.max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 10.0;

    fn pad(cursor: i64) -> Trackpad {
        Trackpad::new(500.0, 100.0, STEP, 30.0, false, Some(cursor))
    }

    fn at(tp: &mut Trackpad, steps: i32, t: u64) -> Vec<Move> {
        let nudge = if steps < 0 { -1.0 } else { 1.0 };
        tp.moved(500.0 + steps as f32 * STEP + nudge, 100.0, t)
    }

    #[test]
    fn small_wobble_does_nothing() {
        let mut tp = pad(3);
        assert!(tp.moved(505.0, 104.0, 0).is_empty());
        assert!(tp.moved(495.0, 96.0, 0).is_empty());
    }

    #[test]
    fn follows_the_finger_both_ways() {
        let mut tp = pad(3);
        assert_eq!(at(&mut tp, 1, 0), vec![Move::Select(4)]);
        tp.selection(4, 5);
        assert_eq!(at(&mut tp, 2, 10), vec![Move::Select(5)]);
        tp.selection(5, 15);
        assert_eq!(at(&mut tp, -1, 20), vec![Move::Select(2)]);
    }

    #[test]
    fn several_steps_in_one_event_jump_straight_there() {
        let mut tp = pad(10);
        assert_eq!(at(&mut tp, -4, 0), vec![Move::Select(6)]);
    }

    #[test]
    fn start_of_text_stops_and_moving_back_is_immediate() {
        let mut tp = pad(2);
        assert_eq!(at(&mut tp, -5, 0), vec![Move::Select(0)]);
        tp.selection(0, 5);
        // Further left: nothing new to ask for.
        assert!(at(&mut tp, -8, 10).is_empty());
        // One step back to the right moves the cursor at once.
        assert_eq!(at(&mut tp, -7, 20), vec![Move::Select(1)]);
    }

    #[test]
    fn end_of_text_is_found_without_reading_the_text() {
        // Text is 5 long, cursor at the end. The app ignores positions past the end.
        let mut tp = pad(5);
        assert_eq!(at(&mut tp, 1, 0), vec![Move::Select(6)]);
        assert_eq!(at(&mut tp, 2, 40), vec![Move::Select(7)]);
        // No confirmation for 150 ms: the end is 5.
        assert_eq!(at(&mut tp, 3, 200), vec![Move::Select(5)]);
        assert_eq!(tp.max(), Some(5));
        assert!(at(&mut tp, 4, 220).is_empty());
        // Moving back left works at once.
        assert_eq!(at(&mut tp, 3, 240), vec![Move::Select(4)]);
    }

    #[test]
    fn slow_confirmations_inside_the_text_are_not_mistaken_for_the_end() {
        let mut tp = pad(0);
        let mut t = 0;
        for s in 1..=20 {
            at(&mut tp, s, t);
            // The app confirms each position 60 ms late.
            if s > 6 {
                tp.selection(i64::from(s - 6), t);
            }
            t += 10;
        }
        assert_eq!(tp.max(), None);
        assert_eq!(at(&mut tp, 21, t + 10), vec![Move::Select(21)]);
    }

    #[test]
    fn text_growing_past_the_end_forgets_it() {
        let mut tp = pad(5);
        at(&mut tp, 1, 0);
        at(&mut tp, 2, 200);
        assert_eq!(tp.max(), Some(5));
        tp.selection(9, 210);
        assert_eq!(tp.max(), None);
    }

    #[test]
    fn unknown_cursor_uses_arrow_keys_until_the_app_reports_it() {
        let mut tp = Trackpad::new(500.0, 100.0, STEP, 30.0, false, None);
        assert_eq!(at(&mut tp, 2, 0), vec![Move::Arrow(Arrow::Right, 2)]);
        assert_eq!(at(&mut tp, 1, 10), vec![Move::Arrow(Arrow::Left, 1)]);
        tp.selection(7, 15);
        assert_eq!(at(&mut tp, 3, 20), vec![Move::Select(9)]);
    }

    #[test]
    fn up_and_down_only_in_multi_line_fields() {
        let mut single = pad(4);
        assert!(single.moved(500.0, 100.0 + 65.0, 0).is_empty());

        let mut multi = Trackpad::new(500.0, 100.0, STEP, 30.0, true, Some(4));
        assert_eq!(
            multi.moved(500.0, 100.0 + 65.0, 0),
            vec![Move::Arrow(Arrow::Down, 2)]
        );
        assert_eq!(
            multi.moved(500.0, 100.0 + 35.0, 10),
            vec![Move::Arrow(Arrow::Up, 1)]
        );
        // Sideways before the app reports the new spot: arrow keys.
        assert_eq!(
            multi.moved(511.0, 100.0 + 35.0, 20),
            vec![Move::Arrow(Arrow::Right, 1)]
        );
        tp_report_then_select(&mut multi);
    }

    fn tp_report_then_select(tp: &mut Trackpad) {
        tp.selection(30, 30);
        assert_eq!(tp.moved(531.0, 135.0, 40), vec![Move::Select(32)]);
    }

    #[test]
    fn negative_cursor_counts_as_unknown() {
        let mut tp = Trackpad::new(0.0, 0.0, STEP, 30.0, false, Some(-1));
        assert_eq!(tp.moved(11.0, 0.0, 0), vec![Move::Arrow(Arrow::Right, 1)]);
    }

    #[test]
    fn nonsense_coordinates_are_ignored() {
        let mut tp = pad(3);
        assert!(tp.moved(f32::NAN, f32::INFINITY, 0).is_empty());
    }
}
