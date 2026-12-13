//! Material Design 3 building blocks drawn on the shared [`Canvas`].
//!
//! Every widget paints in one pass and returns its hit box. Nothing here animates: no ripples,
//! no state transitions, no shadows. Pressed and selected states are just different colours, so
//! a tap repaints one frame and stops.

use std::borrow::Cow;

use tiny_skia::PathBuilder;

use crate::gfx::{Align, Canvas, FontId, Rgba};
use crate::ui::theme::{self, color, shape, space, type_scale};

/// Line icons, drawn as paths so no icon font has to ship with the UI.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home,
    Signal,
    Wifi,
    Cpu,
    Gear,
    Back,
    Chevron,
    Check,
    Plus,
    Minus,
    Bolt,
    Info,
    Shield,
    Power,
}

/// What sits at the right end of a list row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trailing<'a> {
    None,
    Chevron,
    Switch(bool),
    Value(&'a str),
    Badge(&'a str),
}

/// Fits `s` into `max` pixels: returns it unchanged when it already fits, otherwise the longest
/// prefix plus `..`, so a long label never runs over a neighbouring widget.
pub fn ellipsize<'a>(c: &Canvas, font: FontId, s: &'a str, size: f32, max: f32) -> Cow<'a, str> {
    if max <= 0.0 {
        return Cow::Borrowed("");
    }
    if c.fonts.measure(font, s, size) <= max {
        return Cow::Borrowed(s);
    }
    let budget = (max - c.fonts.measure(font, "..", size)).max(0.0);
    let mut cut = 0;
    for (i, ch) in s.char_indices() {
        let end = i + ch.len_utf8();
        if c.fonts.measure(font, &s[..end], size) > budget {
            break;
        }
        cut = end;
    }
    Cow::Owned(format!("{}..", &s[..cut]))
}

/// Fills the whole panel with the base surface colour.
pub fn background(c: &mut Canvas) {
    c.rect(0.0, 0.0, crate::gfx::W as f32, crate::gfx::H as f32, color::SURFACE);
}

/// Top app bar: title on the left, a small meta line under it, a trailing value on the right.
/// Two baselines inside 44 dp: the title sits on top, the meta strip right below it.
pub fn app_bar(c: &mut Canvas, title: &str, meta: &str, trailing: &str) {
    let w = crate::gfx::W as f32;
    let h = theme::APP_BAR_H;
    // Painted down to the content band, not just to `h`: the row that scrolls past must be
    // covered by the bar, never show through the seam between the bar and the first row.
    let fill = theme::content_top();
    c.rect(0.0, 0.0, w, fill, color::SURFACE);
    c.rect(0.0, fill - 1.0, w, 1.0, color::OUTLINE_VARIANT);
    let title_w = if trailing.is_empty() { w - 2.0 * theme::MARGIN } else { w - 2.0 * theme::MARGIN - 44.0 };
    let title = ellipsize(c, FontId::Sans, title, type_scale::HEADLINE, title_w.max(0.0));
    c.text(FontId::Sans, &title, theme::MARGIN, h - 24.0, type_scale::HEADLINE, color::ON_SURFACE, Align::Left);
    if !meta.is_empty() {
        let meta = ellipsize(c, FontId::Sans, meta, type_scale::LABEL, w - 2.0 * theme::MARGIN);
        c.text(FontId::Sans, &meta, theme::MARGIN, h - 9.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    }
    if !trailing.is_empty() {
        c.text(FontId::Digits, trailing, w - theme::MARGIN, h - 23.0, type_scale::TITLE, color::ON_SURFACE, Align::Right);
    }
}

/// Filled card: surface container body with a 1 dp outline.
pub fn card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
    c.rrect(x, y, w, h, shape::LARGE, color::SURFACE_CONTAINER);
    c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, shape::LARGE), color::OUTLINE_VARIANT, 1.0);
}

