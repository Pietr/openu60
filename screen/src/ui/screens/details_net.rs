//! Network & privacy detail pages: DoH, Tailscale, Mihomo, SIM & NetDiag.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::model::{self, device_bands_for};
use crate::pages::Action;
use crate::t9::T9Field;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{ConfirmReq, Detail, Intent};
use crate::ui::screens::{spec_card, titled_card, uptime_str, Ctx, Out};
use crate::ui::theme::{self, color, shape, space, type_scale};

pub fn doh(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let d = &s.doh;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Hero status card.
    components::hero_card(c, x, y, w, 92.0);
    c.text(FontId::Sans, "DNS-over-HTTPS", x + 14.0, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let state_lbl = tr(lang, if d.running { "common.active" } else { "common.off" });
    let (fg, bg) = if d.running { (color::SUCCESS, color::SUCCESS_CONTAINER) } else { (color::ON_SURFACE_VARIANT, color::SURFACE_CONTAINER) };
    let bw = c.fonts.measure(FontId::Sans, state_lbl, type_scale::MICRO) + 14.0;
    components::badge_pill(c, x + w - 14.0 - bw, y + 12.0, state_lbl, fg, bg);
    let up = d.upstreams.first().map(String::as_str).unwrap_or("—");
    let up_fit = components::ellipsize(c, FontId::Sans, up, type_scale::LABEL, w - 28.0);
    c.text(FontId::Sans, &up_fit, x + 14.0, y + 48.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let addr = if d.listen_addr.is_empty() { "127.0.0.1:5353" } else { d.listen_addr.as_str() };
    c.text(FontId::Digits, addr, x + 14.0, y + 72.0, type_scale::BODY, color::PRIMARY, Align::Left);
    y += 92.0 + space::X2;

    // Toggle switches & Timeout.
    let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::SUCCESS)), tr(lang, "md.doh.enable"), tr(lang, "md.doh.enable_note"), Trailing::Switch(d.enabled));
    out.hit(Intent::Act(Action::DohToggle), r);
    y += r[3] + space::X1;

    let r_cache = components::list_row(c, x, y, w, Some((Icon::Layers, color::TERTIARY)), tr(lang, "md.doh.cache_switch"), &format!("{} ms", d.timeout_ms), Trailing::Switch(d.cache_enabled));
    out.hit(Intent::Act(Action::DohToggleCache), r_cache);
    y += r_cache[3] + space::X1;

    let cw_t = (w - 3.0 * space::X1) / 4.0;
    for (i, (lbl, ms)) in [("1s", 1000u32), ("3s", 3000), ("5s", 5000)].iter().enumerate() {
        let rc = components::chip(c, x + i as f32 * (cw_t + space::X1), y, cw_t, 28.0, lbl, d.timeout_ms == *ms);
        out.hit(Intent::Act(Action::DohSetTimeout(*ms)), rc);
    }
    let rc_cust = components::chip(c, x + 3.0 * (cw_t + space::X1), y, cw_t, 28.0, "T9 ms", false);
    out.hit(Intent::Act(Action::OpenT9(T9Field::DohTimeoutMs)), rc_cust);
    y += 28.0 + space::X2;

    // Stats grid.
    let gw = (w - space::X2) / 2.0;
    let hit_rate = if d.queries_total > 0 { format!("{:.0}%", d.cache_hits as f32 * 100.0 / d.queries_total as f32) } else { "0%".into() };
    components::stat_tile(c, x, y, gw, 58.0, tr(lang, "adblock.stat_queries"), &d.queries_total.to_string(), &format!("{} hits", d.cache_hits), color::PRIMARY);
    components::stat_tile(c, x + gw + space::X2, y, gw, 58.0, tr(lang, "md.doh.cache"), &d.cache_entries.to_string(), &hit_rate, color::TERTIARY);
    y += 58.0 + space::X2;

    // Upstream DNS presets + Custom URL (T9).
    y = components::section_label(c, x, y + 4.0, tr(lang, "md.doh.upstream")) + 4.0;
    let ups = [
        ("Cloudflare", "https://1.1.1.1/dns-query"),
        ("Google", "https://dns.google/dns-query"),
        ("Quad9", "https://dns.quad9.net/dns-query"),
        ("AdGuard", "https://dns.adguard-dns.com/dns-query"),
    ];
    let cw = (w - space::X2) / 2.0;
    for (i, (lbl, url)) in ups.iter().enumerate() {
        let cx = x + (i % 2) as f32 * (cw + space::X2);
        let cy = y + (i / 2) as f32 * 36.0;
        let sel = up == *url;
        let r_ch = components::chip(c, cx, cy, cw, 30.0, lbl, sel);
        out.hit(Intent::Act(Action::DohSetUpstream((*url).into())), r_ch);
    }
    y += 2.0 * 36.0 + space::X1;
    let r_cust = components::button(c, x, y, w, 34.0, tr(lang, "md.doh.custom_url"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::OpenT9(T9Field::DohUpstreamUrl)), r_cust);
    y += 34.0 + space::X2;

    let half = (w - space::X2) / 2.0;
    let r_ref = components::button(c, x, y, half, 36.0, tr(lang, "md.refresh"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::DohRefreshCache), r_ref);
    let r_clr = components::button(c, x + half + space::X2, y, half, 36.0, tr(lang, "md.doh.clear"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::DohClearCache), r_clr);
    y += 36.0 + space::X2;

    if !d.cache_list.is_empty() {
        let rows: Vec<(String, String)> = d
            .cache_list
            .iter()
            .take(8)
            .map(|(dom, tp, ttl)| (dom.clone(), format!("{tp} · {ttl}s")))
            .collect();
        let ref_rows: Vec<(&str, String)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        y = spec_card(c, x, y, w, tr(lang, "md.doh.cache_list"), &ref_rows) + space::X2;
    }
    y += space::X2;

    out.height = y - ctx.y0;
    out
}

