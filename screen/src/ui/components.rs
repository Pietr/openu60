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
    Messages,
    Phone,
    Lock,
    Globe,
    Users,
    Qr,
    Refresh,
    Trash,
    Layers,
    Plane,
    Update,
    Tune,
    ShieldOff,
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

/// Top app bar: single compact row with title on the left and meta/clock/trailing on the right.
pub fn app_bar(c: &mut Canvas, title: &str, meta: &str, trailing: &str) {
    app_bar_ex(c, title, meta, trailing, false);
}

pub fn app_bar_ex(c: &mut Canvas, title: &str, meta: &str, trailing: &str, has_back: bool) {
    let w = crate::gfx::W as f32;
    let fill = theme::content_top();
    let baseline = (fill - 1.0) / 2.0 + 5.5;
    // Painted down to the content band so scrolled cards stay covered right up to the divider.
    c.rect(0.0, 0.0, w, fill, color::SURFACE);
    c.rect(0.0, fill - 1.0, w, 1.0, color::OUTLINE_VARIANT);

    let left = if has_back { theme::MARGIN + 22.0 } else { theme::MARGIN };
    let mut right_edge = w - theme::MARGIN;

    if !trailing.is_empty() {
        let tw = c.fonts.measure(FontId::Digits, trailing, type_scale::BODY);
        c.text(FontId::Digits, trailing, right_edge, baseline, type_scale::BODY, color::ON_SURFACE, Align::Right);
        right_edge -= tw + 6.0;
    }

    if !meta.is_empty() {
        let max_meta = ((w - left) * 0.48).min((right_edge - left - 8.0).max(0.0));
        let meta = ellipsize(c, FontId::Sans, meta, type_scale::LABEL, max_meta);
        let mw = c.fonts.measure(FontId::Sans, &meta, type_scale::LABEL);
        c.text(FontId::Sans, &meta, right_edge, baseline - 0.5, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
        right_edge -= mw + 8.0;
    }

    let title_w = (right_edge - left).max(0.0);
    let title = ellipsize(c, FontId::Sans, title, 15.5, title_w);
    c.text(FontId::Sans, &title, left, baseline, 15.5, color::ON_SURFACE, Align::Left);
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
    let lw = c.fonts.measure(FontId::Sans, label, type_scale::LABEL);
    c.text(FontId::Sans, label, x, y, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let avail = (w - lw - 8.0).max(20.0);
    let val = ellipsize(c, FontId::Sans, value, type_scale::BODY, avail);
    c.text(FontId::Sans, &val, x + w, y, type_scale::BODY, fg, Align::Right);
}

/// Compact pill badge; returns its width.
pub fn badge_pill(c: &mut Canvas, x: f32, y: f32, label: &str, fg: Rgba, bg: Rgba) -> f32 {
    let tw = c.fonts.measure(FontId::Sans, label, type_scale::MICRO);
    let bw = (tw + 12.0).max(22.0);
    c.rrect(x, y, bw, 16.0, shape::FULL, bg);
    c.text(FontId::Sans, label, x + bw / 2.0, y + 11.5, type_scale::MICRO, fg, Align::Center);
    bw
}

/// Compact stat tile for 2-up or 3-up metric grids inside cards/screens.
pub fn stat_tile(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, value: &str, sub: &str, tint: Rgba) {
    c.rrect(x, y, w, h, shape::MEDIUM, color::SURFACE_LOW);
    c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, shape::MEDIUM), color::OUTLINE_VARIANT, 1.0);
    let inner = (w - 16.0).max(0.0);
    let lbl = ellipsize(c, FontId::Sans, label, type_scale::MICRO, inner);
    c.text(FontId::Sans, &lbl, x + 8.0, y + 16.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
    let val = ellipsize(c, FontId::Digits, value, type_scale::TITLE, inner);
    c.text(FontId::Digits, &val, x + 8.0, y + 36.0, type_scale::TITLE, tint, Align::Left);
    if !sub.is_empty() {
        let sub = ellipsize(c, FontId::Sans, sub, type_scale::MICRO, inner);
        c.text(FontId::Sans, &sub, x + 8.0, y + h - 8.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
    }
}

/// Thin MD3 scroll thumb along the right edge of the scrollable viewport.
pub fn scrollbar(c: &mut Canvas, fraction: f32, content_h: f32, viewport_h: f32) {
    if content_h <= viewport_h + 1.0 {
        return;
    }
    let track_y = theme::content_top() + 4.0;
    let track_h = viewport_h - 8.0;
    let thumb_h = (track_h * (viewport_h / content_h)).clamp(22.0, track_h * 0.65);
    let ty = track_y + (track_h - thumb_h) * fraction.clamp(0.0, 1.0);
    c.rrect(crate::gfx::W as f32 - 4.0, ty, 2.5, thumb_h, 1.25, color::OUTLINE.alpha(0.55));
}

/// Modal confirmation dialog over the whole screen; returns `(cancel_rect, confirm_rect)`.
pub fn confirm_dialog(c: &mut Canvas, title: &str, body: &str, cancel_lbl: &str, confirm_lbl: &str, danger: bool) -> ([f32; 4], [f32; 4]) {
    c.rect(0.0, 0.0, crate::gfx::W as f32, crate::gfx::H as f32, Rgba(6, 8, 12, 196));
    let (x, w) = (24.0, crate::gfx::W as f32 - 48.0);
    let h = 164.0;
    let y = (crate::gfx::H as f32 - h) / 2.0;
    c.rrect(x, y, w, h, shape::EXTRA_LARGE, color::SURFACE_HIGH);
    c.stroke_path(&crate::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, shape::EXTRA_LARGE), color::OUTLINE_VARIANT, 1.0);
    let title = ellipsize(c, FontId::Sans, title, type_scale::HEADLINE, w - 32.0);
    c.text(FontId::Sans, &title, x + 18.0, y + 34.0, type_scale::HEADLINE, color::ON_SURFACE, Align::Left);
    // Wrap body across up to 2 lines.
    let lines = crate::pages::sms::wrap(&c.fonts, body, type_scale::BODY, w - 36.0);
    for (i, line) in lines.iter().take(3).enumerate() {
        c.text(FontId::Sans, line, x + 18.0, y + 58.0 + i as f32 * 16.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Left);
    }
    let bw = (w - 36.0 - space::X2) / 2.0;
    let by = y + h - 50.0;
    let r_cancel = button(c, x + 18.0, by, bw, 36.0, cancel_lbl, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    let (cfill, cfg) = if danger {
        (color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER)
    } else {
        (color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER)
    };
    let r_confirm = button(c, x + 18.0 + bw + space::X2, by, bw, 36.0, confirm_lbl, cfill, cfg);
    (r_cancel, r_confirm)
}

/// Renders a scannable QR code centered at `cx` with side `size`.
pub fn qr_code(c: &mut Canvas, cx: f32, y: f32, size: f32, payload: &str) -> f32 {
    let Ok(code) = qrcode::QrCode::new(payload.as_bytes()) else {
        return 0.0;
    };
    let n = code.width();
    let cell = (size / (n as f32 + 2.0)).floor().max(1.0);
    let total = cell * (n as f32 + 2.0);
    let qx = cx - total / 2.0;
    c.rrect(qx, y, total, total, shape::MEDIUM, Rgba::rgb(245, 247, 250));
    let colors = code.to_colors();
    for (i, col) in colors.iter().enumerate() {
        if *col == qrcode::Color::Dark {
            let (rx, ry) = ((i % n) as f32, (i / n) as f32);
            c.rect(qx + (rx + 1.0) * cell, y + (ry + 1.0) * cell, cell, cell, Rgba::rgb(12, 16, 26));
        }
    }
    total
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
            let ay = cy + s * 0.56;
            for r in [0.42f32, 0.80, 1.18] {
                let r = s * r;
                let steps = 10;
                for k in 0..=steps {
                    let a = -std::f32::consts::FRAC_PI_4 * 3.0 + std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
                    let (px, py) = (cx + r * a.cos(), ay + r * a.sin());
                    if k == 0 {
                        pb.move_to(px, py)
                    } else {
                        pb.line_to(px, py)
                    }
                }
            }
            c.circle(cx, ay, (w * 0.72).max(1.4), col);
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
        Icon::Messages => {
            let r = s * 0.85;
            pb.move_to(cx - r, cy - r * 0.65);
            pb.line_to(cx + r, cy - r * 0.65);
            pb.line_to(cx + r, cy + r * 0.45);
            pb.line_to(cx - r * 0.25, cy + r * 0.45);
            pb.line_to(cx - r * 0.7, cy + r * 0.9);
            pb.line_to(cx - r * 0.7, cy + r * 0.45);
            pb.line_to(cx - r, cy + r * 0.45);
            pb.close();
        }
        Icon::Phone => {
            pb.move_to(cx - s * 0.65, cy - s * 0.75);
            pb.line_to(cx - s * 0.2, cy - s * 0.75);
            pb.line_to(cx - s * 0.05, cy - s * 0.25);
            pb.line_to(cx - s * 0.35, cy - s * 0.05);
            pb.line_to(cx + s * 0.05, cy + s * 0.35);
            pb.line_to(cx + s * 0.25, cy + s * 0.05);
            pb.line_to(cx + s * 0.75, cy + s * 0.2);
            pb.line_to(cx + s * 0.75, cy + s * 0.65);
            pb.line_to(cx + s * 0.3, cy + s * 0.82);
            pb.line_to(cx - s * 0.82, cy - s * 0.3);
            pb.close();
        }
        Icon::Lock => {
            let bw = s * 0.72;
            pb.move_to(cx - bw, cy - s * 0.05);
            pb.line_to(cx + bw, cy - s * 0.05);
            pb.line_to(cx + bw, cy + s * 0.85);
            pb.line_to(cx - bw, cy + s * 0.85);
            pb.close();
            pb.move_to(cx - s * 0.42, cy - s * 0.05);
            pb.line_to(cx - s * 0.42, cy - s * 0.55);
            pb.line_to(cx, cy - s * 0.85);
            pb.line_to(cx + s * 0.42, cy - s * 0.55);
            pb.line_to(cx + s * 0.42, cy - s * 0.05);
        }
        Icon::Globe => {
            if let Some(ring) = PathBuilder::from_circle(cx, cy, s * 0.85) {
                c.stroke_path(&ring, col, w);
            }
            pb.move_to(cx - s * 0.85, cy);
            pb.line_to(cx + s * 0.85, cy);
            pb.move_to(cx, cy - s * 0.85);
            pb.line_to(cx, cy + s * 0.85);
        }
        Icon::Users => {
            if let Some(h1) = PathBuilder::from_circle(cx - s * 0.22, cy - s * 0.35, s * 0.32) {
                c.stroke_path(&h1, col, w);
            }
            pb.move_to(cx - s * 0.82, cy + s * 0.8);
            pb.line_to(cx - s * 0.55, cy + s * 0.22);
            pb.line_to(cx + s * 0.12, cy + s * 0.22);
            pb.line_to(cx + s * 0.38, cy + s * 0.8);
            pb.move_to(cx + s * 0.48, cy - s * 0.15);
            pb.line_to(cx + s * 0.85, cy + s * 0.65);
        }
        Icon::Qr => {
            let b = s * 0.35;
            for (ox, oy) in [(-s * 0.55, -s * 0.55), (s * 0.2, -s * 0.55), (-s * 0.55, s * 0.2)] {
                pb.move_to(cx + ox, cy + oy);
                pb.line_to(cx + ox + b, cy + oy);
                pb.line_to(cx + ox + b, cy + oy + b);
                pb.line_to(cx + ox, cy + oy + b);
                pb.close();
            }
            pb.move_to(cx + s * 0.2, cy + s * 0.2);
            pb.line_to(cx + s * 0.6, cy + s * 0.6);
        }
        Icon::Refresh => {
            let steps = 14;
            for k in 0..=steps {
                let a = -std::f32::consts::FRAC_PI_3 + std::f32::consts::TAU * 0.78 * k as f32 / steps as f32;
                let (px, py) = (cx + s * 0.75 * a.cos(), cy + s * 0.75 * a.sin());
                if k == 0 { pb.move_to(px, py); } else { pb.line_to(px, py); }
            }
            pb.move_to(cx + s * 0.38, cy - s * 0.92);
            pb.line_to(cx + s * 0.45, cy - s * 0.42);
            pb.line_to(cx - s * 0.02, cy - s * 0.48);
        }
        Icon::Trash => {
            pb.move_to(cx - s * 0.72, cy - s * 0.45);
            pb.line_to(cx + s * 0.72, cy - s * 0.45);
            pb.move_to(cx - s * 0.28, cy - s * 0.78);
            pb.line_to(cx + s * 0.28, cy - s * 0.78);
            pb.move_to(cx - s * 0.52, cy - s * 0.45);
            pb.line_to(cx - s * 0.42, cy + s * 0.8);
            pb.line_to(cx + s * 0.42, cy + s * 0.8);
            pb.line_to(cx + s * 0.52, cy - s * 0.45);
        }
        Icon::Layers => {
            pb.move_to(cx, cy - s * 0.85);
            pb.line_to(cx + s * 0.85, cy - s * 0.3);
            pb.line_to(cx, cy + s * 0.2);
            pb.line_to(cx - s * 0.85, cy - s * 0.3);
            pb.close();
            pb.move_to(cx - s * 0.85, cy + s * 0.22);
            pb.line_to(cx, cy + s * 0.75);
            pb.line_to(cx + s * 0.85, cy + s * 0.22);
        }
        Icon::Plane => {
            pb.move_to(cx, cy - s * 0.9);
            pb.line_to(cx, cy + s * 0.85);
            pb.move_to(cx - s * 0.85, cy + s * 0.1);
            pb.line_to(cx, cy - s * 0.28);
            pb.line_to(cx + s * 0.85, cy + s * 0.1);
            pb.move_to(cx - s * 0.38, cy + s * 0.75);
            pb.line_to(cx + s * 0.38, cy + s * 0.75);
        }
        Icon::Update => {
            pb.move_to(cx, cy - s * 0.85);
            pb.line_to(cx, cy + s * 0.42);
            pb.move_to(cx - s * 0.45, cy - s * 0.02);
            pb.line_to(cx, cy + s * 0.45);
            pb.line_to(cx + s * 0.45, cy - s * 0.02);
            pb.move_to(cx - s * 0.75, cy + s * 0.8);
            pb.line_to(cx + s * 0.75, cy + s * 0.8);
        }
        Icon::Tune => {
            for (row, knob) in [(-s * 0.48, -s * 0.2), (0.0, s * 0.35), (s * 0.48, -s * 0.35)] {
                pb.move_to(cx - s * 0.8, cy + row);
                pb.line_to(cx + s * 0.8, cy + row);
                pb.move_to(cx + knob, cy + row - s * 0.22);
                pb.line_to(cx + knob, cy + row + s * 0.22);
            }
        }
        Icon::ShieldOff => {
            pb.move_to(cx - s * 0.75, cy - s * 0.75);
            pb.line_to(cx + s * 0.75, cy + s * 0.75);
            pb.move_to(cx + s * 0.75, cy - s * 0.75);
            pb.line_to(cx - s * 0.75, cy + s * 0.75);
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
