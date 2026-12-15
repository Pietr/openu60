//! Detail pages: radio signal/neighbors, charging, device info, and sub-module dispatch.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::model::{self, weekday_name};
use crate::pages::Action;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{ConfirmReq, Detail, Intent};
use crate::ui::screens::{quality_tint, spec_card, titled_card, uptime_str, Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

pub fn draw(c: &mut Canvas, ctx: &Ctx, detail: Detail) -> Out {
    match detail {
        Detail::Signal => signal(c, ctx),
        Detail::Charging => charging(c, ctx),
        Detail::About => about(c, ctx),
        Detail::Speedtest => super::details_net::speedtest(c, ctx),
        Detail::SignalDetect => super::details_net::signal_detect(c, ctx),
        Detail::Apn => super::details_net::apn(c, ctx),
        Detail::SimPin => super::details_net::sim_pin(c, ctx),
        Detail::DataPlan => super::details_net::data_plan(c, ctx),
        Detail::Doh => super::details_net::doh(c, ctx),
        Detail::Tailscale => super::details_net::tailscale(c, ctx),
        Detail::Mihomo => super::details_net::mihomo(c, ctx),
        Detail::Sim => super::details_net::sim(c, ctx),
        Detail::Operators => super::details_net::operators(c, ctx),
        Detail::BandLock => super::details_net::band_lock(c, ctx),
        Detail::NetDiag => super::details_net::netdiag(c, ctx),
        Detail::Clients => super::details_comm::clients(c, ctx),
        Detail::Sms => super::details_comm::sms_list(c, ctx),
        Detail::SmsThread(key) => super::details_comm::sms_thread(c, ctx, key),
        Detail::Pair => super::details_comm::pair(c, ctx),
        Detail::WifiSettings => super::details_comm::wifi_settings(c, ctx),
        Detail::WifiChannels(is_5g) => super::details_comm::wifi_channels(c, ctx, is_5g),
        Detail::Adblock => super::details_sys::adblock(c, ctx),
        Detail::Processes => super::details_sys::processes(c, ctx),
        Detail::Update => super::details_sys::update(c, ctx),
        Detail::T9Input => super::t9::draw(c, ctx),
        Detail::SmsForward => super::details_tools::sms_forward(c, ctx),
        Detail::RouterCfg => super::details_tools::router_cfg(c, ctx),
        Detail::Ussd => super::details_tools::ussd(c, ctx),
        Detail::Stk => super::details_tools::stk(c, ctx),
        Detail::AtTerminal => super::details_tools::at_terminal(c, ctx),
        Detail::Scheduler => super::details_tools::scheduler(c, ctx),
        Detail::Dialer => super::details_tools::dialer(c, ctx),
        Detail::Mms => super::details_tools::mms(c, ctx),
    }
}

/// One "label / value" pair inside a card; returns the next y.
pub fn line(c: &mut Canvas, x: f32, w: f32, y: f32, label: &str, value: &str) -> f32 {
    components::spec_row(c, x, y, w, label, value, color::ON_SURFACE);
    y + 22.0
}

/// One carrier line: anchor dot, band + frequency, bandwidth, and RSRP.
fn carrier_row(c: &mut Canvas, x: f32, w: f32, y: f32, car: &model::Carrier) {
    let mut tx = x;
    if car.primary {
        c.circle(x + 3.0, y - 4.0, 2.5, color::PRIMARY);
        tx += 10.0;
    }
    let band_lbl = match (model::band_freq(&car.band), car.pci > 0) {
        (Some(freq), true) => format!("{} {} · {}", car.band, freq.trim_end_matches(" MHz"), car.pci),
        (Some(freq), false) => format!("{} {freq}", car.band),
        (None, true) => format!("{} · {}", car.band, car.pci),
        (None, false) => car.band.clone(),
    };
    let max_w = (x + w - 114.0 - tx).max(40.0);
    let band_fit = components::ellipsize(c, FontId::Sans, &band_lbl, type_scale::TITLE, max_w);
    c.text(FontId::Sans, &band_fit, tx, y, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let bw = if car.bw_mhz > 0.0 { format!("{:.0} MHz", car.bw_mhz) } else { "—".to_string() };
    c.text(FontId::Sans, &bw, x + w - 62.0, y, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    if car.rsrp < 0.0 {
        c.text(FontId::Digits, &format!("{:.0} dBm", car.rsrp), x + w, y, type_scale::BODY, color::ON_SURFACE, Align::Right);
    }
}

fn signal(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // RSRP hero with quality chip and live RSRP sparkline.
    let has_hist = s.rsrp_hist.len() >= 2;
    let hero = if has_hist { 128.0 } else { 102.0 };
    components::hero_card(c, x, y, w, hero);
    let (quality, level) = model::quality(lang, s.rsrp, s.sinr);
    let tint = quality_tint(level);
    c.text(FontId::Sans, quality, x + 14.0, y + 24.0, type_scale::TITLE, tint, Align::Left);
    components::big_number(c, x + 14.0, y + 66.0, &format!("{:.0}", s.rsrp), "dBm RSRP", color::ON_SURFACE, Align::Left);
    c.text(FontId::Digits, &format!("SINR {:.1} dB", s.sinr), x + w - 14.0, y + 62.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    c.level_bar(x + 14.0, y + 78.0, w - 28.0, 6.0, s.bars as f32 / 4.0, tint);
    if has_hist {
        let mapped: Vec<f32> = s.rsrp_hist.iter().map(|v| (v + 140.0).clamp(0.0, 96.0)).collect();
        c.sparkline(x + 14.0, y + 92.0, w - 28.0, 26.0, &mapped, 96.0, tint, true);
    }
    y += hero + space::X2;

    // Cell identity card (PCI / EARFCN / STC).
    let mut info_rows: Vec<(&str, String)> = vec![
        ("LTE PCI / EARFCN", format!("{} / {}", if s.cell_ext.lte_pci.is_empty() { "—" } else { s.cell_ext.lte_pci.as_str() }, if s.cell_ext.lte_earfcn.is_empty() { "—" } else { s.cell_ext.lte_earfcn.as_str() })),
        ("NR PCI / ARFCN", format!("{} / {}", if s.cell_ext.nr_pci.is_empty() { "—" } else { s.cell_ext.nr_pci.as_str() }, if s.cell_ext.nr_earfcn.is_empty() { "—" } else { s.cell_ext.nr_earfcn.as_str() })),
    ];
    if s.cell_ext.stc_available || s.cell_ext.stc_enabled {
        info_rows.push(("Smart Tower", format!("{} (LTE:{} NR:{})", tr(lang, if s.cell_ext.stc_enabled { "common.on" } else { "common.off" }), s.cell_ext.stc_lte_wl, s.cell_ext.stc_nr_wl)));
    }
    y = spec_card(c, x, y, w, tr(lang, "md.detail.signal"), &info_rows) + space::X2;

    // Aggregated carriers.
    let rows = if s.carriers.is_empty() { 2 } else { s.carriers.len() };
    let h = rows as f32 * 22.0 + 40.0;
    let by = titled_card(c, x, y, w, h, tr(lang, "md.signal.carriers"));
    if !s.carriers.is_empty() {
        let total_bw = model::carriers_bw(&s.carriers);
        let summary = if total_bw > 0.0 {
            format!("{} · {:.0} MHz", s.carriers.len(), total_bw)
        } else {
            s.carriers.len().to_string()
        };
        c.text(FontId::Digits, &summary, x + w - theme::CARD_PAD, y + 22.0, type_scale::LABEL, color::PRIMARY, Align::Right);
    }
    let mut ly = by + 12.0;
    if s.carriers.is_empty() {
        let band_txt = if s.band.is_empty() {
            "—".into()
        } else if let Some(freq) = model::band_freq(&s.band) {
            format!("{} ({freq})", s.band)
        } else {
            s.band.clone()
        };
        ly = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "md.signal.band"), &band_txt);
        let _ = line(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, tr(lang, "md.signal.bw"), &format!("{:.0} MHz", s.bandwidth_mhz));
    } else {
        for car in &s.carriers {
            carrier_row(c, x + theme::CARD_PAD, w - 2.0 * theme::CARD_PAD, ly, car);
            ly += 22.0;
        }
    }
    y += h + space::X2;

    // Neighbor cells scanner (tap a neighbor to lock onto its PCI).
    y = components::section_label(c, x, y + 10.0, tr(lang, "md.signal.neighbors")) + 4.0;
    if !s.cell_ext.neighbors.is_empty() {
        for nb in s.cell_ext.neighbors.iter().take(6) {
            let freq_s = model::band_freq(&nb.band).map(|f| format!(" {}", f.trim_end_matches(" MHz"))).unwrap_or_default();
            let title = format!("{} {}{} · PCI {}", nb.rat, nb.band, freq_s, nb.pci);
            let sub = format!("EARFCN {} · {} dBm", nb.earfcn, nb.rsrp);
            let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::PRIMARY)), &title, &sub, Trailing::Chevron);
            if !nb.pci.is_empty() && !nb.earfcn.is_empty() {
                out.hit(Intent::AskConfirm(ConfirmReq {
                    title_key: "md.signal.lock_pci",
                    body_key: "md.confirm.lock_pci",
                    action: Action::CellLockNeighbor(nb.rat.clone(), nb.pci.clone(), nb.earfcn.clone()),
                    danger: true,
                }), r);
            }
            y += r[3] + space::X1;
        }
        y += space::X1;
    }
    let scan_lbl = if s.cell_ext.neighbors_scanning { tr(lang, "wifi.scanning") } else { tr(lang, "md.signal.scan_nbrs") };
    let r = components::button(c, x, y, w, 38.0, scan_lbl, color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    if !s.cell_ext.neighbors_scanning {
        out.hit(Intent::Act(Action::CellNeighborsScan), r);
    }
    y += 38.0 + space::X2;

    // Smart Tower Connect control.
    if s.cell_ext.stc_available || s.cell_ext.stc_enabled {
        let stc_sub = format!("LTE: {} · NR: {}", s.cell_ext.stc_lte_wl, s.cell_ext.stc_nr_wl);
        let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::TERTIARY)), "Smart Tower Connect", &stc_sub, Trailing::Switch(s.cell_ext.stc_enabled));
        out.hit(Intent::Act(Action::StcToggle), r);
        y += r[3] + space::X1;
        let r = components::button(c, x, y, w, 34.0, tr(lang, "md.signal.stc_reset"), color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.signal.stc_reset", body_key: "md.confirm.stc_reset", action: Action::StcReset, danger: true }), r);
        y += 34.0 + space::X2;
    }

    // Signal Detect placement assistant + Band lock shortcut.
    let r_det = components::list_row(c, x, y, w, Some((Icon::Signal, color::TERTIARY)), tr(lang, "md.detail.sigdetect"), tr(lang, "md.sigdetect.sub"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::SignalDetect), r_det);
    y += r_det[3] + space::X1;

    let r_lock = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.detail.bands"), tr(lang, "md.bands.sub"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::BandLock), r_lock);
    y += r_lock[3] + space::X2;

    let half = (w - space::X2) / 2.0;
    let r = components::button(c, x, y, half, 36.0, tr(lang, "md.signal.reset_bands"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.signal.reset_bands", body_key: "md.confirm.reset_bands", action: Action::CellBandReset, danger: true }), r);
    let r = components::button(c, x + half + space::X2, y, half, 36.0, tr(lang, "md.signal.reset_cell"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.signal.reset_cell", body_key: "md.confirm.reset_cell", action: Action::CellLockReset, danger: true }), r);
    y += 36.0 + space::X2;

    if s.roaming {
        let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::WARNING)), tr(lang, "network.roaming"), &s.carrier, Trailing::None);
        y += r[3] + space::X2;
    }
    y += space::X2;

    out.height = y - ctx.y0;
    out
}