pub fn tailscale(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let ts = &s.tailscale;
    let mut out = Out::new();
    let mut y = ctx.y0;

    components::hero_card(c, x, y, w, 96.0);
    c.text(FontId::Sans, "Tailscale VPN", x + 14.0, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let st = if !ts.installed { tr(lang, "md.not_installed") } else if ts.state.is_empty() { "—" } else { ts.state.as_str() };
    let ok = ts.state == "healthy";
    let bw = c.fonts.measure(FontId::Sans, st, type_scale::MICRO) + 14.0;
    components::badge_pill(c, x + w - 14.0 - bw, y + 12.0, st, if ok { color::SUCCESS } else { color::ON_SURFACE_VARIANT }, if ok { color::SUCCESS_CONTAINER } else { color::SURFACE_CONTAINER });
    let ip = ts.ips.first().map(String::as_str).unwrap_or("—");
    c.text(FontId::Digits, ip, x + 14.0, y + 54.0, type_scale::HEADLINE, color::PRIMARY, Align::Left);
    let dns = if ts.dns_name.is_empty() { "—" } else { ts.dns_name.as_str() };
    let dns_fit = components::ellipsize(c, FontId::Sans, dns, type_scale::LABEL, w - 28.0);
    c.text(FontId::Sans, &dns_fit, x + 14.0, y + 78.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    y += 96.0 + space::X2;

    if ts.installed {
        let r = components::list_row(c, x, y, w, Some((Icon::Globe, color::PRIMARY)), tr(lang, "md.ts.enable"), &ts.backend_state, Trailing::Switch(ts.enabled));
        out.hit(Intent::Act(Action::TailscaleToggle), r);
        y += r[3] + space::X2;
    }

    let path = if ts.direct { "Direct P2P" } else if !ts.relay.is_empty() { ts.relay.as_str() } else { "—" };
    let rows = [
        (tr(lang, "md.about.hostname"), if ts.hostname.is_empty() { "—".into() } else { ts.hostname.clone() }),
        (tr(lang, "md.ts.path"), path.into()),
        (tr(lang, "md.ts.version"), if ts.version.is_empty() { "—".into() } else { ts.version.clone() }),
    ];
    y = spec_card(c, x, y, w, "Tailscale", &rows) + space::X2;

    if ts.installed {
        let half = (w - space::X2) / 2.0;
        let r_host = components::button(c, x, y, half, 34.0, tr(lang, "md.ts.hostname_btn"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
        out.hit(Intent::Act(Action::OpenT9(T9Field::TailscaleHostname)), r_host);
        let r_out = components::button(c, x + half + space::X2, y, half, 34.0, tr(lang, "md.ts.logout"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.ts.logout", body_key: "md.confirm.ts_logout", action: Action::TailscaleLogout, danger: true }), r_out);
        y += 34.0 + space::X1;

        if ts.backend_state != "Running" || !ts.login_url.is_empty() {
            let lbl = if ts.login_pending { tr(lang, "md.loading") } else { tr(lang, "md.ts.login_qr") };
            let r_qr = components::button(c, x, y, w, 34.0, lbl, color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
            if !ts.login_pending {
                out.hit(Intent::Act(Action::TailscaleLoginUrl), r_qr);
            }
            y += 34.0 + space::X2;
        }
        if !ts.login_url.is_empty() {
            let qh = components::qr_code(c, x + w / 2.0, y, 168.0, &ts.login_url);
            y += qh + space::X1;
            let url_fit = components::ellipsize(c, FontId::Sans, &ts.login_url, type_scale::MICRO, w);
            c.text(FontId::Sans, &url_fit, x + w / 2.0, y + 12.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Center);
            y += 18.0;
        }
    }
    y += space::X3;

    out.height = y - ctx.y0;
    out
}

pub fn mihomo(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mh = &s.mihomo;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Hero card.
    components::hero_card(c, x, y, w, 92.0);
    c.text(FontId::Sans, "Mihomo Proxy", x + 14.0, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let st = if !mh.installed {
        tr(lang, "md.not_installed")
    } else if mh.safe_mode {
        "Safe Mode"
    } else if mh.running {
        tr(lang, "common.active")
    } else {
        tr(lang, "common.off")
    };
    let bw = c.fonts.measure(FontId::Sans, st, type_scale::MICRO) + 14.0;
    components::badge_pill(c, x + w - 14.0 - bw, y + 12.0, st, if mh.running { color::SUCCESS } else { color::ON_SURFACE_VARIANT }, if mh.running { color::SUCCESS_CONTAINER } else { color::SURFACE_CONTAINER });
    let info = if mh.running {
        format!("{} · {} · {:.1} MB", mh.mode, uptime_str(mh.uptime_secs), mh.memory_kb as f32 / 1024.0)
    } else {
        if mh.version.is_empty() { "—".into() } else { mh.version.clone() }
    };
    c.text(FontId::Sans, &info, x + 14.0, y + 52.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Left);
    if !mh.last_error.is_empty() {
        let err = components::ellipsize(c, FontId::Sans, &mh.last_error, type_scale::MICRO, w - 28.0);
        c.text(FontId::Sans, &err, x + 14.0, y + 74.0, type_scale::MICRO, color::ERROR, Align::Left);
    } else {
        let dns = if mh.dns_override { "DNS override: ON" } else { "DNS override: OFF" };
        c.text(FontId::Sans, dns, x + 14.0, y + 74.0, type_scale::MICRO, color::TERTIARY, Align::Left);
    }
    y += 92.0 + space::X2;

    // Control buttons (Start / Stop / Restart / Panic).
    if mh.installed {
        let half = (w - space::X2) / 2.0;
        let r = if mh.running {
            components::button(c, x, y, half, 36.0, tr(lang, "md.mh.stop"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER)
        } else {
            components::button(c, x, y, half, 36.0, tr(lang, "md.mh.start"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER)
        };
        out.hit(Intent::Act(if mh.running { Action::MihomoStop } else { Action::MihomoStart }), r);
        let r = components::button(c, x + half + space::X2, y, half, 36.0, tr(lang, "md.mh.restart"), color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::Act(Action::MihomoRestart), r);
        y += 36.0 + space::X2;

        let r = components::button(c, x, y, w, 34.0, tr(lang, "md.mh.panic"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.mh.panic", body_key: "md.confirm.panic", action: Action::MihomoPanic, danger: true }), r);
        y += 34.0 + space::X1;

        let half = (w - space::X2) / 2.0;
        let r_logs = components::button(c, x, y, half, 32.0, tr(lang, "md.mh.clear_logs"), color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::Act(Action::MihomoClearLogs), r_logs);
        let r_sm = components::button(
            c,
            x + half + space::X2,
            y,
            half,
            32.0,
            tr(lang, "md.mh.clear_safe"),
            if mh.safe_mode { color::WARNING_CONTAINER } else { color::SURFACE_HIGH },
            if mh.safe_mode { color::WARNING } else { color::ON_SURFACE },
        );
        out.hit(Intent::Act(Action::MihomoClearSafeMode), r_sm);
        y += 32.0 + space::X2;

        // Transparent mode chips.
        y = components::section_label(c, x, y + 4.0, tr(lang, "md.mh.mode")) + 4.0;
        let modes = ["auto", "redirect", "tun", "direct"];
        let cw_m = (w - 3.0 * space::X1) / 4.0;
        for (i, m) in modes.iter().enumerate() {
            let rm = components::chip(c, x + i as f32 * (cw_m + space::X1), y, cw_m, 28.0, m, mh.mode == *m);
            out.hit(Intent::Act(Action::MihomoSetMode((*m).into())), rm);
        }
        y += 28.0 + space::X2;
    }

    // Proxy groups & nodes selector.
    if mh.running {
        y = components::section_label(c, x, y + 10.0, tr(lang, "md.mh.nodes")) + 4.0;
        if mh.groups.is_empty() {
            let r = components::button(c, x, y, w, 36.0, tr(lang, "md.mh.refresh_nodes"), color::SURFACE_HIGH, color::ON_SURFACE);
            out.hit(Intent::Act(Action::MihomoRefreshProxies), r);
            y += 36.0 + space::X2;
        } else {
            for grp in mh.groups.iter().filter(|g| g.selectable && !g.all.is_empty()).take(3) {
                let nodes: Vec<&String> = grp.all.iter().take(6).collect();
                let gh = 42.0 + ((nodes.len() + 1) / 2) as f32 * 34.0;
                let by = titled_card(c, x, y, w, gh, &format!("{} ({})", grp.name, grp.now));
                let cw = (w - 2.0 * theme::CARD_PAD - space::X2) / 2.0;
                for (i, node) in nodes.iter().enumerate() {
                    let row = (i / 2) as f32;
                    let col = (i % 2) as f32;
                    let nx = x + theme::CARD_PAD + col * (cw + space::X2);
                    let ny = by + 4.0 + row * 34.0;
                    let lbl = components::ellipsize(c, FontId::Sans, node, type_scale::LABEL, cw - 12.0);
                    let r = components::chip(c, nx, ny, cw, 28.0, &lbl, *node == &grp.now);
                    out.hit(Intent::Act(Action::MihomoSelectProxy(grp.name.clone(), (*node).clone())), r);
                }
                y += gh + space::X2;
            }
        }
    }

    // Mihomo logs viewer.
    if mh.installed {
        let r_ref_log = components::button(c, x, y, w, 32.0, tr(lang, "md.mh.logs_btn"), color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::Act(Action::MihomoRefreshLogs), r_ref_log);
        y += 32.0 + space::X1;
        if !mh.logs.is_empty() {
            let show = mh.logs.len().min(6);
            let h_log = 36.0 + show as f32 * 14.0;
            let by = titled_card(c, x, y, w, h_log, tr(lang, "md.mh.logs_title")) + 6.0;
            for (i, ln) in mh.logs.iter().rev().take(show).rev().enumerate() {
                let fit = components::ellipsize(c, FontId::Sans, ln, type_scale::MICRO, w - 2.0 * theme::CARD_PAD);
                c.text(FontId::Sans, &fit, x + theme::CARD_PAD, by + i as f32 * 14.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Left);
            }
            y += h_log + space::X2;
        }
    }
    y += space::X2;

    out.height = y - ctx.y0;
    out
}

pub fn sim(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;
    let sim = &s.sim;

    let boxes = components::segmented(c, x, y, w, 32.0, &[tr(lang, "md.sim.tab_info"), tr(lang, "md.sim.tab_pin")], s.draft.sim_sub_tab.min(1) as usize);
    out.hit(Intent::Act(Action::SimSubTab(0)), boxes[0]);
    out.hit(Intent::Act(Action::SimSubTab(1)), boxes[1]);
    y += 32.0 + space::X2;

    let pin_str = if sim.pin_enabled {
        format!("{} ({})", tr(lang, "common.on"), sim.pin_left.max(0))
    } else {
        tr(lang, "common.off").into()
    };

    if s.draft.sim_sub_tab == 0 {
        let dash = |v: &str| if v.is_empty() { "—".to_string() } else { v.to_string() };
        let rows = [
            (tr(lang, "md.sim.operator"), dash(&sim.operator)),
            (tr(lang, "md.sim.state"), dash(&sim.state)),
            ("PIN", pin_str.clone()),
            ("PUK", if sim.puk_left >= 0 { sim.puk_left.to_string() } else { "—".into() }),
            ("MSISDN", dash(&sim.msisdn)),
            ("ICCID", dash(&sim.iccid)),
            ("IMSI", dash(&sim.imsi)),
            ("IMEI", dash(&sim.imei)),
        ];
        y = spec_card(c, x, y, w, tr(lang, "md.detail.sim"), &rows) + space::X2;

        let mod_rows = [
            (tr(lang, "md.sim.op_mode"), dash(&s.modem_operate_mode)),
            (tr(lang, "md.net.pref_mode"), dash(&s.modem_net_select)),
            (tr(lang, "md.sim.lock_trials"), if sim.lock_trials >= 0 { sim.lock_trials.to_string() } else { "—".into() }),
        ];
        y = spec_card(c, x, y, w, "Modem", &mod_rows) + space::X2;

        if s.voice_unlock.supported != Some(false) && s.voice_unlock.loaded {
            let vu_sub = if s.voice_unlock.last_result.is_empty() {
                tr(lang, "md.sim.vu_note").into()
            } else {
                s.voice_unlock.last_result.clone()
            };
            let r = components::list_row(c, x, y, w, Some((Icon::Phone, color::PRIMARY)), tr(lang, "md.sim.vu"), &vu_sub, Trailing::Switch(s.voice_unlock.enabled));
            out.hit(Intent::Act(Action::VoiceUnlockToggle), r);
            y += r[3] + space::X1;
            if !s.voice_unlock.logs.is_empty() {
                let log_rows: Vec<(String, String)> = s
                    .voice_unlock
                    .logs
                    .iter()
                    .take(4)
                    .enumerate()
                    .map(|(i, l)| (format!("#{}", i + 1), l.clone()))
                    .collect();
                let refs: Vec<(&str, String)> = log_rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                y = spec_card(c, x, y, w, tr(lang, "md.sim.vu_log"), &refs) + space::X2;
            }
        }

        // Carrier tools: USSD, STK, APN.
        let r = components::list_row(c, x, y, w, Some((Icon::Phone, color::PRIMARY)), tr(lang, "md.detail.ussd"), tr(lang, "md.ussd.sub"), Trailing::Chevron);
        out.hit(Intent::Detail(Detail::Ussd), r);
        y += r[3] + space::X1;

        let r = components::list_row(c, x, y, w, Some((Icon::Layers, color::TERTIARY)), tr(lang, "md.detail.stk"), tr(lang, "md.stk.sub"), Trailing::Chevron);
        out.hit(Intent::Detail(Detail::Stk), r);
        y += r[3] + space::X1;

        let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::TERTIARY)), tr(lang, "md.detail.apn"), tr(lang, "md.apn.sub"), Trailing::Chevron);
        out.hit(Intent::Detail(Detail::Apn), r);
        y += r[3] + space::X4;
    } else {
        // PIN / PUK management sub-tab.
        let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::WARNING)), tr(lang, "md.detail.sim_pin"), &pin_str, Trailing::Chevron);
        out.hit(Intent::Detail(Detail::SimPin), r);
        y += r[3] + space::X1;

        let mode_lbl = tr(lang, if sim.pin_enabled { "md.sim.pin_disable" } else { "md.sim.pin_enable" });
        let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::PRIMARY)), mode_lbl, tr(lang, "md.sim.pin_mode_note"), Trailing::Switch(sim.pin_enabled));
        out.hit(Intent::Act(Action::OpenT9(T9Field::SimModePin)), r);
        y += r[3] + space::X2;

        // Change PIN form.
        y = components::section_label(c, x, y + 4.0, tr(lang, "md.sim.change_pin")) + 4.0;
        let old_mask = if s.draft.sim_old_pin.is_empty() { tr(lang, "md.t9.tap_enter").into() } else { "*".repeat(s.draft.sim_old_pin.len()) };
        let r1 = components::list_row(c, x, y, w, None, tr(lang, "md.sim.old_pin"), &old_mask, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::SimChangeOldPin)), r1);
        y += r1[3] + space::X1;

        let new_mask = if s.draft.sim_new_pin.is_empty() { tr(lang, "md.t9.tap_enter").into() } else { "*".repeat(s.draft.sim_new_pin.len()) };
        let r2 = components::list_row(c, x, y, w, None, tr(lang, "md.sim.new_pin"), &new_mask, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::SimChangeNewPin)), r2);
        y += r2[3] + space::X1;

        let r_chg = components::button(c, x, y, w, 34.0, tr(lang, "md.sim.change_pin_btn"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
        out.hit(Intent::Act(Action::SimPinChangeSubmit), r_chg);
        y += 34.0 + space::X2;

        // PUK Unlock form.
        y = components::section_label(c, x, y + 4.0, tr(lang, "md.sim.puk_unlock")) + 4.0;
        let puk_lbl = if s.draft.sim_puk.is_empty() { tr(lang, "md.t9.tap_enter") } else { s.draft.sim_puk.as_str() };
        let r3 = components::list_row(c, x, y, w, None, "PUK", puk_lbl, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::SimPukCode)), r3);
        y += r3[3] + space::X1;

        let pnew_mask = if s.draft.sim_puk_new_pin.is_empty() { tr(lang, "md.t9.tap_enter").into() } else { "*".repeat(s.draft.sim_puk_new_pin.len()) };
        let r4 = components::list_row(c, x, y, w, None, tr(lang, "md.sim.new_pin"), &pnew_mask, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::SimPukNewPin)), r4);
        y += r4[3] + space::X1;

        let r_puk = components::button(c, x, y, w, 34.0, tr(lang, "md.sim.puk_btn"), color::WARNING_CONTAINER, color::WARNING);
        out.hit(Intent::Act(Action::SimPukSubmit), r_puk);
        y += 34.0 + space::X2;

        let nck_sub = if sim.lock_trials >= 0 { format!("NCK ({} tries)", sim.lock_trials) } else { "SIM Lock NCK".into() };
        let r_nck = components::list_row(c, x, y, w, Some((Icon::Lock, color::TERTIARY)), tr(lang, "md.sim.unlock_nck"), &nck_sub, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::SimUnlockNck)), r_nck);
        y += r_nck[3] + space::X3;
    }

    out.height = y - ctx.y0;
    out
}