/// Card with a stronger tint, used for the hero block of a screen.
pub fn hero_card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
    c.rrect(x, y, w, h, shape::EXTRA_LARGE, color::SURFACE_HIGH);
    c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, shape::EXTRA_LARGE), color::OUTLINE_VARIANT, 1.0);
}

/// Small uppercase-ish section label; returns the y of the first item below it.
pub fn section_label(c: &mut Canvas, x: f32, y: f32, text: &str) -> f32 {
    c.text(FontId::Sans, text, x, y, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    y + space::X2
}

/// List row: optional leading icon, title, optional supporting line and a trailing element.
/// Returns the row box for hit testing. Height is 64 with a supporting line, 52 without.
pub fn list_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    icon: Option<(Icon, Rgba)>,
    title: &str,
    support: &str,
    trailing: Trailing,
) -> [f32; 4] {
    let h = if support.is_empty() { 52.0 } else { 64.0 };
    card(c, x, y, w, h);
    let mut tx = x + space::X4;
    if let Some((kind, tint)) = icon {
        c.circle(tx + 14.0, y + h / 2.0, 14.0, theme::blend(color::SURFACE_CONTAINER, tint.alpha(0.22)));
        draw_icon(c, tx + 14.0, y + h / 2.0, 16.0, kind, tint);
        tx += 38.0;
    }
    let ty = if support.is_empty() { y + h / 2.0 + 5.0 } else { y + 26.0 };
    let rx = x + w - space::X4;
    // Keep the label clear of whatever sits at the right end of the row.
    let trail_w = match trailing {
        Trailing::None => 0.0,
        Trailing::Chevron => 24.0,
        Trailing::Switch(_) => 52.0,
        Trailing::Value(v) => c.fonts.measure(FontId::Digits, v, type_scale::BODY) + 10.0,
        Trailing::Badge(v) => c.fonts.measure(FontId::Sans, v, type_scale::LABEL) + 26.0,
    };
    let text_w = (rx - trail_w - tx).max(0.0);
    let title = ellipsize(c, FontId::Sans, title, type_scale::TITLE, text_w);
    c.text(FontId::Sans, &title, tx, ty, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    if !support.is_empty() {
        let support = ellipsize(c, FontId::Sans, support, type_scale::LABEL, text_w);
        c.text(FontId::Sans, &support, tx, y + 45.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    }
    match trailing {
        Trailing::None => {}
        Trailing::Chevron => draw_icon(c, rx - 6.0, y + h / 2.0, 16.0, Icon::Chevron, color::ON_SURFACE_VARIANT),
        Trailing::Switch(on) => switch(c, rx - 44.0, y + (h - 24.0) / 2.0, on),
        Trailing::Value(v) => {
            c.text(FontId::Digits, v, rx, y + h / 2.0 + 5.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Right);
        }
        Trailing::Badge(v) => {
            let tw = c.fonts.measure(FontId::Sans, v, type_scale::LABEL);
            let bw = (tw + 16.0).max(24.0);
            c.rrect(rx - bw, y + h / 2.0 - 10.0, bw, 20.0, shape::FULL, color::SECONDARY_CONTAINER);
            c.text(FontId::Sans, v, rx - bw / 2.0, y + h / 2.0 + 4.0, type_scale::LABEL, color::ON_SECONDARY_CONTAINER, Align::Center);
        }
    }
    [x, y, w, h]
}

/// MD3 switch, 44x24.
pub fn switch(c: &mut Canvas, x: f32, y: f32, on: bool) {
    let track = if on { color::PRIMARY } else { color::SURFACE_HIGH };
    let h = 24.0;
    c.rrect(x, y, 44.0, h, h / 2.0, track);
    if !on {
        c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, 43.0, h - 1.0, h / 2.0 - 0.5), color::OUTLINE, 1.0);
    }
    let kr = if on { 9.0 } else { 7.0 };
    let kx = if on { x + 32.0 } else { x + 12.0 };
    c.circle(kx, y + h / 2.0, kr, if on { color::ON_PRIMARY } else { color::OUTLINE });
}

