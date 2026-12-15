//! Communication & clients detail pages: SMS inbox, SMS threads, Wi-Fi clients and QR pairing.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::pages::sms::{self, thread_key, threads};
use crate::pages::Action;
use crate::t9::T9Field;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{ConfirmReq, Detail, Intent};
use crate::ui::screens::{titled_card, Ctx, Out};
use crate::ui::theme::{self, color, shape, space, type_scale};

fn escape_wifi(v: &str) -> String {
    v.chars().flat_map(|c| if "\\;,:\"".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

pub fn clients(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    let gw = (w - space::X2) / 2.0;
    components::stat_tile(c, x, y, gw, 58.0, "2.4 GHz", &s.wifi_ext.clients_2g.to_string(), &s.wifi_ext.ch_2g, color::PRIMARY);
    components::stat_tile(c, x + gw + space::X2, y, gw, 58.0, "5 GHz", &s.wifi_ext.clients_5g.to_string(), &s.wifi_ext.ch_5g, color::TERTIARY);
    y += 58.0 + space::X2;

    if s.clients_list.is_empty() {
        let msg = if s.clients_loaded { tr(lang, "network.no_devices") } else { tr(lang, "md.loading") };
        c.text(FontId::Sans, msg, x + w / 2.0, y + 32.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 54.0;
    } else {
        for cl in &s.clients_list {
            let name = if cl.name.is_empty() { tr(lang, "common.unknown") } else { cl.name.as_str() };
            let sub = format!("{} · {}", cl.ip, cl.mac);
            let r = components::list_row(c, x, y, w, Some((Icon::Users, color::PRIMARY)), name, &sub, Trailing::None);
            y += r[3] + space::X1;
        }
    }
    y += space::X1;
    let r = components::button(c, x, y, w, 38.0, tr(lang, "md.refresh"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::RefreshClients), r);
    y += 38.0 + space::X4;

    out.height = y - ctx.y0;
    out
}

pub fn sms_list(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // SMS Forwarding & MMS shortcuts.
    let half = (w - space::X2) / 2.0;
    let fwd_lbl = format!("{} ({})", tr(lang, "md.detail.sms_fwd"), tr(lang, if s.sms_fwd.enabled { "common.on" } else { "common.off" }));
    let r_fwd = components::button(c, x, y, half, 34.0, &fwd_lbl, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Detail(Detail::SmsForward), r_fwd);
    let mms_lbl = if s.mms.is_empty() { tr(lang, "md.detail.mms").into() } else { format!("{} ({})", tr(lang, "md.detail.mms"), s.mms.len()) };
    let r_mms = components::button(c, x + half + space::X2, y, half, 34.0, &mms_lbl, color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Detail(Detail::Mms), r_mms);
    y += 34.0 + space::X2;

    // Quick Compose SMS card (using T9).
    y = components::section_label(c, x, y + 2.0, tr(lang, "md.sms.compose")) + 4.0;
    let to_lbl = if s.draft.sms_to.is_empty() { tr(lang, "md.t9.tap_enter") } else { s.draft.sms_to.as_str() };
    let r_to = components::list_row(c, x, y, w, Some((Icon::Phone, color::PRIMARY)), tr(lang, "md.sms.to"), to_lbl, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::SmsComposeTo)), r_to);
    y += r_to[3] + space::X1;

    let body_lbl = if s.draft.sms_body.is_empty() { tr(lang, "md.t9.tap_enter") } else { s.draft.sms_body.as_str() };
    let r_body = components::list_row(c, x, y, w, Some((Icon::Messages, color::PRIMARY)), tr(lang, "md.sms.body"), body_lbl, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::SmsComposeBody)), r_body);
    y += r_body[3] + space::X1;

    let send_lbl = if s.draft.sms_sending { tr(lang, "md.loading") } else { tr(lang, "md.sms.send") };
    let r_send = components::button(c, x, y, w, 34.0, send_lbl, color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    if !s.draft.sms_sending {
        out.hit(Intent::Act(Action::SmsSendDraft), r_send);
    }
    y += 34.0 + space::X2;

    if s.sms.is_empty() {
        let msg = if s.sms_loaded { tr(lang, "sms.empty") } else { tr(lang, "sms.loading") };
        c.text(FontId::Sans, msg, x + w / 2.0, y + 32.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 60.0;
        out.height = y - ctx.y0;
        return out;
    }

    for th in threads(s) {
        let unread_ids: Vec<i64> = th.msgs.iter().filter(|m| m.unread).map(|m| m.id).collect();
        let last = th.msgs.last();
        let preview = last.map(|m| m.text.replace('\n', " ")).unwrap_or_default();
        let badge = th.unread.to_string();
        let trail = if th.unread > 0 { Trailing::Badge(&badge) } else { Trailing::Chevron };
        let tint = if th.unread > 0 { color::PRIMARY } else { color::ON_SURFACE_VARIANT };
        let r = components::list_row(c, x, y, w, Some((Icon::Messages, tint)), th.number, &preview, trail);
        out.hit(Intent::OpenSmsThread(th.key, unread_ids), r);
        y += r[3] + space::X1;
    }
    y += space::X3;

    out.height = y - ctx.y0;
    out
}

pub fn sms_thread(c: &mut Canvas, ctx: &Ctx, key: u64) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    let msgs: Vec<&crate::model::Sms> = s.sms.iter().filter(|m| thread_key(&m.number) == key).collect();
    if msgs.is_empty() {
        c.text(FontId::Sans, tr(lang, "sms.empty"), x + w / 2.0, y + 40.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        out.height = 80.0;
        return out;
    }

    let sender = &msgs[0].number;
    let all_ids: Vec<i64> = msgs.iter().map(|m| m.id).collect();
    // Header card with sender, reply and delete button.
    components::card(c, x, y, w, 78.0);
    let num_fit = components::ellipsize(c, FontId::Digits, sender, type_scale::TITLE, w - 24.0);
    c.text(FontId::Digits, &num_fit, x + 12.0, y + 25.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let half = (w - 24.0 - space::X2) / 2.0;
    let r_rep = components::button(c, x + 12.0, y + 38.0, half, 30.0, tr(lang, "md.sms.reply"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::SmsPrepareReply(sender.clone())), r_rep);
    let r_del = components::button(c, x + 12.0 + half + space::X2, y + 38.0, half, 30.0, tr(lang, "md.sms.delete"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.sms.delete", body_key: "md.confirm.sms_delete", action: Action::SmsDelete(all_ids), danger: true }), r_del);
    y += 78.0 + space::X2;

    // Show messages oldest-first so reading flows downward.
    for m in msgs.iter().rev() {
        let lines = sms::wrap(&c.fonts, &m.text, type_scale::BODY, w - 44.0);
        let bh = 28.0 + lines.len().max(1) as f32 * 16.0;
        let bw = (w - 24.0).min(w);
        let bx = if m.incoming { x } else { x + w - bw };
        let fill = if m.incoming { color::SURFACE_CONTAINER } else { color::PRIMARY_CONTAINER };
        let fg = if m.incoming { color::ON_SURFACE } else { color::ON_PRIMARY_CONTAINER };
        c.rrect(bx, y, bw, bh, shape::LARGE, fill);
        for (i, line) in lines.iter().enumerate() {
            c.text(FontId::Sans, line, bx + 12.0, y + 20.0 + i as f32 * 16.0, type_scale::BODY, fg, Align::Left);
        }
        c.text(FontId::Digits, &m.time, bx + bw - 10.0, y + bh - 6.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Right);
        y += bh + space::X2;
    }
    y += space::X2;

    out.height = y - ctx.y0;
    out
}

pub fn pair(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    if s.hotspot_ssid.is_empty() {
        components::card(c, x, y, w, 120.0);
        c.text(FontId::Sans, tr(lang, "pair.loading_wifi"), x + w / 2.0, y + 64.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 120.0 + space::X2;
    } else {
        let kind = if s.hotspot_enc.contains("sae") { "SAE" } else if s.hotspot_enc == "none" { "nopass" } else { "WPA" };
        let payload = format!("WIFI:T:{kind};S:{};P:{};;", escape_wifi(&s.hotspot_ssid), escape_wifi(&s.hotspot_key));
        components::hero_card(c, x, y, w, 250.0);
        let qsize = components::qr_code(c, x + w / 2.0, y + 14.0, 176.0, &payload);
        let lbl = tr_args(lang, "pair.wifi_label", &[("ssid", &s.hotspot_ssid)]);
        let lbl_fit = components::ellipsize(c, FontId::Sans, &lbl, type_scale::TITLE, w - 24.0);
        c.text(FontId::Sans, &lbl_fit, x + w / 2.0, y + 24.0 + qsize + 12.0, type_scale::TITLE, color::ON_SURFACE, Align::Center);
        let key_fit = components::ellipsize(c, FontId::Digits, &s.hotspot_key, type_scale::LABEL, w - 24.0);
        c.text(FontId::Digits, &key_fit, x + w / 2.0, y + 24.0 + qsize + 30.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
        y += 250.0 + space::X2;
    }

    let mode = if s.remote_mode.is_empty() {
        tr(lang, "pair.remote_standby").to_string()
    } else {
        let label = match s.remote_mode.as_str() {
            "direct" => tr(lang, "remote.direct"),
            "relay" => tr(lang, "remote.relay"),
            other => other,
        };
        tr_args(lang, "pair.remote_active", &[("mode", label)])
    };
    let count = s.paired_phones.to_string();
    let r = components::list_row(c, x, y, w, Some((Icon::Phone, color::PRIMARY)), tr(lang, "pair.paired_devices"), &mode, Trailing::Badge(&count));
    y += r[3] + space::X4;

    let _ = &mut out;
    out.height = y - ctx.y0;
    out
}

fn chip_row(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, items: &[(&str, &str)], active: usize, mut on_pick: impl FnMut(usize, [f32; 4])) -> f32 {
    c.text(FontId::Sans, label, x, y + 10.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let cy = y + 15.0;
    let cw = (w - space::X1 * (items.len().saturating_sub(1) as f32)) / items.len().max(1) as f32;
    for (i, (_, lbl)) in items.iter().enumerate() {
        let cx = x + i as f32 * (cw + space::X1);
        let r = components::chip(c, cx, cy, cw, 26.0, lbl, i == active);
        on_pick(i, r);
    }
    cy + 26.0 + space::X2
}

#[allow(clippy::too_many_arguments)]
fn band_card(
    c: &mut Canvas,
    ctx: &Ctx,
    out: &mut Out,
    y: f32,
    is_5g: bool,
    title: &str,
    actual_ch: &str,
    actual_bw: &str,
    cfg_ch: &str,
    ht: &str,
    tx: &str,
    enc: &str,
    hidden: bool,
) -> f32 {
    let (lang, x, w) = (ctx.lang, ctx.x, ctx.w);
    let card_h = 250.0;
    let head = if actual_ch.is_empty() {
        title.to_string()
    } else if actual_bw.is_empty() {
        format!("{title} · CH {actual_ch}")
    } else {
        format!("{title} · CH {actual_ch} ({actual_bw})")
    };
    let by = titled_card(c, x, y, w, card_h, &head);
    let inner_x = x + theme::CARD_PAD;
    let inner_w = w - 2.0 * theme::CARD_PAD;
    let mut cy = by + 6.0;

    // TX Power
    let tx_items = [("25", "25%"), ("50", "50%"), ("75", "75%"), ("100", "100%")];
    let tx_idx = tx_items.iter().position(|(v, _)| *v == tx).unwrap_or(3);
    cy = chip_row(c, inner_x, cy, inner_w, tr(lang, "md.wifi.tx"), &tx_items, tx_idx, |i, r| {
        out.hit(Intent::Act(Action::WifiTxPower(is_5g, tx_items[i].0.into())), r);
    });

    // Channel Width
    let w_items: Vec<(&str, &str)> = if is_5g {
        vec![("auto", "Auto"), ("40", "40M"), ("80", "80M"), ("160", "160M")]
    } else {
        vec![("auto", "Auto"), ("20", "20M"), ("40", "40M")]
    };
    let w_idx = w_items.iter().position(|(k, _)| {
        if *k == "auto" { ht.is_empty() || ht.eq_ignore_ascii_case("auto") } else { ht.ends_with(k) }
    }).unwrap_or(0);
    cy = chip_row(c, inner_x, cy, inner_w, tr(lang, "md.wifi.bw"), &w_items, w_idx, |i, r| {
        out.hit(Intent::Act(Action::WifiWidth(is_5g, w_items[i].0.into())), r);
    });

    // Encryption
    let enc_items = [("psk2+ccmp", "WPA2"), ("sae-mixed", "WPA2/3"), ("sae", "WPA3")];
    let enc_idx = enc_items.iter().position(|(k, _)| *k == enc).unwrap_or(usize::MAX);
    cy = chip_row(c, inner_x, cy, inner_w, tr(lang, "md.wifi.enc"), &enc_items, enc_idx, |i, r| {
        out.hit(Intent::Act(Action::WifiEnc(is_5g, enc_items[i].0.into())), r);
    });

    // Channel picker subpage link
    let ch_val = if cfg_ch.is_empty() || cfg_ch == "auto" {
        if actual_ch.is_empty() { "Auto".into() } else { format!("Auto (CH {actual_ch})") }
    } else {
        format!("CH {cfg_ch}")
    };
    c.text(FontId::Sans, tr(lang, "md.wifi.ch"), inner_x, cy + 16.0, type_scale::BODY, color::ON_SURFACE, Align::Left);
    c.text(FontId::Sans, &ch_val, inner_x + inner_w - 18.0, cy + 16.0, type_scale::BODY, color::PRIMARY, Align::Right);
    components::draw_icon(c, inner_x + inner_w - 6.0, cy + 12.0, 14.0, Icon::Chevron, color::ON_SURFACE_VARIANT);
    out.hit(Intent::Detail(Detail::WifiChannels(is_5g)), [inner_x, cy - 2.0, inner_w, 28.0]);
    cy += 32.0;

    // Hide SSID inline toggle row inside card
    c.text(FontId::Sans, tr(lang, "md.wifi.hidden"), inner_x, cy + 16.0, type_scale::BODY, color::ON_SURFACE, Align::Left);
    components::switch(c, inner_x + inner_w - 44.0, cy, hidden);
    out.hit(Intent::Act(Action::WifiHiddenToggle(is_5g)), [inner_x, cy - 2.0, inner_w, 28.0]);

    y + card_h + space::X2
}

pub fn wifi_settings(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let we = &s.wifi_ext;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Master Wi-Fi switch (turning off asks for confirmation so you don't drop phone access by accident).
    let master_intent = if we.wifi_on {
        Intent::AskConfirm(ConfirmReq { title_key: "md.wifi.master", body_key: "md.confirm.wifi_off", action: Action::WifiMasterToggle, danger: true })
    } else {
        Intent::Act(Action::WifiMasterToggle)
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Wifi, if we.wifi_on { color::PRIMARY } else { color::ERROR })), tr(lang, "md.wifi.master"), tr(lang, "md.wifi.master_note"), Trailing::Switch(we.wifi_on));
    out.hit(master_intent, r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Wifi, color::TERTIARY)), "Wi-Fi 7 (802.11be)", tr(lang, "md.wifi.wifi7_note"), Trailing::Switch(we.wifi7_enabled));
    out.hit(Intent::Act(Action::Wifi7Toggle), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::ON_SURFACE_VARIANT)), tr(lang, "md.wifi.show_keys"), "", Trailing::Switch(s.wifi_show_keys));
    out.hit(Intent::Act(Action::WifiToggleShowKeys), r);
    y += r[3] + space::X1;

    // Individual 2.4G / 5G radio switches & SSID/Password rows (T9).
    let mask_or_show = |k: &str| {
        if k.is_empty() { "—".to_string() } else if s.wifi_show_keys { k.to_string() } else { "••••••••".to_string() }
    };

    let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::PRIMARY)), "Radio 2.4 GHz", &we.ch_2g, Trailing::Switch(!we.radio2_off));
    out.hit(Intent::Act(Action::WifiRadioToggle(false)), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, None, tr(lang, "md.wifi.ssid_2g"), &s.hotspot_ssid, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::WifiSsid2g)), r);
    y += r[3] + space::X1;
    let r = components::list_row(c, x, y, w, None, tr(lang, "md.wifi.pass_2g"), &mask_or_show(&s.hotspot_key), Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::WifiKey2g)), r);
    y += r[3] + space::X2;

    if we.wifi_on && !we.radio2_off {
        y = band_card(c, ctx, &mut out, y, false, "2.4 GHz", &we.ch_2g, &we.bw_2g, &we.cfg_ch_2g, &we.ht_2g, &we.tx_2g, &we.enc_2g, we.hidden_2g);
    }

    let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::TERTIARY)), "Radio 5 GHz", &we.ch_5g, Trailing::Switch(!we.radio5_off));
    out.hit(Intent::Act(Action::WifiRadioToggle(true)), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, None, tr(lang, "md.wifi.ssid_5g"), &we.ssid_5g, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::WifiSsid5g)), r);
    y += r[3] + space::X1;
    let r = components::list_row(c, x, y, w, None, tr(lang, "md.wifi.pass_5g"), &mask_or_show(&we.key_5g), Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::WifiKey5g)), r);
    y += r[3] + space::X2;

    if we.wifi_on && !we.radio5_off {
        y = band_card(c, ctx, &mut out, y, true, "5 GHz", &we.ch_5g, &we.bw_5g, &we.cfg_ch_5g, &we.ht_5g, &we.tx_5g, &we.enc_5g, we.hidden_5g);
    }

    // Guest Wi-Fi advanced options.
    y = components::section_label(c, x, y + 8.0, tr(lang, "md.wifi.guest_title")) + 4.0;
    let r = components::list_row(c, x, y, w, Some((Icon::Users, color::TERTIARY)), tr(lang, "md.wifi.guest_title"), &we.guest_ssid, Trailing::Switch(we.guest_on));
    out.hit(Intent::Act(Action::WifiGuestToggle), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, None, tr(lang, "md.wifi.guest_ssid"), &we.guest_ssid, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::WifiGuestSsid)), r);
    y += r[3] + space::X1;
    let r = components::list_row(c, x, y, w, None, tr(lang, "md.wifi.guest_pass"), &mask_or_show(&we.guest_key), Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::WifiGuestKey)), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::WARNING)), tr(lang, "md.wifi.guest_isolate"), tr(lang, "md.wifi.guest_isolate_note"), Trailing::Switch(we.guest_isolate));
    out.hit(Intent::Act(Action::WifiGuestIsolateToggle), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::ON_SURFACE_VARIANT)), tr(lang, "md.wifi.hidden"), "", Trailing::Switch(we.guest_hidden));
    out.hit(Intent::Act(Action::WifiGuestHiddenToggle), r);
    y += r[3] + space::X1;

    let dur_items = [("0", "∞"), ("30", "30m"), ("60", "1h"), ("120", "2h"), ("240", "4h"), ("480", "8h")];
    let dur_idx = dur_items.iter().position(|(k, _)| *k == we.guest_active_time).unwrap_or(0);
    let dur_lbl = if we.guest_remaining_secs > 0 {
        format!("{} ({}m)", tr(lang, "md.wifi.guest_dur"), (we.guest_remaining_secs + 59) / 60)
    } else {
        tr(lang, "md.wifi.guest_dur").into()
    };
    let card_y = y;
    components::card(c, x, card_y, w, 58.0);
    let _ = chip_row(c, x + theme::CARD_PAD, card_y + 6.0, w - 2.0 * theme::CARD_PAD, &dur_lbl, &dur_items, dur_idx, |i, r| {
        out.hit(Intent::Act(Action::WifiGuestDuration(dur_items[i].0.into())), r);
    });
    y = card_y + 58.0 + space::X4;

    out.height = y - ctx.y0;
    out
}

