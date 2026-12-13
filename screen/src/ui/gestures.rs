//! Touch gestures for the panel: a tap, or a swipe that switches tab.
//!
//! Recognition is immediate. A swipe acts on lift-off; there is no fling, no inertia, no
//! settling curve and nothing scheduled after the finger leaves the glass.

use std::time::Instant;

/// Movement under this (in device pixels) on both axes is still a tap.
pub const TAP_SLOP: f32 = 12.0;
/// A slow but long drag counts as a swipe.
pub const SWIPE_MIN: f32 = 56.0;
/// A quick flick counts from this distance.
pub const FLICK_MIN: f32 = 28.0;
/// "Quick" means the whole contact was shorter than this.
pub const FLICK_MS: u128 = 250.0 as u128;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// What the finger did between press and release.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    /// No contact had started.
    None,
    /// Stillness: act on this point.
    Tap { x: f32, y: f32 },
    /// Direction is +1 (right / down) or -1 (left / up).
    Swipe { axis: Axis, dir: i8 },
}

#[derive(Clone, Copy, Debug)]
struct Start {
    x: f32,
    y: f32,
    at: Instant,
}

/// Tracks one contact at a time.
#[derive(Clone, Copy, Debug)]
pub struct Tracker {
    start: Option<Start>,
    last: (f32, f32),
}

impl Default for Tracker {
    fn default() -> Self {
        Tracker::new()
    }
}

impl Tracker {
    pub const fn new() -> Self {
        Tracker { start: None, last: (0.0, 0.0) }
    }

    pub fn down(&mut self, x: f32, y: f32) {
        self.start = Some(Start { x, y, at: Instant::now() });
        self.last = (x, y);
    }

    pub fn active(&self) -> bool {
        self.start.is_some()
    }

    /// Movement since the previous position, for dragging the content.
    pub fn moved(&mut self, x: f32, y: f32) -> (f32, f32) {
        let delta = (x - self.last.0, y - self.last.1);
        self.last = (x, y);
        delta
    }

    /// Offset from the press point to the latest position.
    pub fn total(&self) -> (f32, f32) {
        match self.start {
            Some(s) => (self.last.0 - s.x, self.last.1 - s.y),
            None => (0.0, 0.0),
        }
    }

    /// True once the contact is clearly a vertical drag, so the content follows the finger.
    pub fn scrolling(&self) -> bool {
        let (dx, dy) = self.total();
        dy.abs() > TAP_SLOP && dy.abs() > dx.abs()
    }

    pub fn up(&mut self, x: f32, y: f32) -> Gesture {
        let Some(start) = self.start.take() else { return Gesture::None };
        let (dx, dy) = (x - start.x, y - start.y);
        if dx.abs() < TAP_SLOP && dy.abs() < TAP_SLOP {
            return Gesture::Tap { x, y };
        }
        match swipe(dx, dy, start.at.elapsed().as_millis() <= FLICK_MS) {
            Some((axis, dir)) => Gesture::Swipe { axis, dir },
            None => Gesture::None,
        }
    }

    pub fn cancel(&mut self) {
        self.start = None;
    }
}

/// Pure swipe classifier: the dominant axis wins, and a short quick flick still counts.
pub fn swipe(dx: f32, dy: f32, fast: bool) -> Option<(Axis, i8)> {
    let (axis, dist, signed) = if dx.abs() >= dy.abs() { (Axis::Horizontal, dx.abs(), dx) } else { (Axis::Vertical, dy.abs(), dy) };
    let long_enough = dist >= SWIPE_MIN || (fast && dist >= FLICK_MIN);
    long_enough.then_some((axis, if signed >= 0.0 { 1 } else { -1 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_movement_is_a_tap_at_the_release_point() {
        let mut t = Tracker::new();
        t.down(100.0, 200.0);
        t.moved(103.0, 202.0);
        match t.up(104.0, 203.0) {
            Gesture::Tap { x, y } => {
                assert_eq!(x, 104.0);
                assert_eq!(y, 203.0);
            }
            other => panic!("expected tap, got {other:?}"),
        }
        assert!(!t.active());
    }

    #[test]
    fn horizontal_drag_switches_tab_while_vertical_drag_scrolls() {
        assert_eq!(swipe(-90.0, 10.0, false), Some((Axis::Horizontal, -1)));
        assert_eq!(swipe(70.0, 12.0, false), Some((Axis::Horizontal, 1)));
        assert_eq!(swipe(4.0, -80.0, false), Some((Axis::Vertical, -1)));
        assert_eq!(swipe(6.0, 80.0, false), Some((Axis::Vertical, 1)));
    }

    #[test]
    fn short_quick_flicks_count_and_slow_short_drags_do_not() {
        assert_eq!(swipe(-40.0, 2.0, true), Some((Axis::Horizontal, -1)));
        assert_eq!(swipe(-40.0, 2.0, false), None);
        assert_eq!(swipe(-10.0, 2.0, true), None);
    }

    #[test]
    fn scrolling_starts_only_after_vertical_slop() {
        let mut t = Tracker::new();
        t.down(50.0, 300.0);
        t.moved(52.0, 305.0);
        assert!(!t.scrolling());
        t.moved(53.0, 330.0);
        assert!(t.scrolling());
        let (dx, dy) = t.moved(53.0, 340.0);
        assert_eq!((dx, dy), (0.0, 10.0));
    }

    #[test]
    fn release_without_press_is_a_no_op() {
        let mut t = Tracker::new();
        assert_eq!(t.up(10.0, 10.0), Gesture::None);
    }

    #[test]
    fn cancel_drops_the_contact() {
        let mut t = Tracker::new();
        t.down(1.0, 1.0);
        t.cancel();
        assert!(!t.active());
        assert_eq!(t.up(2.0, 2.0), Gesture::None);
    }
}
