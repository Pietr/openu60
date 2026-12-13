//! System tab: what the hardware is doing, the USB port, and the maintenance actions.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::pages::Action;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{titled_card, Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

/// One "label, value, bar" line inside the device card; returns the next y.
fn gauge(c: &mut Canvas, x: f32, w: f32, y: f32, label: &str, value: &str, frac: f32) -> f32 {
    c.text(FontId::Sans, label, x, y, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Sans, value, x + w, y, type_scale::BODY, color::ON_SURFACE, Align::Right);
    components::progress(c, x, y + 6.0, w, 5.0, frac, theme::level_color(frac));
    y + 24.0
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Device card: the three numbers the stock panel shows, with bars for a quick read.
    let h = 122.0;
    let by = titled_card(c, x, y, w, h, tr(lang, "settings.device"));
    let mut gy = by + 14.0;
    gy = gauge(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, gy, "CPU", &format!("{:.0}%", s.cpu_pct), s.cpu_pct / 100.0);
    gy = gauge(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, gy, "RAM", &format!("{:.0}%", s.memory_pct), s.memory_pct / 100.0);
    let _ = gauge(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, gy, tr(lang, "adv.sys_line1"), &format!("{:.0} °C", s.temp_c), (s.temp_c / 80.0).clamp(0.0, 1.0));
    y += h + space::X2;

    // Charging summary, opening the battery page.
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
    y += r[3] + space::X3;

    // USB port mode: three choices, exactly the ones the agent accepts.
    y = components::section_label(c, x, y + 12.0, tr(lang, "adv.usb_mode")) + 4.0;
    let usb = [("user", tr(lang, "usb.mode_user")), ("debug", tr(lang, "usb.mode_debug")), ("charging", tr(lang, "usb.mode_charging"))];
    let idx = usb.iter().position(|(m, _)| *m == s.usb_mode).unwrap_or(0);
    // The stock names are long, so the segments carry the short forms and the full name sits
    // underneath the control.
    let short = ["USB", "ADB", "USB"];
    let boxes = components::segmented(c, x, y, w, 34.0, &short, idx);
    for (i, b) in boxes.iter().enumerate() {
        out.hit(Intent::Act(Action::UsbMode(usb[i].0.to_string())), *b);
    }
    c.text(FontId::Sans, usb[idx].1, x + w / 2.0, y + 34.0 + 14.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
    y += 34.0 + 24.0;

    // Ad filtering: the update is the only maintenance action that belongs here.
    let (n, unit) = if s.adblock.domains >= 1000 { (s.adblock.domains / 1000, "k") } else { (s.adblock.domains, "") };
    let rules = if s.adblock.domains > 0 {
        tr_args(lang, "adv.rules_count", &[("n", &format!("{n}{unit}"))])
    } else {
        tr(lang, "adv.rules_none").to_string()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::TERTIARY)), tr(lang, "adv.adblock_update"), &rules, Trailing::None);
    out.hit(Intent::Act(Action::AdblockUpdate), r);
    y += r[3] + space::X2;

    // Stock UI hand-off.
    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::PRIMARY)), tr(lang, "adv.stock_ui"), tr(lang, "adv.stock_ui_note"), Trailing::None);
    out.hit(Intent::Act(Action::StockUi), r);
    y += r[3] + space::X3;

    // Power actions, as two buttons so neither is a single mis-tap away from a switch row.
    let half = (w - space::X2) / 2.0;
    let r = components::button(c, x, y, half, 40.0, tr(lang, "adv.reboot"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::Reboot), r);
    let r = components::button(c, x + half + space::X2, y, half, 40.0, tr(lang, "adv.poweroff"), color::ERROR.alpha(0.22), color::ERROR);
    out.hit(Intent::Act(Action::PowerOff), r);
    y += 40.0 + space::X3;

    // Version line, opening the about page.
    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::ON_SURFACE_VARIANT)), tr(lang, "md.detail.about"), env!("CARGO_PKG_VERSION"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::About), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Fonts;
    use crate::model::Status;
    use crate::settings::Settings;

    fn fonts() -> Fonts {
        let f = include_bytes!("../../../assets/latin-ext-fallback.ttf");
        Fonts::load(f, f).expect("fallback font")
    }

    #[test]
    fn usb_index_maps_known_modes() {
        let modes = ["user", "debug", "charging"];
        for (i, m) in modes.iter().enumerate() {
            let mut s = Status::mock();
            s.usb_mode = (*m).into();
            let fonts = fonts();
            let mut c = Canvas::new(&fonts);
            let set = Settings::default();
            let ctx = Ctx::new(&s, &set, s.lang, theme::content_top());
            let out = draw(&mut c, &ctx);
            let hit = out.hits.iter().find(|(i, _)| matches!(i, Intent::Act(Action::UsbMode(_))));
            assert!(hit.is_some(), "no USB hit for {m} at {i}");
        }
    }

    #[test]
    fn power_buttons_never_overlap() {
        let fonts = fonts();
        let s = Status::mock();
        let mut c = Canvas::new(&fonts);
        let set = Settings::default();
        let ctx = Ctx::new(&s, &set, s.lang, theme::content_top());
        let out = draw(&mut c, &ctx);
        let a = out.hits.iter().find(|(i, _)| matches!(i, Intent::Act(Action::Reboot))).unwrap().1;
        let b = out.hits.iter().find(|(i, _)| matches!(i, Intent::Act(Action::PowerOff))).unwrap().1;
        assert!(a[0] + a[2] <= b[0], "reboot and power off overlap: {a:?} {b:?}");
    }
}
