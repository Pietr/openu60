//! Shown for a while after a USB cable goes in, like the stock screen: pick what the port does.

use super::{button, Action, Hits};
use crate::gfx::{palette, Align, Canvas, FontId, Rgba};
use crate::i18n::tr;
use crate::model::Status;

/// How long the prompt stays up without a tap.
pub const PROMPT_FOR: std::time::Duration = std::time::Duration::from_secs(30);

pub fn draw(c: &mut Canvas, s: &Status) -> Hits {
    let mut hits = Hits::new();
    c.rect(0.0, 0.0, 320.0, 480.0, Rgba(4, 6, 12, 200));
    let (x, w) = (18.0, 284.0);
    let (y, h) = (70.0, 352.0);
    c.rrect(x, y, w, h, 22.0, Rgba(24, 30, 46, 250));
    c.text(FontId::Sans, tr(s.lang, "usb.prompt_title"), 160.0, y + 36.0, 17.0, palette::WHITE, Align::Center);
    c.text(FontId::Sans, tr(s.lang, "usb.prompt_sub"), 160.0, y + 58.0, 11.0, palette::DIM, Align::Center);
    let options: [(&str, &str, Action); 4] = [
        (tr(s.lang, "usb.mode_user"), "user", Action::UsbMode("user".into())),
        (tr(s.lang, "usb.mode_debug"), "debug", Action::UsbMode("debug".into())),
        (tr(s.lang, "usb.mode_charging"), "charging", Action::UsbMode("charging".into())),
        (tr(s.lang, "usb.powerbank"), "", Action::PowerbankToggle),
    ];
    for (i, (label, mode, action)) in options.into_iter().enumerate() {
        let by = y + 76.0 + i as f32 * 56.0;
        let current = (!mode.is_empty() && s.usb_mode == mode) || (mode.is_empty() && s.powerbank);
        let fill = if current { Rgba(70, 150, 255, 110) } else { Rgba(255, 255, 255, 26) };
        let r = button(c, x + 16.0, by, w - 32.0, 46.0, label, fill);
        if current {
            let tag = if mode.is_empty() { tr(s.lang, "common.on") } else { tr(s.lang, "common.active") };
            c.text(FontId::Sans, tag, x + w - 28.0, by + 28.0, 10.0, palette::SKY, Align::Right);
        }
        hits.push((action, r));
    }
    hits.push((Action::UsbPromptClose, button(c, x + 16.0, y + h - 54.0, w - 32.0, 40.0, tr(s.lang, "usb.keep_btn"), Rgba(255, 255, 255, 14))));
    hits
}
