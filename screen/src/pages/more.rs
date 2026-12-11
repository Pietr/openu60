//! Settings: a tile grid like the reference design, with sub-pages for appearance, display,
//! screen lock and advanced options.

use super::{back_header, button, chevron, header, tile, Action, Hits, Sub};
use crate::gfx::{hgradient, palette, rounded_rect, Align, Canvas, FontId, Rgba};
use crate::i18n::{tr, tr_args, Lang};
use crate::model::{weekday_name, Status};
use crate::settings::{Settings, TIMEOUTS};

fn theme_name(lang: Lang, key: &str) -> &'static str {
    match key {
        "earth" => tr(lang, "theme.earth"),
        "space" => tr(lang, "theme.space"),
        "aurora" => tr(lang, "theme.aurora"),
        "custom" => tr(lang, "theme.custom"),
        _ => tr(lang, "theme.earth"),
    }
}

fn timeout_label(lang: Lang, t: u32) -> String {
    if t < 60 {
        tr_args(lang, "display.sec", &[("n", &t.to_string())])
    } else {
        tr_args(lang, "display.min", &[("n", &(t / 60).to_string())])
    }
}

pub fn draw(c: &mut Canvas, s: &Status, set: &Settings, sub: Option<Sub>, page: usize, pages: usize) -> Hits {
    super::status_bar(c, s, true);
    let hits = match sub {
        None => home(c, s, set),
        Some(Sub::Appearance) => appearance(c, s.lang, set),
        Some(Sub::Display) => display(c, s.lang, set),
        Some(Sub::Advanced) => advanced(c, s),
        Some(Sub::Time) => time(c, s),
        Some(Sub::Usb) => usb(c, s),
        Some(Sub::Language) => super::language::draw_settings(c, s),
        Some(Sub::Sms(_)) => home(c, s, set),
    };
    if sub.is_none() {
        c.page_dots(160.0, 466.0, pages, page);
    }
    hits
}