/// Horizontal progress bar; `frac` is clamped.
pub fn progress(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, frac: f32, col: Rgba) {
    c.rrect(x, y, w, h, h / 2.0, color::SURFACE_HIGH);
    let frac = frac.clamp(0.0, 1.0);
    if frac > 0.0 {
        c.rrect(x, y, (w * frac).max(h), h, h / 2.0, col);
    }
}

/// Filter chip; returns its box. Selected chips are filled, the rest outlined.
pub fn chip(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, selected: bool) -> [f32; 4] {
    if selected {
        c.rrect(x, y, w, h, h / 2.0, color::SECONDARY_CONTAINER);
        c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, h / 2.0), color::ON_SECONDARY_CONTAINER.alpha(0.25), 1.0);
    } else {
        c.rrect(x, y, w, h, h / 2.0, color::SURFACE_CONTAINER);
        c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, h / 2.0), color::OUTLINE_VARIANT, 1.0);
    }
    let fg = if selected { color::ON_SECONDARY_CONTAINER } else { color::ON_SURFACE_VARIANT };
    c.text(FontId::Sans, label, x + w / 2.0, y + h / 2.0 + 4.0, type_scale::BODY, fg, Align::Center);
    [x, y, w, h]
}

/// Segmented button across `w`; returns one box per segment.
pub fn segmented(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, labels: &[&str], selected: usize) -> Vec<[f32; 4]> {
    c.rrect(x, y, w, h, h / 2.0, color::SURFACE_LOW);
    c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, h / 2.0), color::OUTLINE_VARIANT, 1.0);
    let n = labels.len().max(1);
    let seg = w / n as f32;
    let mut out = Vec::with_capacity(n);
    for (i, label) in labels.iter().enumerate() {
        let sx = x + seg * i as f32;
        if i == selected {
            c.rrect(sx + 2.0, y + 2.0, seg - 4.0, h - 4.0, (h - 4.0) / 2.0, color::PRIMARY_CONTAINER);
        }
        let fg = if i == selected { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE_VARIANT };
        c.text(FontId::Sans, label, sx + seg / 2.0, y + h / 2.0 + 4.0, type_scale::BODY, fg, Align::Center);
        out.push([sx, y, seg, h]);
    }
    out
}

/// Filled button; returns its box.
pub fn button(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, fill: Rgba, fg: Rgba) -> [f32; 4] {
    c.rrect(x, y, w, h, h / 2.0, fill);
    c.text(FontId::Sans, label, x + w / 2.0, y + h / 2.0 + 4.5, type_scale::BODY, fg, Align::Center);
    [x, y, w, h]
}

/// Bottom navigation bar; returns one hit box per destination.
pub fn nav_bar(c: &mut Canvas, current: usize, labels: &[&str], icons: &[Icon]) -> Vec<[f32; 4]> {
    let w = crate::gfx::W as f32;
    let y0 = crate::gfx::H as f32 - theme::NAV_BAR_H;
    // The bar covers everything below the content band, so a row scrolled into the gap above it
    // never shows: the band edge and the bar edge are the same line.
    let top = theme::content_bottom();
    c.rect(0.0, top, w, crate::gfx::H as f32 - top, color::SURFACE_LOW);
    c.rect(0.0, top, w, 1.0, color::OUTLINE_VARIANT);
    let n = labels.len().max(1);
    let item = w / n as f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let cx = item * (i as f32 + 0.5);
        let active = i == current;
        if active {
            c.rrect(cx - 18.0, y0 + 8.0, 36.0, 20.0, shape::FULL, color::SECONDARY_CONTAINER);
        }
        let tint = if active { color::PRIMARY } else { color::ON_SURFACE_VARIANT };
        draw_icon(c, cx, y0 + 18.0, 18.0, icons[i], tint);
        c.text(FontId::Sans, labels[i], cx, y0 + 44.0, type_scale::MICRO, tint, Align::Center);
        out.push([item * i as f32, y0, item, theme::NAV_BAR_H]);
    }
    out
}

