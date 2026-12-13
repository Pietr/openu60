//! Detail pages: radio measurements, the charging system and the build information.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::model::{self, weekday_name};
use crate::pages::Action;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

pub fn draw(c: &mut Canvas, ctx: &Ctx, detail: Detail) -> Out {
    match detail {
        Detail::Signal => signal(c, ctx),
        Detail::Charging => charging(c, ctx),
        Detail::About => about(c, ctx),
    }
}

/// One "label / value" pair inside a card; returns the next y.
fn line(c: &mut Canvas, x: f32, w: f32, y: f32, label: &str, value: &str) -> f32 {
    components::spec_row(c, x, y, w, label, value, color::ON_SURFACE);
    y + 22.0
}

/// One carrier line: a dot marks the anchor cell, then the band, its width and the RSRP when the
/// firmware reports one. Columns are fixed so a list stays readable down the card.
fn carrier_row(c: &mut Canvas, x: f32, w: f32, y: f32, car: &model::Carrier) {
    let mut tx = x;
    if car.primary {
        c.circle(x + 3.0, y - 4.0, 2.5, color::PRIMARY);
        tx += 10.0;
    }
    c.text(FontId::Sans, &car.band, tx, y, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let bw = if car.bw_mhz > 0.0 { format!("{:.0} MHz", car.bw_mhz) } else { "—".to_string() };
    c.text(FontId::Sans, &bw, x + w - 84.0, y, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    if car.rsrp < 0.0 {
        c.text(FontId::Digits, &format!("{:.0} dBm", car.rsrp), x + w, y, type_scale::BODY, color::ON_SURFACE, Align::Right);
    }
}

fn signal(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // RSRP hero with the quality word, exactly the numbers the network page shows.
    let hero = 104.0;
    components::hero_card(c, x, y, w, hero);
    let (quality, level) = model::quality(lang, s.rsrp, s.sinr);
    let tint = match level {
        0 => color::SUCCESS,
        1 => color::TERTIARY,
        2 => color::WARNING,
        _ => color::ERROR,
    };
    c.text(FontId::Sans, quality, x + 14.0, y + 24.0, type_scale::TITLE, tint, Align::Left);
    components::big_number(c, x + 14.0, y + 68.0, &format!("{:.0}", s.rsrp), "dBm RSRP", color::ON_SURFACE, Align::Left);
    c.level_bar(x + 14.0, y + 82.0, w - 28.0, 8.0, s.bars as f32 / 4.0, tint);
    y += hero + space::X3;

    let h = 2.0 * 22.0 + 34.0;
    let by = super::titled_card(c, x, y, w, h, tr(lang, "md.detail.signal"));
    let mut ly = by + 12.0;
    ly = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, "RSRP", &format!("{:.0} dBm", s.rsrp));
    let _ = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, "SINR", &format!("{:.1} dB", s.sinr));
    y += h + space::X3;

    // Every carrier the modem has aggregated, anchor first. A 5G NSA link always has more than
    // one, and the old page showed only the main band, so the whole point was invisible.
    let rows = if s.carriers.is_empty() { 2 } else { s.carriers.len() };
    let h = rows as f32 * 22.0 + 40.0;
    let by = super::titled_card(c, x, y, w, h, tr(lang, "md.signal.carriers"));
    let mut ly = by + 12.0;
    if s.carriers.is_empty() {
        // Nothing from the modem yet: fall back to the summary the network page shows.
        ly = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "md.signal.band"), if s.band.is_empty() { "—" } else { s.band.as_str() });
        let _ = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "md.signal.bw"), &format!("{:.0} MHz", s.bandwidth_mhz));
    } else {
        for car in &s.carriers {
            carrier_row(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, car);
            ly += 22.0;
        }
    }
    y += h + space::X3;

    // Roaming and the manual clock sync, which the stock network page also offers here.
    if s.roaming {
        let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::WARNING)), tr(lang, "network.roaming"), &s.carrier, Trailing::None);
        y += r[3] + space::X2;
    }
    let zone = if s.clock.zone.is_empty() { crate::clock_label(s.clock.offset_min) } else { s.clock.zone.clone() };
    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::TERTIARY)), tr(lang, "time.sync_now"), &zone, Trailing::Chevron);
    out.hit(Intent::Act(Action::SyncNow), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}

