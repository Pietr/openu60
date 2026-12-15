//! Settings tab: display, language, date/time and about.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args, Lang};
use crate::pages::Action;
use crate::settings::{TIMEOUTS, WAKE_HOME_DELAYS};
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

fn timeout_label(lang: Lang, t: u32) -> String {
    if t < 60 {
        tr_args(lang, "display.sec", &[("n", &t.to_string())])
    } else {
        tr_args(lang, "display.min", &[("n", &(t / 60).to_string())])
    }
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let set = ctx.set;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Brightness card with visual bar and -/+ buttons.
    let h = 88.0;
    components::card(c, x, y, w, h);
    c.text(FontId::Sans, tr(lang, "display.brightness"), x + theme::CARD_PAD, y + 22.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    c.text(FontId::Digits, &format!("{}%", (set.brightness as u32 * 100 / 255).max(1)), x + w - theme::CARD_PAD, y + 22.0, type_scale::TITLE, color::ON_SURFACE, Align::Right);
    components::progress(c, x + theme::CARD_PAD, y + 32.0, w - 2.0 * theme::CARD_PAD, 5.0, set.brightness as f32 / 255.0, color::PRIMARY);
    let half = (w - 2.0 * theme::CARD_PAD - space::X2) / 2.0;
    let r = components::button(c, x + theme::CARD_PAD, y + 46.0, half, 30.0, "-", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::Brightness(-25)), r);
    let r = components::button(c, x + theme::CARD_PAD + half + space::X2, y + 46.0, half, 30.0, "+", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::Brightness(25)), r);
    y += h + space::X2;

    // Auto sleep timeout chips.
    y = components::section_label(c, x, y + 10.0, tr(lang, "display.auto_sleep")) + 2.0;
    let cw = (w - space::X2 * (TIMEOUTS.len() as f32 - 1.0)) / TIMEOUTS.len() as f32;
    for (i, t) in TIMEOUTS.iter().enumerate() {
        let cx = x + i as f32 * (cw + space::X2);
        let r = components::chip(c, cx, y, cw, 30.0, &timeout_label(lang, *t), set.timeout_secs == *t);
        out.hit(Intent::Act(Action::Timeout(*t)), r);
    }
    y += 30.0 + space::X2;

    // Screen preference toggles.
    let rows: [(&str, &str, Trailing, Intent); 3] = [
        (tr(lang, "settings.wake_cover"), tr(lang, "settings.wake_cover_note"), Trailing::Switch(set.wake_cover), Intent::Act(Action::ToggleWakeCover)),
        (tr(lang, "settings.battery_pct"), tr(lang, "settings.battery_pct_note"), Trailing::Switch(set.battery_pct), Intent::Act(Action::ToggleBatteryPct)),
        (tr(lang, "settings.speed_unit"), tr(lang, "settings.speed_unit_note"), Trailing::Value(if set.speed_bytes { "MB/s" } else { "Mbps" }), Intent::Act(Action::ToggleSpeedUnit)),
    ];
    for (title, note, trailing, intent) in rows {
        let icon = match trailing {
            Trailing::Switch(_) => Icon::Gear,
            _ => Icon::Tune,
        };
        let r = components::list_row(c, x, y, w, Some((icon, color::PRIMARY)), title, note, trailing);
        out.hit(intent, r);
        y += r[3] + space::X1;
    }
    y += space::X1;

    // Reset to Dashboard after screen sleep threshold.
    y = components::section_label(c, x, y + 10.0, tr(lang, "md.settings.wake_home")) + 2.0;
    let hw = (w - space::X2 * (WAKE_HOME_DELAYS.len() as f32 - 1.0)) / WAKE_HOME_DELAYS.len() as f32;
    for (i, &t) in WAKE_HOME_DELAYS.iter().enumerate() {
        let cx = x + i as f32 * (hw + space::X2);
        let lbl = if t == 0 { tr(lang, "common.off").to_string() } else { timeout_label(lang, t) };
        let r = components::chip(c, cx, y, hw, 30.0, &lbl, set.wake_home_secs == t);
        out.hit(Intent::Act(Action::WakeHomeDelay(t)), r);
    }
    y += 30.0 + space::X2;

    // Direct 3-way language selector.
    y = components::section_label(c, x, y + 10.0, tr(lang, "settings.language")) + 2.0;
    let lw = (w - space::X2 * (Lang::ALL.len() as f32 - 1.0)) / Lang::ALL.len() as f32;
    for (i, l) in Lang::ALL.iter().enumerate() {
        let lx = x + i as f32 * (lw + space::X2);
        let r = components::chip(c, lx, y, lw, 30.0, l.native_name(), *l == lang);
        out.hit(Intent::Act(Action::SetLang(*l)), r);
    }
    y += 30.0 + space::X2;

    // Date & Time controls.
    y = components::section_label(c, x, y + 10.0, tr(lang, "time.title")) + 2.0;
    let src_lbl = match s.clock.source.as_str() {
        "network" => tr(lang, "time.src_network"),
        "phone" => tr(lang, "time.src_phone"),
        "manual" => tr(lang, "time.src_manual"),
        _ => tr(lang, "time.src_unknown"),
    };
    let tz_sub = if s.clock.manual {
        format!("{} · {}", tr(lang, "time.auto_tz_manual"), crate::clock_label(s.clock.offset_min))
    } else {
        format!("{} · {}", tr(lang, "time.auto_tz_on"), src_lbl)
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Globe, color::TERTIARY)), tr(lang, "time.auto_tz"), &tz_sub, Trailing::Switch(!s.clock.manual));
    out.hit(Intent::Act(Action::TzAuto(s.clock.manual)), r);
    y += r[3] + space::X1;

    if s.clock.manual {
        let off_lbl = crate::clock_label(s.clock.offset_min);
        components::card(c, x, y, w, 68.0);
        c.text(FontId::Digits, &off_lbl, x + w / 2.0, y + 22.0, type_scale::TITLE, color::ON_SURFACE, Align::Center);
        let steps: [(&str, i32); 4] = [("-1h", -60), ("-30m", -30), ("+30m", 30), ("+1h", 60)];
        let bw = (w - 2.0 * theme::CARD_PAD - 3.0 * space::X1) / 4.0;
        for (i, (lbl, mins)) in steps.iter().enumerate() {
            let bx = x + theme::CARD_PAD + i as f32 * (bw + space::X1);
            let r = components::button(c, bx, y + 32.0, bw, 28.0, lbl, color::SURFACE_HIGH, color::ON_SURFACE);
            out.hit(Intent::Act(Action::TzStep(*mins)), r);
        }
        y += 68.0 + space::X1;
    }

    let sync_sub = if !s.clock.time_auto {
        tr(lang, "time.sync_off").to_string()
    } else if !s.clock.sync_error.is_empty() && s.clock.last_sync == 0 {
        tr(lang, "time.sync_err").to_string()
    } else if s.clock.last_sync > 0 {
        tr_args(lang, "time.sync_ago", &[("ago", &super::ago_text(lang, s.clock.last_sync))])
    } else {
        tr(lang, "time.sync_wait").to_string()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Refresh, color::PRIMARY)), tr(lang, "time.auto_sync"), &sync_sub, Trailing::Switch(s.clock.time_auto));
    out.hit(Intent::Act(Action::TimeAutoToggle), r);
    y += r[3] + space::X1;

    let zone = if s.clock.zone.is_empty() { crate::clock_label(s.clock.offset_min) } else { s.clock.zone.clone() };
    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::TERTIARY)), tr(lang, "time.sync_now"), &zone, Trailing::Chevron);
    out.hit(Intent::Act(Action::SyncNow), r);
    y += r[3] + space::X2;

    // About row.
    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::ON_SURFACE_VARIANT)), tr(lang, "md.detail.about"), env!("CARGO_PKG_VERSION"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::About), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}