fn charging(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Battery hero with the current power flow.
    let hero = 104.0;
    components::hero_card(c, x, y, w, hero);
    components::big_number(c, x + 14.0, y + 66.0, &format!("{}", s.battery), "%", color::PRIMARY, Align::Left);
    let state = if s.bypass {
        tr(lang, "charge.bypass_full")
    } else if s.powerbank {
        tr(lang, "charge.powerbank_on")
    } else if s.charging && s.slow_charge {
        tr(lang, "charge.slow")
    } else if s.charging {
        tr(lang, "charge.charging")
    } else if s.charger_connected {
        tr(lang, "charge.plugged")
    } else {
        tr(lang, "charge.unplugged")
    };
    c.text(FontId::Sans, state, x + w - 14.0, y + 36.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    c.text(FontId::Digits, &format!("{:.1} W", s.battery_watts), x + w - 14.0, y + 58.0, type_scale::BODY, color::ON_SURFACE, Align::Right);
    let temp_est = if let Some(hrs) = s.battery_hours {
        format!("{:.0} °C · ~{:.0}h", s.battery_temp_c, hrs)
    } else {
        format!("{:.0} °C", s.battery_temp_c)
    };
    c.text(FontId::Sans, &temp_est, x + w - 14.0, y + 78.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    components::progress(c, x + 14.0, y + 84.0, w * 0.45, 6.0, s.battery as f32 / 100.0, theme::level_color(1.0 - s.battery as f32 / 100.0));
    y += hero + space::X2;

    let r = components::list_row(
        c,
        x,
        y,
        w,
        Some((Icon::Bolt, if s.charging_stopped { color::WARNING } else { color::PRIMARY })),
        tr(lang, "charge.manual_stop_title"),
        tr(lang, if s.charging_stopped { "charge.manual_stopped_note" } else { "charge.manual_active_note" }),
        Trailing::Switch(s.charging_stopped),
    );
    out.hit(Intent::Act(Action::ChargeStopToggle), r);
    y += r[3] + space::X1;

    let r = components::list_row(
        c,
        x,
        y,
        w,
        Some((Icon::Bolt, color::SUCCESS)),
        tr(lang, "charge.direct_title"),
        tr(lang, "charge.direct_note"),
        Trailing::Switch(s.charge_limit_enabled),
    );
    out.hit(Intent::Act(Action::ChargeLimitToggle), r);
    y += r[3] + space::X2;

    let limit = 92.0;
    components::card(c, x, y, w, limit);
    c.text(FontId::Sans, tr(lang, "charge.limit_title"), x + theme::CARD_PAD, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    c.text(FontId::Digits, &format!("{}%", s.charge_limit), x + w - theme::CARD_PAD, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Right);
    let half = (w - 2.0 * theme::CARD_PAD - space::X2) / 2.0;
    let r = components::button(c, x + theme::CARD_PAD, y + 50.0, half, 30.0, "-5", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::ChargeLimit(-5)), r);
    let r = components::button(c, x + theme::CARD_PAD + half + space::X2, y + 50.0, half, 30.0, "+5", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::ChargeLimit(5)), r);
    y += limit + space::X2;

    let r = components::list_row(
        c,
        x,
        y,
        w,
        Some((Icon::Power, color::WARNING)),
        tr(lang, "charge.powerbank_title"),
        tr(lang, "charge.powerbank_note"),
        Trailing::Switch(s.powerbank),
    );
    out.hit(Intent::Act(Action::PowerbankToggle), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}

fn about(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    let h = 92.0;
    components::hero_card(c, x, y, w, h);
    c.text(FontId::Sans, "OpenU60", x + 14.0, y + 30.0, type_scale::HEADLINE, color::ON_SURFACE, Align::Left);
    let model = if s.device_sys.model.is_empty() { "ZTE U60 Pro" } else { s.device_sys.model.as_str() };
    c.text(FontId::Sans, model, x + 14.0, y + 52.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let ver = tr_args(lang, "md.about.version", &[("v", env!("CARGO_PKG_VERSION"))]);
    c.text(FontId::Sans, &ver, x + 14.0, y + 72.0, type_scale::LABEL, color::PRIMARY, Align::Left);
    y += h + space::X2;

    let d = &s.device_sys;
    let mem_used = d.mem_total_kb.saturating_sub(d.mem_free_kb) / 1024;
    let mem_tot = d.mem_total_kb / 1024;
    let mem_str = if mem_tot > 0 { format!("{mem_used} / {mem_tot} MB") } else { format!("{:.0}%", s.memory_pct) };
    let hw_rows = [
        (tr(lang, "md.about.firmware"), if d.firmware.is_empty() { "—".into() } else { d.firmware.clone() }),
        (tr(lang, "md.about.kernel"), if d.kernel.is_empty() { "—".into() } else { d.kernel.clone() }),
        (tr(lang, "md.about.hostname"), if d.hostname.is_empty() { "—".into() } else { d.hostname.clone() }),
        (tr(lang, "md.about.uptime"), uptime_str(d.uptime_secs)),
        (tr(lang, "md.about.load"), format!("{:.2} · {:.2}", d.load_1, d.load_5)),
        ("RAM", mem_str),
    ];
    y = spec_card(c, x, y, w, tr(lang, "settings.device"), &hw_rows) + space::X2;

    let date = tr_args(lang, "time.date_fmt", &[("month", &s.month.to_string()), ("day", &s.day.to_string()), ("weekday", weekday_name(lang, s.weekday))]);
    let rt_rows = [
        (tr(lang, "md.about.agent"), "127.0.0.1:9090".into()),
        (tr(lang, "settings.language"), lang.native_name().into()),
        (tr(lang, "time.title"), date),
    ];
    y = spec_card(c, x, y, w, tr(lang, "md.about.runtime"), &rt_rows) + space::X4;

    out.height = y - ctx.y0;
    out
}
