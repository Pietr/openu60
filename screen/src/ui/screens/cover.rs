//! Material Design 3 Lock Screen: clock, date, battery, data usage, live radio/speed chart,
//! connected clients, alerts, and bottom unlock pill.

use crate::gfx::{Align, Canvas, FontId, W};
use crate::i18n::{tr, tr_args};
use crate::model::{self, bytes, quality, speed, weekday_name, Status};
use crate::pages::{net_type_label, Action};
use crate::ui::components::{self, Icon};
use crate::ui::navigation::{Detail, Intent, Tab};
use crate::ui::screens::{battery_state_text, dashboard::plan_frac, quality_tint, Out};
use crate::ui::theme::{self, color, shape, space, type_scale};

fn signal_bars_md(c: &mut Canvas, x: f32, y: f32, bars: u8) {
    for i in 0..4u8 {
        let h = 4.0 + i as f32 * 2.5;
        let col = if i < bars { color::PRIMARY } else { color::OUTLINE_VARIANT };
        c.rrect(x + i as f32 * 4.5, y - h, 3.0, h, 1.0, col);
    }
}

pub fn draw(c: &mut Canvas, s: &Status) -> Out {
    let lang = s.lang;
    let mut out = Out::new();
    components::background(c);

    // Subtle Material tonal halo behind the clock.
    c.circle(W as f32 / 2.0, 102.0, 88.0, color::PRIMARY_CONTAINER.alpha(0.18));

    // Top compact status strip (0..34 px).
    let top_y = 22.0;
    signal_bars_md(c, theme::MARGIN, top_y, s.bars);
    let carrier = if s.modem_airplane {
        tr(lang, "md.airplane_short")
    } else if s.carrier.is_empty() {
        tr(lang, "common.no_service")
    } else {
        s.carrier.as_str()
    };
    let rat = net_type_label(s);
    let roam = if s.roaming && !s.wifi_uplink { " · R" } else { "" };
    let net_meta = if s.wifi_uplink {
        format!("{carrier} · Wi-Fi{roam}")
    } else {
        format!("{carrier} · {rat}{roam}")
    };
    let net_fit = components::ellipsize(c, FontId::Sans, &net_meta, type_scale::LABEL, 194.0);
    c.text(FontId::Sans, &net_fit, theme::MARGIN + 22.0, top_y, type_scale::LABEL, color::ON_SURFACE, Align::Left);

    let bat_col = if s.charging || s.bypass {
        color::PRIMARY
    } else if s.battery <= 15 {
        color::ERROR
    } else if s.battery <= 30 {
        color::WARNING
    } else {
        color::SUCCESS
    };
    let right_x = W as f32 - theme::MARGIN;
    c.rrect(right_x - 22.0, top_y - 9.0, 20.0, 9.0, 2.5, color::SURFACE_HIGH);
    let fill_w = (16.0 * (s.battery as f32 / 100.0)).clamp(2.0, 16.0);
    c.rrect(right_x - 20.0, top_y - 7.0, fill_w, 5.0, 1.5, bat_col);
    c.rrect(right_x - 1.5, top_y - 6.5, 1.5, 4.0, 0.75, color::OUTLINE);
    c.text(FontId::Digits, &format!("{}%", s.battery), right_x - 26.0, top_y, type_scale::LABEL, color::ON_SURFACE, Align::Right);
    c.rect(0.0, 33.0, W as f32, 1.0, color::OUTLINE_VARIANT.alpha(0.35));

    // Hero Clock & Date.
    let cx = W as f32 / 2.0;
    c.text(FontId::Digits, &format!("{:02}:{:02}", s.hour, s.minute), cx, 114.0, 74.0, color::ON_SURFACE, Align::Center);
    let date = tr_args(
        lang,
        "cover.date",
        &[
            ("month", &s.month.to_string()),
            ("day", &s.day.to_string()),
            ("weekday", weekday_name(lang, s.weekday)),
        ],
    );
    let date_w = (c.fonts.measure(FontId::Sans, &date, type_scale::TITLE) + 26.0).min(W as f32 - 32.0);
    c.rrect(cx - date_w / 2.0, 126.0, date_w, 24.0, shape::FULL, color::SURFACE_HIGH);
    let date_fit = components::ellipsize(c, FontId::Sans, &date, type_scale::LABEL, date_w - 16.0);
    c.text(FontId::Sans, &date_fit, cx, 142.0, type_scale::LABEL, color::PRIMARY, Align::Center);

    // Row 1: Two key info cards (Battery + Data Usage).
    let (x, w) = (theme::MARGIN, theme::content_w());
    let hw = (w - space::X2) / 2.0;
    let y1 = 162.0;
    let h1 = 74.0;

    // Battery card.
    components::card(c, x, y1, hw, h1);
    c.text(FontId::Sans, tr(lang, "network.battery"), x + 12.0, y1 + 19.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Digits, &format!("{}%", s.battery), x + 12.0, y1 + 43.0, type_scale::HEADLINE, color::ON_SURFACE, Align::Left);
    let bat_meta = if let Some(hrs) = s.battery_hours {
        format!("~{hrs:.0}h")
    } else if s.charging || s.powerbank {
        format!("{:.1}W", s.battery_watts)
    } else {
        battery_state_text(lang, s).to_string()
    };
    let bm_fit = components::ellipsize(c, FontId::Sans, &bat_meta, type_scale::MICRO, hw - 70.0);
    c.text(FontId::Sans, &bm_fit, x + hw - 10.0, y1 + 42.0, type_scale::MICRO, bat_col, Align::Right);
    components::progress(c, x + 12.0, y1 + 58.0, hw - 24.0, 5.0, s.battery as f32 / 100.0, bat_col);

    // Data usage card.
    let x2 = x + hw + space::X2;
    components::card(c, x2, y1, hw, h1);
    c.text(FontId::Sans, tr(lang, "cover.month_data"), x2 + 12.0, y1 + 19.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let (mv, mu) = bytes(s.month_bytes);
    components::big_number(c, x2 + 12.0, y1 + 43.0, &mv, mu, color::ON_SURFACE, Align::Left);
    let (tv, tu) = bytes(s.today_bytes);
    c.text(FontId::Sans, &format!("{tv}{tu}"), x2 + hw - 10.0, y1 + 19.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Right);
    let frac = plan_frac(s.month_bytes, s.plan_bytes);
    components::progress(c, x2 + 12.0, y1 + 58.0, hw - 24.0, 5.0, if s.plan_bytes.is_some() { frac } else { 0.35 }, theme::level_color(frac));

    // Row 2: Live Throughput & Radio Card.
    let y2 = y1 + h1 + space::X2;
    let h2 = 92.0;
    components::hero_card(c, x, y2, w, h2);
    let (dv, du) = speed(s.down_bps, s.speed_bytes);
    components::big_number(c, x + 14.0, y2 + 34.0, &dv, du, color::PRIMARY, Align::Left);
    let (uv, uu) = speed(s.up_bps, s.speed_bytes);
    c.text(FontId::Sans, &format!("↑ {uv} {uu}"), x + 14.0, y2 + 52.0, type_scale::LABEL, color::TERTIARY, Align::Left);

    let (q, q_lvl) = quality(lang, s.rsrp, s.sinr);
    let q_col = quality_tint(q_lvl);
    let band_lbl = if s.band.is_empty() {
        rat.to_string()
    } else if s.bandwidth_mhz > 0.0 {
        format!("{} ({:.0}M)", s.band, s.bandwidth_mhz)
    } else {
        s.band.clone()
    };
    let band_max_w = 166.0;
    let band_size = if c.fonts.measure(FontId::Sans, &band_lbl, type_scale::LABEL) <= band_max_w {
        type_scale::LABEL
    } else {
        type_scale::MICRO
    };
    let band_fit = components::ellipsize(c, FontId::Sans, &band_lbl, band_size, band_max_w);
    c.text(FontId::Sans, &band_fit, x + w - 14.0, y2 + 22.0, band_size, color::ON_SURFACE, Align::Right);
    let q_txt = if s.rsrp < 0.0 { format!("{q} · {:.0} dBm", s.rsrp) } else { q.to_string() };
    let q_fit = components::ellipsize(c, FontId::Sans, &q_txt, type_scale::MICRO, 150.0);
    c.text(FontId::Sans, &q_fit, x + w - 14.0, y2 + 40.0, type_scale::MICRO, q_col, Align::Right);

    let peak = s.down_hist.iter().chain(s.up_hist.iter()).cloned().fold(0.0f32, f32::max);
    let top = (peak * 1.15).max(1.0);
    c.sparkline(x + 14.0, y2 + 58.0, w - 28.0, 24.0, &s.up_hist, top, color::TERTIARY, false);
    c.sparkline(x + 14.0, y2 + 58.0, w - 28.0, 24.0, &s.down_hist, top, color::PRIMARY, true);

    // Row 3: Quick Status & Interactive Alerts (Clients / AdBlock / Remote / SMS / Missed Calls).
    let y3 = y2 + h2 + space::X2;
    let cw = (w - space::X2) / 2.0;
    let ch = 36.0;
    // Connected devices pill.
    components::card(c, x, y3, cw, ch);
    components::draw_icon(c, x + 16.0, y3 + 18.0, 14.0, Icon::Users, color::PRIMARY);
    let dev_unit = tr(lang, "network.unit_devices");
    let cl_lbl = if dev_unit.is_empty() {
        format!("{} · {}", s.clients, tr(lang, "network.connected"))
    } else {
        format!("{} {dev_unit}", s.clients)
    };
    let cl_fit = components::ellipsize(c, FontId::Sans, &cl_lbl, type_scale::LABEL, cw - 34.0);
    c.text(FontId::Sans, &cl_fit, x + 28.0, y3 + 22.0, type_scale::LABEL, color::ON_SURFACE, Align::Left);

    // Protection / Remote pill.
    components::card(c, x2, y3, cw, ch);
    let (p_icon, p_col, p_lbl) = if s.adblock.enabled {
        (
            Icon::Shield,
            color::TERTIARY,
            format!("AdBlock · {}", model::thousands(s.adblock.blocked)),
        )
    } else if !s.remote_mode.is_empty() {
        (
            Icon::Globe,
            color::SUCCESS,
            match s.remote_mode.as_str() {
                "direct" => tr(lang, "remote.direct").into(),
                "relay" => tr(lang, "remote.relay").into(),
                other => other.into(),
            },
        )
    } else {
        (Icon::Shield, color::ON_SURFACE_VARIANT, tr(lang, "adblock.state_off").into())
    };
    components::draw_icon(c, x2 + 16.0, y3 + 18.0, 14.0, p_icon, p_col);
    let p_fit = components::ellipsize(c, FontId::Sans, &p_lbl, type_scale::LABEL, cw - 34.0);
    c.text(FontId::Sans, &p_fit, x2 + 28.0, y3 + 22.0, type_scale::LABEL, color::ON_SURFACE, Align::Left);

    // Alert chips row (unread SMS -> opens SMS, missed calls -> tap to dismiss).
    let y4 = y3 + ch + space::X1;
    let has_sms = s.unread_sms > 0;
    let has_missed = !s.missed.is_empty();
    if has_sms && has_missed {
        let sms_lbl = tr_args(lang, "cover.unread_sms", &[("n", &s.unread_sms.to_string())]);
        let r_sms = components::button(c, x, y4, cw, 30.0, &sms_lbl, color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
        out.hit(Intent::Detail(Detail::Sms), r_sms);

        let mis_lbl = tr_args(lang, "cover.missed_calls", &[("n", &s.missed.len().to_string())]);
        let r_mis = components::button(c, x2, y4, cw, 30.0, &mis_lbl, color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::Act(Action::DismissMissed), r_mis);
    } else if has_sms {
        let sms_lbl = tr_args(lang, "cover.unread_sms", &[("n", &s.unread_sms.to_string())]);
        let r_sms = components::button(c, x, y4, w, 30.0, &sms_lbl, color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
        out.hit(Intent::Detail(Detail::Sms), r_sms);
    } else if has_missed {
        let mis_lbl = tr_args(lang, "cover.missed_calls", &[("n", &s.missed.len().to_string())]);
        let r_mis = components::button(c, x, y4, w, 30.0, &mis_lbl, color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::Act(Action::DismissMissed), r_mis);
    } else if !s.live {
        c.text(FontId::Sans, tr(lang, "common.connecting"), cx, y4 + 19.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
    }

    // Bottom MD3 Unlock pill (swipe up OR tap).
    let swipe_lbl = tr(lang, "cover.swipe_up");
    let pill_w = (c.fonts.measure(FontId::Sans, swipe_lbl, type_scale::LABEL) + 46.0).clamp(132.0, w);
    let px = cx - pill_w / 2.0;
    let py = 434.0;
    let ph = 32.0;
    c.rrect(px, py, pill_w, ph, shape::FULL, color::SURFACE_HIGH);
    c.stroke_path(&crate::gfx::rounded_rect(px + 0.5, py + 0.5, pill_w - 1.0, ph - 1.0, shape::FULL), color::OUTLINE_VARIANT, 1.0);
    // Up chevron icon.
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(px + 16.0, py + 19.0);
    pb.line_to(px + 21.0, py + 13.0);
    pb.line_to(px + 26.0, py + 19.0);
    if let Some(p) = pb.finish() {
        c.stroke_path(&p, color::PRIMARY, 1.8);
    }
    c.text(FontId::Sans, swipe_lbl, px + 34.0, py + 21.0, type_scale::LABEL, color::ON_SURFACE, Align::Left);
    out.hit(Intent::Tab(Tab::Dashboard), [px, py, pill_w, ph]);

    out.height = 480.0;
    out
}