fn home(c: &mut Canvas, s: &Status, set: &Settings) -> Hits {
    let lang = s.lang;
    header(c, tr(lang, "settings.title"));
    let mut hits = Hits::new();
    let (x, w) = (14.0, 292.0);
    let half = (w - 8.0) / 2.0;
    let x2 = x + half + 8.0;

    // Appearance row with a tiny preview.
    let y = 80.0;
    c.glass(x, y, w, 54.0, 16.0);
    c.rrect(x + 12.0, y + 8.0, 26.0, 38.0, 6.0, Rgba(30, 60, 120, 255));
    c.rrect(x + 42.0, y + 8.0, 26.0, 38.0, 6.0, Rgba(20, 40, 80, 255));
    c.text(FontId::Digits, &format!("{:02}:{:02}", s.hour, s.minute), x + 25.0, y + 26.0, 9.0, palette::WHITE, Align::Center);
    c.text(FontId::Sans, tr(lang, "settings.appearance"), x + 80.0, y + 24.0, 14.0, palette::TEXT, Align::Left);
    let wake = if set.wake_cover { tr(lang, "settings.wake_cover_short") } else { tr(lang, "settings.wake_last_short") };
    let app_note = tr_args(lang, "settings.appearance_note", &[("theme", theme_name(lang, &set.theme)), ("wake", wake)]);
    c.text(FontId::Sans, &app_note, x + 80.0, y + 41.0, 10.0, palette::DIM, Align::Left);
    chevron(c, x + w - 18.0, y + 27.0);
    hits.push((Action::Open(Sub::Appearance), [x, y, w, 54.0]));

    let row = |i: f32| 140.0 + i * 47.0;
    let pct = (set.brightness as u32 * 100 / 255).max(1);
    let disp_note = format!("{pct}% · {}", timeout_label(lang, set.timeout_secs));
    hits.push((Action::Open(Sub::Display), tile(c, x, row(0.0), half, 42.0, (tr(lang, "settings.display_icon"), palette::AMBER), tr(lang, "settings.display"), &disp_note, None)));
    let ad = if s.adblock.enabled {
        if s.adblock.paused_until > 0 { tr(lang, "settings.adblock_paused") } else { tr(lang, "settings.adblock_on") }
    } else {
        tr(lang, "settings.adblock_off")
    };
    hits.push((Action::AdblockToggle, tile(c, x2, row(0.0), half, 42.0, ("", palette::GREEN), tr(lang, "settings.adblock"), ad, Some(s.adblock.enabled))));
    hits.push((Action::ToggleWakeCover, tile(c, x, row(1.0), half, 42.0, ("", palette::BLUE), tr(lang, "settings.wake_cover"), "", Some(set.wake_cover))));
    hits.push((Action::ToggleBatteryPct, tile(c, x2, row(1.0), half, 42.0, ("", palette::BLUE), tr(lang, "settings.battery_pct"), "", Some(set.battery_pct))));
    hits.push((Action::PowerbankToggle, tile(c, x, row(2.0), half, 42.0, ("", palette::BLUE), tr(lang, "settings.powerbank"), "", Some(s.powerbank))));
    let unit = if set.speed_bytes { "MB/s" } else { "Mbps" };
    let r = tile(c, x2, row(2.0), half, 42.0, ("", palette::BLUE), tr(lang, "settings.speed_unit"), "", None);
    c.text(FontId::Sans, unit, x2 + half - 12.0, row(2.0) + 26.0, 12.0, palette::SKY, Align::Right);
    hits.push((Action::ToggleSpeedUnit, r));

    // Language selector row with vector globe icon.
    let r = tile(c, x, row(3.0), w, 42.0, (" ", palette::SKY), tr(lang, "settings.language"), "EN / PL / 中文", None);
    super::language::draw_globe(c, x + 25.0, row(3.0) + 21.0, 8.0, palette::WHITE);
    c.text(FontId::Sans, lang.native_name(), x + w - 28.0, row(3.0) + 26.0, 12.0, palette::SKY, Align::Right);
    chevron(c, x + w - 16.0, row(3.0) + 21.0);
    hits.push((Action::Open(Sub::Language), r));

    let r = tile(c, x, row(4.0), w, 42.0, ("", palette::BLUE), tr(lang, "settings.advanced"), "", None);
    chevron(c, x + w - 16.0, row(4.0) + 21.0);
    hits.push((Action::Open(Sub::Advanced), r));
    let push = if s.push_enabled {
        tr_args(lang, "settings.push_on", &[("n", &s.push_devices.to_string())])
    } else {
        tr(lang, "settings.push_off").into()
    };
    tile(c, x, row(5.0), w, 42.0, (tr(lang, "settings.push_icon"), palette::PURPLE), tr(lang, "settings.push"), &push, None);

    // Device line.
    let y = 422.0;
    c.glass(x, y, w, 30.0, 13.0);
    c.text(FontId::Sans, tr(lang, "settings.device"), x + 12.0, y + 20.0, 11.0, palette::TEXT, Align::Left);
    let info = tr_args(lang, "settings.device_info", &[
        ("cpu", &format!("{:.0}", s.cpu_pct)),
        ("temp", &format!("{:.0}", s.temp_c)),
        ("mem", &format!("{:.0}", s.memory_pct)),
    ]);
    c.text(FontId::Sans, &info, x + w - 12.0, y + 20.0, 10.0, palette::DIM, Align::Right);
    hits
}

fn appearance(c: &mut Canvas, lang: Lang, set: &Settings) -> Hits {
    let mut hits = Hits::new();
    back_header(c, tr(lang, "settings.appearance"), &mut hits);
    let (x, w) = (14.0, 292.0);
    let tw = (w - 16.0) / 3.0;
    let swatches: [(&str, [Rgba; 2]); 3] = [
        ("earth", [Rgba::rgb(8, 16, 40), Rgba::rgb(60, 140, 255)]),
        ("space", [Rgba::rgb(6, 6, 16), Rgba::rgb(90, 50, 140)]),
        ("aurora", [Rgba::rgb(4, 14, 24), Rgba::rgb(40, 220, 150)]),
    ];
    for (i, (key, cols)) in swatches.iter().enumerate() {
        let tx = x + i as f32 * (tw + 8.0);
        let y = 84.0;
        let sel = set.theme == *key;
        c.fill_path_shader(&rounded_rect(tx, y, tw, 150.0, 14.0), crate::gfx::vgradient(y, y + 150.0, &[(0.0, cols[0]), (0.6, cols[0]), (1.0, cols[1])]));
        if sel {
            c.stroke_path(&rounded_rect(tx + 1.0, y + 1.0, tw - 2.0, 148.0, 14.0), palette::SKY, 2.5);
        }
        c.text(FontId::Sans, theme_name(lang, key), tx + tw / 2.0, y + 172.0, 13.0, if sel { palette::SKY } else { palette::TEXT }, Align::Center);
        hits.push((Action::Theme(key.to_string()), [tx, y, tw, 180.0]));
    }
    let y = 280.0;
    let custom = std::path::Path::new(&format!("{}/wallpaper.png", crate::settings::HOME)).exists();
    let note = if custom { tr(lang, "appearance.custom_set") } else { tr(lang, "appearance.custom_none") };
    let r = tile(c, x, y, w, 56.0, ("", palette::PURPLE), tr(lang, "appearance.custom_wp"), note, None);
    if custom {
        if set.theme == "custom" {
            c.text(FontId::Sans, tr(lang, "common.active"), x + w - 14.0, y + 33.0, 11.0, palette::SKY, Align::Right);
        }
        hits.push((Action::Theme("custom".into()), r));
    }
    hits.push((Action::ToggleWakeCover, tile(c, x, 344.0, w, 56.0, ("", palette::BLUE), tr(lang, "settings.wake_cover"), tr(lang, "settings.wake_cover_note"), Some(set.wake_cover))));
    hits
}

