//! What moves in the window: each part glides from where it is seen to where it belongs.
//! Pure sums, stepped by the time gone by, so that it takes as long on a slow screen as on a fast one.

use crate::paint::{px, Hit, Layout, Rect};

/// How things should end up.
pub struct Goal<'a> {
    pub layout: &'a Layout,
    /// The tabs' numbers, in order.
    pub tabs: &'a [u32],
    pub active: usize,
    pub hover: Hit,
    pub progress: u8,
    pub editing: bool,
    /// Where the hand holds the open tab.
    pub held: Option<i32>,
    /// No motion was asked for in Windows, or the colours allow no shades: straight to the end.
    pub still: bool,
}

#[derive(Default)]
pub struct Motion {
    /// How lit each part is, from 0 to 1.
    glow: Vec<(Hit, f32)>,
    /// Number, left and width of each tab as seen.
    seats: Vec<(u32, f32, f32)>,
    plus: f32,
    /// The line of a page on its way: how far, and how strong.
    pub line: (f32, f32),
    /// How far the field's frame has turned red.
    pub edge: f32,
    /// Whose line it is, and what it was told last.
    of: (u32, u8),
    size: (i32, i32),
}

/// Goes part of the way; says whether it moved.
fn glide(v: &mut f32, to: f32, part: f32, near: f32) -> bool {
    if *v == to {
        return false;
    }
    *v += (to - *v) * part;
    if (to - *v).abs() < near {
        *v = to;
    }
    true
}

impl Motion {
    /// Moves everything on by `dt` seconds. Gives the places to draw again: none when all is at rest.
    pub fn step(&mut self, dt: f32, g: &Goal) -> Vec<Rect> {
        let l = g.layout;
        let p = |v| px(v, l.scale);
        let part = |seconds: f32| if g.still { 1.0 } else { 1.0 - (-dt / seconds).exp() };
        let mut dirty = Vec::new();

        // The places of the tabs are not theirs any more once the order changes.
        if !self.seats.iter().map(|s| s.0).eq(g.tabs.iter().copied()) {
            self.glow.retain(|(h, _)| !matches!(h, Hit::Tab(_) | Hit::CloseTab(_)));
        }
        let under = if let Hit::CloseTab(i) = g.hover { Hit::Tab(i) } else { Hit::None };
        for h in [g.hover, under] {
            if h != Hit::None && !self.glow.iter().any(|x| x.0 == h) {
                self.glow.push((h, 0.0));
            }
        }
        for (h, v) in &mut self.glow {
            let on = *h == g.hover || *h == under;
            if glide(v, on as i32 as f32, part(0.04), 0.02) {
                dirty.extend(l.rect(if let Hit::CloseTab(i) = *h { Hit::Tab(i) } else { *h }));
            }
        }
        self.glow.retain(|(h, v)| *v > 0.0 || *h == g.hover || *h == under);

        // While the window is being resized the tabs stay with its edge.
        let at_once = g.still || self.seats.is_empty() || self.size != (l.width, l.scale);
        self.size = (l.width, l.scale);
        let slide = if at_once { 1.0 } else { part(0.05) };
        // From where to where the strip has changed.
        let (mut from, mut to) = (i32::MAX, 0);
        let mut touch = |a: f32, b: f32| (from, to) = (from.min(a.floor() as i32), to.max(b.ceil() as i32));
        let mut moved = false;
        let old = std::mem::take(&mut self.seats);
        for (_, x, w) in old.iter().filter(|s| !g.tabs.contains(&s.0)) {
            touch(*x, x + w);
            moved = true;
        }
        for (i, (id, r)) in g.tabs.iter().zip(&l.tabs).enumerate() {
            let seat = old.iter().find(|s| s.0 == *id);
            // A new one opens from the width that shows its cross and grows.
            let (_, mut x, mut w) = seat.copied().unwrap_or((*id, r.x as f32, r.w.min(p(76)) as f32));
            let was = (x, w);
            let held = g.held.filter(|_| i == g.active);
            let slid = glide(&mut x, held.unwrap_or(r.x) as f32, if held.is_some() { 1.0 } else { slide }, 0.5);
            let grown = glide(&mut w, r.w as f32, slide, 0.5);
            if seat.is_none() || slid || grown {
                moved = true;
                touch(was.0.min(x), (was.0 + was.1).max(x + w));
            }
            self.seats.push((*id, x, w));
        }
        if let Some(plus) = l.rect(Hit::Plus) {
            let was = self.plus;
            moved |= glide(&mut self.plus, plus.x as f32, slide, 0.5);
            if let Some((_, x, w)) = self.seats.last().filter(|_| g.held.is_none()) {
                self.plus = self.plus.max(x + w);
            }
            if self.plus != was {
                touch(self.plus.min(was), self.plus.max(was) + plus.w as f32);
            }
        }
        if moved {
            // A pixel more: the line between two tabs belongs to the one before.
            dirty.push(Rect { x: from.saturating_sub(1).max(0), y: 0, w: to + 2 - from.saturating_sub(1).max(0), h: l.strip });
        }

        let of = (g.tabs.get(g.active).copied().unwrap_or(0), g.progress);
        let (far, strong) = match g.progress { 0 => (1.0, 0.0), 1 => (0.25, 1.0), _ => (0.67, 1.0) };
        let before = self.line;
        if of.0 != self.of.0 || g.still {
            self.line = (far, strong);
        } else {
            if g.progress > 0 && self.of.1 == 0 {
                self.line.0 = 0.0;
            }
            if g.progress > 0 {
                self.line.1 = 1.0;
            }
            glide(&mut self.line.0, far, part(if g.progress > 0 { 0.12 } else { 0.05 }), 0.001);
            glide(&mut self.line.1, strong, part(0.1), 0.02);
        }
        self.of = of;
        if self.line != before {
            dirty.push(Rect { x: 0, y: l.strip + p(44) - p(2), w: l.width, h: p(2) });
        }

        if glide(&mut self.edge, g.editing as i32 as f32, part(0.04), 0.02) {
            dirty.push(l.field);
        }
        dirty
    }