pub fn operators(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;
    let op = &s.op_scan;

    // Hero card: current operator, roaming status & action progress.
    components::hero_card(c, x, y, w, 92.0);
    let cur_name = if s.carrier.is_empty() { tr(lang, "common.no_service") } else { s.carrier.as_str() };
    let cur_fit = components::ellipsize(c, FontId::Sans, cur_name, type_scale::TITLE, w - 90.0);
    c.text(FontId::Sans, &cur_fit, x + 14.0, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    if s.roaming {
        let rlbl = tr(lang, "network.roaming");
        let bw = c.fonts.measure(FontId::Sans, rlbl, type_scale::MICRO) + 14.0;
        components::badge_pill(c, x + w - 14.0 - bw, y + 12.0, rlbl, color::WARNING, color::WARNING_CONTAINER);
    }
    let state_txt = if op.scanning {
        tr(lang, "md.op.scanning")
    } else if !op.registering.is_empty() {
        tr(lang, "md.op.registering")
    } else {
        tr(lang, "md.op.hint")
    };
    let state_fit = components::ellipsize(c, FontId::Sans, state_txt, type_scale::LABEL, w - 28.0);
    c.text(FontId::Sans, &state_fit, x + 14.0, y + 50.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let band = if s.band.is_empty() { "—" } else { s.band.as_str() };
    c.text(FontId::Digits, &format!("{} · {}", s.net_type, band), x + 14.0, y + 74.0, type_scale::BODY, color::PRIMARY, Align::Left);
    let mode_lbl = tr(lang, if op.manual_mode { "md.op.mode_manual" } else { "md.op.mode_auto" });
    let mode_fg = if op.manual_mode { color::WARNING } else { color::ON_SURFACE_VARIANT };
    c.text(FontId::Sans, mode_lbl, x + w - 14.0, y + 74.0, type_scale::MICRO, mode_fg, Align::Right);
    y += 92.0 + space::X2;

    // Auto-select restore + manual scan buttons, plus Mobile Data switch.
    let busy = op.scanning || !op.registering.is_empty();
    let half = (w - space::X1) / 2.0;
    let r_auto = components::button(c, x, y, half, 38.0, tr(lang, "md.op.auto_btn"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    let scan_lbl = if op.scanning { tr(lang, "wifi.scanning") } else { tr(lang, "md.op.scan_btn") };
    let r_scan = components::button(c, x + half + space::X1, y, half, 38.0, scan_lbl, color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    if !busy {
        out.hit(Intent::Act(Action::OperatorAuto), r_auto);
        out.hit(Intent::Act(Action::OperatorScan), r_scan);
    }
    y += 38.0 + space::X1;

    // On ZTE firmware, PLMN scanning often requires mobile data to be disconnected first.
    let data_note = tr(lang, if s.modem_data_on { "md.op.data_off_hint" } else { "common.off" });
    let r_data = components::list_row(c, x, y, w, Some((Icon::Signal, if s.modem_data_on { color::PRIMARY } else { color::ON_SURFACE_VARIANT })), tr(lang, "md.net.mobile_data"), data_note, Trailing::Switch(s.modem_data_on));
    if !busy {
        out.hit(Intent::Act(Action::ModemDataToggle), r_data);
    }
    y += r_data[3] + space::X2;

    if !op.last_error.is_empty() && !op.scanning {
        c.rrect(x, y, w, 52.0, shape::LARGE, color::ERROR_CONTAINER);
        let msg = format!("{} ({})", tr(lang, "md.toast.op_scan_fail"), op.last_error);
        let m_fit = components::ellipsize(c, FontId::Sans, &msg, type_scale::LABEL, w - 24.0);
        c.text(FontId::Sans, &m_fit, x + 12.0, y + 20.0, type_scale::LABEL, color::ON_ERROR_CONTAINER, Align::Left);
        let h_fit = components::ellipsize(c, FontId::Sans, tr(lang, "md.op.err_hint"), type_scale::MICRO, w - 24.0);
        c.text(FontId::Sans, &h_fit, x + 12.0, y + 38.0, type_scale::MICRO, color::ON_ERROR_CONTAINER, Align::Left);
        y += 52.0 + space::X2;
    }

    // Operator scan results.
    y = components::section_label(c, x, y + 8.0, tr(lang, "md.op.list_title")) + 4.0;
    if op.scanning {
        let scan_line = if op.scan_status.is_empty() {
            tr(lang, "md.op.scanning").to_string()
        } else {
            format!("{} [{}]", tr(lang, "md.op.scanning"), op.scan_status)
        };
        let fit = components::ellipsize(c, FontId::Sans, &scan_line, type_scale::LABEL, w - 16.0);
        c.text(FontId::Sans, &fit, x + w / 2.0, y + 24.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
        y += 42.0;
    } else if op.operators.is_empty() {
        let hint = if op.loaded { tr(lang, "md.op.empty") } else { tr(lang, "md.op.prompt") };
        c.text(FontId::Sans, hint, x + w / 2.0, y + 24.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
        y += 42.0;
    } else {
        for entry in &op.operators {
            let is_cur = entry.status == "current";
            let is_forb = entry.status == "forbidden";
            let is_reg = !op.registering.is_empty() && op.registering == entry.mcc_mnc;
            let tint = if is_cur {
                color::SUCCESS
            } else if is_forb {
                color::ERROR
            } else {
                color::PRIMARY
            };
            let rat_lbl = match entry.rat.as_str() {
                "0" | "1" | "3" => "2G",
                "2" | "4" | "5" | "6" => "3G",
                "7" | "9" => "4G LTE",
                "10" | "11" | "12" | "13" => "5G",
                "" => "—",
                other => other,
            };
            let title = format!("{} ({})", entry.name, rat_lbl);
            let mcc = if entry.mcc_mnc.is_empty() { "—" } else { entry.mcc_mnc.as_str() };
            let sub = if is_cur && !op.manual_mode {
                format!("PLMN {mcc} · {}", tr(lang, "wifi.state_connected"))
            } else {
                format!("PLMN {mcc}")
            };
            let right = if is_reg {
                tr(lang, "md.op.reg_short")
            } else if is_cur && !op.manual_mode {
                tr(lang, "md.op.lock_cur")
            } else if is_cur {
                tr(lang, "wifi.state_connected")
            } else if is_forb {
                tr(lang, "md.op.forbidden")
            } else {
                tr(lang, "wifi.state_connect")
            };
            let r = components::list_row(c, x, y, w, Some((Icon::Globe, tint)), &title, &sub, Trailing::Value(right));
            if !is_forb && !op.scanning && op.registering.is_empty() {
                out.hit(Intent::Act(Action::OperatorRegister(entry.mcc_mnc.clone(), entry.rat.clone(), entry.name.clone())), r);
            }
            y += r[3] + space::X1;
        }
    }
    y += space::X3;

    out.height = y - ctx.y0;
    out
}

pub fn netdiag(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;
    let n = &s.net_ifaces;

    let dash = |v: &str| if v.is_empty() { "—".to_string() } else { v.to_string() };
    let rmnet_val = if n.rmnet_up || n.rmnet_rx_bytes > 0 {
        format!("{:.1} / {:.1} MB", n.rmnet_rx_bytes as f64 / 1_048_576.0, n.rmnet_tx_bytes as f64 / 1_048_576.0)
    } else {
        tr(lang, "common.off").into()
    };
    let if_rows = [
        ("LAN IP", dash(&n.lan_ip)),
        ("WAN IPv4", if n.wan_up { format!("{} ({})", dash(&n.wan_ip), n.wan_proto) } else { tr(lang, "common.off").into() }),
        ("WAN IPv6", if n.wan6_up { dash(&n.wan6_ip) } else { tr(lang, "common.off").into() }),
        ("RMNET Rx/Tx", rmnet_val),
        ("WatchLink", if s.remote_mode.is_empty() { tr(lang, "remote.standby").into() } else { s.remote_mode.clone() }),
        (tr(lang, "pair.paired_devices"), s.paired_phones.to_string()),
    ];
    y = spec_card(c, x, y, w, tr(lang, "md.net.ifaces"), &if_rows) + space::X2;

    if s.router_sec.loaded {
        y = components::section_label(c, x, y + 8.0, tr(lang, "md.net.router_sec")) + 4.0;
        let toggles: [(&str, &str, bool, Action); 3] = [
            (tr(lang, "md.net.firewall"), tr(lang, "md.net.firewall_note"), s.router_sec.fw_enabled, Action::FirewallToggle),
            ("UPnP", tr(lang, "md.net.upnp_note"), s.router_sec.upnp_enabled, Action::UpnpToggle),
            ("Smart QoS", tr(lang, "md.net.qos_note"), s.router_sec.qos_enabled, Action::QosToggle),
        ];
        for (title, note, on, act) in toggles {
            let r = components::list_row(c, x, y, w, Some((Icon::Shield, if on { color::PRIMARY } else { color::ON_SURFACE_VARIANT })), title, note, Trailing::Switch(on));
            out.hit(Intent::Act(act), r);
            y += r[3] + space::X1;
        }
        y += space::X1;
    }

    if s.watchdog.oos_supported == Some(true) || s.watchdog.cw_supported == Some(true) {
        y = components::section_label(c, x, y + 8.0, tr(lang, "md.net.watchdogs")) + 4.0;
        if s.watchdog.oos_supported == Some(true) {
            let sub = format!("{} · {} min", s.watchdog.oos_state, s.watchdog.oos_grace_min);
            let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::TERTIARY)), tr(lang, "md.net.oos"), &sub, Trailing::Switch(s.watchdog.oos_enabled));
            out.hit(Intent::Act(Action::OosPolicyToggle), r);
            y += r[3] + space::X1;
        }
        if s.watchdog.cw_supported == Some(true) {
            let sub = if s.watchdog.cw_state.is_empty() { tr(lang, "md.net.cw_note").into() } else { s.watchdog.cw_state.clone() };
            let r = components::list_row(c, x, y, w, Some((Icon::Refresh, color::PRIMARY)), tr(lang, "md.net.cw"), &sub, Trailing::Switch(s.watchdog.cw_enabled));
            out.hit(Intent::Act(Action::ConnWatchdogToggle), r);
            y += r[3] + space::X1;
        }
    }

    let ping_sub = match s.router_cfg.lan_ping_ms {
        Some(ms) => format!("{:.2} ms ({})", ms, s.router_cfg.lan_ping_host),
        None => tr(lang, "md.net.lan_ping_note").into(),
    };
    let r_ping = components::list_row(c, x, y, w, Some((Icon::Signal, color::TERTIARY)), tr(lang, "md.net.lan_ping"), &ping_sub, Trailing::Chevron);
    out.hit(Intent::Act(Action::LanPingRun), r_ping);
    y += r_ping[3] + space::X1;

    let lan_spd_sub = if s.router_cfg.lan_testing {
        tr(lang, "md.loading").into()
    } else if let (Some(dl), Some(ul)) = (s.router_cfg.lan_dl_mbps, s.router_cfg.lan_ul_mbps) {
        format!("↓ {dl:.0} · ↑ {ul:.0} Mbps")
    } else {
        tr(lang, "md.net.lan_speed_note").into()
    };
    let r_lspd = components::list_row(c, x, y, w, Some((Icon::Signal, color::PRIMARY)), tr(lang, "md.net.lan_speed"), &lan_spd_sub, Trailing::Chevron);
    if !s.router_cfg.lan_testing {
        out.hit(Intent::Act(Action::LanSpeedRun), r_lspd);
    }
    y += r_lspd[3] + space::X1;

    let r_cfg = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.detail.router_cfg"), tr(lang, "md.router.sub"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::RouterCfg), r_cfg);
    y += r_cfg[3] + space::X3;

    out.height = y - ctx.y0;
    out
}

pub fn band_lock(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;
    let is_nr = s.band_lock.tab_nr;
    let selected = if is_nr { &s.band_lock.nr } else { &s.band_lock.lte };

    let bands = device_bands_for(is_nr, s);

    // Hero summary: currently active modem bands + detected MU5250 variant & lock mode.
    components::hero_card(c, x, y, w, 74.0);
    let active_lbl = if s.band.is_empty() { "—" } else { s.band.as_str() };
    let active_raw = format!("{}: {}", tr(lang, "md.bands.active"), active_lbl);
    let active_fit = components::ellipsize(c, FontId::Sans, &active_raw, type_scale::TITLE, w - 28.0);
    c.text(FontId::Sans, &active_fit, x + 14.0, y + 26.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let variant_lbl = match s.device_sys.variant.as_str() {
        "international" => "MU5250 (EU/Global)",
        "hongkong" => "MU5250 (HK)",
        "mainland" => "MU5250 (CN)",
        _ => "MU5250",
    };
    let is_custom = if is_nr { s.band_lock.nr_custom } else { s.band_lock.lte_custom };
    let mode_lbl = tr(lang, if is_custom { "md.bands.mode_custom" } else { "md.bands.mode_all" });
    let sub_raw = format!("{variant_lbl} · {mode_lbl}");
    let sub_fit = components::ellipsize(c, FontId::Sans, &sub_raw, type_scale::LABEL, w - 28.0);
    c.text(FontId::Sans, &sub_fit, x + 14.0, y + 48.0, type_scale::LABEL, if is_custom { color::PRIMARY } else { color::ON_SURFACE_VARIANT }, Align::Left);
    y += 74.0 + space::X2;

    // LTE (4G) vs NR (5G) switcher.
    let seg_labels = [
        format!("LTE 4G ({})", s.band_lock.lte.len()),
        format!("5G NR ({})", s.band_lock.nr.len()),
    ];
    let seg_refs: [&str; 2] = [&seg_labels[0], &seg_labels[1]];
    let boxes = components::segmented(c, x, y, w, 34.0, &seg_refs, if is_nr { 1 } else { 0 });
    out.hit(Intent::Act(Action::BandLockTab(false)), boxes[0]);
    out.hit(Intent::Act(Action::BandLockTab(true)), boxes[1]);
    y += 34.0 + space::X2;

    // Quick tools: Select All / Clear / Apply.
    let bw = (w - 2.0 * space::X2) / 3.0;
    let r = components::button(c, x, y, bw, 34.0, tr(lang, "md.bands.all"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::BandSelectAll(is_nr)), r);
    let r = components::button(c, x + bw + space::X2, y, bw, 34.0, tr(lang, "md.bands.clear"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::BandSelectClear(is_nr)), r);
    let dirty = if is_nr { s.band_lock.dirty_nr } else { s.band_lock.dirty_lte };
    let apply_lbl = if selected.is_empty() {
        tr(lang, "md.bands.apply").to_string()
    } else if dirty {
        format!("{} ({})*", tr(lang, "md.bands.apply"), selected.len())
    } else {
        format!("{} ({})", tr(lang, "md.bands.apply"), selected.len())
    };
    let (apply_bg, apply_fg) = if dirty {
        (color::PRIMARY, color::ON_PRIMARY)
    } else {
        (color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER)
    };
    let r = components::button(c, x + 2.0 * (bw + space::X2), y, bw, 34.0, &apply_lbl, apply_bg, apply_fg);
    out.hit(Intent::Act(Action::BandApply(is_nr)), r);
    y += 34.0 + space::X2;

    // 3-column technician band grid: "B20" + "FDD" on line 1, "800 MHz" + live dot on line 2.
    let prefix = if is_nr { "n" } else { "B" };
    let cols = 3usize;
    let tw = (w - space::X1 * (cols as f32 - 1.0)) / cols as f32;
    let th = 44.0;
    for (i, (code, freq, duplex)) in bands.iter().enumerate() {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        let bx = x + col * (tw + space::X1);
        let by = y + row * (th + space::X1);
        let on = selected.iter().any(|b| b == code);
        let name = format!("{prefix}{code}");
        let is_live = s.carriers.iter().any(|car| car.band.eq_ignore_ascii_case(&name));
        let fill = if on { color::PRIMARY_CONTAINER } else { color::SURFACE_CONTAINER };
        let border = if on { color::PRIMARY } else { color::OUTLINE_VARIANT };
        c.rrect(bx, by, tw, th, shape::MEDIUM, fill);
        c.stroke_path(&crate::gfx::rounded_rect(bx + 0.5, by + 0.5, tw - 1.0, th - 1.0, shape::MEDIUM), border, 1.0);

        let fg = if on { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE };
        let dup_col = if on {
            color::ON_PRIMARY_CONTAINER.alpha(0.85)
        } else if *duplex == "TDD" {
            color::TERTIARY
        } else if *duplex == "SDL" {
            color::WARNING
        } else {
            color::PRIMARY
        };
        c.text(FontId::Digits, &name, bx + 8.0, by + 19.0, type_scale::TITLE, fg, Align::Left);
        if !duplex.is_empty() {
            c.text(FontId::Sans, duplex, bx + tw - 8.0, by + 18.0, type_scale::MICRO, dup_col, Align::Right);
        }
        let f_col = if on { color::ON_PRIMARY_CONTAINER.alpha(0.85) } else { color::ON_SURFACE_VARIANT };
        c.text(FontId::Sans, freq, bx + 8.0, by + 35.0, type_scale::LABEL, f_col, Align::Left);
        if is_live {
            c.circle(bx + tw - 11.0, by + 32.0, 3.5, color::SUCCESS);
        }

        out.hit(Intent::Act(Action::BandSelectToggle(is_nr, code.clone())), [bx, by, tw, th]);
    }
    let rows = (bands.len() + cols - 1) / cols;
    y += rows as f32 * (th + space::X1) + space::X2;

    // Reset all bands to factory defaults.
    let r = components::button(c, x, y, w, 38.0, tr(lang, "md.signal.reset_bands"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.signal.reset_bands", body_key: "md.confirm.reset_bands", action: Action::CellBandReset, danger: true }), r);
    y += 38.0 + space::X4;

    out.height = y - ctx.y0;
    out
}

pub fn speedtest(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let st = &s.speedtest;
    let mut out = Out::new();
    let mut y = ctx.y0;
    let running = matches!(st.phase.as_str(), "latency" | "download" | "upload");

    // Hero card: active carriers/bandwidth header, live throughput gauge, phase badge, server & progress.
    components::hero_card(c, x, y, w, 128.0);
    let phase_lbl = match st.phase.as_str() {
        "latency" => tr(lang, "md.st.phase_ping"),
        "download" => tr(lang, "md.st.phase_dl"),
        "upload" => tr(lang, "md.st.phase_ul"),
        "done" | "complete" => tr(lang, "md.st.phase_done"),
        "error" => tr(lang, "md.st.phase_err"),
        _ => tr(lang, "md.st.phase_idle"),
    };
    let bw = c.fonts.measure(FontId::Sans, phase_lbl, type_scale::MICRO) + 14.0;
    let (p_fg, p_bg) = if running {
        (color::PRIMARY, color::PRIMARY_CONTAINER)
    } else if st.phase == "error" {
        (color::ERROR, color::ERROR_CONTAINER)
    } else {
        (color::SUCCESS, color::SUCCESS_CONTAINER)
    };
    let total_bw: f32 = if !s.carriers.is_empty() {
        model::carriers_bw(&s.carriers)
    } else {
        s.bandwidth_mhz
    };
    let carrier_info = if !s.carriers.is_empty() {
        let list: Vec<&str> = s.carriers.iter().map(|car| car.band.as_str()).collect();
        let joined = list.join("+");
        if total_bw > 0.0 {
            format!("{joined} · {total_bw:.0} MHz")
        } else {
            joined
        }
    } else {
        let b = if s.band.is_empty() { "—" } else { s.band.as_str() };
        if total_bw > 0.0 {
            format!("{} · {b} · {total_bw:.0} MHz", s.net_type)
        } else {
            format!("{} · {b}", s.net_type)
        }
    };
    let car_fit = components::ellipsize(c, FontId::Digits, &carrier_info, type_scale::LABEL, (w - 34.0 - bw).max(40.0));
    c.text(FontId::Digits, &car_fit, x + 14.0, y + 23.0, type_scale::LABEL, color::TERTIARY, Align::Left);
    components::badge_pill(c, x + w - 14.0 - bw, y + 12.0, phase_lbl, p_fg, p_bg);

    let main_mbps = if running { st.live_mbps } else { st.download_mbps.unwrap_or(0.0) };
    let num_col = if st.phase == "upload" { color::TERTIARY } else { color::PRIMARY };
    components::big_number(c, x + 14.0, y + 60.0, &format!("{main_mbps:.1}"), "Mbps", num_col, Align::Left);
    let srv_txt = if st.server.is_empty() { tr(lang, "md.st.auto_srv") } else { st.server.as_str() };
    let srv_fit = components::ellipsize(c, FontId::Sans, srv_txt, type_scale::LABEL, w - 28.0);
    c.text(FontId::Sans, &srv_fit, x + 14.0, y + 84.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    components::progress(c, x + 14.0, y + 98.0, w - 28.0, 6.0, st.progress as f32 / 100.0, if st.phase == "error" { color::ERROR } else { color::PRIMARY });
    c.text(FontId::Digits, &format!("{}%", st.progress), x + w - 14.0, y + 118.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Right);
    y += 128.0 + space::X2;

    if !st.error.is_empty() {
        c.rrect(x, y, w, 40.0, shape::LARGE, color::ERROR_CONTAINER);
        let fit = components::ellipsize(c, FontId::Sans, &st.error, type_scale::LABEL, w - 24.0);
        c.text(FontId::Sans, &fit, x + 12.0, y + 25.0, type_scale::LABEL, color::ON_ERROR_CONTAINER, Align::Left);
        y += 40.0 + space::X2;
    }

    // 3 result stat tiles: Ping, Download, Upload.
    let tw = (w - 2.0 * space::X2) / 3.0;
    let ping_v = st.ping_ms.map(|v| format!("{v:.0} ms")).unwrap_or_else(|| "—".into());
    let jitter_sub = st.jitter_ms.map(|v| format!("±{v:.1} ms")).unwrap_or_default();
    let dl_v = st.download_mbps.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
    let ul_v = st.upload_mbps.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
    components::stat_tile(c, x, y, tw, 60.0, "Ping", &ping_v, &jitter_sub, color::WARNING);
    components::stat_tile(c, x + tw + space::X2, y, tw, 60.0, "DL Mbps", &dl_v, "", color::PRIMARY);
    components::stat_tile(c, x + 2.0 * (tw + space::X2), y, tw, 60.0, "UL Mbps", &ul_v, "", color::TERTIARY);
    y += 60.0 + space::X2;

    // Start / Stop button.
    let (lbl, fill, fg, act) = if running {
        (tr(lang, "md.st.stop"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER, Action::SpeedtestStop)
    } else {
        (tr(lang, "md.st.start"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER, Action::SpeedtestStart)
    };
    let r = components::button(c, x, y, w, 40.0, lbl, fill, fg);
    out.hit(Intent::Act(act), r);
    y += 40.0 + space::X2;

    // Server list.
    y = components::section_label(c, x, y + 8.0, tr(lang, "md.st.servers")) + 4.0;
    let r = components::list_row(
        c, x, y, w,
        Some((Icon::Globe, if st.selected_server_id.is_none() { color::PRIMARY } else { color::ON_SURFACE_VARIANT })),
        tr(lang, "md.st.auto_srv"),
        tr(lang, "md.st.auto_srv_note"),
        if st.selected_server_id.is_none() { Trailing::Value("✓") } else { Trailing::None },
    );
    if !running { out.hit(Intent::Act(Action::SpeedtestSelectServer(None)), r); }
    y += r[3] + space::X1;
    for srv in st.servers.iter().take(6) {
        let sel = st.selected_server_id == Some(srv.id);
        let r = components::list_row(
            c, x, y, w,
            Some((Icon::Globe, if sel { color::PRIMARY } else { color::ON_SURFACE_VARIANT })),
            &srv.sponsor,
            &format!("{} ({})", srv.name, srv.country),
            if sel { Trailing::Value("✓") } else { Trailing::None },
        );
        if !running { out.hit(Intent::Act(Action::SpeedtestSelectServer(Some(srv.id))), r); }
        y += r[3] + space::X1;
    }
    let r = components::button(c, x, y + 4.0, w, 36.0, tr(lang, "md.refresh"), color::SURFACE_HIGH, color::ON_SURFACE);
    if !running { out.hit(Intent::Act(Action::SpeedtestRefreshServers), r); }
    y += 40.0 + space::X4;

    out.height = y - ctx.y0;
    out
}

pub fn signal_detect(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let sd = &s.signal_detect;
    let mut out = Out::new();
    let mut y = ctx.y0;

    components::hero_card(c, x, y, w, 100.0);
    let band = if s.band.is_empty() { "—" } else { s.band.as_str() };
    c.text(FontId::Sans, &format!("{} · {band}", s.net_type), x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    components::big_number(c, x + 14.0, y + 60.0, &format!("{:.0}", s.rsrp), &format!("dBm · SINR {:.1}", s.sinr), color::PRIMARY, Align::Left);
    components::progress(c, x + 14.0, y + 76.0, w - 28.0, 6.0, sd.progress as f32 / 100.0, if sd.running { color::PRIMARY } else { color::TERTIARY });
    c.text(FontId::Digits, &format!("{}%", sd.progress), x + w - 14.0, y + 92.0, type_scale::MICRO, color::ON_SURFACE_VARIANT, Align::Right);
    y += 100.0 + space::X2;

    let (lbl, fill, fg, act) = if sd.running {
        (tr(lang, "md.st.stop"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER, Action::SignalDetectStop)
    } else {
        (tr(lang, "md.sigdetect.start"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER, Action::SignalDetectStart)
    };
    let r = components::button(c, x, y, w, 40.0, lbl, fill, fg);
    out.hit(Intent::Act(act), r);
    y += 40.0 + space::X2;

    y = components::section_label(c, x, y + 8.0, tr(lang, "md.sigdetect.results")) + 4.0;
    if sd.results.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.sigdetect.empty"), x + w / 2.0, y + 22.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
        y += 38.0;
    } else {
        for e in sd.results.iter().take(12) {
            let freq_s = model::band_freq(&e.band).map(|f| format!(" {}", f.trim_end_matches(" MHz"))).unwrap_or_default();
            let title = format!("{} {}{} · PCI {}", e.rat, e.band, freq_s, e.pci);
            let sub = format!("EARFCN {} · RSRP {} dBm · SINR {}", e.earfcn, e.rsrp, e.sinr);
            let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::TERTIARY)), &title, &sub, Trailing::Chevron);
            if !e.pci.is_empty() && !e.earfcn.is_empty() {
                out.hit(Intent::AskConfirm(ConfirmReq {
                    title_key: "md.signal.lock_pci",
                    body_key: "md.confirm.lock_pci",
                    action: Action::CellLockNeighbor(e.rat.clone(), e.pci.clone(), e.earfcn.clone()),
                    danger: true,
                }), r);
            }
            y += r[3] + space::X1;
        }
    }

    // Manual Cell Lock (PCI + EARFCN/ARFCN via T9).
    y = components::section_label(c, x, y + 8.0, tr(lang, "md.cell.manual_lock")) + 4.0;
    let half = (w - space::X2) / 2.0;
    let lte_pci = if s.draft.cell_lte_pci.is_empty() { s.cell_ext.lte_pci.as_str() } else { s.draft.cell_lte_pci.as_str() };
    let lte_earfcn = if s.draft.cell_lte_earfcn.is_empty() { s.cell_ext.lte_earfcn.as_str() } else { s.draft.cell_lte_earfcn.as_str() };
    let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::PRIMARY)), "LTE PCI", if lte_pci.is_empty() { "—" } else { lte_pci }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::CellLtePci)), r);
    y += r[3] + space::X1;
    let r = components::list_row(c, x, y, w, None, "LTE EARFCN", if lte_earfcn.is_empty() { "—" } else { lte_earfcn }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::CellLteEarfcn)), r);
    y += r[3] + space::X1;
    let r_lte = components::button(c, x, y, half, 34.0, tr(lang, "md.cell.lock_lte"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::CellLockLteDraft), r_lte);
    let r_rst = components::button(c, x + half + space::X2, y, half, 34.0, tr(lang, "md.signal.reset_cell"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.signal.reset_cell", body_key: "md.confirm.reset_cell", action: Action::CellLockReset, danger: true }), r_rst);
    y += 34.0 + space::X2;

    let nr_pci = if s.draft.cell_nr_pci.is_empty() { s.cell_ext.nr_pci.as_str() } else { s.draft.cell_nr_pci.as_str() };
    let nr_arfcn = if s.draft.cell_nr_arfcn.is_empty() { s.cell_ext.nr_earfcn.as_str() } else { s.draft.cell_nr_arfcn.as_str() };
    let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::TERTIARY)), "5G NR PCI", if nr_pci.is_empty() { "—" } else { nr_pci }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::CellNrPci)), r);
    y += r[3] + space::X1;
    let r = components::list_row(c, x, y, w, None, "5G NR ARFCN", if nr_arfcn.is_empty() { "—" } else { nr_arfcn }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::CellNrArfcn)), r);
    y += r[3] + space::X1;
    let nr_band = if s.draft.cell_nr_band.is_empty() { "Auto" } else { s.draft.cell_nr_band.as_str() };
    let r = components::list_row(c, x, y, w, None, "5G NR Band", nr_band, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::CellNrBand)), r);
    y += r[3] + space::X1;
    let r_nr = components::button(c, x, y, w, 34.0, tr(lang, "md.cell.lock_nr"), color::TERTIARY_CONTAINER, color::ON_TERTIARY_CONTAINER);
    out.hit(Intent::Act(Action::CellLockNrDraft), r_nr);
    y += 34.0 + space::X2;

    // Smart Tower Connect (STC) parameters tuning.
    y = components::section_label(c, x, y + 6.0, "Smart Tower Connect") + 4.0;
    let sp = &s.stc_params;
    for (idx, lbl, val, step) in [
        (0u8, "LTE timer (s)", sp.lte_timer, 5),
        (1u8, "NR timer (s)", sp.nrsa_timer, 5),
        (2u8, "LTE max", sp.lte_max, 1),
        (3u8, "NR max", sp.nrsa_max, 1),
    ] {
        components::card(c, x, y, w, 40.0);
        c.text(FontId::Sans, lbl, x + 12.0, y + 25.0, type_scale::BODY, color::ON_SURFACE, Align::Left);
        let rm = components::button(c, x + w - 122.0, y + 6.0, 34.0, 28.0, "-", color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::Act(Action::StcParamStep(idx, -step)), rm);
        c.text(FontId::Digits, &val.to_string(), x + w - 66.0, y + 25.0, type_scale::BODY, color::PRIMARY, Align::Center);
        let rp = components::button(c, x + w - 44.0, y + 6.0, 34.0, 28.0, "+", color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::Act(Action::StcParamStep(idx, step)), rp);
        y += 40.0 + space::X1;
    }
    let r_stc_s = components::button(c, x, y, half, 34.0, tr(lang, "md.stc.save"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::StcParamsSave), r_stc_s);
    let r_stc_r = components::button(c, x + half + space::X2, y, half, 34.0, tr(lang, "md.signal.stc_reset"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::AskConfirm(ConfirmReq { title_key: "md.signal.stc_reset", body_key: "md.confirm.stc_reset", action: Action::StcReset, danger: true }), r_stc_r);
    y += 34.0 + space::X3;

    out.height = y - ctx.y0;
    out
}

