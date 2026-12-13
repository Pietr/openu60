//! Wi-Fi tab: the current uplink, the internet mode switch and the nearby networks.
//!
//! Joining a network reuses the stock page's semantics: only saved or open networks are
//! joinable from the panel, the rest point at the Web Admin password flow.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::model::Net;
use crate::pages::Action;
use crate::ui::components;
use crate::ui::navigation::Intent;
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

fn net_row(c: &mut Canvas, ctx: &Ctx, out: &mut Out, y: f32, n: &Net) -> f32 {
    let (lang, x, w) = (ctx.s.lang, ctx.x, ctx.w);
    components::card(c, x, y, w, NET_H);
    let current = ctx.s.wifi_uplink && n.ssid == ctx.s.relay_ssid;
    let (name, tint) = (n.ssid.as_str(), if current { color::PRIMARY } else { color::ON_SURFACE });
    let mut trimmed = name.to_string();
    while c.fonts.measure(FontId::Sans, &trimmed, type_scale::TITLE) > w - 130.0 && trimmed.chars().count() > 4 {
        trimmed.pop();
        trimmed.pop();
        trimmed.push('…');
    }
    c.text(FontId::Sans, &trimmed, x + 44.0, y + 22.0, type_scale::TITLE, tint, Align::Left);
    let sec = if n.secure { tr(lang, "wifi.sec_enc") } else { tr(lang, "wifi.sec_open") };
    c.text(FontId::Sans, &format!("{} · {}", freq_band(n.freq), sec.trim()), x + 44.0, y + 38.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let known = n.ssid == ctx.s.relay_last_ssid || !n.secure;
    let right = if current {
        tr(lang, "wifi.state_connected")
    } else if known {
        tr(lang, "wifi.state_connect")
    } else {
        tr(lang, "wifi.state_need_pass")
    };
    c.text(FontId::Sans, right, x + w - theme::MARGIN - 20.0, y + NET_H / 2.0 + 4.0, type_scale::LABEL, if current { color::SUCCESS } else { color::ON_SURFACE_VARIANT }, Align::Right);
    if !current {
        out.hit(Intent::Act(Action::RelayJoin(n.ssid.clone(), known)), [x, y, w, NET_H]);
    }
    y + NET_H + space::X1
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Uplink status hero.
    let hero = 84.0;
    components::hero_card(c, x, y, w, hero);
    let head = if s.wifi_uplink { tr(lang, "wifi.title") } else { tr(lang, "wifi.mode.hotspot") };
    c.text(FontId::Sans, &head, x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    c.text(FontId::Sans, &uplink_note(s), x + 14.0, y + 44.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    // Uplink strength from either source.
    let bars = if s.wifi_uplink { wifi_bars_count(s.wifi_uplink_signal) } else { s.bars };
    let mut bx = x + w - 14.0 - (4 * 9 - 2) as f32;
    for i in 0..4u8 {
        let h = 6.0 + 4.0 * i as f32;
        let on = i < bars;
        c.rrect(bx, y + 52.0 - h, 5.0, h, 1.5, if on { color::PRIMARY } else { color::SURFACE_HIGH });
        bx += 9.0;
    }
    y += hero + space::X3;

    // Internet mode, same three actions as the stock page.
    y = components::section_label(c, x, y + 16.0, tr(lang, "wifi.pick_network").is_empty().then(|| tr(lang, "wifi.title")).unwrap_or(tr(lang, "wifi.title"))) + 6.0;
    let labels = [tr(lang, "wifi.mode.hotspot"), tr(lang, "wifi.mode.repeater"), tr(lang, "wifi.mode.client")];
    let idx = super::network::MODES.iter().position(|m| *m == s.uplink_mode).unwrap_or(0);
    let boxes = components::segmented(c, x, y, w, 36.0, &labels, idx);
    for (i, b) in boxes.iter().enumerate() {
        out.hit(Intent::Act(Action::SetMode(super::network::MODES[i].to_string())), *b);
    }
    y += 36.0 + space::X3;

    // Own hotspot credentials, useful right before pairing a phone.
    let cred = tr_args(lang, "pair.wifi_label", &[("ssid", &s.hotspot_ssid)]);
    let body = titled_card(c, x, y, w, 84.0, &cred);
    c.text(FontId::Sans, &format!("{} · {} · {}", s.hotspot_key, if s.hotspot_enc == "psk2" { "WPA2" } else { s.hotspot_enc.as_str() }, freq_band(0)), x + theme::CARD_PAD, body + 18.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Sans, tr(lang, "wifi.footer_hint"), x + theme::CARD_PAD, body + 38.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
    y += 84.0 + space::X3;

    // Nearby networks.
    y = components::section_label(c, x, y + 12.0, tr(lang, "wifi.nearby")) + 4.0;
    if s.scan.is_empty() {
        let hint = if s.scanning { tr(lang, "wifi.scanning_hint") } else { tr(lang, "wifi.scan_prompt") };
        c.text(FontId::Sans, hint, x + w / 2.0, y + 24.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
        y += 40.0;
    } else {
        for n in &s.scan {
            y = net_row(c, ctx, &mut out, y, n);
        }
    }
    y += space::X1;

    // Rescan button.
    let label = if s.scanning { tr(lang, "wifi.scanning") } else { tr(lang, "wifi.scan") };
    let r = components::button(c, x, y + 4.0, w, 40.0, label, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    if !s.scanning {
        out.hit(Intent::Act(Action::RelayScan), r);
    }
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}