fn charging(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Battery hero with the current power flow.
    let hero = 104.0;
    components::hero_card(c, x, y, w, hero);
    components::big_number(c, x + 14.0, y + 66.0, &format!("{}", s.battery), "%", color::PRIMARY, Align::Left);
    let state = if s.bypass {
        tr(lang, "charge.bypass_full")
    } else if s.powerbank {
        tr(lang, "charge.powerbank_on")
    } else if s.charging && s.slow_charge {
        tr(lang, "charge.slow")
    } else if s.charging {
        tr(lang, "charge.charging")
    } else if s.charger_connected {
        tr(lang, "charge.plugged")
    } else {
        tr(lang, "charge.unplugged")
    };
    c.text(FontId::Sans, state, x + w - 14.0, y + 40.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    c.text(FontId::Sans, &format!("{:.1} W", s.battery_watts), x + w - 14.0, y + 62.0, type_scale::BODY, color::ON_SURFACE, Align::Right);
    c.text(FontId::Sans, &format!("{:.0} °C", s.battery_temp_c), x + w - 14.0, y + 82.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    components::progress(c, x + 14.0, y + 84.0, w * 0.45, 6.0, s.battery as f32 / 100.0, theme::level_color(1.0 - s.battery as f32 / 100.0));
    y += hero + space::X2;

    // Battery bypass: stop charging at the limit and run from the charger.
    let r = components::list_row(
        c,
        x,
        y,
        w,
        Some((Icon::Bolt, color::SUCCESS)),
        tr(lang, "charge.direct_title"),
        tr(lang, "charge.direct_note"),
        Trailing::Switch(s.charge_limit_enabled),
    );
    out.hit(Intent::Act(Action::ChargeLimitToggle), r);
    y += r[3] + space::X2;

    // Charging limit with -/+ steps of 5 %.
    let limit = 92.0;
    components::card(c, x, y, w, limit);
    c.text(FontId::Sans, tr(lang, "charge.limit_title"), x + theme::CARD_PAD, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    c.text(FontId::Digits, &format!("{}%", s.charge_limit), x + w - theme::CARD_PAD, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Right);
    let half = (w - 2.0 * theme::CARD_PAD - space::X2) / 2.0;
    let r = components::button(c, x + theme::CARD_PAD, y + 50.0, half, 30.0, "-5", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::ChargeLimit(-5)), r);
    let r = components::button(c, x + theme::CARD_PAD + half + space::X2, y + 50.0, half, 30.0, "+5", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::ChargeLimit(5)), r);
    y += limit + space::X2;

    // Reverse charging over USB-C.
    let r = components::list_row(
        c,
        x,
        y,
        w,
        Some((Icon::Power, color::WARNING)),
        tr(lang, "charge.powerbank_title"),
        tr(lang, "charge.powerbank_note"),
        Trailing::Switch(s.powerbank),
    );
    out.hit(Intent::Act(Action::PowerbankToggle), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}

fn about(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Build identity.
    let h = 96.0;
    components::hero_card(c, x, y, w, h);
    c.text(FontId::Sans, "OpenU60", x + 14.0, y + 30.0, type_scale::HEADLINE, color::ON_SURFACE, Align::Left);
    let ver = tr_args(lang, "md.about.version", &[("v", env!("CARGO_PKG_VERSION"))]);
    c.text(FontId::Sans, &ver, x + 14.0, y + 52.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Sans, "ZTE U60 Pro", x + 14.0, y + 72.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    y += h + space::X3;

    // The screen talks to the local agent only: say so, so nobody looks for a cloud.
    let h = 4.0 * 22.0 + 34.0;
    let by = super::titled_card(c, x, y, w, h, tr(lang, "md.about.runtime"));
    let mut ly = by + 12.0;
    ly = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "md.about.agent"), "127.0.0.1:9090");
    ly = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "settings.device"), &format!("CPU {:.0}% · RAM {:.0}%", s.cpu_pct, s.memory_pct));
    ly = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "settings.language"), lang.native_name());
    let date = tr_args(lang, "time.date_fmt", &[("month", &s.month.to_string()), ("day", &s.day.to_string()), ("weekday", weekday_name(lang, s.weekday))]);
    let _ = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "time.title"), &date);
    y += h + space::X3;

    let info = tr_args(lang, "settings.device_info", &[("cpu", &format!("{:.0}", s.cpu_pct)), ("temp", &format!("{:.0}", s.temp_c)), ("mem", &format!("{:.0}", s.memory_pct))]);
    c.text(FontId::Sans, &info, x + w / 2.0, y, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Center);
    y += space::X4;

    out.height = y - ctx.y0;
    out
}
