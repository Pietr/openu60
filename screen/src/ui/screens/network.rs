//! Network tab: radio measurements, internet mode and the data plan.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::model;
use crate::pages::{net_type_label, Action};
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{titled_card, Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

/// The three internet modes in segmented-button order.
pub const MODES: [&str; 3] = ["hotspot", "repeater", "client"];

pub fn mode_index(uplink_mode: &str) -> usize {
    MODES.iter().position(|m| *m == uplink_mode).unwrap_or(0)
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Radio card: quality word, RSRP and SINR.
    let hero = 112.0;
    components::hero_card(c, x, y, w, hero);
    let (quality, level) = model::quality(lang, s.rsrp, s.sinr);
    let tint = match level {
        0 => color::SUCCESS,
        1 => color::TERTIARY,
        2 => color::WARNING,
        _ => color::ERROR,
    };
    let head = format!("{} · {}", net_type_label(s), if s.band.is_empty() { "—" } else { s.band.as_str() });
    c.text(FontId::Sans, &head, x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let qw = c.fonts.measure(FontId::Sans, quality, type_scale::LABEL) + 20.0;
    components::chip(c, x + w - 12.0 - qw, y + 9.0, qw, 20.0, quality, true);
    components::big_number(c, x + 14.0, y + 66.0, &format!("{:.0}", s.rsrp), "dBm", color::ON_SURFACE, Align::Left);
    c.text(
        FontId::Sans,
        &format!("SINR {:.1} dB", s.sinr),
        x + w - 14.0,
        y + 60.0,
        type_scale::LABEL,
        color::ON_SURFACE_VARIANT,
        Align::Right,
    );
    c.level_bar(x + 14.0, y + 80.0, w - 28.0, 8.0, s.bars as f32 / 4.0, tint);
    if s.roaming {
        c.text(FontId::Sans, tr(lang, "network.roaming"), x + 14.0, y + 104.0, type_scale::MICRO, color::WARNING, Align::Left);
    }
    y += hero + space::X3;

    // Internet mode: the same three choices the stock UI offers.
    y = components::section_label(c, x, y + 16.0, tr(lang, "wifi.title")) + 6.0;
    let labels = [tr(lang, "wifi.mode.hotspot"), tr(lang, "wifi.mode.repeater"), tr(lang, "wifi.mode.client")];
    let boxes = components::segmented(c, x, y, w, 36.0, &labels, mode_index(&s.uplink_mode));
    for (i, b) in boxes.iter().enumerate() {
        out.hit(Intent::Act(Action::SetMode(MODES[i].to_string())), *b);
    }
    y += 36.0 + space::X2;
    let note = match s.uplink_mode.as_str() {
        "repeater" => tr(lang, "wifi.mode.repeater_note"),
        "client" => tr(lang, "wifi.mode.client_note"),
        _ => tr(lang, "wifi.mode.hotspot_note"),
    };
    c.text(FontId::Sans, note, x, y + 12.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    y += 24.0;

    // Data plan, same figures as the dashboard.
    let data_h = 96.0;
    let by = titled_card(c, x, y, w, data_h, tr(lang, "md.section.data"));
    let frac = super::dashboard::plan_frac(s.month_bytes, s.plan_bytes);
    let (mv, mu) = model::bytes(s.month_bytes);
    let (pv, pu) = match s.plan_bytes {
        Some(p) if p > 0.0 => model::bytes(p),
        _ => ("—".to_string(), ""),
    };
    c.text(FontId::Sans, &tr_args(lang, "network.month_plan", &[("mv", &mv), ("mu", mu), ("pv", &pv), ("pu", pu)]), x + theme::CARD_PAD, by + 18.0, type_scale::BODY, color::ON_SURFACE, Align::Left);
    components::progress(c, x + theme::CARD_PAD, by + 30.0, w - 2.0 * theme::CARD_PAD, 6.0, frac, theme::level_color(frac));
    let (tv, tu) = model::bytes(s.today_bytes);
    c.text(FontId::Sans, tr(lang, "network.today_data"), x + theme::CARD_PAD, by + 54.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Digits, &format!("{tv} {tu}"), x + w - theme::CARD_PAD, by + 54.0, type_scale::BODY, color::ON_SURFACE, Align::Right);
    y += data_h + space::X2;

    // Details and the one manual clock action that belongs here.
    let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::PRIMARY)), tr(lang, "md.detail.signal"), &format!("{} · {:.0} MHz", s.band, s.bandwidth_mhz), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Signal), r);
    y += r[3] + space::X2;
    let zone = if s.clock.zone.is_empty() { crate::clock_label(s.clock.offset_min) } else { s.clock.zone.clone() };
    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::TERTIARY)), tr(lang, "time.sync_now"), &zone, Trailing::Chevron);
    out.hit(Intent::Act(Action::SyncNow), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}
