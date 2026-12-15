//! The emoji panel's sliding grid: emoji in a few rows that move sideways, one
//! section after another, like the iPhone emoji keyboard.
//!
//! Everything about it is decided here: how many rows fit, where each emoji
//! sits, which one a finger touches, how far a drag or a flick slides it, where
//! the section names are pinned and which section is in view. The Android side
//! only draws the cells it is given and passes touches and frame ticks.

use serde::{Deserialize, Serialize};

/// Smallest cell (dp). Rows are as many as fit.
pub const CELL_MIN_DP: f32 = 36.0;
/// Space between two sections (dp).
pub const GAP_DP: f32 = 14.0;
/// Space before the first and after the last column (dp).
pub const PAD_DP: f32 = 6.0;
/// Height of the section names above the grid (dp).
pub const LABEL_DP: f32 = 18.0;
/// A finger must move this far before it counts as sliding, not tapping (dp).
pub const SLOP_DP: f32 = 8.0;
/// Slower flicks than this just stop (dp per millisecond).
pub const MIN_FLING_DP_MS: f32 = 0.15;
/// How fast a flick slows down: speed halves about every 225 ms.
pub const FLING_DECAY_MS: f32 = 325.0;
/// Jumping to a section takes this long.
pub const JUMP_MS: u64 = 260;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Section {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Anim {
    /// Sliding on after a flick, in px per ms (positive = scroll grows).
    Fling { v: f32, last: u64 },
    /// Moving to a section.
    Jump {
        from: f32,
        to: f32,
        start: u64,
        started: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Strip {
    sections: Vec<Section>,
    starts: Vec<usize>,
    total_cols: usize,
    width: f32,
    height: f32,
    density: f32,
    labels: bool,
    rows: usize,
    cell: f32,
    scroll: f32,
    down_x: f32,
    last_x: f32,
    dragging: bool,
    pressed: Option<usize>,
    moves: Vec<(f32, u64)>,
    anim: Option<Anim>,
    section_in_view: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct StripOut {
    /// Draw again.
    #[serde(skip_serializing_if = "is_false")]
    pub redraw: bool,
    /// Keep asking for frames (`strip.tick`) until this is false.
    #[serde(skip_serializing_if = "is_false")]
    pub animating: bool,
    /// The emoji that was tapped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick: Option<String>,
    /// A different section came into view.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<usize>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub e: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Label {
    pub t: String,
    pub x: f32,
    pub y: f32,
}

/// What to draw right now: only the cells that are on screen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StripFrame {
    pub cell: f32,
    pub cells: Vec<Cell>,
    pub labels: Vec<Label>,
    /// Top-left corner of the pressed cell, if a finger is on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed: Option<(f32, f32)>,
    pub empty: bool,
}

impl Default for Strip {
    fn default() -> Self {
        Self::new()
    }
}

impl Strip {
    pub fn new() -> Self {
        Strip {
            sections: Vec::new(),
            starts: Vec::new(),
            total_cols: 0,
            width: 0.0,
            height: 0.0,
            density: 1.0,
            labels: true,
            rows: 1,
            cell: CELL_MIN_DP,
            scroll: 0.0,
            down_x: 0.0,
            last_x: 0.0,
            dragging: false,
            pressed: None,
            moves: Vec::new(),
            anim: None,
            section_in_view: None,
        }
    }

    fn dp(&self, v: f32) -> f32 {
        v * self.density
    }

    fn label_h(&self) -> f32 {
        if self.labels {
            self.dp(LABEL_DP)
        } else {
            0.0
        }
    }

    /// New content: starts at the beginning.
    pub fn set_sections(&mut self, sections: Vec<Section>, labels: bool) -> StripOut {
        self.sections = sections
            .into_iter()
            .map(|mut s| {
                s.items.retain(|e| !e.trim().is_empty());
                s
            })
            .filter(|s| !s.items.is_empty())
            .collect();
        self.labels = labels;
        self.scroll = 0.0;
        self.anim = None;
        self.pressed = None;
        self.dragging = false;
        self.section_in_view = None;
        self.relayout();
        let mut out = StripOut {
            redraw: true,
            ..Default::default()
        };
        self.report(&mut out);
        out
    }

    pub fn set_size(&mut self, width: f32, height: f32, density: f32) -> StripOut {
        let ok = |v: f32| v.is_finite() && v >= 0.0;
        self.width = if ok(width) { width } else { 0.0 };
        self.height = if ok(height) { height } else { 0.0 };
        self.density = if density.is_finite() && density > 0.1 {
            density
        } else {
            1.0
        };
        self.relayout();
        self.scroll = self.clamp(self.scroll);
        let mut out = StripOut {
            redraw: true,
            ..Default::default()
        };
        self.report(&mut out);
        out
    }

    fn relayout(&mut self) {
        let grid_h = self.height - self.label_h();
        let min = self.dp(CELL_MIN_DP);
        if grid_h <= 0.0 {
            self.rows = 1;
            self.cell = min;
        } else {
            self.rows = ((grid_h / min) as usize).max(1);
            self.cell = grid_h / self.rows as f32;
        }
        self.starts.clear();
        let mut col = 0;
        for s in &self.sections {
            self.starts.push(col);
            col += s.items.len().div_ceil(self.rows);
        }
        self.total_cols = col;
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    fn section_of_col(&self, col: usize) -> usize {
        match self.starts.binary_search(&col) {
            Ok(i) => {
                // Empty sections are filtered out, so starts are distinct.
                i
            }
            Err(i) => i.saturating_sub(1),
        }
    }

    /// Left edge of a column in content coordinates.
    fn col_x(&self, col: usize) -> f32 {
        self.dp(PAD_DP) + col as f32 * self.cell + self.section_of_col(col) as f32 * self.dp(GAP_DP)
    }

    fn content_width(&self) -> f32 {
        if self.total_cols == 0 {
            0.0
        } else {
            self.col_x(self.total_cols - 1) + self.cell + self.dp(PAD_DP)
        }
    }

    fn max_scroll(&self) -> f32 {
        (self.content_width() - self.width).max(0.0)
    }

    fn clamp(&self, v: f32) -> f32 {
        if v.is_finite() {
            v.clamp(0.0, self.max_scroll())
        } else {
            0.0
        }
    }

    /// The section filling the left third of the view.
    fn section_at_scroll(&self) -> Option<usize> {
        if self.sections.is_empty() {
            return None;
        }
        if self.width > 0.0 && self.scroll >= self.max_scroll() - 1.0 && self.max_scroll() > 0.0 {
            return Some(self.sections.len() - 1);
        }
        let mid = self.scroll + self.width / 3.0;
        let mut s = 0;
        while s + 1 < self.starts.len() && self.col_x(self.starts[s + 1]) <= mid {
            s += 1;
        }
        Some(s)
    }

    fn report(&mut self, out: &mut StripOut) {
        let now = self.section_at_scroll();
        if now != self.section_in_view {
            self.section_in_view = now;
            out.section = now;
        }
    }

    // ---------- touches ----------

    /// The emoji under a point, as (section, index).
    fn hit(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let top = self.label_h();
        if y < top || x < 0.0 || x > self.width {
            return None;
        }
        let row = ((y - top) / self.cell) as usize;
        if row >= self.rows {
            return None;
        }
        let cx = x + self.scroll;
        for (si, s) in self.sections.iter().enumerate() {
            let x0 = self.col_x(self.starts[si]);
            let cols = s.items.len().div_ceil(self.rows);
            if cx >= x0 && cx < x0 + cols as f32 * self.cell {
                let col = ((cx - x0) / self.cell) as usize;
                let i = col * self.rows + row;
                return (i < s.items.len()).then_some((si, i));
            }
        }
        None
    }

    fn flat(&self, si: usize, i: usize) -> usize {
        self.sections[..si]
            .iter()
            .map(|s| s.items.len())
            .sum::<usize>()
            + i
    }

    fn by_flat(&self, mut f: usize) -> Option<(usize, usize)> {
        for (si, s) in self.sections.iter().enumerate() {
            if f < s.items.len() {
                return Some((si, f));
            }
            f -= s.items.len();
        }
        None
    }

    pub fn down(&mut self, x: f32, y: f32, t: u64) -> StripOut {
        self.anim = None;
        self.down_x = x;
        self.last_x = x;
        self.dragging = false;
        self.moves.clear();
        self.moves.push((x, t));
        self.pressed = self.hit(x, y).map(|(si, i)| self.flat(si, i));
        StripOut {
            redraw: true,
            ..Default::default()
        }
    }

    pub fn moved(&mut self, x: f32, t: u64) -> StripOut {
        let mut out = StripOut::default();
        if !self.dragging && (x - self.down_x).abs() > self.dp(SLOP_DP) {
            self.dragging = true;
            if self.pressed.take().is_some() {
                out.redraw = true;
            }
        }
        if self.dragging {
            let before = self.scroll;
            self.scroll = self.clamp(self.scroll + (self.last_x - x));
            out.redraw |= self.scroll != before;
            self.report(&mut out);
        }
        self.last_x = x;
        self.moves.push((x, t));
        // Only the last 100 ms decide the flick speed.
        let keep_from = t.saturating_sub(100);
        self.moves.retain(|m| m.1 >= keep_from);
        out
    }

    pub fn up(&mut self, x: f32, t: u64) -> StripOut {
        let mut out = self.moved(x, t);
        out.redraw = true;
        if self.dragging {
            if let (Some(first), Some(last)) = (self.moves.first(), self.moves.last()) {
                let dt = last.1.saturating_sub(first.1) as f32;
                if dt > 0.0 {
                    // Finger moving left slides the content right (scroll grows).
                    let v = -(last.0 - first.0) / dt;
                    if v.abs() >= self.dp(MIN_FLING_DP_MS) && self.max_scroll() > 0.0 {
                        self.anim = Some(Anim::Fling { v, last: t });
                        out.animating = true;
                    }
                }
            }
        } else if let Some(f) = self.pressed {
            if let Some((si, i)) = self.by_flat(f) {
                out.pick = Some(self.sections[si].items[i].clone());
            }
        }
        self.pressed = None;
        self.dragging = false;
        self.moves.clear();
        out
    }

    pub fn cancel(&mut self) -> StripOut {
        self.pressed = None;
        self.dragging = false;
        self.moves.clear();
        StripOut {
            redraw: true,
            ..Default::default()
        }
    }

    /// Slides to a section (a category icon was tapped).
    pub fn jump_to(&mut self, section: usize, t: u64) -> StripOut {
        let Some(&col) = self.starts.get(section) else {
            return StripOut::default();
        };
        let to = self.clamp(self.col_x(col) - self.dp(PAD_DP));
        self.anim = Some(Anim::Jump {
            from: self.scroll,
            to,
            start: t,
            started: false,
        });
        StripOut {
            animating: true,
            ..Default::default()
        }
    }

    /// One animation frame.
    pub fn tick(&mut self, t: u64) -> StripOut {
        let mut out = StripOut::default();
        let Some(anim) = self.anim else {
            return out;
        };
        let before = self.scroll;
        match anim {
            Anim::Fling { v, last } => {
                let dt = t.saturating_sub(last) as f32;
                // Distance covered while the speed decays exponentially.
                let decay = (-dt / FLING_DECAY_MS).exp();
                let travel = v * FLING_DECAY_MS * (1.0 - decay);
                let v2 = v * decay;
                self.scroll = self.clamp(self.scroll + travel);
                let hit_edge = self.scroll <= 0.0 || self.scroll >= self.max_scroll();
                if v2.abs() < self.dp(0.02) || hit_edge {
                    self.anim = None;
                } else {
                    self.anim = Some(Anim::Fling { v: v2, last: t });
                }
            }
            Anim::Jump {
                from,
                to,
                start,
                started,
            } => {
                // The first frame may come a little later than the tap: start from it.
                let start = if started { start } else { t };
                let p = (t.saturating_sub(start) as f32 / JUMP_MS as f32).min(1.0);
                let ease = 1.0 - (1.0 - p).powi(3);
                self.scroll = self.clamp(from + (to - from) * ease);
                self.anim = if p >= 1.0 {
                    None
                } else {
                    Some(Anim::Jump {
                        from,
                        to,
                        start,
                        started: true,
                    })
                };
            }
        }
        out.redraw = self.scroll != before;
        out.animating = self.anim.is_some();
        self.report(&mut out);
        out
    }

    // ---------- drawing ----------

    pub fn frame(&self) -> StripFrame {
        let top = self.label_h();
        let mut cells = Vec::new();
        let mut labels = Vec::new();
        let mut pressed = None;
        let mut flat = 0;
        for (si, s) in self.sections.iter().enumerate() {
            let cols = s.items.len().div_ceil(self.rows);
            let x0 = self.col_x(self.starts[si]) - self.scroll;
            let x1 = x0 + cols as f32 * self.cell;
            if x1 >= 0.0 && x0 <= self.width {
                for (i, e) in s.items.iter().enumerate() {
                    let x = x0 + (i / self.rows) as f32 * self.cell;
                    if x + self.cell < 0.0 || x > self.width {
                        continue;
                    }
                    let y = top + (i % self.rows) as f32 * self.cell;
                    if self.pressed == Some(flat + i) {
                        pressed = Some((x, y));
                    }
                    cells.push(Cell { e: e.clone(), x, y });
                }
                if self.labels && !s.name.is_empty() {
                    // Pinned to the left edge while the section is in view,
                    // pushed out by the next one. Text width is not known
                    // here, so it is estimated from the label font (11 dp).
                    let name = s.name.to_uppercase();
                    let w = name.chars().count() as f32 * self.dp(7.0);
                    let left = self.dp(PAD_DP + 4.0);
                    let x = (x0 + self.dp(4.0)).max(left).min(x1 - w - self.dp(4.0));
                    if x + w >= 0.0 && x <= self.width {
                        labels.push(Label {
                            t: name,
                            x,
                            y: top - self.dp(5.0),
                        });
                    }
                }
            }
            flat += s.items.len();
        }
        StripFrame {
            cell: self.cell,
            cells,
            labels,
            pressed,
            empty: self.sections.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sec(name: &str, n: usize) -> Section {
        Section {
            name: name.into(),
            items: (0..n).map(|i| format!("e{name}{i}")).collect(),
        }
    }

    /// 400 x 133 px at density 1: label 18, grid 115 -> 3 rows of 38.3.
    fn strip() -> Strip {
        let mut s = Strip::new();
        s.set_size(400.0, 133.0, 1.0);
        s.set_sections(vec![sec("a", 10), sec("b", 30), sec("c", 50)], true);
        s
    }

    #[test]
    fn rows_fit_the_height() {
        let s = strip();
        assert_eq!(s.rows(), 3);
        let mut one = Strip::new();
        one.set_size(400.0, 48.0, 1.0);
        one.set_sections(vec![sec("x", 5)], false);
        assert_eq!(one.rows(), 1);
        // A phone at density 2.75 gets the same number of rows for the same dp.
        let mut hd = Strip::new();
        hd.set_size(1100.0, 133.0 * 2.75, 2.75);
        hd.set_sections(vec![sec("a", 10)], true);
        assert_eq!(hd.rows(), 3);
    }

    #[test]
    fn tapping_picks_the_emoji_under_the_finger() {
        let mut s = strip();
        let cell = s.frame().cell;
        // First section, column 0, row 1 -> item 1.
        s.down(6.0 + cell / 2.0, 18.0 + cell * 1.5, 0);
        let o = s.up(6.0 + cell / 2.0, 30);
        assert_eq!(o.pick.as_deref(), Some("ea1"));
        // Second column, row 0 -> item 3.
        s.down(6.0 + cell * 1.5, 18.0 + cell / 2.0, 100);
        assert_eq!(s.up(6.0 + cell * 1.5, 130).pick.as_deref(), Some("ea3"));
        // The names row and empty cells pick nothing.
        s.down(20.0, 5.0, 200);
        assert_eq!(s.up(20.0, 230).pick, None);
    }

    #[test]
    fn sliding_moves_sideways_and_does_not_pick() {
        let mut s = strip();
        s.down(300.0, 60.0, 0);
        s.moved(250.0, 16);
        let o = s.up(150.0, 200);
        assert_eq!(o.pick, None);
        assert!(s.scroll() > 140.0, "slid {}", s.scroll());
    }

    #[test]
    fn small_wobbles_still_count_as_taps() {
        let mut s = strip();
        s.down(30.0, 40.0, 0);
        s.moved(33.0, 10);
        let o = s.up(33.0, 40);
        assert!(o.pick.is_some());
        assert_eq!(s.scroll(), 0.0);
    }

    #[test]
    fn it_never_slides_past_the_ends() {
        let mut s = strip();
        s.down(10.0, 60.0, 0);
        s.up(390.0, 100);
        assert_eq!(s.scroll(), 0.0);
        for t in 0..20 {
            s.down(390.0, 60.0, t * 1000);
            s.up(10.0, t * 1000 + 300);
        }
        let max = s.max_scroll();
        assert!(max > 0.0);
        assert!(s.scroll() <= max + 0.01);
    }

    #[test]
    fn a_flick_keeps_sliding_and_slows_down() {
        let mut s = strip();
        s.down(380.0, 60.0, 0);
        s.moved(300.0, 40);
        let o = s.up(200.0, 80);
        assert!(o.animating);
        let after_up = s.scroll();
        let mut t = 80;
        let mut last_step = f32::MAX;
        let mut frames = 0;
        loop {
            t += 16;
            let before = s.scroll();
            let o = s.tick(t);
            let step = s.scroll() - before;
            assert!(step <= last_step + 0.01, "slows down");
            last_step = step;
            frames += 1;
            if !o.animating || frames > 500 {
                break;
            }
        }
        assert!(s.scroll() > after_up + 50.0, "kept sliding");
        assert!(frames < 500, "it stops");
    }

    #[test]
    fn a_touch_stops_a_flick() {
        let mut s = strip();
        s.down(380.0, 60.0, 0);
        s.up(200.0, 60);
        s.tick(76);
        s.down(100.0, 60.0, 90);
        let o = s.tick(106);
        assert!(!o.animating);
    }

    #[test]
    fn sections_report_as_they_come_into_view() {
        let mut s = strip();
        let o = s.set_sections(vec![sec("a", 10), sec("b", 30), sec("c", 50)], true);
        assert_eq!(o.section, Some(0));
        s.down(390.0, 60.0, 0);
        let mut seen = Vec::new();
        let mut x = 390.0;
        let mut t = 0;
        while x > 50.0 {
            x -= 20.0;
            t += 16;
            if let Some(sec) = s.moved(x, t).section {
                seen.push(sec);
            }
        }
        assert_eq!(seen.first(), Some(&1));
    }

    #[test]
    fn jumping_to_a_section_eases_there() {
        let mut s = strip();
        let o = s.jump_to(2, 1000);
        assert!(o.animating);
        let mut t = 1000;
        let mut last = None;
        for _ in 0..40 {
            t += 16;
            let o = s.tick(t);
            if o.section.is_some() {
                last = o.section;
            }
            if !o.animating {
                break;
            }
        }
        assert_eq!(last, Some(2));
        assert!(s.tick(t + 16).section.is_none(), "nothing more to report");
        // Unknown sections do nothing.
        assert!(!s.jump_to(99, t).animating);
    }

    #[test]
    fn only_visible_cells_are_drawn() {
        let s = strip();
        let f = s.frame();
        assert!(!f.cells.is_empty());
        assert!(f.cells.len() < 90);
        assert!(f.cells.iter().all(|c| c.x + f.cell >= 0.0 && c.x <= 400.0));
        assert_eq!(f.labels[0].t, "A");
        assert!(!f.empty);
    }

    #[test]
    fn the_name_of_the_section_in_view_stays_pinned() {
        let mut s = strip();
        // Slide so that section b fills the view.
        s.down(390.0, 60.0, 0);
        s.up(150.0, 1000);
        assert!(s.scroll() > 200.0);
        let f = s.frame();
        let b = f.labels.iter().find(|l| l.t == "B").expect("label B");
        assert!(b.x >= 0.0 && b.x < 40.0, "pinned left at {}", b.x);
    }

    #[test]
    fn the_pressed_cell_is_highlighted_until_release() {
        let mut s = strip();
        s.down(20.0, 40.0, 0);
        assert!(s.frame().pressed.is_some());
        s.up(20.0, 30);
        assert!(s.frame().pressed.is_none());
    }

    #[test]
    fn empty_content_and_bad_sizes_are_safe() {
        let mut s = Strip::new();
        s.set_sections(vec![sec("x", 0)], true);
        assert!(s.frame().empty);
        s.down(10.0, 10.0, 0);
        assert_eq!(s.up(10.0, 5).pick, None);
        assert!(!s.tick(20).animating);
        s.set_size(f32::NAN, -5.0, 0.0);
        s.set_sections(vec![sec("y", 3)], true);
        let _ = s.frame();
        s.down(f32::INFINITY, 1.0, 0);
        s.up(f32::NAN, 1);
    }
}