fn display(c: &mut Canvas, lang: Lang, set: &Settings) -> Hits {
    let mut hits = Hits::new();
    back_header(c, tr(lang, "settings.display"), &mut hits);
    let (x, w) = (14.0, 292.0);
    let y = 84.0;
    c.glass(x, y, w, 86.0, 18.0);
    c.text(FontId::Sans, tr(lang, "display.brightness"), x + 14.0, y + 24.0, 13.0, palette::TEXT, Align::Left);
    c.text(FontId::Digits, &format!("{}%", (set.brightness as u32 * 100 / 255).max(1)), x + w - 14.0, y + 24.0, 15.0, palette::TEXT, Align::Right);
    let (bx, by, bw) = (x + 60.0, y + 46.0, w - 120.0);
    c.rrect(bx, by, bw, 22.0, 11.0, Rgba(255, 255, 255, 30));
    let frac = set.brightness as f32 / 255.0;
    c.fill_path_shader(&rounded_rect(bx, by, (bw * frac).max(22.0), 22.0, 11.0), hgradient(bx, bx + bw, &[(0.0, palette::AMBER), (1.0, Rgba::rgb(255, 230, 120))]));
    hits.push((Action::Brightness(-25), button(c, x + 12.0, y + 40.0, 40.0, 34.0, "-", Rgba(255, 255, 255, 28))));
    hits.push((Action::Brightness(25), button(c, x + w - 52.0, y + 40.0, 40.0, 34.0, "+", Rgba(255, 255, 255, 28))));

    let y = 180.0;
    c.glass(x, y, w, 84.0, 18.0);
    c.text(FontId::Sans, tr(lang, "display.auto_sleep"), x + 14.0, y + 24.0, 13.0, palette::TEXT, Align::Left);
    let tw = (w - 28.0 - 18.0) / 4.0;
    for (i, t) in TIMEOUTS.iter().enumerate() {
        let tx = x + 14.0 + i as f32 * (tw + 6.0);
        let fill = if *t == set.timeout_secs { palette::BLUE } else { Rgba(255, 255, 255, 24) };
        hits.push((Action::Timeout(*t), button(c, tx, y + 40.0, tw, 32.0, &timeout_label(lang, *t), fill)));
    }
    hits.push((Action::ToggleBatteryPct, tile(c, x, 274.0, w, 52.0, ("", palette::BLUE), tr(lang, "settings.battery_pct"), tr(lang, "settings.battery_pct_note"), Some(set.battery_pct))));
    let r = tile(c, x, 334.0, w, 52.0, ("", palette::BLUE), tr(lang, "settings.speed_unit"), tr(lang, "settings.speed_unit_note"), None);
    c.text(FontId::Sans, if set.speed_bytes { "MB/s" } else { "Mbps" }, x + w - 14.0, 365.0, 13.0, palette::SKY, Align::Right);
    hits.push((Action::ToggleSpeedUnit, r));
    hits
}

