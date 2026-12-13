//! The tab screens and the detail pages of the Material panel.
//!
//! A screen paints into the shared canvas using absolute y coordinates that already include the
//! scroll offset, records hit boxes for whatever is tappable, and reports how tall its content
//! is. The panel crops the result to the band between the app bar and the navigation bar.

pub mod dashboard;
pub mod details;
pub mod network;
pub mod settings;
pub mod system;
pub mod wifi;

use crate::gfx::{Align, Canvas, FontId, Rgba};
use crate::i18n::Lang;
use crate::model::Status;
use crate::settings::Settings;
use crate::ui::components::{self, Icon};
use crate::ui::navigation::{Intent, Tab};
use crate::ui::theme::{self, color, type_scale};

/// Everything a screen may read while drawing.
pub struct Ctx<'a> {
    pub s: &'a Status,
    pub set: &'a Settings,
    pub lang: Lang,
    /// Left edge of the content column.
    pub x: f32,
    /// Width of the content column.
    pub w: f32,
    /// Canvas y of the first content row, already scrolled.
    pub y0: f32,
}

impl<'a> Ctx<'a> {
    pub fn new(s: &'a Status, set: &'a Settings, lang: Lang, y0: f32) -> Self {
        Ctx { s, set, lang, x: theme::MARGIN, w: theme::content_w(), y0 }
    }
}

/// Hit boxes plus the height the content needs without scrolling.
#[derive(Default)]
pub struct Out {
    pub hits: Vec<(Intent, [f32; 4])>,
    pub height: f32,
}

impl Out {
    pub fn new() -> Self {
        Out::default()
    }

    pub fn hit(&mut self, intent: Intent, rect: [f32; 4]) {
        self.hits.push((intent, rect));
    }
}

/// Draws one tab, or its detail page when `detail` is set.
pub fn draw(c: &mut Canvas, ctx: &Ctx, tab: Tab) -> Out {
    match tab {
        Tab::Dashboard => dashboard::draw(c, ctx),
        Tab::Network => network::draw(c, ctx),
        Tab::Wifi => wifi::draw(c, ctx),
        Tab::System => system::draw(c, ctx),
        Tab::Settings => settings::draw(c, ctx),
    }
}

/// Quick-action tile: icon, label, value. Returns its box.
pub fn tile(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, icon: Icon, label: &str, value: &str, tint: Rgba) -> [f32; 4] {
    components::card(c, x, y, w, h);
    c.circle(x + 24.0, y + 24.0, 14.0, theme::blend(color::SURFACE_CONTAINER, tint.alpha(0.20)));
    components::draw_icon(c, x + 24.0, y + 24.0, 16.0, icon, tint);
    let inner = (w - 24.0).max(0.0);
    let label = components::ellipsize(c, FontId::Sans, label, type_scale::LABEL, inner);
    c.text(FontId::Sans, &label, x + 12.0, y + 54.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let value = components::ellipsize(c, FontId::Sans, value, type_scale::TITLE, inner);
    c.text(FontId::Sans, &value, x + 12.0, y + 70.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    [x, y, w, h]
}

/// A titled card that holds custom content: draws the card and the title, returns the body y.
pub fn titled_card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, title: &str) -> f32 {
    components::card(c, x, y, w, h);
    c.text(FontId::Sans, title, x + theme::CARD_PAD, y + 22.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    y + 34.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Fonts;

    fn fonts() -> Fonts {
        let f = include_bytes!("../../../assets/latin-ext-fallback.ttf");
        Fonts::load(f, f).expect("fallback font")
    }

    fn ctx<'a>(s: &'a Status, set: &'a Settings) -> Ctx<'a> {
        Ctx::new(s, set, s.lang, theme::content_top())
    }

    #[test]
    fn every_tab_draws_and_reports_a_height() {
        let fonts = fonts();
        let s = Status::mock();
        let set = Settings::default();
        for tab in Tab::ALL {
            let mut c = Canvas::new(&fonts);
            let out = draw(&mut c, &ctx(&s, &set), tab);
            assert!(out.height > 0.0, "{tab:?} reported no height");
            assert!(!out.hits.is_empty(), "{tab:?} has nothing tappable");
        }
    }

    #[test]
    fn hit_boxes_stay_inside_the_panel_width() {
        let fonts = fonts();
        let s = Status::mock();
        let set = Settings::default();
        for tab in Tab::ALL {
            let mut c = Canvas::new(&fonts);
            for (intent, r) in draw(&mut c, &ctx(&s, &set), tab).hits {
                assert!(r[0] >= 0.0 && r[0] + r[2] <= 320.5, "{tab:?} {intent:?} is off the panel: {r:?}");
                assert!(r[3] > 0.0 && r[2] > 0.0, "{tab:?} {intent:?} has an empty box");
            }
        }
    }
}