pub fn apn(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let apn = &s.apn;
    let mut out = Out::new();
    let mut y = ctx.y0;

    y = components::section_label(c, x, y + 6.0, tr(lang, "md.apn.mode")) + 4.0;
    let boxes = components::segmented(c, x, y, w, 34.0, &[tr(lang, "md.bands.auto_short"), tr(lang, "md.apn.manual")], if apn.manual { 1 } else { 0 });
    out.hit(Intent::Act(Action::ApnModeSet(false)), boxes[0]);
    out.hit(Intent::Act(Action::ApnModeSet(true)), boxes[1]);
    y += 34.0 + space::X2;

    if !apn.manual && !apn.auto_profiles.is_empty() {
        y = components::section_label(c, x, y + 6.0, tr(lang, "md.apn.auto_list")) + 4.0;
        for p in &apn.auto_profiles {
            let pdp = match p.pdp_type { 1 => "IPv4", 2 => "IPv6", _ => "IPv4v6" };
            let r = components::list_row(
                c, x, y, w,
                Some((Icon::Globe, if p.active { color::SUCCESS } else { color::ON_SURFACE_VARIANT })),
                if p.name.is_empty() { p.apn.as_str() } else { p.name.as_str() },
                &format!("{} · {pdp}", p.apn),
                if p.active { Trailing::Value("✓") } else { Trailing::None },
            );
            y += r[3] + space::X1;
        }
        y += space::X1;
    }

    y = components::section_label(c, x, y + 6.0, tr(lang, "md.apn.profiles")) + 4.0;
    if apn.profiles.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.apn.empty"), x + w / 2.0, y + 22.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
        y += 38.0;
    } else {
        for p in &apn.profiles {
            let pdp = match p.pdp_type { 1 => "IPv4", 2 => "IPv6", _ => "IPv4v6" };
            let trailing = if p.active {
                Trailing::Value("✓")
            } else if apn.manual {
                Trailing::Chevron
            } else {
                Trailing::None
            };
            let r = components::list_row(
                c, x, y, w,
                Some((Icon::Tune, if p.active { color::PRIMARY } else { color::ON_SURFACE_VARIANT })),
                if p.name.is_empty() { p.apn.as_str() } else { p.name.as_str() },
                &format!("{} · {pdp}", p.apn),
                trailing,
            );
            if apn.manual && !p.active {
                out.hit(Intent::Act(Action::ApnActivate(p.id.clone())), r);
            }
            y += r[3] + space::X1;
            if !p.active {
                let r_del = components::button(c, x, y, w, 28.0, tr(lang, "md.apn.delete"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
                out.hit(Intent::AskConfirm(ConfirmReq {
                    title_key: "md.apn.delete",
                    body_key: "md.confirm.apn_delete",
                    action: Action::ApnDelete(p.id.clone()),
                    danger: true,
                }), r_del);
                y += 28.0 + space::X2;
            }
        }
    }

    // Create new APN profile (with T9).
    y = components::section_label(c, x, y + 6.0, tr(lang, "md.apn.new_title")) + 4.0;
    let name_s = if s.draft.apn_name.is_empty() { tr(lang, "md.t9.tap_enter") } else { s.draft.apn_name.as_str() };
    let r = components::list_row(c, x, y, w, None, tr(lang, "md.apn.name"), name_s, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::ApnNewName)), r);
    y += r[3] + space::X1;

    let apn_s = if s.draft.apn_apn.is_empty() { tr(lang, "md.t9.tap_enter") } else { s.draft.apn_apn.as_str() };
    let r = components::list_row(c, x, y, w, None, "APN", apn_s, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::ApnNewApn)), r);
    y += r[3] + space::X1;

    let pdp_s = match s.draft.apn_pdp { 1 => "IPv4", 2 => "IPv6", _ => "IPv4v6" };
    let r = components::list_row(c, x, y, w, None, "PDP Type", pdp_s, Trailing::Chevron);
    out.hit(Intent::Act(Action::ApnPdpCycle), r);
    y += r[3] + space::X1;

    let r_add = components::button(c, x, y, w, 36.0, tr(lang, "md.apn.create"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::ApnCreate), r_add);
    y += 36.0 + space::X3;

    out.height = y - ctx.y0;
    out
}

