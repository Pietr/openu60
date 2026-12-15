//! System tab: hardware telemetry, power management, USB mode, updates and maintenance.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::pages::Action;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{ConfirmReq, Detail, Intent};
use crate::ui::screens::{battery_state_text, titled_card, uptime_str, Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

/// One "label, value, bar" line inside the device card; returns the next y.
fn gauge(c: &mut Canvas, x: f32, w: f32, y: f32, label: &str, value: &str, frac: f32) -> f32 {
    c.text(FontId::Sans, label, x, y, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    c.text(FontId::Digits, value, x + w, y, type_scale::BODY, color::ON_SURFACE, Align::Right);
    components::progress(c, x, y + 6.0, w, 5.0, frac, theme::level_color(frac));
    y + 24.0
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Device card: CPU, RAM, Temperature. Tapping opens Processes & Sensors.
    let h = 114.0;
    let by = titled_card(c, x, y, w, h, tr(lang, "settings.device"));
    let mut gy = by + 12.0;
    gy = gauge(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, gy, "CPU", &format!("{:.0}%", s.cpu_pct), s.cpu_pct / 100.0);
    gy = gauge(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, gy, "RAM", &format!("{:.0}%", s.memory_pct), s.memory_pct / 100.0);
    let _ = gauge(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, gy, tr(lang, "md.temp"), &format!("{:.0} °C", s.temp_c), (s.temp_c / 80.0).clamp(0.0, 1.0));
    out.hit(Intent::Detail(Detail::Processes), [x, y, w, h]);
    y += h + space::X1;

    let proc_sub = if s.device_sys.loaded {
        format!("{} · {} {}", uptime_str(s.device_sys.uptime_secs), s.device_sys.top_procs.len(), tr(lang, "md.sys.procs_short"))
    } else {
        tr(lang, "md.sys.procs_note").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Cpu, color::TERTIARY)), tr(lang, "md.detail.processes"), &proc_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Processes), r);
    y += r[3] + space::X2;

    // Charging summary, opening the battery page.
    let title = format!("{} {}%", tr(lang, "md.battery"), s.battery);
    let r = components::list_row(c, x, y, w, Some((Icon::Bolt, color::WARNING)), &title, battery_state_text(lang, s), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Charging), r);
    y += r[3] + space::X2;

    // Power management switches.
    y = components::section_label(c, x, y + 10.0, tr(lang, "md.section.power")) + 4.0;
    let r = components::list_row(c, x, y, w, Some((Icon::Bolt, color::SUCCESS)), tr(lang, "md.sys.power_save"), tr(lang, "md.sys.power_save_note"), Trailing::Switch(s.device_sys.power_save));
    out.hit(Intent::Act(Action::PowerSaveToggle), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.sys.fast_boot"), tr(lang, "md.sys.fast_boot_note"), Trailing::Switch(s.device_sys.fast_boot));
    out.hit(Intent::Act(Action::FastBootToggle), r);
    y += r[3] + space::X1;

    let as_sub = if s.device_sys.auto_sleep_enabled && !s.device_sys.auto_sleep_timeout.is_empty() && s.device_sys.auto_sleep_timeout != "-1" {
        format!("{} min", s.device_sys.auto_sleep_timeout)
    } else {
        tr(lang, if s.device_sys.auto_sleep_enabled { "common.on" } else { "common.off" }).into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Power, color::ON_SURFACE_VARIANT)), tr(lang, "md.sys.auto_sleep"), &as_sub, Trailing::Switch(s.device_sys.auto_sleep_enabled));
    out.hit(Intent::Act(Action::AutoSleepToggle), r);
    y += r[3] + space::X1;

    if s.device_sys.auto_sleep_enabled {
        let presets = [("5", "5m"), ("15", "15m"), ("30", "30m"), ("60", "60m")];
        let cw = (w - space::X2 * 3.0) / 4.0;
        for (i, (val, lbl)) in presets.iter().enumerate() {
            let cx = x + i as f32 * (cw + space::X2);
            let r = components::chip(c, cx, y, cw, 28.0, lbl, s.device_sys.auto_sleep_timeout == *val);
            out.hit(Intent::Act(Action::AutoSleepTimeout((*val).into())), r);
        }
        y += 28.0 + space::X2;
    }

    // USB port mode.
    y = components::section_label(c, x, y + 10.0, tr(lang, "adv.usb_mode")) + 4.0;
    let usb = [("user", tr(lang, "usb.mode_user")), ("debug", tr(lang, "usb.mode_debug")), ("charging", tr(lang, "usb.mode_charging"))];
    let idx = usb.iter().position(|(m, _)| *m == s.usb_mode).unwrap_or(0);
    let short = ["USB", "ADB", tr(lang, "md.usb.charge_short")];
    let boxes = components::segmented(c, x, y, w, 34.0, &short, idx);
    for (i, b) in boxes.iter().enumerate() {
        out.hit(Intent::Act(Action::UsbMode(usb[i].0.to_string())), *b);
    }
    let cable_note = match s.usb_cable {
        Some(true) => format!("{} · USB-C ✓", usb[idx].1),
        _ => usb[idx].1.to_string(),
    };
    c.text(FontId::Sans, &cable_note, x + w / 2.0, y + 34.0 + 14.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
    y += 34.0 + 24.0;

    // Updates, Push test, Adblock rules & Stock UI.
    if s.update_info.supported != Some(false) && s.update_info.loaded {
        let upd_sub = if s.update_info.available {
            format!("v{} {}", s.update_info.latest_version, tr(lang, "md.upd.avail_short"))
        } else {
            format!("v{} (#{})", s.update_info.version, s.update_info.build)
        };
        let r = components::list_row(c, x, y, w, Some((Icon::Update, color::PRIMARY)), tr(lang, "md.detail.update"), &upd_sub, Trailing::Chevron);
        out.hit(Intent::Detail(Detail::Update), r);
        y += r[3] + space::X1;
    }

    let push_sub = if s.push_enabled {
        tr_args(lang, "settings.push_on", &[("n", &s.push_devices.to_string())])
    } else {
        tr(lang, "settings.push_off").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Messages, color::TERTIARY)), tr(lang, "md.sys.push_test"), &push_sub, Trailing::Chevron);
    out.hit(Intent::Act(Action::PushTest), r);
    y += r[3] + space::X1;

    let (n, unit) = if s.adblock.domains >= 1000 { (s.adblock.domains / 1000, "k") } else { (s.adblock.domains, "") };
    let rules = if s.adblock.domains > 0 {
        tr_args(lang, "adv.rules_count", &[("n", &format!("{n}{unit}"))])
    } else {
        tr(lang, "adv.rules_none").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::TERTIARY)), tr(lang, "adv.adblock_update"), &rules, Trailing::None);
    out.hit(Intent::Act(Action::AdblockUpdate), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::PRIMARY)), tr(lang, "adv.stock_ui"), tr(lang, "adv.stock_ui_note"), Trailing::None);
    out.hit(Intent::Act(Action::StockUi), r);
    y += r[3] + space::X1;

    // Advanced tools: AT Command Terminal & Scheduler.
    let at_sub = if s.at.port.is_empty() { tr(lang, "md.at.sub") } else { s.at.port.as_str() };
    let r = components::list_row(c, x, y, w, Some((Icon::Cpu, color::PRIMARY)), tr(lang, "md.detail.at"), at_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::AtTerminal), r);
    y += r[3] + space::X1;

    let sch_sub = format!("{} {}", s.scheduler.jobs.len(), tr(lang, "md.sched.jobs_short"));
    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::TERTIARY)), tr(lang, "md.detail.scheduler"), &sch_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Scheduler), r);
    y += r[3] + space::X2;

    // Power & Reset actions.
    let half = (w - space::X2) / 2.0;
    let r = components::button(c, x, y, half, 40.0, tr(lang, "adv.reboot"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::Reboot), r);
    let r = components::button(c, x + half + space::X2, y, half, 40.0, tr(lang, "adv.poweroff"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::Act(Action::PowerOff), r);
    y += 40.0 + space::X2;

    let r_fr = components::button(c, x, y, w, 34.0, tr(lang, "md.sys.factory_reset"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::AskConfirm(ConfirmReq {
        title_key: "md.sys.factory_reset",
        body_key: "md.confirm.factory_reset",
        action: Action::FactoryReset,
        danger: true,
    }), r_fr);
    y += 34.0 + space::X2;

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