    pub fn glow(&self, h: Hit) -> f32 {
        self.glow.iter().find(|x| x.0 == h).map_or(0.0, |x| x.1)
    }

    /// The layout as it is seen now. Clicks and screen readers go by the real one.
    pub fn seen(&self, l: &Layout) -> Layout {
        let mut l = l.clone();
        if self.seats.len() == l.tabs.len() {
            for (r, (_, x, w)) in l.tabs.iter_mut().zip(&self.seats) {
                (r.x, r.w) = (x.round() as i32, w.round() as i32);
            }
            if let Some((_, r)) = l.parts.iter_mut().find(|p| p.0 == Hit::Plus) {
                r.x = self.plus.round() as i32;
            }
        }
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal<'a>(layout: &'a Layout, tabs: &'a [u32]) -> Goal<'a> {
        Goal { layout, tabs, active: 0, hover: Hit::None, progress: 0, editing: false, held: None, still: false }
    }

    /// Frames until nothing moves, at `hz` a second.
    fn rest(m: &mut Motion, g: &Goal, hz: f32) -> usize {
        (0..10_000).find(|_| m.step(1.0 / hz, g).is_empty()).expect("it never rests")
    }

    fn places(l: &Layout) -> Vec<(i32, i32)> {
        l.tabs.iter().map(|r| (r.x, r.w)).collect()
    }

    #[test]
    fn it_ends_where_the_layout_says_and_rests() {
        for hz in [30.0, 60.0, 144.0, 240.0] {
            let mut m = Motion::default();
            let (two, nine) = (Layout::new(1000, 96, 2, false, 0, false), Layout::new(1000, 96, 9, false, 0, false));
            rest(&mut m, &goal(&two, &[1, 2]), hz);
            assert_eq!(places(&m.seen(&two)), places(&two), "the first ones do not move");
            let ids = [1, 3, 4, 5, 2, 6, 7, 8, 9];
            let g = Goal { hover: Hit::CloseTab(1), progress: 1, editing: true, ..goal(&nine, &ids) };
            let frames = rest(&mut m, &g, hz);
            assert!(frames as f32 / hz < 1.2, "{frames} frames at {hz}");
            assert_eq!(places(&m.seen(&nine)), places(&nine));
            assert_eq!(m.seen(&nine).rect(Hit::Plus), nine.rect(Hit::Plus));
            assert_eq!((m.glow(Hit::Tab(1)), m.glow(Hit::CloseTab(1)), m.edge, m.line), (1.0, 1.0, 1.0, (0.25, 1.0)));
            rest(&mut m, &goal(&two, &[2, 1]), hz);
            assert_eq!((places(&m.seen(&two)), m.line.1, m.edge, m.glow.len()), (places(&two), 0.0, 0.0, 0));
        }
    }

    #[test]
    fn without_motion_one_step_is_enough() {
        let mut m = Motion::default();
        let (one, two) = (Layout::new(1000, 96, 1, false, 0, false), Layout::new(1000, 96, 2, false, 0, false));
        m.step(0.016, &goal(&one, &[1]));
        let g = Goal { hover: Hit::Menu, progress: 2, editing: true, still: true, ..goal(&two, &[2, 1]) };
        assert!(!m.step(0.016, &g).is_empty() && m.step(0.016, &g).is_empty());
        assert_eq!((places(&m.seen(&two)), m.glow(Hit::Menu)), (places(&two), 1.0));
    }

    #[test]
    fn a_held_tab_is_under_the_hand_and_a_resized_window_does_not_wait() {
        let mut m = Motion::default();
        let l = Layout::new(1000, 96, 3, false, 0, false);
        rest(&mut m, &goal(&l, &[1, 2, 3]), 60.0);
        m.step(0.016, &Goal { held: Some(57), ..goal(&l, &[1, 2, 3]) });
        assert_eq!(m.seen(&l).tabs[0].x, 57);
        m.step(0.016, &goal(&l, &[1, 2, 3]));
        assert!((1..57).contains(&m.seen(&l).tabs[0].x), "let go, it slides home");
        let small = Layout::new(600, 96, 3, false, 0, false);
        m.step(0.016, &goal(&small, &[1, 2, 3]));
        assert_eq!(places(&m.seen(&small)), places(&small));
    }

    #[test]
    fn another_tab_brings_its_own_line_at_once() {
        let mut m = Motion::default();
        let l = Layout::new(1000, 96, 2, false, 0, false);
        rest(&mut m, &Goal { progress: 2, ..goal(&l, &[1, 2]) }, 60.0);
        m.step(0.016, &Goal { active: 1, ..goal(&l, &[1, 2]) });
        assert_eq!(m.line.1, 0.0);
    }
}