pub fn sim_pin(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // PIN display card.
    components::hero_card(c, x, y, w, 74.0);
    let stars = if s.pin_input.is_empty() {
        tr(lang, "md.pin.enter").to_string()
    } else {
        "• ".repeat(s.pin_input.len()).trim_end().to_string()
    };
    let col = if s.pin_input.is_empty() { color::ON_SURFACE_VARIANT } else { color::ON_SURFACE };
    c.text(FontId::Digits, &stars, x + w / 2.0, y + 36.0, if s.pin_input.is_empty() { type_scale::TITLE } else { type_scale::HEADLINE }, col, Align::Center);
    let left_txt = tr_args(lang, "md.pin.left", &[("n", &s.sim.pin_left.max(0).to_string())]);
    c.text(FontId::Sans, &left_txt, x + w / 2.0, y + 58.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Center);
    y += 74.0 + space::X2;

    // 3x4 numeric keypad (1..9, Clear, 0, Backspace).
    let keys: [(&str, char); 12] = [
        ("1", '1'), ("2", '2'), ("3", '3'),
        ("4", '4'), ("5", '5'), ("6", '6'),
        ("7", '7'), ("8", '8'), ("9", '9'),
        ("C", 'C'), ("0", '0'), ("⌫", '<'),
    ];
    let kw = (w - 2.0 * space::X2) / 3.0;
    let kh = 46.0;
    for (i, (lbl, ch)) in keys.iter().enumerate() {
        let col_i = (i % 3) as f32;
        let row_i = (i / 3) as f32;
        let kx = x + col_i * (kw + space::X2);
        let ky = y + row_i * (kh + space::X1);
        let is_ctrl = !ch.is_ascii_digit();
        let fill = if is_ctrl { color::SURFACE_HIGH } else { color::SURFACE_CONTAINER };
        let r = components::button(c, kx, ky, kw, kh, lbl, fill, color::ON_SURFACE);
        out.hit(Intent::Act(Action::SimPinKey(*ch)), r);
    }
    y += 4.0 * (kh + space::X1) + space::X2;

    let ready = s.pin_input.len() >= 4;
    let fill = if ready { color::PRIMARY_CONTAINER } else { color::SURFACE_HIGH };
    let fg = if ready { color::ON_PRIMARY_CONTAINER } else { color::ON_SURFACE_VARIANT };
    let r = components::button(c, x, y, w, 40.0, tr(lang, "md.pin.submit"), fill, fg);
    if ready {
        out.hit(Intent::Act(Action::SimPinSubmit), r);
    }
    y += 40.0 + space::X4;

    out.height = y - ctx.y0;
    out
}

