//! Wi-Fi tab: uplink, internet mode, Wi-Fi 7, guest network, hotspot credentials, clients and scan.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::model::Net;
use crate::pages::Action;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{titled_card, Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

/// Row height of one nearby network.
const NET_H: f32 = 48.0;

fn uplink_note(s: &crate::model::Status) -> String {
    if s.wifi_uplink {
        tr_args(s.lang, "wifi.connected_to", &[("ssid", &s.relay_ssid), ("band", &freq_band(s.relay_freq))])
    } else {
        tr_args(s.lang, "wifi.using_sim", &[("net", crate::pages::net_type_label(s))])
    }
}

/// "5 GHz" / "2.4 GHz", as the stock page shows.
fn freq_band(freq: u32) -> String {
    if freq >= 4900 {
        "5 GHz".into()
    } else if freq > 0 {
        "2.4 GHz".into()
    } else {
        String::new()
    }
}

fn wifi_bars_count(dbm: i32) -> u8 {
    if dbm >= -55 {
        4
    } else if dbm >= -67 {
        3
    } else if dbm >= -75 {
        2
    } else if dbm >= -85 {
        1
    } else {
        0
    }
}

fn draw_wifi_signal(c: &mut Canvas, x: f32, y: f32, bars: u8) {
    let active_col = if bars >= 3 { color::SUCCESS } else if bars == 2 { color::PRIMARY } else { color::WARNING };
    let mut pb_on = false;
    for i in 0..3u8 {
        let r = 3.2 + i as f32 * 3.2;
        let on = i < bars;
        if on { pb_on = true; }
        let col = if on { active_col } else { color::OUTLINE_VARIANT };
        let mut pb = tiny_skia::PathBuilder::new();
        for k in 0..=8 {
            let a = -std::f32::consts::FRAC_PI_4 * 3.0 + std::f32::consts::FRAC_PI_2 * k as f32 / 8.0;
            let (px, py) = (x + r * a.cos(), y + r * a.sin());
            if k == 0 { pb.move_to(px, py) } else { pb.line_to(px, py) }
        }
        if let Some(p) = pb.finish() {
            c.stroke_path(&p, col, 1.7);
        }
    }
    c.circle(x, y, 1.6, if pb_on { active_col } else { color::OUTLINE_VARIANT });
}

fn net_row(c: &mut Canvas, ctx: &Ctx, out: &mut Out, y: f32, n: &Net) -> f32 {
    let (lang, x, w) = (ctx.s.lang, ctx.x, ctx.w);
    components::card(c, x, y, w, NET_H);
    let bars = wifi_bars_count(n.signal);
    draw_wifi_signal(c, x + 22.0, y + 30.0, bars);
    let current = ctx.s.wifi_uplink && n.ssid == ctx.s.relay_ssid;
    let tint = if current { color::PRIMARY } else { color::ON_SURFACE };
    let name = components::ellipsize(c, FontId::Sans, &n.ssid, type_scale::TITLE, (w - 150.0).max(40.0));
    c.text(FontId::Sans, &name, x + 40.0, y + 22.0, type_scale::TITLE, tint, Align::Left);
    let sec = if n.secure { tr(lang, "wifi.sec_enc") } else { tr(lang, "wifi.sec_open") };
    let sig_str = if n.signal < 0 { format!("{} dBm · ", n.signal) } else { String::new() };
    let sub = format!("{} · {sig_str}{}", freq_band(n.freq), sec.trim_start_matches(" · "));
    let sub_fit = components::ellipsize(c, FontId::Sans, &sub, type_scale::LABEL, (w - 150.0).max(40.0));
    c.text(FontId::Sans, &sub_fit, x + 40.0, y + 38.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let known = n.ssid == ctx.s.relay_last_ssid || !n.secure;
    let right = if current {
        tr(lang, "wifi.state_connected")
    } else if known {
        tr(lang, "wifi.state_connect")
    } else {
        tr(lang, "wifi.state_need_pass")
    };
    c.text(FontId::Sans, right, x + w - 14.0, y + NET_H / 2.0 + 4.0, type_scale::LABEL, if current { color::SUCCESS } else { color::ON_SURFACE_VARIANT }, Align::Right);
    if !current {
        let act = if known { Action::RelayJoin(n.ssid.clone(), true) } else { Action::RelayJoinPrompt(n.ssid.clone()) };
        out.hit(Intent::Act(act), [x, y, w, NET_H]);
    }
    y + NET_H + space::X1
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Uplink status hero.
    let hero = if s.wifi_uplink { 104.0 } else { 76.0 };
    components::hero_card(c, x, y, w, hero);
    let head = if s.wifi_uplink { tr(lang, "wifi.title") } else { tr(lang, "wifi.mode.hotspot") };
    c.text(FontId::Sans, head, x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let note_str = uplink_note(s);
    let note = components::ellipsize(c, FontId::Sans, &note_str, type_scale::LABEL, (w - 84.0).max(40.0));
    c.text(FontId::Sans, &note, x + 14.0, y + 44.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    // Uplink strength bars.
    let bars = if s.wifi_uplink { wifi_bars_count(s.wifi_uplink_signal) } else { s.bars };
    let mut bx = x + w - 14.0 - (4 * 9 - 2) as f32;
    for i in 0..4u8 {
        let h = 6.0 + 4.0 * i as f32;
        let on = i < bars;
        c.rrect(bx, y + 48.0 - h, 5.0, h, 1.5, if on { color::PRIMARY } else { color::SURFACE_HIGH });
        bx += 9.0;
    }
    if s.wifi_uplink {
        let r = components::button(c, x + 14.0, y + 60.0, w - 28.0, 32.0, tr(lang, "md.wifi.disconnect"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::Act(Action::RelayDisconnect), r);
    }
    y += hero + space::X2;

    // Internet mode.
    y = components::section_label(c, x, y + 10.0, tr(lang, "wifi.title")) + 4.0;
    let labels = [tr(lang, "wifi.mode.hotspot"), tr(lang, "wifi.mode.repeater"), tr(lang, "wifi.mode.client")];
    let idx = super::network::MODES.iter().position(|m| *m == s.uplink_mode).unwrap_or(0);
    let boxes = components::segmented(c, x, y, w, 34.0, &labels, idx);
    for (i, b) in boxes.iter().enumerate() {
        out.hit(Intent::Act(Action::SetMode(super::network::MODES[i].to_string())), *b);
    }
    y += 34.0 + space::X2;

    // Wi-Fi 7 & Guest network toggles.
    let w7_sub = format!(
        "2.4 GHz CH{} ({}) · 5 GHz CH{} ({})",
        if s.wifi_ext.ch_2g.is_empty() { "—" } else { s.wifi_ext.ch_2g.as_str() },
        if s.wifi_ext.bw_2g.is_empty() { "20M" } else { s.wifi_ext.bw_2g.as_str() },
        if s.wifi_ext.ch_5g.is_empty() { "—" } else { s.wifi_ext.ch_5g.as_str() },
        if s.wifi_ext.bw_5g.is_empty() { "160M" } else { s.wifi_ext.bw_5g.as_str() },
    );
    let r = components::list_row(c, x, y, w, Some((Icon::Wifi, color::PRIMARY)), "Wi-Fi 7 (802.11be)", &w7_sub, Trailing::Switch(s.wifi_ext.wifi7_enabled));
    out.hit(Intent::Act(Action::Wifi7Toggle), r);
    y += r[3] + space::X1;

    let guest_sub = if s.wifi_ext.guest_on && s.wifi_ext.guest_remaining_secs > 0 {
        let mins = (s.wifi_ext.guest_remaining_secs + 59) / 60;
        format!("{} · {mins}m", if s.wifi_ext.guest_ssid.is_empty() { tr(lang, "common.on") } else { s.wifi_ext.guest_ssid.as_str() })
    } else if s.wifi_ext.guest_ssid.is_empty() {
        tr(lang, if s.wifi_ext.guest_on { "common.on" } else { "common.off" }).into()
    } else {
        s.wifi_ext.guest_ssid.clone()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Users, color::TERTIARY)), tr(lang, "md.wifi.guest_title"), &guest_sub, Trailing::Switch(s.wifi_ext.guest_on));
    out.hit(Intent::Act(Action::WifiGuestToggle), r);
    y += r[3] + space::X1;

    let cfg_sub = if !s.wifi_ext.wifi_on {
        tr(lang, "common.off").into()
    } else {
        format!(
            "TX {}%/{}% · {} / {}",
            s.wifi_ext.tx_2g,
            s.wifi_ext.tx_5g,
            if s.wifi_ext.radio2_off { "2.4 GHz off" } else { "2.4 GHz" },
            if s.wifi_ext.radio5_off { "5 GHz off" } else { "5 GHz" },
        )
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.detail.wifi_cfg"), &cfg_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::WifiSettings), r);
    y += r[3] + space::X2;

    // Own hotspot card + QR pairing link.
    let cred = tr_args(lang, "pair.wifi_label", &[("ssid", &s.hotspot_ssid)]);
    let body = titled_card(c, x, y, w, 92.0, &cred);
    let enc = if s.hotspot_enc == "psk2" { "WPA2" } else { s.hotspot_enc.as_str() };
    c.text(FontId::Sans, &format!("{} · {}", s.hotspot_key, enc), x + theme::CARD_PAD, body + 14.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let r_qr = components::button(c, x + theme::CARD_PAD, body + 24.0, w - 2.0 * theme::CARD_PAD, 28.0, tr(lang, "md.wifi.show_qr"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Detail(Detail::Pair), r_qr);
    y += 92.0 + space::X2;

    // Connected devices row.
    let count = s.clients.to_string();
    let cl_sub = format!("2.4 GHz: {} · 5 GHz: {}", s.wifi_ext.clients_2g, s.wifi_ext.clients_5g);
    let r = components::list_row(c, x, y, w, Some((Icon::Users, color::PRIMARY)), tr(lang, "network.connected"), &cl_sub, Trailing::Badge(&count));
    out.hit(Intent::Detail(Detail::Clients), r);
    y += r[3] + space::X2;

    // Nearby networks.
    y = components::section_label(c, x, y + 10.0, tr(lang, "wifi.nearby")) + 4.0;
    if s.scan.is_empty() {
        let hint = if s.scanning { tr(lang, "wifi.scanning_hint") } else { tr(lang, "wifi.scan_prompt") };
        c.text(FontId::Sans, hint, x + w / 2.0, y + 20.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
        y += 34.0;
    } else {
        for n in &s.scan {
            y = net_row(c, ctx, &mut out, y, n);
        }
    }
    y += space::X1;

    // Rescan button.
    let label = if s.scanning { tr(lang, "wifi.scanning") } else { tr(lang, "wifi.scan") };
    let r = components::button(c, x, y + 2.0, w, 38.0, label, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    if !s.scanning {
        out.hit(Intent::Act(Action::RelayScan), r);
    }
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}