fn channel_grid(c: &mut Canvas, x: f32, y: f32, w: f32, out: &mut Out, is_5g: bool, active: &str, channels: &[&str]) -> f32 {
    let cols = 4;
    let cw = (w - space::X2 * (cols as f32 - 1.0)) / cols as f32;
    let ch = 34.0;
    for (i, code) in channels.iter().enumerate() {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        let cx = x + col * (cw + space::X2);
        let cy = y + row * (ch + space::X2);
        let r = components::chip(c, cx, cy, cw, ch, code, active == *code);
        out.hit(Intent::Act(Action::WifiChannel(is_5g, (*code).into())), r);
    }
    let rows = (channels.len() + cols - 1) / cols;
    y + rows as f32 * (ch + space::X2)
}

pub fn wifi_channels(c: &mut Canvas, ctx: &Ctx, is_5g: bool) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let we = &s.wifi_ext;
    let mut out = Out::new();
    let mut y = ctx.y0;

    let (cfg_ch, actual_ch, actual_bw) = if is_5g {
        (we.cfg_ch_5g.as_str(), we.ch_5g.as_str(), we.bw_5g.as_str())
    } else {
        (we.cfg_ch_2g.as_str(), we.ch_2g.as_str(), we.bw_2g.as_str())
    };
    let is_auto = cfg_ch.is_empty() || cfg_ch == "auto";

    // Summary hero card.
    components::hero_card(c, x, y, w, 68.0);
    let cur_lbl = if is_auto { "Auto".to_string() } else { format!("CH {cfg_ch}") };
    c.text(FontId::Sans, tr(lang, "md.wifi.ch_cur"), x + 14.0, y + 24.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Digits, &cur_lbl, x + 14.0, y + 48.0, type_scale::HEADLINE, color::PRIMARY, Align::Left);
    if !actual_ch.is_empty() {
        let act = if actual_bw.is_empty() { format!("CH {actual_ch}") } else { format!("CH {actual_ch} · {actual_bw}") };
        c.text(FontId::Digits, &act, x + w - 14.0, y + 46.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Right);
    }
    y += 68.0 + space::X2;

    // Auto button.
    let r_auto = components::chip(c, x, y, w, 34.0, tr(lang, "md.wifi.ch_auto"), is_auto);
    out.hit(Intent::Act(Action::WifiChannel(is_5g, "auto".into())), r_auto);
    y += 34.0 + space::X2;

    if is_5g {
        y = components::section_label(c, x, y + 8.0, "UNII-1 (36–48)") + 4.0;
        y = channel_grid(c, x, y, w, &mut out, true, cfg_ch, &["36", "40", "44", "48"]);
        y = components::section_label(c, x, y + 8.0, "DFS · UNII-2 (52–140)") + 4.0;
        y = channel_grid(c, x, y, w, &mut out, true, cfg_ch, &[
            "52", "56", "60", "64",
            "100", "104", "108", "112",
            "116", "120", "124", "128",
            "132", "136", "140",
        ]);
        y = components::section_label(c, x, y + 8.0, "UNII-3 (149–165)") + 4.0;
        y = channel_grid(c, x, y, w, &mut out, true, cfg_ch, &["149", "153", "157", "161", "165"]);
    } else {
        y = components::section_label(c, x, y + 8.0, "2.4 GHz (1–13)") + 4.0;
        y = channel_grid(c, x, y, w, &mut out, false, cfg_ch, &[
            "1", "2", "3", "4",
            "5", "6", "7", "8",
            "9", "10", "11", "12",
            "13",
        ]);
    }
    y += space::X3;

    out.height = y - ctx.y0;
    out
}
