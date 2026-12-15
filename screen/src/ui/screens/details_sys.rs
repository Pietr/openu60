//! System & maintenance detail pages: AdBlock, Processes/Sensors and Firmware Updates.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args, Lang};
use crate::model::{format_rules_short, thousands, ADBLOCK_SOURCES};
use crate::pages::Action;
use crate::t9::T9Field;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{ConfirmReq, Intent};
use crate::ui::screens::{titled_card, Ctx, Out};
use crate::ui::theme::{self, color, shape, space, type_scale};

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn adblock_age(lang: Lang, updated_at: u64) -> String {
    if updated_at == 0 { "—".into() } else { super::ago_text(lang, updated_at) }
}

fn adblock_pause_left(lang: Lang, paused_until: u64) -> String {
    let rem = paused_until.saturating_sub(now_unix());
    if rem == 0 {
        return tr(lang, "adblock.paused_hint").into();
    }
    if rem >= 3600 {
        let h = rem / 3600;
        let m = (rem % 3600) / 60;
        tr_args(lang, "md.adblock.pause_left_hm", &[("h", &h.to_string()), ("m", &m.to_string())])
    } else {
        let m = (rem + 59) / 60;
        tr_args(lang, "md.adblock.pause_left_m", &[("m", &m.to_string())])
    }
}

fn adblock_source_label(src: &str) -> String {
    if src.is_empty() {
        return "—".into();
    }
    if let Some((name, _, _)) = ADBLOCK_SOURCES.iter().find(|(_, pat, _)| src.contains(pat)) {
        return (*name).to_string();
    }
    src.trim_start_matches("https://").trim_start_matches("http://").to_string()
}

