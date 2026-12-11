//! Network page: radio, live speeds, data usage, clients, battery, remote link.

use crate::gfx::{palette, Align, Canvas, FontId, Rgba};
use crate::i18n::{tr, tr_args};
use crate::model::{bytes, mode_name, quality, speed, Status};

pub fn draw(c: &mut Canvas, s: &Status, page: usize, pages: usize) {
    super::status_bar(c, s, true);

    // Radio card.
    let (x, y, w) = (14.0, 40.0, 292.0);
    c.glass(x, y, w, 72.0, 18.0);
    let net_label = super::net_type_label(s);
    c.text(FontId::Digits, net_label, x + 14.0, y + 44.0, 40.0, palette::WHITE, Align::Left);
    let sub = format!("{} · {} · {:.0} MHz", short_carrier(&s.carrier), s.band, s.bandwidth_mhz);
    c.text(FontId::Sans, &sub, x + 14.0, y + 62.0, 11.0, palette::DIM, Align::Left);
    let (q, level) = quality(s.lang, s.rsrp, s.sinr);
    let qc = [palette::GREEN, palette::MINT, palette::AMBER, palette::RED][level as usize];
    let qw = c.fonts.measure(FontId::Sans, q, 12.0);
    c.circle(x + w - 22.0 - qw, y + 22.0, 3.0, qc);
    c.text(FontId::Sans, q, x + w - 14.0, y + 26.0, 12.0, qc, Align::Right);
    let line = format!("{:.0} dBm · SINR {:.1}", s.rsrp, s.sinr);
    c.text(FontId::Digits, &line, x + w - 14.0, y + 60.0, 14.0, palette::TEXT, Align::Right);
    let tag_x = x + 14.0 + c.fonts.measure(FontId::Digits, net_label, 40.0) + 8.0;
    if s.wifi_uplink {
        let via = tr_args(s.lang, "network.via_mode", &[("mode", mode_name(s.lang, &s.uplink_mode))]);
        c.text(FontId::Sans, &via, tag_x, y + 26.0, 10.0, palette::MINT, Align::Left);
    } else if s.roaming {
        c.text(FontId::Sans, tr(s.lang, "network.roaming"), tag_x, y + 26.0, 10.0, palette::AMBER, Align::Left);
    }

    // Speeds.
    let y = 120.0;
    c.glass(x, y, w, 104.0, 18.0);
    c.text(FontId::Sans, tr(s.lang, "cover.down"), x + 14.0, y + 20.0, 12.0, palette::DIM, Align::Left);
    c.text(FontId::Sans, tr(s.lang, "cover.up"), x + w - 14.0, y + 20.0, 12.0, palette::DIM, Align::Right);
    let (dv, du) = speed(s.down_bps, s.speed_bytes);
    let adv = c.text(FontId::Digits, &dv, x + 14.0, y + 56.0, 34.0, palette::WHITE, Align::Left);
    c.text(FontId::Sans, du, x + 18.0 + adv, y + 56.0, 11.0, palette::DIM, Align::Left);
    let (uv, uu) = speed(s.up_bps, s.speed_bytes);
    let uw = c.fonts.measure(FontId::Sans, uu, 11.0);
    c.text(FontId::Sans, uu, x + w - 14.0, y + 56.0, 11.0, palette::DIM, Align::Right);
    c.text(FontId::Digits, &uv, x + w - 18.0 - uw, y + 56.0, 30.0, palette::WHITE, Align::Right);
    let top = s.down_hist.iter().chain(s.up_hist.iter()).cloned().fold(0.0, f32::max).max(1.0) * 1.15;
    c.sparkline(x + 12.0, y + 64.0, w - 24.0, 30.0, &s.up_hist, top, palette::ORANGE, false);
    c.sparkline(x + 12.0, y + 64.0, w - 24.0, 30.0, &s.down_hist, top, palette::SKY, true);

    // Data today / clients.
    let y = 232.0;
    let hw = (w - 8.0) / 2.0;
    c.glass(x, y, hw, 76.0, 18.0);
    c.text(FontId::Sans, tr(s.lang, "network.today_data"), x + 12.0, y + 20.0, 12.0, palette::DIM, Align::Left);
    let (tv, tu) = bytes(s.today_bytes);
    let a = c.text(FontId::Digits, &tv, x + 12.0, y + 50.0, 28.0, palette::WHITE, Align::Left);
    c.text(FontId::Sans, tu, x + 15.0 + a, y + 50.0, 11.0, palette::DIM, Align::Left);
    let (mv, mu) = bytes(s.month_bytes);
    let plan = match s.plan_bytes {
        Some(p) => {
            let (pv, pu) = bytes(p);
            tr_args(s.lang, "network.month_plan", &[("mv", &mv), ("mu", mu), ("pv", &pv), ("pu", pu)])
        }
        None => tr_args(s.lang, "network.month_unlim", &[("mv", &mv), ("mu", mu)]),
    };
    c.text(FontId::Sans, &plan, x + 12.0, y + 66.0, 10.0, palette::DIM, Align::Left);

    let x2 = x + hw + 8.0;
    c.glass(x2, y, hw, 76.0, 18.0);
    c.text(FontId::Sans, tr(s.lang, "network.connected"), x2 + 12.0, y + 20.0, 12.0, palette::DIM, Align::Left);
    let a = c.text(FontId::Digits, &s.clients.to_string(), x2 + 12.0, y + 50.0, 28.0, palette::WHITE, Align::Left);
    let dev_unit = tr(s.lang, "network.unit_devices");
    if !dev_unit.is_empty() {
        c.text(FontId::Sans, dev_unit, x2 + 15.0 + a, y + 50.0, 11.0, palette::DIM, Align::Left);
    }
    let band = if s.clients == 0 {
        tr(s.lang, "network.no_devices").to_string()
    } else {
        let b_str = if s.clients_band == "both" { tr(s.lang, "network.band_both") } else { &s.clients_band };
        tr_args(s.lang, "network.devices_band", &[("band", b_str)])
    };
    c.text(FontId::Sans, &band, x2 + 12.0, y + 66.0, 10.0, palette::DIM, Align::Left);

    // Battery.
    let y = 316.0;
    c.glass(x, y, w, 76.0, 18.0);
    c.text(FontId::Sans, tr(s.lang, "network.battery"), x + 14.0, y + 20.0, 12.0, palette::DIM, Align::Left);
    let a = c.text(FontId::Digits, &s.battery.to_string(), x + 14.0, y + 52.0, 32.0, palette::WHITE, Align::Left);
    c.text(FontId::Sans, "%", x + 17.0 + a, y + 52.0, 11.0, palette::DIM, Align::Left);
    let state = match s.battery_look() {
        crate::model::BatteryLook::Bypass => tr(s.lang, "network.bat_bypass"),
        crate::model::BatteryLook::Slow => tr(s.lang, "network.bat_slow"),
        crate::model::BatteryLook::Charging => tr(s.lang, "network.bat_charging"),
        crate::model::BatteryLook::Idle if s.powerbank => tr(s.lang, "network.bat_powerbank"),
        crate::model::BatteryLook::Idle => tr(s.lang, "network.bat_idle"),
    };
    c.text(FontId::Sans, state, x + 14.0, y + 68.0, 11.0, palette::DIM, Align::Left);
    if let Some(hrs) = s.battery_hours {
        let hrs_str = tr_args(s.lang, "network.bat_hours", &[("hrs", &format!("{hrs:.0}"))]);
        c.text(FontId::Sans, &hrs_str, x + w - 14.0, y + 20.0, 11.0, palette::DIM, Align::Right);
    }
    let col = if s.battery <= 15 { palette::RED } else if s.battery <= 30 { palette::AMBER } else { palette::GREEN };
    c.level_bar(x + 92.0, y + 38.0, w - 106.0, 12.0, s.battery as f32 / 100.0, col);

    // Remote link (new): how the phones reach this router.
    let y = 400.0;
    c.glass(x, y, w, 44.0, 16.0);
    let dot = if s.remote_mode.is_empty() { palette::FAINT } else { palette::GREEN };
    c.circle(x + 18.0, y + 22.0, 4.0, dot);
    c.text(FontId::Sans, tr(s.lang, "network.remote_title"), x + 30.0, y + 27.0, 13.0, palette::TEXT, Align::Left);
    let right = if s.paired_phones == 0 {
        tr(s.lang, "network.no_phones").to_string()
    } else {
        let status = match s.remote_mode.as_str() {
            "direct" => tr(s.lang, "remote.direct"),
            "relay" => tr(s.lang, "remote.relay"),
            "" => tr(s.lang, "remote.standby"),
            other => other,
        };
        tr_args(s.lang, "network.phones_status", &[("n", &s.paired_phones.to_string()), ("status", status)])
    };
    c.text(FontId::Sans, &right, x + w - 14.0, y + 27.0, 12.0, palette::DIM, Align::Right);

    c.page_dots(160.0, 462.0, pages, page);
    let _ = Rgba::rgb(0, 0, 0);
}

fn short_carrier(c: &str) -> &str {
    c.strip_prefix("中国").unwrap_or(c)
}