/// Snackbar-style toast above the navigation bar.
pub fn snackbar(c: &mut Canvas, text: &str) {
    let w = c.fonts.measure(FontId::Sans, text, type_scale::BODY) + 32.0;
    let w = w.min(crate::gfx::W as f32 - 2.0 * theme::MARGIN);
    let x = (crate::gfx::W as f32 - w) / 2.0;
    let y = crate::gfx::H as f32 - theme::NAV_BAR_H - 44.0;
    c.rrect(x, y, w, 32.0, shape::SMALL, color::SURFACE_HIGH);
    c.text(FontId::Sans, text, x + w / 2.0, y + 21.0, type_scale::BODY, color::ON_SURFACE, Align::Center);
}

/// Big number with a unit, as used on the dashboard hero.
pub fn big_number(c: &mut Canvas, x: f32, y: f32, value: &str, unit: &str, fg: Rgba, align: Align) {
    let vw = c.text(FontId::Digits, value, x, y, type_scale::DISPLAY, fg, align);
    let ux = match align {
        Align::Left => x + vw + 4.0,
        Align::Center => x + vw / 2.0 + 4.0,
        Align::Right => x + 4.0,
    };
    c.text(FontId::Sans, unit, ux, y - 2.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
}

/// One line of "label ... value" inside a card.
pub fn spec_row(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, value: &str, fg: Rgba) {
    c.text(FontId::Sans, label, x, y, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Sans, value, x + w, y, type_scale::BODY, fg, Align::Right);
}

/// Draws one icon centred at (cx, cy) with a `size` box and `col` stroke.
pub fn draw_icon(c: &mut Canvas, cx: f32, cy: f32, size: f32, kind: Icon, col: Rgba) {
    let s = size / 2.0;
    let w = (size / 11.0).max(1.2);
    let mut pb = PathBuilder::new();
    match kind {
        Icon::Home => {
            pb.move_to(cx - s, cy + 0.02 * size);
            pb.line_to(cx, cy - s * 0.92);
            pb.line_to(cx + s, cy + 0.02 * size);
            pb.move_to(cx - s * 0.6, cy - 0.04 * size);
            pb.line_to(cx - s * 0.6, cy + s * 0.86);
            pb.line_to(cx + s * 0.6, cy + s * 0.86);
            pb.line_to(cx + s * 0.6, cy - 0.04 * size);
        }
        Icon::Signal => {
            for i in 0..4 {
                let h = s * (0.35 + 0.22 * i as f32);
                let bx = cx - s * 0.75 + i as f32 * s * 0.5;
                pb.move_to(bx, cy + s * 0.8);
                pb.line_to(bx, cy + s * 0.8 - h);
            }
        }
        Icon::Wifi => {
            for (i, r) in [0.35f32, 0.62, 0.9].iter().enumerate() {
                let r = s * r;
                let steps = 9;
                for k in 0..=steps {
                    let a = -std::f32::consts::FRAC_PI_4 * 3.0 + std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
                    let (px, py) = (cx + r * a.cos(), cy + s * 0.35 - r * -a.sin() * -1.0);
                    let (px, py) = (px, py);
                    if k == 0 {
                        pb.move_to(px, py)
                    } else {
                        pb.line_to(px, py)
                    }
                }
                if i == 0 {
                    pb.move_to(cx + 1.6, cy + s * 0.72);
                    pb.line_to(cx - 1.6, cy + s * 0.72);
                }
            }
        }
        Icon::Cpu => {
            let b = s * 0.62;
            pb.move_to(cx - b, cy - b);
            pb.line_to(cx + b, cy - b);
            pb.line_to(cx + b, cy + b);
            pb.line_to(cx - b, cy + b);
            pb.close();
            for i in 0..3 {
                let off = (i as f32 - 1.0) * s * 0.42;
                pb.move_to(cx + off, cy - b);
                pb.line_to(cx + off, cy - s * 0.98);
                pb.move_to(cx + off, cy + b);
                pb.line_to(cx + off, cy + s * 0.98);
                pb.move_to(cx - b, cy + off);
                pb.line_to(cx - s * 0.98, cy + off);
                pb.move_to(cx + b, cy + off);
                pb.line_to(cx + s * 0.98, cy + off);
            }
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = std::f32::consts::TAU * i as f32 / 8.0;
                pb.move_to(cx + s * 0.55 * a.cos(), cy + s * 0.55 * a.sin());
                pb.line_to(cx + s * 0.92 * a.cos(), cy + s * 0.92 * a.sin());
            }
            if let Some(ring) = PathBuilder::from_circle(cx, cy, s * 0.5) {
                c.stroke_path(&ring, col, w);
            }
        }
        Icon::Back => {
            pb.move_to(cx + s * 0.4, cy - s * 0.7);
            pb.line_to(cx - s * 0.3, cy);
            pb.line_to(cx + s * 0.4, cy + s * 0.7);
        }
        Icon::Chevron => {
            pb.move_to(cx - s * 0.3, cy - s * 0.6);
            pb.line_to(cx + s * 0.35, cy);
            pb.line_to(cx - s * 0.3, cy + s * 0.6);
        }
        Icon::Check => {
            pb.move_to(cx - s * 0.6, cy);
            pb.line_to(cx - s * 0.15, cy + s * 0.5);
            pb.line_to(cx + s * 0.65, cy - s * 0.55);
        }
        Icon::Plus => {
            pb.move_to(cx - s * 0.6, cy);
            pb.line_to(cx + s * 0.6, cy);
            pb.move_to(cx, cy - s * 0.6);
            pb.line_to(cx, cy + s * 0.6);
        }
        Icon::Minus => {
            pb.move_to(cx - s * 0.6, cy);
            pb.line_to(cx + s * 0.6, cy);
        }
        Icon::Bolt => {
            pb.move_to(cx + s * 0.25, cy - s * 0.85);
            pb.line_to(cx - s * 0.5, cy + s * 0.12);
            pb.line_to(cx - s * 0.02, cy + s * 0.12);
            pb.line_to(cx - s * 0.25, cy + s * 0.85);
            pb.line_to(cx + s * 0.5, cy - s * 0.1);
            pb.line_to(cx + s * 0.02, cy - s * 0.1);
            pb.close();
        }
        Icon::Info => {
            if let Some(ring) = PathBuilder::from_circle(cx, cy, s * 0.85) {
                c.stroke_path(&ring, col, w);
            }
            pb.move_to(cx, cy - s * 0.35);
            pb.line_to(cx, cy - s * 0.3);
            pb.move_to(cx, cy + s * 0.02);
            pb.line_to(cx, cy + s * 0.45);
        }
        Icon::Shield => {
            let h = s * 0.9;
            let bw = h * 0.82;
            pb.move_to(cx, cy - h);
            pb.line_to(cx + bw, cy - h * 0.62);
            pb.line_to(cx + bw, cy + h * 0.05);
            pb.line_to(cx + bw * 0.62, cy + h * 0.62);
            pb.line_to(cx, cy + h);
            pb.line_to(cx - bw * 0.62, cy + h * 0.62);
            pb.line_to(cx - bw, cy + h * 0.05);
            pb.line_to(cx - bw, cy - h * 0.62);
            pb.close();
        }
        Icon::Power => {
            let steps = 14;
            for k in 0..=steps {
                let a = -std::f32::consts::FRAC_PI_2 + 0.85 + std::f32::consts::TAU * 0.78 * k as f32 / steps as f32;
                let (px, py) = (cx + s * 0.72 * a.cos(), cy + s * 0.72 * a.sin());
                if k == 0 {
                    pb.move_to(px, py)
                } else {
                    pb.line_to(px, py)
                }
            }
            pb.move_to(cx, cy - s * 0.95);
            pb.line_to(cx, cy - s * 0.1);
        }
    }
    if let Some(p) = pb.finish() {
        c.stroke_path(&p, col, w);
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

    #[test]
    fn ellipsize_keeps_text_inside_its_box() {
        let fonts = fonts();
        let mut c = Canvas::new(&fonts);
        let long = "Tethering (Normal) which is far too long for a tile";
        let cut = ellipsize(&c, FontId::Sans, long, type_scale::TITLE, 118.0);
        assert!(cut.ends_with(".."), "long text was not cut: {cut}");
        assert!(cut.len() < long.len());
        assert!(c.fonts.measure(FontId::Sans, &cut, type_scale::TITLE) <= 118.0, "{cut} still overflows");
        assert_eq!(ellipsize(&c, FontId::Sans, "On", type_scale::TITLE, 118.0), "On");
        assert_eq!(ellipsize(&c, FontId::Sans, "On", type_scale::TITLE, 0.0), "");
        // No panic on multi-byte text or on a box too narrow for the dots.
        let _ = ellipsize(&c, FontId::Sans, "Przełącz na polski", type_scale::TITLE, 30.0);
        let empty = ellipsize(&c, FontId::Sans, "", type_scale::TITLE, 10.0);
        assert_eq!(empty, "");
        let _ = list_row(&mut c, 12.0, 0.0, 296.0, Some((Icon::Gear, color::PRIMARY)), long, long, Trailing::Switch(true));
        let _ = c.pm.width();
    }

    #[test]
    fn list_row_height_follows_support_text() {
        let fonts = fonts();
        let mut c = Canvas::new(&fonts);
        let a = list_row(&mut c, 12.0, 0.0, 296.0, None, "Title", "", Trailing::None);
        assert_eq!(a[3], 52.0);
        let b = list_row(&mut c, 12.0, 70.0, 296.0, None, "Title", "Support", Trailing::Switch(true));
        assert_eq!(b[3], 64.0);
    }

    #[test]
    fn nav_bar_hits_cover_the_whole_bar() {
        let fonts = fonts();
        let mut c = Canvas::new(&fonts);
        let labels = ["a", "b", "c", "d", "e"];
        let icons = [Icon::Home, Icon::Signal, Icon::Wifi, Icon::Cpu, Icon::Gear];
        let hits = nav_bar(&mut c, 2, &labels, &icons);
        assert_eq!(hits.len(), 5);
        assert_eq!(hits[0][0], 0.0);
        assert_eq!(hits[4][0] + hits[4][2], 320.0);
        assert_eq!(hits[0][1] + hits[0][3], 480.0);
    }

    #[test]
    fn segmented_returns_one_box_per_label() {
        let fonts = fonts();
        let mut c = Canvas::new(&fonts);
        let boxes = segmented(&mut c, 12.0, 0.0, 296.0, 34.0, &["one", "two", "three"], 1);
        assert_eq!(boxes.len(), 3);
        assert!((boxes[2][0] + boxes[2][2] - 308.0).abs() < 0.01);
    }

    #[test]
    fn icons_do_not_panic_at_every_size() {
        let fonts = fonts();
        let mut c = Canvas::new(&fonts);
        for kind in [Icon::Home, Icon::Signal, Icon::Wifi, Icon::Cpu, Icon::Gear, Icon::Back, Icon::Chevron, Icon::Check, Icon::Plus, Icon::Minus, Icon::Bolt, Icon::Info, Icon::Shield, Icon::Power] {
            for size in [10.0, 18.0, 26.0] {
                draw_icon(&mut c, 100.0, 100.0, size, kind, color::ON_SURFACE);
            }
        }
    }
}
