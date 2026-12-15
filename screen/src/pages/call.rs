//! Full-screen call card shown over everything while the router's line rings or talks.
//! Answering happens on the phone (that is where the audio is); here you can only decline.

use super::{Action, Hits};
use crate::gfx::{palette, Align, Canvas, FontId, Rgba};
use crate::i18n::{tr, tr_args, Lang};
use crate::model::{Call, CallState};

pub fn draw(c: &mut Canvas, call: &Call, lang: Lang) -> Hits {
    c.rect(0.0, 0.0, 320.0, 480.0, Rgba(4, 6, 12, 236));
    let pulse = (call.since.elapsed().as_millis() % 1600) as f32 / 1600.0;
    let is_incoming = call.state == CallState::Incoming;
    let is_active = call.state == CallState::Active;
    let cy_avatar = if is_active { 104.0 } else { 170.0 };
    if is_incoming {
        for k in 0..3 {
            let t = (pulse + k as f32 / 3.0) % 1.0;
            c.circle(160.0, cy_avatar, 44.0 + 50.0 * t, palette::GREEN.alpha(0.25 * (1.0 - t)));
        }
    }
    c.circle(160.0, cy_avatar, if is_active { 34.0 } else { 44.0 }, if is_incoming { palette::GREEN } else { palette::BLUE });
    let badge = if is_incoming { tr(lang, "call.incoming_badge") } else { tr(lang, "call.active_badge") };
    c.text(FontId::Sans, badge, 160.0, cy_avatar + 7.0, 18.0, palette::WHITE, Align::Center);
    let number = if call.number.is_empty() {
        tr(lang, "call.unknown_number").to_string()
    } else {
        call.number.clone()
    };
    let num_y = if is_active { 174.0 } else { 268.0 };
    c.text(FontId::Digits, &number, 160.0, num_y, if is_active { 24.0 } else { 30.0 }, palette::WHITE, Align::Center);
    let sub = match call.state {
        CallState::Incoming => tr(lang, "call.sub_incoming").to_string(),
        CallState::Outgoing => tr(lang, "call.sub_outgoing").to_string(),
        CallState::Active => {
            let s = call.since.elapsed().as_secs();
            tr_args(lang, "call.sub_active", &[("time", &format!("{:02}:{:02}", s / 60, s % 60))])
        }
    };
    c.text(FontId::Sans, &sub, 160.0, num_y + 26.0, 13.0, palette::DIM, Align::Center);
    let mut hits = Hits::new();
    if is_incoming {
        c.circle(96.0, 388.0, 32.0, palette::GREEN);
        c.text(FontId::Sans, tr(lang, "md.call.answer"), 96.0, 394.0, 14.0, palette::WHITE, Align::Center);
        hits.push((Action::CallAnswer, [56.0, 348.0, 80.0, 80.0]));

        c.circle(224.0, 388.0, 32.0, palette::RED);
        c.text(FontId::Sans, tr(lang, "call.decline"), 224.0, 394.0, 14.0, palette::WHITE, Align::Center);
        hits.push((Action::Hangup, [184.0, 348.0, 80.0, 80.0]));
    } else if is_active {
        let keys = [['1', '2', '3'], ['4', '5', '6'], ['7', '8', '9'], ['*', '0', '#']];
        let kw = 76.0;
        let kh = 32.0;
        let gap = 8.0;
        let x0 = (320.0 - (3.0 * kw + 2.0 * gap)) / 2.0;
        let y0 = 218.0;
        for (r, row) in keys.iter().enumerate() {
            for (col, ch) in row.iter().enumerate() {
                let kx = x0 + col as f32 * (kw + gap);
                let ky = y0 + r as f32 * (kh + gap);
                c.rrect(kx, ky, kw, kh, 10.0, Rgba(42, 48, 66, 230));
                c.text(FontId::Digits, &ch.to_string(), kx + kw / 2.0, ky + 22.0, 16.0, palette::WHITE, Align::Center);
                hits.push((Action::CallDtmf(*ch), [kx, ky, kw, kh]));
            }
        }
        c.circle(96.0, 416.0, 28.0, Rgba(56, 62, 82, 240));
        c.text(FontId::Sans, tr(lang, "md.call.mute"), 96.0, 421.0, 12.0, palette::WHITE, Align::Center);
        hits.push((Action::CallMuteToggle, [60.0, 380.0, 72.0, 72.0]));

        c.circle(224.0, 416.0, 28.0, palette::RED);
        c.text(FontId::Sans, tr(lang, "call.hangup"), 224.0, 421.0, 13.0, palette::WHITE, Align::Center);
        hits.push((Action::Hangup, [188.0, 380.0, 72.0, 72.0]));
    } else {
        c.circle(160.0, 388.0, 32.0, palette::RED);
        c.text(FontId::Sans, tr(lang, "call.hangup"), 160.0, 394.0, 15.0, palette::WHITE, Align::Center);
        hits.push((Action::Hangup, [120.0, 348.0, 80.0, 80.0]));
    }
    hits
}
