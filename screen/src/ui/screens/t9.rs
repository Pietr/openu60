//! Universal multi-tap T9 keyboard detail page (fits 320x480 without scrolling).

use crate::gfx::{rounded_rect, Align, Canvas, FontId};
use crate::i18n::tr;
use crate::pages::Action;
use crate::t9::{key_caption, T9Mode};
use crate::ui::components;
use crate::ui::navigation::Intent;
use crate::ui::screens::{Ctx, Out};
use crate::ui::theme::{color, shape, type_scale};

/// Fits the text around the cursor so the cursor stays visible inside `max_w`.
fn window_around_cursor(c: &Canvas, font: FontId, before: &str, after: &str, size: f32, max_w: f32) -> (String, String) {
    let full_w = c.fonts.measure(font, before, size) + c.fonts.measure(font, after, size) + 3.0;
    if full_w <= max_w {
        return (before.to_string(), after.to_string());
    }
    let b_chars: Vec<char> = before.chars().collect();
    let a_chars: Vec<char> = after.chars().collect();

    // First keep all of `before` if it fits inside 75% of the box and trim `after`.
    let b_budget = (max_w * 0.72).max(40.0);
    let mut b_fit = before.to_string();
    if c.fonts.measure(font, &b_fit, size) > b_budget {
        b_fit = "…".to_string();
        for start in 1..b_chars.len() {
            let cand: String = std::iter::once('…').chain(b_chars[start..].iter().copied()).collect();
            if c.fonts.measure(font, &cand, size) <= b_budget {
                b_fit = cand;
                break;
            }
        }
    }

    let rem_w = (max_w - c.fonts.measure(font, &b_fit, size) - 4.0).max(0.0);
    let mut a_fit = after.to_string();
    if c.fonts.measure(font, &a_fit, size) > rem_w {
        a_fit.clear();
        for len in (0..=a_chars.len()).rev() {
            let cand: String = if len == a_chars.len() {
                a_chars.iter().collect()
            } else {
                a_chars[..len].iter().copied().chain(std::iter::once('…')).collect()
            };
            if c.fonts.measure(font, &cand, size) <= rem_w {
                a_fit = cand;
                break;
            }
        }
    }
    (b_fit, a_fit)
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0 + 2.0;
    let t9 = &s.t9;

    // 1. Input display card (60px): always plaintext with cursor at `t9.cursor`.
    let disp_h = 60.0;
    components::card(c, x, y, w, disp_h);
    let inner = w - 20.0;

    let cnt = format!("{}/{}", t9.char_len(), t9.max_len);
    let cnt_w = c.fonts.measure(FontId::Digits, &cnt, type_scale::MICRO);
    let title_fit = components::ellipsize(c, FontId::Sans, &t9.title, type_scale::LABEL, (inner - cnt_w - 8.0).max(40.0));
    c.text(FontId::Sans, &title_fit, x + 10.0, y + 16.0, type_scale::LABEL, color::PRIMARY, Align::Left);
    c.text(FontId::Digits, &cnt, x + w - 10.0, y + 16.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Right);

    let (before_raw, after_raw) = t9.split_at_cursor();
    let (before, after) = window_around_cursor(c, FontId::Sans, before_raw, after_raw, type_scale::TITLE, inner);
    let tx = x + 10.0;
    let ty = y + 37.0;
    c.text(FontId::Sans, &before, tx, ty, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let bw_before = c.fonts.measure(FontId::Sans, &before, type_scale::TITLE);
    c.rect(tx + bw_before, y + 23.0, 2.0, 17.0, color::PRIMARY);
    if !after.is_empty() {
        c.text(FontId::Sans, &after, tx + bw_before + 3.0, ty, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    }

    // Bottom status strip inside the input card: active multi-tap candidate chips or hint.
    if let Some((cands, sel)) = t9.active_candidates() {
        let mut cx = x + 10.0;
        for (i, ch) in cands.iter().enumerate() {
            let lbl = if *ch == ' ' { tr(lang, "md.t9.space").to_string() } else { ch.to_string() };
            let active = i == sel;
            let cw = (c.fonts.measure(FontId::Sans, &lbl, type_scale::MICRO) + 10.0).max(16.0);
            if cx + cw > x + w - 8.0 {
                break;
            }
            let bg = if active { color::PRIMARY_CONTAINER } else { color::SURFACE_HIGH };
            let fg = if active { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE_VARIANT };
            c.rrect(cx, y + 43.0, cw, 14.0, 4.0, bg);
            c.text(FontId::Sans, &lbl, cx + cw / 2.0, y + 53.0, type_scale::MICRO, fg, Align::Center);
            cx += cw + 3.0;
        }
    } else if !t9.hint.is_empty() {
        let hint_fit = components::ellipsize(c, FontId::Sans, &t9.hint, type_scale::MICRO, inner);
        c.text(FontId::Sans, &hint_fit, x + 10.0, y + 53.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
    }
    y += disp_h + 6.0;

    // 2. Top mode bar (hidden when field accepts strictly numeric digits):
    //    [ Symbols ] | [ Letters (abc / ABC toggle) ] | [ Numbers ]
    if !t9.digits_only {
        let gap = 5.0;
        let tw = (w - gap * 2.0) / 3.0;
        let sym_active = t9.mode == T9Mode::Symbols;
        let let_active = t9.mode.is_letters();
        let dig_active = t9.mode == T9Mode::Digits;

        let (s_bg, s_fg) = if sym_active {
            (color::PRIMARY, color::ON_PRIMARY)
        } else {
            (color::SURFACE_HIGH, color::ON_SURFACE)
        };
        let r_sym = components::button(c, x, y, tw, 32.0, tr(lang, "md.t9.tab_symbols"), s_bg, s_fg);
        out.hit(Intent::Act(Action::T9TabSymbols), r_sym);

        let let_lbl = if let_active {
            if t9.mode == T9Mode::Upper { "ABC ↕" } else { "abc ↕" }
        } else {
            tr(lang, "md.t9.tab_letters")
        };
        let (l_bg, l_fg) = if let_active {
            (color::PRIMARY, color::ON_PRIMARY)
        } else {
            (color::SURFACE_HIGH, color::ON_SURFACE)
        };
        let r_let = components::button(c, x + tw + gap, y, tw, 32.0, let_lbl, l_bg, l_fg);
        out.hit(Intent::Act(Action::T9TabLetters), r_let);

        let (d_bg, d_fg) = if dig_active {
            (color::PRIMARY, color::ON_PRIMARY)
        } else {
            (color::SURFACE_HIGH, color::ON_SURFACE)
        };
        let r_dig = components::button(c, x + (tw + gap) * 2.0, y, tw, 32.0, tr(lang, "md.t9.tab_digits"), d_bg, d_fg);
        out.hit(Intent::Act(Action::T9TabDigits), r_dig);
        y += 32.0 + 6.0;
    } else {
        y += 2.0;
    }

    // 3. T9 keypad grid:
    //    - Letters / Symbols: pure 3x3 (1..9), where key '1' in Letters is Space.
    //    - Digits: 3x3 (1..9) + bottom centered '0' row.
    let gap = 5.0;
    let kw = (w - gap * 2.0) / 3.0;
    let kh = match (t9.mode == T9Mode::Digits, t9.digits_only) {
        (true, true) => 52.0,
        (true, false) => 46.0,
        (false, _) => 56.0,
    };

    let rows3: [[char; 3]; 3] = [['1', '2', '3'], ['4', '5', '6'], ['7', '8', '9']];
    for row in rows3 {
        for (col, key) in row.iter().enumerate() {
            let kx = x + col as f32 * (kw + gap);
            let active = t9.last_key == Some(*key);
            let fill = if active { color::PRIMARY_CONTAINER } else { color::SURFACE_CONTAINER };
            let border = if active { color::PRIMARY } else { color::OUTLINE_VARIANT };
            c.rrect(kx, y, kw, kh, shape::MEDIUM, fill);
            c.stroke_path(&rounded_rect(kx + 0.5, y + 0.5, kw - 1.0, kh - 1.0, shape::MEDIUM), border, if active { 1.4 } else { 1.0 });

            let main_fg = if active { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE };
            let sub_fg = if active { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE_VARIANT };
            match t9.mode {
                T9Mode::Lower | T9Mode::Upper => {
                    let (num_lbl, let_lbl) = key_caption(t9.mode, *key);
                    let display = if *key == '1' { tr(lang, "md.t9.space") } else { let_lbl };
                    c.text(FontId::Digits, num_lbl, kx + 9.0, y + 15.0, type_scale::MICRO, sub_fg, Align::Left);
                    c.text(FontId::Sans, display, kx + kw / 2.0, y + kh * 0.62, type_scale::TITLE, main_fg, Align::Center);
                }
                T9Mode::Digits => {
                    let (num_lbl, _) = key_caption(t9.mode, *key);
                    c.text(FontId::Digits, num_lbl, kx + kw / 2.0, y + kh / 2.0 + 7.0, type_scale::HEADLINE, main_fg, Align::Center);
                }
                T9Mode::Symbols => {
                    let (sym_lbl, _) = key_caption(t9.mode, *key);
                    let display = if *key == '9' { tr(lang, "md.t9.space") } else { sym_lbl };
                    c.text(FontId::Sans, display, kx + kw / 2.0, y + kh / 2.0 + 6.0, type_scale::TITLE, main_fg, Align::Center);
                }
            }
            out.hit(Intent::Act(Action::T9Key(*key)), [kx, y, kw, kh]);
        }
        y += kh + gap;
    }

    if t9.mode == T9Mode::Digits {
        let zx = x + kw + gap;
        c.rrect(zx, y, kw, kh, shape::MEDIUM, color::SURFACE_CONTAINER);
        c.stroke_path(&rounded_rect(zx + 0.5, y + 0.5, kw - 1.0, kh - 1.0, shape::MEDIUM), color::OUTLINE_VARIANT, 1.0);
        c.text(FontId::Digits, "0", zx + kw / 2.0, y + kh / 2.0 + 7.0, type_scale::HEADLINE, color::ON_SURFACE, Align::Center);
        out.hit(Intent::Act(Action::T9Key('0')), [zx, y, kw, kh]);
        y += kh + gap;
    }

    // 4. Bottom control row (always): [ Backspace ] [ Cursor Left (<-) ] [ OK ]
    y += 2.0;
    let act_h = 40.0;
    let act_w = (w - gap * 2.0) / 3.0;
    let r_bk = components::button(c, x, y, act_w, act_h, "⌫", color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::Act(Action::T9Backspace), r_bk);

    let r_left = components::button(c, x + act_w + gap, y, act_w, act_h, "←", color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::T9CursorLeft), r_left);

    let r_ok = components::button(c, x + (act_w + gap) * 2.0, y, act_w, act_h, tr(lang, "md.t9.ok"), color::PRIMARY, color::ON_PRIMARY);
    out.hit(Intent::Act(Action::T9Confirm), r_ok);
    y += act_h + 4.0;

    out.height = y - ctx.y0;
    out
}
