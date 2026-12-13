//! The Material panel: five tabs, one level of detail pages, no animation anywhere.
//!
//! The panel owns its own navigation and scroll state. It draws a full frame in one pass:
//! background, content, then the app bar and the navigation bar over it, so content that
//! scrolls past the band is simply covered instead of clipped. Taps are matched against the
//! boxes collected during that same draw, and a tab switch is visible on the very next frame.

pub mod components;
pub mod gestures;
pub mod navigation;
pub mod screens;
pub mod scroll;
pub mod theme;

use std::time::{Duration, Instant};

use crate::gfx::Canvas;
use crate::i18n::tr;
use crate::model::Status;
use crate::pages::Action;
use crate::settings::Settings;

use gestures::{Axis, Gesture, Tracker};
use navigation::{Detail, Intent, Nav, Tab};
use scroll::Scroll;

/// How long a toast stays on screen. Static, like everything else: it is removed on the next
/// draw after this, with no fade.
pub const TOAST_MS: u128 = 2600;

/// One panel instance, kept alive for as long as the UI runs.
pub struct Panel {
    nav: Nav,
    /// Scroll position per tab, in `Tab::ALL` order.
    scrolls: [Scroll; 5],
    detail_scroll: Scroll,
    tracker: Tracker,
    hits: Vec<(Intent, [f32; 4])>,
    toast: Option<(String, Instant)>,
    /// Set when a gesture asked to leave the panel.
    exit: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Panel::new()
    }
}

impl Panel {
    pub fn new() -> Self {
        Panel {
            nav: Nav::new(),
            scrolls: [Scroll::new(); 5],
            detail_scroll: Scroll::new(),
            tracker: Tracker::new(),
            hits: Vec::new(),
            toast: None,
            exit: false,
        }
    }

    pub fn nav(&self) -> Nav {
        self.nav
    }

    /// Jumps straight to a tab and an optional detail page, used by the preview binary and
    /// by anything that opens the panel on a chosen screen.
    pub fn go(&mut self, tab: Tab, detail: Option<Detail>) {
        self.nav.select(tab);
        self.nav.detail = detail;
        self.detail_scroll = Scroll::new();
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    /// The scroll that belongs to whatever is on screen now.
    fn scroll_mut(&mut self) -> &mut Scroll {
        if self.nav.detail.is_some() {
            &mut self.detail_scroll
        } else {
            &mut self.scrolls[self.nav.tab.index()]
        }
    }

    /// Draws the whole panel and records the hit boxes for the next tap.
    pub fn draw(&mut self, c: &mut Canvas, s: &Status, set: &Settings) {
        components::background(c);
        // The toast clock is read, not animated: an expired one is dropped here.
        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_millis(TOAST_MS as u64) {
                self.toast = None;
            }
        }

        let offset = self.scroll_mut().offset();
        let ctx = screens::Ctx::new(s, set, s.lang, theme::content_top() - offset);
        let out = match self.nav.detail {
            Some(d) => screens::details::draw(c, &ctx, d),
            None => screens::draw(c, &ctx, self.nav.tab),
        };
        self.scroll_mut().set_content(out.height, theme::content_h());

        // Only boxes inside the content band can be tapped: the bars cover the rest.
        let (top, bottom) = (theme::content_top(), theme::content_bottom());
        self.hits = out
            .hits
            .into_iter()
            .filter(|(_, r)| r[1] + r[3] > top + 1.0 && r[1] < bottom - 1.0)
            .collect();

        self.draw_app_bar(c, s);
        self.draw_nav_bar(c, s);
        if let Some((text, _)) = &self.toast {
            components::snackbar(c, text);
        }
    }

    fn draw_app_bar(&mut self, c: &mut Canvas, s: &Status) {
        let lang = s.lang;
        let title = tr(lang, self.nav.title_key());
        let meta = format!("{:02}:{:02} · {}", s.hour, s.minute, if s.carrier.is_empty() { "—" } else { s.carrier.as_str() });
        let trailing = if s.battery_pct { format!("{}%", s.battery) } else { String::new() };
        components::app_bar(c, title, &meta, &trailing);
        if self.nav.detail.is_some() {
            components::draw_icon(c, 18.0, theme::APP_BAR_H / 2.0, 18.0, components::Icon::Back, theme::color::ON_SURFACE);
            self.hits.push((Intent::Back, [0.0, 0.0, 44.0, theme::APP_BAR_H]));
        }
    }

