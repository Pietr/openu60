//! Vertical scrolling without momentum.
//!
//! The offset follows the finger while it is down and stops dead on lift-off. Clamping happens
//! on every update, so the content can never be left between two positions or overshoot the
//! ends. There is no rubber band and no settle step.

/// Scroll state of one screen. Each tab keeps its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    offset: f32,
    max: f32,
}

impl Scroll {
    pub const fn new() -> Self {
        Scroll { offset: 0.0, max: 0.0 }
    }

    /// Pixels scrolled from the top of the content.
    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// Largest offset allowed by the current content height.
    pub fn max(&self) -> f32 {
        self.max
    }

    /// Tells the scroll how tall the content and the viewport are; clamps the offset at once.
    pub fn set_content(&mut self, content_height: f32, viewport_height: f32) {
        self.max = (content_height - viewport_height).max(0.0);
        self.clamp();
    }

    /// Moves by a finger delta (positive = finger moved down = content moves down).
    /// Returns true when the visible offset actually changed.
    pub fn drag(&mut self, dy: f32) -> bool {
        let before = self.offset;
        self.offset -= dy;
        self.clamp();
        (self.offset - before).abs() > 0.005
    }

    /// Moves by a wheel-like step, positive scrolling down.
    pub fn step(&mut self, delta: f32) -> bool {
        let before = self.offset;
        self.offset += delta;
        self.clamp();
        (self.offset - before).abs() > 0.005
    }

    pub fn to_top(&mut self) {
        self.offset = 0.0;
    }

    /// 0 at the top, 1 at the end; 0 when everything fits.
    pub fn fraction(&self) -> f32 {
        if self.max <= 0.0 {
            0.0
        } else {
            (self.offset / self.max).clamp(0.0, 1.0)
        }
    }

    pub fn at_top(&self) -> bool {
        self.offset <= 0.5
    }

    pub fn at_end(&self) -> bool {
        self.offset >= self.max - 0.5
    }

    fn clamp(&mut self) {
        if !self.offset.is_finite() {
            self.offset = 0.0;
        }
        self.offset = self.offset.clamp(0.0, self.max);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_content_never_scrolls() {
        let mut s = Scroll::new();
        s.set_content(200.0, 372.0);
        assert_eq!(s.max(), 0.0);
        assert!(!s.drag(-80.0));
        assert_eq!(s.offset(), 0.0);
    }

    #[test]
    fn drag_follows_the_finger_and_stops_at_the_ends() {
        let mut s = Scroll::new();
        s.set_content(800.0, 372.0);
        assert_eq!(s.max(), 428.0);
        assert!(s.drag(-100.0));
        assert_eq!(s.offset(), 100.0);
        // Further drags clamp at the end, and the overshoot is not remembered.
        assert!(s.drag(-5000.0));
        assert_eq!(s.offset(), 428.0);
        assert!(s.at_end());
        assert!(!s.drag(-10.0));
        assert!(s.drag(5000.0));
        assert_eq!(s.offset(), 0.0);
        assert!(s.at_top());
    }

    #[test]
    fn shrink_after_rotation_clamps_back() {
        let mut s = Scroll::new();
        s.set_content(800.0, 372.0);
        s.drag(-300.0);
        assert_eq!(s.offset(), 300.0);
        s.set_content(300.0, 372.0);
        assert_eq!(s.offset(), 0.0);
        assert_eq!(s.fraction(), 0.0);
    }

    #[test]
    fn fraction_reports_position() {
        let mut s = Scroll::new();
        s.set_content(744.0, 372.0);
        assert_eq!(s.max(), 372.0);
        s.step(186.0);
        assert!((s.fraction() - 0.5).abs() < 0.01);
        s.to_top();
        assert_eq!(s.fraction(), 0.0);
    }

    #[test]
    fn non_finite_offsets_are_ignored() {
        let mut s = Scroll::new();
        s.set_content(800.0, 372.0);
        s.drag(f32::NEG_INFINITY);
        assert_eq!(s.offset(), 0.0);
        s.drag(-50.0);
        s.drag(f32::NAN);
        assert!(s.offset().is_finite());
    }
}
