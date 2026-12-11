//! Language selection screens:
//! - First-run full-screen picker (`draw_setup`), shown only when no language is saved yet.
//! - Settings sub-page (`draw_settings`), accessible anytime from Settings -> Language.

use super::{back_header, button, Action, Hits};
use crate::gfx::{palette, rounded_rect, Align, Canvas, FontId, Rgba};
use crate::i18n::{tr, Lang};
use crate::model::Status;

pub fn draw_globe(c: &mut Canvas, cx: f32, cy: f32, r: f32, col: Rgba) {
    if let Some(circle) = tiny_skia::PathBuilder::from_circle(cx, cy, r) {
        c.stroke_path(&circle, col, 1.8);
    }
    let mut h = tiny_skia::PathBuilder::new();
    h.move_to(cx - r, cy);
    h.line_to(cx + r, cy);
    if let Some(p) = h.finish() {
        c.stroke_path(&p, col.alpha(0.85), 1.3);
    }
    let mut v = tiny_skia::PathBuilder::new();
    v.move_to(cx, cy - r);
    v.cubic_to(cx + r * 0.55, cy - r * 0.5, cx + r * 0.55, cy + r * 0.5, cx, cy + r);
    v.cubic_to(cx - r * 0.55, cy + r * 0.5, cx - r * 0.55, cy - r * 0.5, cx, cy - r);
    if let Some(p) = v.finish() {
        c.stroke_path(&p, col.alpha(0.85), 1.3);
    }
}

fn draw_lang_card(c: &mut Canvas, x: f32, y: f32, w: f32, lang: Lang, selected: bool) -> [f32; 4] {
    let h = 62.0;
    if selected {
        c.fill_path(&rounded_rect(x, y, w, h, 16.0), Rgba(64, 132, 255, 72));
        c.stroke_path(&rounded_rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 16.0), palette::SKY, 2.0);
    } else {
        c.glass(x, y, w, h, 16.0);
    }
    // Badge pill
    let badge_bg = if selected { palette::BLUE } else { Rgba(255, 255, 255, 28) };
    c.rrect(x + 12.0, y + 16.0, 42.0, 30.0, 9.0, badge_bg);
    c.text(FontId::Sans, lang.badge(), x + 33.0, y + 36.0, 12.0, palette::WHITE, Align::Center);

    c.text(
        FontId::Sans,
        lang.native_name(),
        x + 66.0,
        y + 37.0,
        16.0,
        if selected { palette::WHITE } else { palette::TEXT },
        Align::Left,
    );

    if selected {
        c.circle(x + w - 24.0, y + h / 2.0, 9.0, palette::SKY);
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(x + w - 28.0, y + h / 2.0);
        pb.line_to(x + w - 25.0, y + h / 2.0 + 3.5);
        pb.line_to(x + w - 19.5, y + h / 2.0 - 3.5);
        if let Some(p) = pb.finish() {
            c.stroke_path(&p, palette::WHITE, 2.0);
        }
    }
    [x, y, w, h]
}

/// First-run language selection screen: English is pre-selected by default.
pub fn draw_setup(c: &mut Canvas, selected: Lang) -> Hits {
    let mut hits = Hits::new();
    draw_globe(c, 160.0, 62.0, 20.0, palette::SKY);
    c.text(FontId::Sans, tr(selected, "lang.setup.title"), 160.0, 108.0, 20.0, palette::WHITE, Align::Center);
    c.text(FontId::Sans, tr(selected, "lang.setup.subtitle"), 160.0, 130.0, 12.0, palette::DIM, Align::Center);

    let (x, w) = (18.0, 284.0);
    for (i, lang) in Lang::ALL.iter().enumerate() {
        let y = 156.0 + i as f32 * 72.0;
        let rect = draw_lang_card(c, x, y, w, *lang, *lang == selected);
        hits.push((Action::SelectLang(*lang), rect));
    }

    let confirm_rect = button(c, x, 396.0, w, 48.0, tr(selected, "lang.setup.confirm"), palette::BLUE);
    hits.push((Action::ConfirmLang(selected), confirm_rect));
    hits
}

/// Settings -> Language sub-page: switches immediately without restarting.
pub fn draw_settings(c: &mut Canvas, s: &Status) -> Hits {
    let mut hits = Hits::new();
    back_header(c, tr(s.lang, "lang.page.title"), &mut hits);
    let (x, w) = (14.0, 292.0);
    for (i, lang) in Lang::ALL.iter().enumerate() {
        let y = 92.0 + i as f32 * 72.0;
        let rect = draw_lang_card(c, x, y, w, *lang, *lang == s.lang);
        hits.push((Action::SetLang(*lang), rect));
    }
    c.glass(x, 320.0, w, 54.0, 16.0);
    c.text(FontId::Sans, tr(s.lang, "lang.page.note"), 160.0, 352.0, 11.0, palette::DIM, Align::Center);
    hits
}