pub fn adblock(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let a = &s.adblock;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // 1. Hero card: 24h blocked counter, state badge, protected devices, dual sparkline + legend, 3 metrics.
    components::hero_card(c, x, y, w, 174.0);
    c.text(FontId::Sans, tr(lang, "adblock.blocked_24h"), x + 14.0, y + 22.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let (state, st_fg, st_bg) = if !a.loaded {
        (tr(lang, "adblock.state_loading"), color::ON_SURFACE_VARIANT, color::SURFACE_CONTAINER)
    } else if !a.enabled {
        (tr(lang, "adblock.state_off"), color::ON_SURFACE_VARIANT, color::SURFACE_CONTAINER)
    } else if a.paused_until > 0 {
        (tr(lang, "adblock.state_paused"), color::WARNING, color::WARNING_CONTAINER)
    } else if a.active {
        (tr(lang, "adblock.state_active"), color::SUCCESS, color::SUCCESS_CONTAINER)
    } else if a.updating || a.domains == 0 {
        (tr(lang, "adblock.state_updating"), color::WARNING, color::WARNING_CONTAINER)
    } else {
        (tr(lang, "adblock.state_ready"), color::PRIMARY, color::PRIMARY_CONTAINER)
    };
    let bw = c.fonts.measure(FontId::Sans, state, type_scale::MICRO) + 14.0;
    components::badge_pill(c, x + w - 14.0 - bw, y + 10.0, state, st_fg, st_bg);

    components::big_number(c, x + 14.0, y + 54.0, &thousands(a.blocked), tr(lang, "adblock.unit_times"), color::TERTIARY, Align::Left);
    let devs = tr_args(lang, "adblock.devices", &[("n", &a.devices.to_string())]);
    c.text(FontId::Sans, &devs, x + w - 14.0, y + 52.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);

    // Chart legend + 24h sparkline (queries vs blocked).
    c.rrect(x + 14.0, y + 67.0, 10.0, 3.0, 1.5, color::PRIMARY);
    c.text(FontId::Sans, tr(lang, "adblock.legend_queries"), x + 28.0, y + 72.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
    let lx = x + 36.0 + c.fonts.measure(FontId::Sans, tr(lang, "adblock.legend_queries"), type_scale::MICRO);
    c.rrect(lx, y + 67.0, 10.0, 3.0, 1.5, color::TERTIARY);
    c.text(FontId::Sans, tr(lang, "adblock.legend_blocked"), lx + 14.0, y + 72.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);

    let top = a.hourly_queries.iter().cloned().fold(1.0, f32::max) * 1.1;
    c.sparkline(x + 14.0, y + 79.0, w - 28.0, 32.0, &a.hourly_queries, top, color::PRIMARY, false);
    c.sparkline(x + 14.0, y + 79.0, w - 28.0, 32.0, &a.hourly_blocked, top, color::TERTIARY, false);

    // Three summary metrics (Queries 24h / Block rate / Filter rules).
    let col3 = (w - 28.0) / 3.0;
    let metrics = [
        (tr(lang, "adblock.stat_queries"), thousands(a.queries)),
        (tr(lang, "adblock.stat_rate"), format!("{:.1}%", a.rate * 100.0)),
        (tr(lang, "adblock.stat_rules"), format_rules_short(lang, a.domains)),
    ];
    for (i, (lbl, val)) in metrics.iter().enumerate() {
        let sx = x + 14.0 + col3 * i as f32;
        c.text(FontId::Sans, lbl, sx, y + 132.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
        let val_fit = components::ellipsize(c, FontId::Digits, val, type_scale::TITLE, col3 - 6.0);
        c.text(FontId::Digits, &val_fit, sx, y + 153.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    }
    y += 174.0 + space::X2;

    // Last filter update error (if backend reported one).
    if !a.last_error.is_empty() {
        let eh = 54.0;
        c.rrect(x, y, w, eh, shape::LARGE, color::ERROR_CONTAINER);
        c.text(FontId::Sans, tr(lang, "md.adblock.error"), x + 14.0, y + 20.0, type_scale::TITLE, color::ON_ERROR_CONTAINER, Align::Left);
        let err_fit = components::ellipsize(c, FontId::Sans, &a.last_error, type_scale::LABEL, w - 28.0);
        c.text(FontId::Sans, &err_fit, x + 14.0, y + 40.0, type_scale::LABEL, color::ON_ERROR_CONTAINER, Align::Left);
        y += eh + space::X2;
    }

    // 2. Master switch.
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::TERTIARY)), tr(lang, "adblock.switch_title"), tr(lang, "adblock.switch_note"), Trailing::Switch(a.enabled));
    out.hit(Intent::Act(Action::AdblockToggle), r);
    y += r[3] + space::X2;

    // 3. Pause / Resume with remaining-time display.
    if a.enabled {
        if a.paused_until > 0 {
            let ch = 82.0;
            let by = titled_card(c, x, y, w, ch, tr(lang, "adblock.pause_title"));
            let left = adblock_pause_left(lang, a.paused_until);
            c.text(FontId::Sans, &left, x + 14.0, by + 10.0, type_scale::LABEL, color::WARNING, Align::Left);
            let r = components::button(c, x + 14.0, by + 20.0, w - 28.0, 34.0, tr(lang, "adblock.resume_btn"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
            out.hit(Intent::Act(Action::AdblockResume), r);
            y += ch + space::X2;
        } else {
            let ch = 90.0;
            let by = titled_card(c, x, y, w, ch, tr(lang, "adblock.pause_title"));
            let hint_fit = components::ellipsize(c, FontId::Sans, tr(lang, "adblock.pause_hint"), type_scale::LABEL, w - 28.0);
            c.text(FontId::Sans, &hint_fit, x + 14.0, by + 10.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
            let bw = (w - 28.0 - 2.0 * space::X2) / 3.0;
            for (i, (mins, key)) in [(10, "adblock.pause_10m"), (60, "adblock.pause_1h"), (0, "adblock.pause_morning")].iter().enumerate() {
                let bx = x + 14.0 + i as f32 * (bw + space::X2);
                let r = components::button(c, bx, by + 22.0, bw, 34.0, tr(lang, key), color::SURFACE_HIGH, color::ON_SURFACE);
                out.hit(Intent::Act(Action::AdblockPause(*mins)), r);
            }
            y += ch + space::X2;
        }
    }

    // 4. Filter lists: active source, last update time, source presets + update trigger.
    let lh = 166.0;
    let by = titled_card(c, x, y, w, lh, tr(lang, "md.adblock.lists"));
    components::spec_row(c, x + theme::CARD_PAD, by + 12.0, w - 2.0 * theme::CARD_PAD, tr(lang, "md.adblock.source"), &adblock_source_label(&a.list_source), color::ON_SURFACE);
    components::spec_row(c, x + theme::CARD_PAD, by + 34.0, w - 2.0 * theme::CARD_PAD, tr(lang, "md.adblock.updated"), &adblock_age(lang, a.list_updated_at), color::ON_SURFACE);
    let sw = (w - 28.0 - 2.0 * space::X1) / 3.0;
    let active_idx = ADBLOCK_SOURCES
        .iter()
        .position(|(_, pat, _)| !a.list_source.is_empty() && a.list_source.contains(pat))
        .unwrap_or(0);
    for (i, (lbl, _, _)) in ADBLOCK_SOURCES.iter().enumerate() {
        let bx = x + 14.0 + i as f32 * (sw + space::X1);
        let sel = i == active_idx;
        let fill = if sel { color::PRIMARY_CONTAINER } else { color::SURFACE_HIGH };
        let fg = if sel { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE };
        let r = components::button(c, bx, by + 50.0, sw, 30.0, lbl, fill, fg);
        out.hit(Intent::Act(Action::AdblockSetSource(i)), r);
    }
    let upd_lbl = if a.updating { tr(lang, "adblock.state_updating") } else { tr(lang, "adv.adblock_update") };
    let r = components::button(c, x + 14.0, by + 88.0, w - 28.0, 34.0, upd_lbl, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::AdblockUpdate), r);
    y += lh + space::X2;

    // 5. Top blocked domains (up to 10) with proportional bar + 1-tap allow button.
    let top_n = a.top.len().min(10);
    let top_h = if top_n == 0 { 68.0 } else { top_n as f32 * 40.0 + 42.0 };
    let by = titled_card(c, x, y, w, top_h, tr(lang, "adblock.top_title"));
    c.text(FontId::Sans, tr(lang, "adblock.top_window"), x + w - 14.0, y + 24.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    if top_n == 0 {
        c.text(FontId::Sans, tr(lang, "adblock.no_hits"), x + w / 2.0, by + 18.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
    } else {
        let max_hits = a.top.iter().map(|(_, n)| *n).max().unwrap_or(1).max(1) as f32;
        let ix = x + theme::CARD_PAD;
        let iw = w - 2.0 * theme::CARD_PAD;
        let mut ly = by + 6.0;
        for (i, (dom, hits)) in a.top.iter().take(10).enumerate() {
            c.text(FontId::Digits, &format!("{}", i + 1), ix, ly + 15.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
            let dom_fit = components::ellipsize(c, FontId::Sans, dom, type_scale::LABEL, iw - 22.0 - 78.0);
            c.text(FontId::Sans, &dom_fit, ix + 20.0, ly + 15.0, type_scale::LABEL, color::ON_SURFACE, Align::Left);
            c.text(FontId::Digits, &thousands(*hits), ix + iw - 34.0, ly + 15.0, type_scale::LABEL, color::TERTIARY, Align::Right);

            // Proportional bar across the row.
            let bar_w = iw - 20.0 - 34.0;
            c.rrect(ix + 20.0, ly + 24.0, bar_w, 4.0, 2.0, color::SURFACE_HIGH);
            let frac = (*hits as f32 / max_hits).clamp(0.03, 1.0);
            c.rrect(ix + 20.0, ly + 24.0, bar_w * frac, 4.0, 2.0, color::TERTIARY);

            // Quick allow (+) or already-allowed checkmark on the right.
            let bx = ix + iw - 26.0;
            let b_rect = [bx, ly + 4.0, 26.0, 26.0];
            let already = a.allow.iter().any(|d| d.eq_ignore_ascii_case(dom));
            c.rrect(b_rect[0], b_rect[1], b_rect[2], b_rect[3], shape::SMALL, if already { color::SUCCESS_CONTAINER } else { color::SURFACE_HIGH });
            components::draw_icon(
                c,
                bx + 13.0,
                ly + 17.0,
                14.0,
                if already { Icon::Check } else { Icon::Plus },
                if already { color::SUCCESS } else { color::PRIMARY },
            );
            if !already {
                out.hit(Intent::AskConfirm(ConfirmReq {
                    title_key: "md.adblock.allow_title",
                    body_key: "md.adblock.allow_confirm",
                    action: Action::AdblockAllowDomain(dom.clone()),
                    danger: false,
                }), b_rect);
            }
            ly += 40.0;
        }
    }
    y += top_h + space::X2;

    // 6. Whitelist (`allow`) management.
    let allow_title = tr_args(lang, "md.adblock.allow_list", &[("n", &a.allow.len().to_string())]);
    let clear_extra = if a.allow.len() >= 2 { 40.0 } else { 0.0 };
    let add_h = 42.0;
    let allow_h = if a.allow.is_empty() { 78.0 + add_h } else { a.allow.len() as f32 * 32.0 + 46.0 + clear_extra + add_h };
    let by = titled_card(c, x, y, w, allow_h, &allow_title);
    let ix = x + theme::CARD_PAD;
    let iw = w - 2.0 * theme::CARD_PAD;
    let mut ly = by + 6.0;
    if a.allow.is_empty() {
        let lines = crate::pages::sms::wrap(&c.fonts, tr(lang, "md.adblock.allow_empty"), type_scale::LABEL, iw);
        for (i, line) in lines.iter().take(2).enumerate() {
            c.text(FontId::Sans, line, ix, ly + 6.0 + i as f32 * 16.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
        }
        ly += 36.0;
    } else {
        for dom in &a.allow {
            let dom_fit = components::ellipsize(c, FontId::Sans, dom, type_scale::LABEL, iw - 34.0);
            c.text(FontId::Sans, &dom_fit, ix, ly + 17.0, type_scale::LABEL, color::ON_SURFACE, Align::Left);
            let b_rect = [ix + iw - 26.0, ly + 2.0, 26.0, 26.0];
            c.rrect(b_rect[0], b_rect[1], b_rect[2], b_rect[3], shape::SMALL, color::ERROR_CONTAINER);
            components::draw_icon(c, b_rect[0] + 13.0, b_rect[1] + 13.0, 13.0, Icon::Trash, color::ON_ERROR_CONTAINER);
            out.hit(Intent::Act(Action::AdblockRemoveAllow(dom.clone())), b_rect);
            ly += 32.0;
        }
        if a.allow.len() >= 2 {
            let r = components::button(c, ix, ly + 4.0, iw, 32.0, tr(lang, "md.adblock.allow_clear"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
            out.hit(Intent::AskConfirm(ConfirmReq {
                title_key: "md.adblock.allow_clear",
                body_key: "md.adblock.allow_clear_confirm",
                action: Action::AdblockClearAllow,
                danger: true,
            }), r);
            ly += 40.0;
        }
    }
    let r_add = components::button(c, ix, ly + 4.0, iw, 32.0, tr(lang, "md.adblock.add_domain"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::OpenT9(T9Field::AdblockAllowDomain)), r_add);
    y += allow_h + space::X4;

    out.height = y - ctx.y0;
    out
}

pub fn processes(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;
    let d = &s.device_sys;

    // Thermal sensors.
    if !d.thermal_sensors.is_empty() {
        let count = d.thermal_sensors.len().min(6);
        let th = count as f32 * 22.0 + 40.0;
        let by = titled_card(c, x, y, w, th, tr(lang, "md.sys.thermals"));
        let mut ly = by + 12.0;
        for (name, temp) in d.thermal_sensors.iter().take(6) {
            let col = if *temp >= 75.0 { color::ERROR } else if *temp >= 60.0 { color::WARNING } else { color::ON_SURFACE };
            components::spec_row(c, x + theme::CARD_PAD, ly, w - 2.0 * theme::CARD_PAD, name, &format!("{:.1} °C", temp), col);
            ly += 22.0;
        }
        y += th + space::X2;
    }

    // Top processes.
    let pcount = d.top_procs.len().min(10);
    let ph = (pcount.max(1) as f32) * 22.0 + 40.0;
    let by = titled_card(c, x, y, w, ph, tr(lang, "md.sys.top_procs"));
    let mut ly = by + 12.0;
    if d.top_procs.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.loading"), x + theme::CARD_PAD, ly, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    } else {
        for p in d.top_procs.iter().take(10) {
            let val = format!("{:.1}% · {:.1}M", p.cpu_pct, p.rss_kb as f32 / 1024.0);
            components::spec_row(c, x + theme::CARD_PAD, ly, w - 2.0 * theme::CARD_PAD, &p.name, &val, color::ON_SURFACE);
            ly += 22.0;
        }
    }
    y += ph + space::X2;

    // Actions: Refresh & Kill bloat.
    let half = (w - space::X2) / 2.0;
    let r = components::button(c, x, y, half, 38.0, tr(lang, "md.refresh"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::RefreshTop), r);
    let r = components::button(c, x + half + space::X2, y, half, 38.0, tr(lang, "md.sys.kill_bloat"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.sys.kill_bloat", body_key: "md.confirm.kill_bloat", action: Action::KillBloat, danger: true }), r);
    y += 38.0 + space::X4;

    out.height = y - ctx.y0;
    out
}

pub fn update(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;
    let u = &s.update_info;

    components::hero_card(c, x, y, w, 96.0);
    c.text(FontId::Sans, tr(lang, "md.detail.update"), x + 14.0, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    c.text(FontId::Digits, &format!("v{} (#{})", u.version, u.build), x + 14.0, y + 50.0, type_scale::HEADLINE, color::PRIMARY, Align::Left);
    let ch = format!("{} · {}", if u.channel.is_empty() { "dev" } else { u.channel.as_str() }, u.state);
    c.text(FontId::Sans, &ch, x + 14.0, y + 74.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    y += 96.0 + space::X2;

    if u.available {
        let head = tr_args(lang, "md.upd.new_ver", &[("v", &u.latest_version), ("b", &u.latest_build.to_string())]);
        let r = components::list_row(c, x, y, w, Some((Icon::Update, color::TERTIARY)), &head, &u.latest_notes, Trailing::None);
        y += r[3] + space::X2;

        let r = components::button(c, x, y, w, 40.0, tr(lang, "md.upd.install"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
        out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.upd.install", body_key: "md.confirm.update", action: Action::UpdateApply, danger: false }), r);
        y += 40.0 + space::X2;
    } else if !u.error.is_empty() {
        let r = components::list_row(c, x, y, w, Some((Icon::Info, color::ERROR)), tr(lang, "toast.fail"), &u.error, Trailing::None);
        y += r[3] + space::X2;
    }

    let lbl = if u.checking { tr(lang, "md.upd.checking") } else { tr(lang, "md.upd.check") };
    let r = components::button(c, x, y, w, 38.0, lbl, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    if !u.checking {
        out.hit(Intent::Act(Action::UpdateCheck), r);
    }
    y += 38.0 + space::X4;

    out.height = y - ctx.y0;
    out
}
