//! Dashboard: live status hero, dynamic quick controls, data plan and shortcuts.

use crate::gfx::{Align, Canvas, FontId, Rgba};
use crate::i18n::{tr, tr_args};
use crate::model::{self, CallState};
use crate::pages::{net_type_label, Action};
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{battery_state_text, tile, titled_card, Ctx, Out};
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

    // Active call banner when a voice call is ringing or in progress.
    if let Some(call) = &s.call {
        let ch = 104.0;
        components::hero_card(c, x, y, w, ch);
        let is_in = call.state == CallState::Incoming;
        let badge = if is_in { tr(lang, "call.incoming_badge") } else { tr(lang, "call.active_badge") };
        let num = if call.number.is_empty() { tr(lang, "call.unknown_number") } else { call.number.as_str() };
        components::badge_pill(c, x + 12.0, y + 10.0, badge, color::ON_PRIMARY, if is_in { color::SUCCESS } else { color::PRIMARY });
        c.text(FontId::Digits, num, x + 12.0, y + 48.0, type_scale::HEADLINE, color::ON_SURFACE, Align::Left);
        let bw = (w - 24.0 - space::X2 * if is_in { 2.0 } else { 1.0 }) / if is_in { 3.0 } else { 2.0 };
        let mut bx = x + 12.0;
        if is_in {
            let r = components::button(c, bx, y + 62.0, bw, 32.0, tr(lang, "md.call.answer"), color::SUCCESS_CONTAINER, color::SUCCESS);
            out.hit(Intent::Act(Action::CallAnswer), r);
            bx += bw + space::X2;
        }
        let mute_lbl = tr(lang, if s.call_muted { "md.call.unmute" } else { "md.call.mute" });
        let r = components::button(c, bx, y + 62.0, bw, 32.0, mute_lbl, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
        out.hit(Intent::Act(Action::CallMuteToggle), r);
        bx += bw + space::X2;
        let r = components::button(c, bx, y + 62.0, bw, 32.0, tr(lang, "call.hangup"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::Act(Action::Hangup), r);
        y += ch + space::X2;
    }

    // Missed calls banner.
    if !s.missed.is_empty() {
        let last_num = s.missed.last().map(|(n, _)| n.as_str()).unwrap_or("");
        let sub = tr_args(lang, "cover.missed_calls", &[("n", &s.missed.len().to_string())]);
        let title = if last_num.is_empty() { sub.clone() } else { format!("{last_num} · {sub}") };
        let r = components::list_row(c, x, y, w, Some((Icon::Phone, color::ERROR)), &title, tr(lang, "md.missed.tap_clear"), Trailing::Value("×"));
        out.hit(Intent::Act(Action::DismissMissed), r);
        y += r[3] + space::X2;
    }

    // Update available banner.
    if s.update_info.available {
        let r = components::list_row(
            c,
            x,
            y,
            w,
            Some((Icon::Update, color::TERTIARY)),
            tr(lang, "md.upd.avail_title"),
            &format!("v{} (#{})", s.update_info.latest_version, s.update_info.latest_build),
            Trailing::Chevron,
        );
        out.hit(Intent::Detail(Detail::Update), r);
        y += r[3] + space::X2;
    }

    // Hero: carrier, band/RSRP, live throughput, and dynamically scaled dual (DL + UL) sparkline.
    let hero = 126.0;
    components::hero_card(c, x, y, w, hero);
    let carrier = if s.modem_airplane {
        tr(lang, "md.airplane_mode")
    } else if s.carrier.is_empty() {
        tr(lang, "common.no_service")
    } else {
        s.carrier.as_str()
    };
    let net = net_type_label(s);
    let tw = c.fonts.measure(FontId::Sans, net, type_scale::LABEL) + 20.0;
    let cw = (w - 32.0 - tw).max(40.0);
    let carrier_fit = components::ellipsize(c, FontId::Sans, carrier, type_scale::TITLE, cw);
    c.text(FontId::Sans, &carrier_fit, x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    components::chip(c, x + w - 12.0 - tw, y + 9.0, tw, 20.0, net, true);
    let (dv, du) = model::speed(s.down_bps, s.speed_bytes);
    components::big_number(c, x + 14.0, y + 62.0, &dv, du, color::PRIMARY, Align::Left);
    let (uv, uu) = model::speed(s.up_bps, s.speed_bytes);
    c.text(FontId::Sans, &format!("↑ {uv} {uu}"), x + w - 14.0, y + 50.0, type_scale::LABEL, color::TERTIARY, Align::Right);
    if s.rsrp < 0.0 {
        let band = if s.band.is_empty() { "—" } else { s.band.as_str() };
        let meta = if s.bandwidth_mhz > 0.0 {
            format!("{band} ({:.0}M) · {:.0} dBm", s.bandwidth_mhz, s.rsrp)
        } else {
            format!("{band} · {:.0} dBm", s.rsrp)
        };
        let meta_fit = components::ellipsize(c, FontId::Sans, &meta, type_scale::MICRO, 166.0);
        c.text(FontId::Sans, &meta_fit, x + w - 14.0, y + 66.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Right);
    }
    let peak = s.down_hist.iter().chain(s.up_hist.iter()).cloned().fold(0.0f32, f32::max);
    let top = (peak * 1.15).max(1.0);
    if peak > 0.0 {
        let (pv, pu) = model::speed(peak as f64, s.speed_bytes);
        c.text(FontId::Digits, &format!("max {pv} {pu}"), x + 14.0, y + 81.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
    }
    c.sparkline(x + 14.0, y + 86.0, w - 28.0, 28.0, &s.up_hist, top, color::TERTIARY, false);
    c.sparkline(x + 14.0, y + 86.0, w - 28.0, 28.0, &s.down_hist, top, color::PRIMARY, true);
    y += hero + space::X2;

    // Quick controls: built dynamically so hidden fork features leave no gaps.
    y = components::section_label(c, x, y + 14.0, tr(lang, "md.section.quick")) + 6.0;
    let mut tiles: Vec<(Icon, &str, String, Rgba, Intent)> = vec![
        (
            Icon::Signal,
            tr(lang, "md.tile.data"),
            tr(lang, if s.modem_data_on { "common.on" } else { "common.off" }).into(),
            if s.modem_data_on { color::PRIMARY } else { color::ON_SURFACE_VARIANT },
            Intent::Act(Action::ModemDataToggle),
        ),
        (
            Icon::Plane,
            tr(lang, "md.tile.airplane"),
            tr(lang, if s.modem_airplane { "common.on" } else { "common.off" }).into(),
            if s.modem_airplane { color::WARNING } else { color::ON_SURFACE_VARIANT },
            Intent::Act(Action::AirplaneToggle),
        ),
        (
            Icon::Shield,
            tr(lang, "adblock.switch_title"),
            if s.adblock.enabled {
                format!("{} · {}", tr(lang, "common.on"), s.adblock.blocked)
            } else {
                tr(lang, "common.off").into()
            },
            if s.adblock.enabled { color::TERTIARY } else { color::ON_SURFACE_VARIANT },
            Intent::Act(Action::AdblockToggle),
        ),
        (
            Icon::Bolt,
            tr(lang, "charge.direct_title"),
            tr(lang, if s.charge_limit_enabled { "common.on" } else { "common.off" }).into(),
            if s.charge_limit_enabled { color::WARNING } else { color::ON_SURFACE_VARIANT },
            Intent::Act(Action::ChargeLimitToggle),
        ),
        (
            Icon::Wifi,
            tr(lang, "md.tile.guest"),
            tr(lang, if s.wifi_ext.guest_on { "common.on" } else { "common.off" }).into(),
            if s.wifi_ext.guest_on { color::PRIMARY } else { color::ON_SURFACE_VARIANT },
            Intent::Act(Action::WifiGuestToggle),
        ),
    ];
    if s.doh.supported != Some(false) && s.doh.loaded {
        tiles.push((
            Icon::Lock,
            "DoH DNS",
            tr(lang, if s.doh.enabled { "common.on" } else { "common.off" }).into(),
            if s.doh.enabled { color::SUCCESS } else { color::ON_SURFACE_VARIANT },
            Intent::Act(Action::DohToggle),
        ));
    }
    if s.tailscale.supported != Some(false) && s.tailscale.installed {
        tiles.push((
            Icon::Globe,
            "Tailscale",
            tr(lang, if s.tailscale.enabled { "common.on" } else { "common.off" }).into(),
            if s.tailscale.enabled { color::PRIMARY } else { color::ON_SURFACE_VARIANT },
            Intent::Act(Action::TailscaleToggle),
        ));
    }
    if s.mihomo.supported != Some(false) && s.mihomo.installed {
        tiles.push((
            Icon::Layers,
            "Mihomo",
            tr(lang, if s.mihomo.running { "common.active" } else { "common.off" }).into(),
            if s.mihomo.running { color::TERTIARY } else { color::ON_SURFACE_VARIANT },
            Intent::Act(if s.mihomo.running { Action::MihomoStop } else { Action::MihomoStart }),
        ));
    }
    // Keep rows paired cleanly (if odd after optional fork tiles, append USB Mode tile).
    if tiles.len() % 2 == 1 {
        let usb = match s.usb_mode.as_str() {
            "debug" => "ADB",
            "charging" => tr(lang, "usb.mode_charging"),
            _ => tr(lang, "usb.mode_user"),
        };
        tiles.push((Icon::Power, tr(lang, "adv.usb_mode"), usb.into(), color::ON_SURFACE_VARIANT, Intent::Tab(crate::ui::navigation::Tab::System)));
    }

    let tw = (w - space::X2) / 2.0;
    let th = 52.0;
    for pair in tiles.chunks(2) {
        let (ic, lbl, val, tint, int) = &pair[0];
        let r = tile(c, x, y, tw, th, *ic, lbl, val, *tint);
        out.hit(int.clone(), r);
        if let Some((ic, lbl, val, tint, int)) = pair.get(1) {
            let r = tile(c, x + tw + space::X2, y, tw, th, *ic, lbl, val, *tint);
            out.hit(int.clone(), r);
        }
        y += th + space::X2;
    }
    y += space::X1;

    // Data plan card (tappable for quota/daily/reset-day details).
    let data_h = 94.0;
    let by = titled_card(c, x, y, w, data_h, tr(lang, "md.section.data"));
    components::draw_icon(c, x + w - 18.0, y + 18.0, 14.0, Icon::Chevron, color::ON_SURFACE_VARIANT);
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
    c.text(FontId::Sans, &plan, x + theme::CARD_PAD, by + 50.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    out.hit(Intent::Detail(Detail::DataPlan), [x, y, w, data_h]);
    y += data_h + space::X2;

    // Messages (SMS) shortcut with unread badge.
    let unread = s.unread_sms.to_string();
    let sms_sub = if s.sms.is_empty() {
        tr(lang, "sms.empty").into()
    } else {
        format!("{}: {}", s.sms[0].number, s.sms[0].text)
    };
    let sms_trail = if s.unread_sms > 0 { Trailing::Badge(&unread) } else { Trailing::Chevron };
    let r = components::list_row(c, x, y, w, Some((Icon::Messages, color::PRIMARY)), tr(lang, "sms.title"), &sms_sub, sms_trail);
    out.hit(Intent::Detail(Detail::Sms), r);
    y += r[3] + space::X2;

    // Battery & Charging shortcut.
    let btitle = format!("{} {}%", tr(lang, "md.battery"), s.battery);
    let bsub = if let Some(hrs) = s.battery_hours {
        format!("{} · ~{:.0}h", battery_state_text(lang, s), hrs)
    } else {
        format!("{} · {:.1} W", battery_state_text(lang, s), s.battery_watts)
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Bolt, color::WARNING)), &btitle, &bsub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Charging), r);
    y += r[3] + space::X2;

    // Connected devices shortcut -> Clients list.
    let count = s.clients.to_string();
    let band_sub = match s.clients_band.as_str() {
        "both" => tr(lang, "network.band_both"),
        "5G" => "5 GHz",
        "2.4G" => "2.4 GHz",
        other => other,
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Users, color::PRIMARY)), tr(lang, "network.connected"), band_sub, Trailing::Badge(&count));
    out.hit(Intent::Detail(Detail::Clients), r);
    y += r[3] + space::X2;

    // Pairing, QR code & remote connection shortcut.
    let pair_sub = super::remote_link_text(lang, s);
    let pair_tint = if s.remote_mode.is_empty() { color::ON_SURFACE_VARIANT } else { color::SUCCESS };
    let r = components::list_row(c, x, y, w, Some((Icon::Qr, pair_tint)), tr(lang, "pair.title"), &pair_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Pair), r);
    y += r[3];

    out.height = y - ctx.y0;
    out
}
