//! Settings tab: screen settings only, through the same actions the stock page uses.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::pages::Action;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};
use crate::settings::TIMEOUTS;

fn timeout_label(lang: crate::i18n::Lang, t: u32) -> String {
    if t < 60 {
        tr_args(lang, "display.sec", &[("n", &t.to_string())])
    } else {
        tr_args(lang, "display.min", &[("n", &(t / 60).to_string())])
    }
}

fn theme_label(lang: crate::i18n::Lang, key: &str) -> &'static str {
    match key {
        "space" => tr(lang, "theme.space"),
        "aurora" => tr(lang, "theme.aurora"),
        "custom" => tr(lang, "theme.custom"),
        _ => tr(lang, "theme.earth"),
    }
}

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (lang, x, w) = (ctx.lang, ctx.x, ctx.w);
    let set = ctx.set;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Brightness: minus / plus steps, the same +/-25 the stock page sends.
    let h = 78.0;
    components::card(c, x, y, w, h);
    c.text(FontId::Sans, tr(lang, "display.brightness"), x + theme::CARD_PAD, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    c.text(FontId::Digits, &format!("{}%", (set.brightness as u32 * 100 / 255).max(1)), x + w - theme::CARD_PAD, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Right);
    let half = (w - 2.0 * theme::CARD_PAD - space::X2) / 2.0;
    let r = components::button(c, x + theme::CARD_PAD, y + 36.0, half, 30.0, "-", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::Brightness(-25)), r);
    let r = components::button(c, x + theme::CARD_PAD + half + space::X2, y + 36.0, half, 30.0, "+", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::Brightness(25)), r);
    y += h + space::X2;

    // Auto sleep timeout: one chip per timeout.
    y = components::section_label(c, x, y + 10.0, tr(lang, "display.auto_sleep")) + 2.0;
    let cw = (w - space::X2 * (TIMEOUTS.len() as f32 - 1.0)) / TIMEOUTS.len() as f32;
    for (i, t) in TIMEOUTS.iter().enumerate() {
        let cx = x + i as f32 * (cw + space::X2);
        let r = components::chip(c, cx, y, cw, 30.0, &timeout_label(lang, *t), set.timeout_secs == *t);
        out.hit(Intent::Act(Action::Timeout(*t)), r);
    }
    y += 30.0 + space::X2;

    // Simple toggles and pickers as list rows.
    let next_lang = {
        let i = crate::i18n::Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
        crate::i18n::Lang::ALL[(i + 1) % crate::i18n::Lang::ALL.len()]
    };
    let rows: [(&str, &str, Trailing, Intent); 4] = [
        (
            tr(lang, "settings.wake_cover"),
            tr(lang, "settings.wake_cover_note"),
            Trailing::Switch(set.wake_cover),
            Intent::Act(Action::ToggleWakeCover),
        ),
        (
            tr(lang, "settings.battery_pct"),
            tr(lang, "settings.battery_pct_note"),
            Trailing::Switch(set.battery_pct),
            Intent::Act(Action::ToggleBatteryPct),
        ),
        (
            tr(lang, "settings.speed_unit"),
            tr(lang, "settings.speed_unit_note"),
            Trailing::Value(if set.speed_bytes { "MB/s" } else { "Mbps" }),
            Intent::Act(Action::ToggleSpeedUnit),
        ),
        (
            tr(lang, "settings.language"),
            &tr_args(lang, "md.settings.language_next", &[("lang", next_lang.native_name())]),
            Trailing::Value(lang.native_name()),
            Intent::Act(Action::SetLang(next_lang)),
        ),
    ];
    for (title, note, trailing, intent) in rows {
        let icon = match trailing {
            Trailing::Switch(_) => Icon::Gear,
            _ => Icon::Check,
        };
        let r = components::list_row(c, x, y, w, Some((icon, color::PRIMARY)), title, note, trailing);
        out.hit(intent, r);
        y += r[3] + space::X1;
    }
    y += space::X2;

    // Wallpaper theme: chips, including the custom one only when a wallpaper was uploaded.
    y = components::section_label(c, x, y + 10.0, tr(lang, "settings.appearance")) + 2.0;
    let mut themes: Vec<&str> = vec!["earth", "space", "aurora"];
    let custom_wp = std::path::Path::new(&format!("{}/wallpaper.png", crate::settings::HOME)).exists();
    if custom_wp {
        themes.push("custom");
    }
    let cw = (w - space::X2 * (themes.len() as f32 - 1.0)) / themes.len() as f32;
    for (i, key) in themes.iter().enumerate() {
        let cx = x + i as f32 * (cw + space::X2);
        let r = components::chip(c, cx, y, cw, 30.0, theme_label(lang, key), set.theme == *key);
        out.hit(Intent::Act(Action::Theme((*key).to_string())), r);
    }
    y += 30.0 + space::X2;

    // Ad block rule refresh, since it is a settings-level maintenance item.
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::TERTIARY)), tr(lang, "adv.adblock_update"), tr(lang, "adblock.switch_note"), Trailing::None);
    out.hit(Intent::Act(Action::AdblockUpdate), r);
    y += r[3] + space::X2;

    // About row.
    let r = components::list_row(c, x, y, w, Some((Icon::Info, color::ON_SURFACE_VARIANT)), tr(lang, "md.detail.about"), env!("CARGO_PKG_VERSION"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::About), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}