fn advanced(c: &mut Canvas, s: &Status) -> Hits {
    let lang = s.lang;
    let mut hits = Hits::new();
    back_header(c, tr(lang, "settings.advanced"), &mut hits);
    let (x, w) = (14.0, 292.0);
    let r = tile(c, x, 84.0, w, 56.0, ("", palette::PURPLE), tr(lang, "adv.time"), &format!("{} · {}", crate::clock_label(s.clock.offset_min), source_label(lang, &s.clock.source)), None);
    chevron(c, x + w - 16.0, 112.0);
    hits.push((Action::Open(Sub::Time), r));
    hits.push((Action::StockUi, tile(c, x, 146.0, w, 54.0, ("", palette::BLUE), tr(lang, "adv.stock_ui"), tr(lang, "adv.stock_ui_note"), None)));
    let r = tile(c, x, 206.0, w, 54.0, ("", palette::AMBER), tr(lang, "adv.usb_mode"), usb_label(lang, &s.usb_mode), None);
    chevron(c, x + w - 16.0, 233.0);
    hits.push((Action::Open(Sub::Usb), r));
    let div = if lang == Lang::ZhCn { 10_000.0 } else { 1_000.0 };
    let rules = if s.adblock.domains > 0 {
        tr_args(lang, "adv.rules_count", &[("n", &format!("{:.1}", s.adblock.domains as f32 / div))])
    } else {
        tr(lang, "adv.rules_none").to_string()
    };
    hits.push((Action::AdblockUpdate, tile(c, x, 266.0, w, 54.0, ("", palette::GREEN), tr(lang, "adv.adblock_update"), &rules, None)));
    let half = (w - 8.0) / 2.0;
    hits.push((Action::Reboot, button(c, x, 328.0, half, 42.0, tr(lang, "adv.reboot"), Rgba(255, 190, 70, 80))));
    hits.push((Action::PowerOff, button(c, x + half + 8.0, 328.0, half, 42.0, tr(lang, "adv.poweroff"), Rgba(255, 95, 90, 80))));
    c.glass(x, 378.0, w, 76.0, 16.0);
    let lines = [
        tr_args(lang, "adv.sys_line1", &[
            ("cpu", &format!("{:.0}", s.cpu_pct)),
            ("temp", &format!("{:.0}", s.temp_c)),
            ("mem", &format!("{:.0}", s.memory_pct)),
        ]),
        tr_args(lang, "adv.sys_line2", &[
            ("bat", &s.battery.to_string()),
            ("watts", &format!("{:.1}", s.battery_watts)),
        ]),
        tr_args(lang, "adv.sys_line3", &[("ver", env!("CARGO_PKG_VERSION"))]),
    ];
    for (i, l) in lines.iter().enumerate() {
        c.text(FontId::Sans, l, x + 14.0, 398.0 + i as f32 * 21.0, 11.0, palette::DIM, Align::Left);
    }
    hits
}

fn usb_label(lang: Lang, mode: &str) -> &'static str {
    match mode {
        "debug" => tr(lang, "usb.mode_debug"),
        "charging" => tr(lang, "usb.mode_charging"),
        "user" => tr(lang, "usb.mode_user"),
        _ => tr(lang, "common.unknown"),
    }
}

/// USB mode: what the USB-C port does when a cable to a computer or phone is plugged in.
fn usb(c: &mut Canvas, s: &Status) -> Hits {
    let lang = s.lang;
    let mut hits = Hits::new();
    back_header(c, tr(lang, "adv.usb_mode"), &mut hits);
    let (x, w) = (14.0, 292.0);
    let options: [(&str, &str, &str); 3] = [
        ("user", tr(lang, "usb.mode_user"), tr(lang, "usb.mode_user_note")),
        ("debug", tr(lang, "usb.mode_debug"), tr(lang, "usb.mode_debug_note")),
        ("charging", tr(lang, "usb.mode_charging"), tr(lang, "usb.mode_charging_note")),
    ];
    for (i, (mode, title, note)) in options.iter().enumerate() {
        let y = 84.0 + i as f32 * 66.0;
        let r = tile(c, x, y, w, 58.0, ("", palette::BLUE), title, note, None);
        if s.usb_mode == *mode {
            c.stroke_path(&rounded_rect(x + 1.0, y + 1.0, w - 2.0, 56.0, 16.0), palette::SKY, 2.0);
            c.text(FontId::Sans, tr(lang, "common.active"), x + w - 14.0, y + 34.0, 11.0, palette::SKY, Align::Right);
        }
        hits.push((Action::UsbMode(mode.to_string()), r));
    }
    c.glass(x, 290.0, w, 70.0, 16.0);
    c.text(FontId::Sans, tr(lang, "usb.footer_1"), x + 14.0, 314.0, 11.0, palette::DIM, Align::Left);
    c.text(FontId::Sans, tr(lang, "usb.footer_2"), x + 14.0, 336.0, 11.0, palette::DIM, Align::Left);
    hits
}

