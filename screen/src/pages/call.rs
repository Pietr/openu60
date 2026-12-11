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
    if is_incoming {
        for k in 0..3 {
            let t = (pulse + k as f32 / 3.0) % 1.0;
            c.circle(160.0, 170.0, 44.0 + 50.0 * t, palette::GREEN.alpha(0.25 * (1.0 - t)));
        }
    }
    c.circle(160.0, 170.0, 44.0, if is_incoming { palette::GREEN } else { palette::BLUE });
    let badge = if is_incoming { tr(lang, "call.incoming_badge") } else { tr(lang, "call.active_badge") };
    c.text(FontId::Sans, badge, 160.0, 178.0, 20.0, palette::WHITE, Align::Center);
    let number = if call.number.is_empty() {
        tr(lang, "call.unknown_number").to_string()
    } else {
        call.number.clone()
    };
    c.text(FontId::Digits, &number, 160.0, 268.0, 30.0, palette::WHITE, Align::Center);
    let sub = match call.state {
        CallState::Incoming => tr(lang, "call.sub_incoming").to_string(),
        CallState::Outgoing => tr(lang, "call.sub_outgoing").to_string(),
        CallState::Active => {
            let s = call.since.elapsed().as_secs();
            tr_args(lang, "call.sub_active", &[("time", &format!("{:02}:{:02}", s / 60, s % 60))])
        }
    };
    c.text(FontId::Sans, &sub, 160.0, 296.0, 13.0, palette::DIM, Align::Center);
    let mut hits = Hits::new();
    let label = if is_incoming { tr(lang, "call.decline") } else { tr(lang, "call.hangup") };
    c.circle(160.0, 388.0, 32.0, palette::RED);
    c.text(FontId::Sans, label, 160.0, 394.0, 15.0, palette::WHITE, Align::Center);
    hits.push((Action::Hangup, [120.0, 348.0, 80.0, 80.0]));
    hits
}