pub fn data_plan(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let dp = &s.data_plan;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Hero usage overview: cycle used vs quota, progress bar, today & days left.
    components::hero_card(c, x, y, w, 114.0);
    let (mv, mu) = model::bytes(s.month_bytes);
    let (tv, tu) = model::bytes(s.today_bytes);
    let frac = super::dashboard::plan_frac(s.month_bytes, s.plan_bytes);
    c.text(FontId::Sans, tr(lang, "md.detail.dataplan"), x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let pct_str = if s.plan_bytes.is_some() { format!("{:.0}%", dp.percent) } else { tr(lang, "md.dp.unlim").into() };
    components::badge_pill(c, x + w - 14.0 - (c.fonts.measure(FontId::Sans, &pct_str, type_scale::MICRO) + 14.0), y + 12.0, &pct_str, color::ON_PRIMARY_CONTAINER, color::PRIMARY_CONTAINER);
    components::big_number(c, x + 14.0, y + 60.0, &mv, mu, color::PRIMARY, Align::Left);
    c.text(FontId::Digits, &format!("{}: {tv} {tu}", tr(lang, "network.today_data")), x + w - 14.0, y + 58.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Right);
    components::progress(c, x + 14.0, y + 74.0, w - 28.0, 6.0, frac, theme::level_color(frac));
    let bot_left = if dp.quota_mb > 0 && dp.enabled {
        let (qv, qu) = model::bytes(dp.quota_mb as f64 * 1024.0 * 1024.0);
        format!("{mv} {mu} / {qv} {qu}")
    } else {
        tr(lang, "md.dp.unlim").into()
    };
    c.text(FontId::Sans, &bot_left, x + 14.0, y + 98.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    if dp.days_left > 0 {
        c.text(FontId::Sans, &format!("{}: {}", tr(lang, "md.dp.days_left"), dp.days_left), x + w - 14.0, y + 98.0, type_scale::LABEL, color::TERTIARY, Align::Right);
    }
    y += 114.0 + space::X2;

    // Enable plan & alerts switch.
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, if dp.enabled { color::PRIMARY } else { color::ON_SURFACE_VARIANT })), tr(lang, "md.dp.enabled"), tr(lang, "md.dp.enabled_note"), Trailing::Switch(dp.enabled));
    out.hit(Intent::Act(Action::DataPlanToggle), r);
    y += r[3] + space::X2;

    // Monthly quota chips (MB).
    y = components::section_label(c, x, y + 6.0, tr(lang, "md.dp.quota")) + 4.0;
    let q_opts: [(u64, &str); 6] = [
        (0, tr(lang, "md.dp.unlim")),
        (20 * 1024, "20 GB"),
        (50 * 1024, "50 GB"),
        (100 * 1024, "100 GB"),
        (200 * 1024, "200 GB"),
        (500 * 1024, "500 GB"),
    ];
    let qw = (w - 2.0 * space::X2) / 3.0;
    for (i, (mb, lbl)) in q_opts.iter().enumerate() {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let cx = x + col * (qw + space::X2);
        let cy = y + row * 38.0;
        let r = components::chip(c, cx, cy, qw, 32.0, lbl, dp.quota_mb == *mb);
        out.hit(Intent::Act(Action::DataPlanQuota(*mb)), r);
    }
    y += 2.0 * 38.0;
    let r_cq = components::button(c, x, y, w, 32.0, tr(lang, "md.dp.custom_quota"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::OpenT9(T9Field::DataPlanQuotaMb)), r_cq);
    y += 32.0 + space::X2;

    // Daily limit chips (MB).
    y = components::section_label(c, x, y + 4.0, tr(lang, "md.dp.daily")) + 4.0;
    let d_opts: [(u64, &str); 6] = [
        (0, tr(lang, "md.dp.off")),
        (1024, "1 GB"),
        (2 * 1024, "2 GB"),
        (5 * 1024, "5 GB"),
        (10 * 1024, "10 GB"),
        (20 * 1024, "20 GB"),
    ];
    for (i, (mb, lbl)) in d_opts.iter().enumerate() {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let cx = x + col * (qw + space::X2);
        let cy = y + row * 38.0;
        let r = components::chip(c, cx, cy, qw, 32.0, lbl, dp.daily_mb == *mb);
        out.hit(Intent::Act(Action::DataPlanDaily(*mb)), r);
    }
    y += 2.0 * 38.0;
    let r_cd = components::button(c, x, y, w, 32.0, tr(lang, "md.dp.custom_daily"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::OpenT9(T9Field::DataPlanDailyMb)), r_cd);
    y += 32.0 + space::X2;

    // Billing reset day stepper (1..=28).
    y = components::section_label(c, x, y + 4.0, tr(lang, "md.dp.reset_day")) + 4.0;
    components::card(c, x, y, w, 46.0);
    let prev_day = dp.reset_day.saturating_sub(1).max(1);
    let next_day = (dp.reset_day + 1).min(28);
    let r_m = components::button(c, x + 8.0, y + 7.0, 54.0, 32.0, "-", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::DataPlanResetDay(prev_day)), r_m);
    c.text(FontId::Digits, &format!("{}", dp.reset_day), x + w / 2.0, y + 29.0, type_scale::HEADLINE, color::PRIMARY, Align::Center);
    let r_p = components::button(c, x + w - 62.0, y + 7.0, 54.0, 32.0, "+", color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::DataPlanResetDay(next_day)), r_p);
    y += 46.0 + space::X4;

    out.height = y - ctx.y0;
    out
}