    fn draw_nav_bar(&mut self, c: &mut Canvas, s: &Status) {
        let lang = s.lang;
        let labels: Vec<&str> = Tab::ALL.iter().map(|t| tr(lang, t.title_key())).collect();
        let icons: Vec<components::Icon> = Tab::ALL.iter().map(|t| t.icon()).collect();
        let boxes = components::nav_bar(c, self.nav.active_tab().index(), &labels, &icons);
        for (i, b) in boxes.into_iter().enumerate() {
            self.hits.push((Intent::Tab(Tab::from_index(i)), b));
        }
    }

    /// Applies one intent; router actions are handed back for `actions::run`.
    fn apply(&mut self, intent: Intent) -> Option<Action> {
        match intent {
            Intent::Act(a) => Some(a),
            Intent::Tab(t) => {
                self.nav.select(t);
                None
            }
            Intent::Detail(d) => {
                self.nav.open(d);
                self.detail_scroll = Scroll::new();
                None
            }
            Intent::Back => {
                self.nav.back();
                None
            }
            Intent::Scroll(dy) => {
                self.scroll_mut().step(dy);
                None
            }
        }
    }

    /// A tap at panel coordinates. Returns the router action to run, if any.
    pub fn tap(&mut self, x: f32, y: f32) -> Option<Action> {
        let hit = self.hits.iter().rev().find(|(_, r)| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]).map(|(i, _)| i.clone());
        hit.and_then(|i| self.apply(i))
    }

    /// Horizontal swipe: the next or previous tab, applied at once. A right swipe on the
    /// Dashboard root asks to leave the panel instead of wrapping round to Settings.
    pub fn swipe(&mut self, dir: i8) {
        if dir > 0 && self.at_root() {
            self.exit = true;
            return;
        }
        let t = if dir < 0 { self.nav.tab.next() } else { self.nav.tab.prev() };
        self.nav.select(t);
    }

    /// True once, when the panel was asked to close from its own gesture.
    pub fn take_exit(&mut self) -> bool {
        std::mem::take(&mut self.exit)
    }

    /// A vertical drag; returns true when anything actually moved.
    pub fn drag(&mut self, dy: f32) -> bool {
        self.scroll_mut().drag(dy)
    }

    /// Delegates a finished gesture. Returns an action only for taps on router controls.
    pub fn gesture(&mut self, g: Gesture) -> Option<Action> {
        match g {
            Gesture::Tap { x, y } => self.tap(x, y),
            Gesture::Swipe { axis: Axis::Horizontal, dir } => {
                self.swipe(dir);
                None
            }
            Gesture::Swipe { axis: Axis::Vertical, dir: _ } => {
                // The finger drag has already moved the list; adding a fling here would double
                // count it and make a light touch jump the content.
                None
            }
            Gesture::None => None,
        }
    }

    /// Back button / power key short press: closes the detail page, or reports that the panel
    /// itself should close.
    pub fn back(&mut self) -> bool {
        self.nav.back()
    }

    /// True on the Dashboard with no detail page open: a swipe right from here leaves the panel.
    pub fn at_root(&self) -> bool {
        self.nav.detail.is_none() && self.nav.tab == Tab::Dashboard
    }

    /// Drops any contact in progress, for a caller that takes the gesture over.
    pub fn cancel(&mut self) {
        self.tracker.cancel();
    }

    /// Touch plumbing for callers that do not use [`Tracker`] directly.
    pub fn down(&mut self, x: f32, y: f32) {
        self.tracker.down(x, y);
    }

    pub fn moved(&mut self, x: f32, y: f32) -> bool {
        let (_, dy) = self.tracker.moved(x, y);
        if self.tracker.scrolling() {
            self.drag(dy)
        } else {
            false
        }
    }

    pub fn up(&mut self, x: f32, y: f32) -> Option<Action> {
        let g = self.tracker.up(x, y);
        self.gesture(g)
    }
}

/// Colours of a pressed state are available to callers that draw their own chrome.
pub fn pressed(base: crate::gfx::Rgba) -> crate::gfx::Rgba {
    theme::state_layer(base, true)
}