fn source_label(lang: Lang, source: &str) -> &'static str {
    match source {
        "network" => tr(lang, "time.src_network"),
        "phone" => tr(lang, "time.src_phone"),
        "manual" => tr(lang, "time.src_manual"),
        _ => tr(lang, "time.src_unknown"),
    }
}

fn ago(lang: Lang, t: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let d = now.saturating_sub(t);
    if d < 120 {
        tr(lang, "ago.just_now").into()
    } else if d < 3600 {
        tr_args(lang, "ago.mins", &[("n", &(d / 60).to_string())])
    } else if d < 86_400 {
        tr_args(lang, "ago.hours", &[("n", &(d / 3600).to_string())])
    } else {
        tr_args(lang, "ago.days", &[("n", &(d / 86_400).to_string())])
    }
}

fn time(c: &mut Canvas, s: &Status) -> Hits {
    let lang = s.lang;
    let mut hits = Hits::new();
    back_header(c, tr(lang, "time.title"), &mut hits);
    let (x, w) = (14.0, 292.0);
    let k = &s.clock;

    // Current time as the router shows it.
    let y = 84.0;
    c.glass(x, y, w, 92.0, 18.0);
    c.text(FontId::Digits, &format!("{:02}:{:02}", s.hour, s.minute), x + 16.0, y + 52.0, 40.0, palette::WHITE, Align::Left);
    let date = tr_args(lang, "time.date_fmt", &[
        ("month", &s.month.to_string()),
        ("day", &s.day.to_string()),
        ("weekday", weekday_name(lang, s.weekday)),
    ]);
    c.text(FontId::Sans, &date, x + w - 14.0, y + 34.0, 12.0, palette::TEXT, Align::Right);
    c.text(FontId::Sans, &crate::clock_label(k.offset_min), x + w - 14.0, y + 54.0, 12.0, palette::SKY, Align::Right);
    let note = if k.manual && !k.zone.starts_with("UTC") { k.zone.clone() } else { source_label(lang, &k.source).to_string() };
    c.text(FontId::Sans, &note, x + 16.0, y + 78.0, 10.0, palette::DIM, Align::Left);

    let sub = if k.manual { tr(lang, "time.auto_tz_manual") } else { tr(lang, "time.auto_tz_on") };
    hits.push((Action::TzAuto(k.manual), tile(c, x, 186.0, w, 52.0, ("", palette::PURPLE), tr(lang, "time.auto_tz"), sub, Some(!k.manual))));

    let mut y = 246.0;
    if k.manual {
        c.glass(x, y, w, 52.0, 16.0);
        hits.push((Action::TzStep(-30), button(c, x + 10.0, y + 8.0, 52.0, 36.0, "-", Rgba(255, 255, 255, 28))));
        hits.push((Action::TzStep(30), button(c, x + w - 62.0, y + 8.0, 52.0, 36.0, "+", Rgba(255, 255, 255, 28))));
        c.text(FontId::Digits, &crate::clock_label(k.offset_min), x + w / 2.0, y + 33.0, 17.0, palette::WHITE, Align::Center);
        y += 60.0;
    }

    let sync = if !k.time_auto {
        tr(lang, "time.sync_off").to_string()
    } else if !k.sync_error.is_empty() && k.last_sync == 0 {
        tr(lang, "time.sync_err").to_string()
    } else if k.last_sync > 0 {
        tr_args(lang, "time.sync_ago", &[("ago", &ago(lang, k.last_sync))])
    } else {
        tr(lang, "time.sync_wait").to_string()
    };
    hits.push((Action::TimeAutoToggle, tile(c, x, y, w, 52.0, ("", palette::BLUE), tr(lang, "time.auto_sync"), &sync, Some(k.time_auto))));
    y += 60.0;
    if k.time_auto {
        hits.push((Action::SyncNow, button(c, x, y, w, 40.0, tr(lang, "time.sync_now"), Rgba(255, 255, 255, 24))));
    }
    hits
}
