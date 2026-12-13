//! Dashboard: what the router is doing right now, then four quick controls.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::model::{self, mode_name};
use crate::pages::{net_type_label, Action};
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent, Tab};
use crate::ui::screens::{tile, titled_card, Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

/// Share of the data plan used, or 0 when there is no plan.
pub fn plan_frac(used: f64, plan: Option<f64>) -> f32 {
    match plan {
        Some(p) if p > 0.0 => (used / p).clamp(0.0, 1.0) as f32,
        _ => 0.0,
    }
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Hero: carrier, live throughput, a short history.
    let hero = 116.0;
    components::hero_card(c, x, y, w, hero);
    let carrier = if s.carrier.is_empty() { tr(lang, "common.no_service") } else { s.carrier.as_str() };
    c.text(FontId::Sans, carrier, x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let net = net_type_label(s);
    let tw = c.fonts.measure(FontId::Sans, net, type_scale::LABEL) + 20.0;
    components::chip(c, x + w - 12.0 - tw, y + 9.0, tw, 20.0, net, true);
    let (dv, du) = model::speed(s.down_bps, s.speed_bytes);
    components::big_number(c, x + 14.0, y + 64.0, &dv, du, color::PRIMARY, Align::Left);
    let (uv, uu) = model::speed(s.up_bps, s.speed_bytes);
    c.text(FontId::Sans, &format!("↑ {uv} {uu}"), x + w - 14.0, y + 58.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    c.sparkline(x + 14.0, y + 78.0, w - 28.0, 26.0, &s.down_hist, 0.0, color::PRIMARY, true);
    y += hero + space::X2;

    // Quick controls. Each one either flips a real switch or opens its tab.
    y = components::section_label(c, x, y + 16.0, tr(lang, "md.section.quick")) + 6.0;
    let tw = (w - space::X2) / 2.0;
    let th = 78.0;
    let adblock = if s.adblock.enabled { tr(lang, "common.on") } else { tr(lang, "common.off") };
    let r = tile(c, x, y, tw, th, Icon::Shield, tr(lang, "adblock.switch_title"), adblock, color::TERTIARY);
    out.hit(Intent::Act(Action::AdblockToggle), r);
    let r = tile(c, x + tw + space::X2, y, tw, th, Icon::Wifi, tr(lang, "wifi.title"), mode_name(lang, &s.uplink_mode), color::PRIMARY);
    out.hit(Intent::Tab(Tab::Wifi), r);
    y += th + space::X2;
    let bypass = if s.charge_limit_enabled { tr(lang, "common.on") } else { tr(lang, "common.off") };
    let r = tile(c, x, y, tw, th, Icon::Bolt, tr(lang, "charge.direct_title"), bypass, color::WARNING);
    out.hit(Intent::Act(Action::ChargeLimitToggle), r);
    let usb = match s.usb_mode.as_str() {
        "debug" => tr(lang, "usb.mode_debug"),
        "charging" => tr(lang, "usb.mode_charging"),
        _ => tr(lang, "usb.mode_user"),
    };
    let r = tile(c, x + tw + space::X2, y, tw, th, Icon::Power, tr(lang, "adv.usb_mode"), usb, color::ON_SURFACE_VARIANT);
    out.hit(Intent::Tab(Tab::System), r);
    y += th + space::X3;

    // Data plan.
    let data_h = 96.0;
    let by = titled_card(c, x, y, w, data_h, tr(lang, "md.section.data"));
    let (tv, tu) = model::bytes(s.today_bytes);
    c.text(FontId::Sans, tr(lang, "network.today_data"), x + theme::CARD_PAD, by + 16.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Digits, &format!("{tv} {tu}"), x + w - theme::CARD_PAD, by + 16.0, type_scale::BODY, color::ON_SURFACE, Align::Right);
    let frac = plan_frac(s.month_bytes, s.plan_bytes);
    components::progress(c, x + theme::CARD_PAD, by + 28.0, w - 2.0 * theme::CARD_PAD, 6.0, frac, theme::level_color(frac));
    let (mv, mu) = model::bytes(s.month_bytes);
    let plan = match s.plan_bytes {
        Some(p) if p > 0.0 => {
            let (pv, pu) = model::bytes(p);
            tr_args(lang, "network.month_plan", &[("mv", &mv), ("mu", mu), ("pv", &pv), ("pu", pu)])
        }
        _ => tr_args(lang, "network.month_unlim", &[("mv", &mv), ("mu", mu)]),
    };
    c.text(FontId::Sans, &plan, x + theme::CARD_PAD, by + 52.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    y += data_h + space::X2;

    // Battery, opening the charging page.
    let state = if s.bypass {
        tr(lang, "network.bat_bypass")
    } else if s.powerbank {
        tr(lang, "network.bat_powerbank")
    } else if s.charging && s.slow_charge {
        tr(lang, "network.bat_slow")
    } else if s.charging {
        tr(lang, "network.bat_charging")
    } else {
        tr(lang, "network.bat_idle")
    };
    let title = format!("{} {}%", tr(lang, "md.battery"), s.battery);
    let r = components::list_row(c, x, y, w, Some((Icon::Bolt, color::WARNING)), &title, state, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Charging), r);
    y += r[3] + space::X2;

    // Connected devices lead to the Wi-Fi tab, where the uplink lives.
    let count = s.clients.to_string();
    let r = components::list_row(c, x, y, w, Some((Icon::Wifi, color::PRIMARY)), tr(lang, "network.connected"), &s.clients_band, Trailing::Badge(&count));
    out.hit(Intent::Tab(Tab::Wifi), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}