/// Text helper used by the preview binary to label a screen.
pub fn title_of(detail: Option<Detail>, tab: Tab, lang: crate::i18n::Lang) -> &'static str {
    match detail {
        Some(d) => tr(lang, d.title_key()),
        None => tr(lang, tab.title_key()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Fonts;

    fn fonts() -> Fonts {
        let f = include_bytes!("../../assets/latin-ext-fallback.ttf");
        Fonts::load(f, f).expect("fallback font")
    }

    fn panel_drawn(fonts: &Fonts) -> Panel {
        let s = Status::mock();
        let set = Settings::default();
        let mut p = Panel::new();
        let mut c = Canvas::new(fonts);
        p.draw(&mut c, &s, &set);
        p
    }

    #[test]
    fn every_tab_can_be_tapped_from_the_bar() {
        let fonts = fonts();
        let s = Status::mock();
        let set = Settings::default();
        for (i, tab) in Tab::ALL.iter().enumerate() {
            let mut p = Panel::new();
            let mut c = Canvas::new(&fonts);
            p.draw(&mut c, &s, &set);
            let x = (320.0 / 5.0) * (i as f32 + 0.5);
            let y = 480.0 - 20.0;
            p.tap(x, y);
            assert_eq!(p.nav().tab, *tab);
            assert_eq!(p.nav().detail, None);
        }
    }

    #[test]
    fn a_detail_page_opens_and_closes_with_back() {
        let fonts = fonts();
        let mut p = panel_drawn(&fonts);
        let s = Status::mock();
        let set = Settings::default();
        // Tapping the panel's own back arrow in the app bar.
        p.nav.open(Detail::About);
        let mut c = Canvas::new(&fonts);
        p.draw(&mut c, &s, &set);
        assert_eq!(p.nav().detail, Some(Detail::About));
        let action = p.tap(18.0, 28.0);
        assert_eq!(action, None);
        assert_eq!(p.nav().detail, None);
        assert!(!p.back(), "back with no detail page reports a close");
    }

    #[test]
    fn swipe_moves_between_tabs_instantly() {
        let mut p = Panel::new();
        p.swipe(-1);
        assert_eq!(p.nav().tab, Tab::Network);
        p.swipe(1);
        assert_eq!(p.nav().tab, Tab::Dashboard);
        // Right from the first tab is the panel's own exit, not a wrap round to Settings.
        p.swipe(1);
        assert_eq!(p.nav().tab, Tab::Dashboard);
        assert!(p.take_exit());
        assert!(!p.take_exit(), "the exit flag is reported once");
    }

    #[test]
    fn taps_outside_the_content_band_do_not_fire() {
        let fonts = fonts();
        let mut p = panel_drawn(&fonts);
        // The app bar area holds only the title text for a tab, so nothing should fire.
        assert_eq!(p.tap(160.0, 20.0), None);
        assert_eq!(p.nav().detail, None);
    }

    #[test]
    fn toast_expires_without_any_transition() {
        let fonts = fonts();
        let s = Status::mock();
        let set = Settings::default();
        let mut p = Panel::new();
        p.toast("hello");
        let mut c = Canvas::new(&fonts);
        p.draw(&mut c, &s, &set);
        assert!(p.toast.is_some());
        std::thread::sleep(Duration::from_millis(TOAST_MS as u64 + 50));
        p.draw(&mut c, &s, &set);
        assert!(p.toast.is_none());
    }

    #[test]
    fn bars_cover_the_scrolled_content_at_the_band_edges() {
        let fonts = fonts();
        let s = Status::mock();
        let set = Settings::default();
        let mut p = Panel::new();
        p.drag(-10_000.0);
        let mut c = Canvas::new(&fonts);
        p.draw(&mut c, &s, &set);
        let pm = c.pm.data();
        let px = |x: u32, y: u32| {
            let i = (y * crate::gfx::W + x) as usize * 4;
            (pm[i], pm[i + 1], pm[i + 2])
        };
        // A row scrolled right under the app bar must be fully covered down to the band edge.
        let bg = (17, 19, 24); // color::SURFACE, the app bar fill.
        for y in [0u32, 20, 40, theme::APP_BAR_H as u32 - 2, theme::content_top() as u32 - 2] {
            assert_eq!(px(160, y), bg, "app bar leak at y={y}");
        }
        // The one row at the band edge is the bar divider, never content.
        assert_eq!(px(160, theme::content_top() as u32 - 1), (66, 71, 82), "app bar divider moved");
        // Same for the nav bar, up to the very last row of the screen; its first row is the divider.
        let bg_low = (25, 28, 33); // color::SURFACE_LOW, the nav bar fill.
        let h = crate::gfx::H;
        assert_eq!(px(160, theme::content_bottom() as u32), (66, 71, 82), "nav bar divider moved");
        for y in [theme::content_bottom() as u32 + 2, 432, h - 2, h - 1] {
            assert_eq!(px(160, y), bg_low, "nav bar leak at y={y}");
        }
    }

    #[test]
    fn scroll_never_leaves_the_content_between_two_positions() {
        let mut p = Panel::new();
        p.drag(-10_000.0);
        let off = p.scroll_mut().offset();
        assert!(off.is_finite());
        assert!((0.0..=p.scroll_mut().max()).contains(&off));
    }
}
