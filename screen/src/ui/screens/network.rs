//! Network tab: radio hero, cellular controls, privacy/tunnels and diagnostic details.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::tr;
use crate::model;
use crate::pages::{net_type_label, Action};
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{Detail, Intent};
use crate::ui::screens::{quality_tint, Ctx, Out};
use crate::ui::theme::{color, space, type_scale};

/// The three internet modes in segmented-button order.
pub const MODES: [&str; 3] = ["hotspot", "repeater", "client"];

pub fn mode_index(uplink_mode: &str) -> usize {
    MODES.iter().position(|m| *m == uplink_mode).unwrap_or(0)
}

const NET_MODES: [(&str, &str); 5] = [
    ("WL_AND_5G", "Auto"),
    ("4G_AND_5G", "5G/4G"),
    ("Only_5G", "5G"),
    ("Only_LTE", "4G"),
    ("WCDMA_AND_LTE", "4G/3G"),
];

pub fn draw(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Radio card: quality word, RSRP and SINR.
    let hero = 112.0;
    components::hero_card(c, x, y, w, hero);
    let (quality, level) = model::quality(lang, s.rsrp, s.sinr);
    let tint = quality_tint(level);
    let band = if s.band.is_empty() { "—" } else { s.band.as_str() };
    let head = if s.bandwidth_mhz > 0.0 {
        format!("{} · {} ({:.0}M)", net_type_label(s), band, s.bandwidth_mhz)
    } else {
        format!("{} · {}", net_type_label(s), band)
    };
    let qw = c.fonts.measure(FontId::Sans, quality, type_scale::LABEL) + 20.0;
    let head_fit = components::ellipsize(c, FontId::Sans, &head, type_scale::TITLE, (w - 34.0 - qw).max(40.0));
    c.text(FontId::Sans, &head_fit, x + 14.0, y + 24.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    components::chip(c, x + w - 12.0 - qw, y + 9.0, qw, 20.0, quality, true);
    components::big_number(c, x + 14.0, y + 66.0, &format!("{:.0}", s.rsrp), "dBm", color::ON_SURFACE, Align::Left);
    c.text(
        FontId::Sans,
        &format!("SINR {:.1} dB", s.sinr),
        x + w - 14.0,
        y + 60.0,
        type_scale::LABEL,
        color::ON_SURFACE_VARIANT,
        Align::Right,
    );
    c.level_bar(x + 14.0, y + 80.0, w - 28.0, 8.0, s.bars as f32 / 4.0, tint);
    if s.roaming {
        c.text(FontId::Sans, tr(lang, "network.roaming"), x + 14.0, y + 104.0, type_scale::MICRO, color::WARNING, Align::Left);
    }
    y += hero + space::X2;

    // Cellular toggles.
    let conn_note = if s.modem_conn_status.is_empty() {
        tr(lang, if s.modem_data_on { "common.on" } else { "common.off" }).into()
    } else {
        s.modem_conn_status.clone()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::PRIMARY)), tr(lang, "md.net.mobile_data"), &conn_note, Trailing::Switch(s.modem_data_on));
    out.hit(Intent::Act(Action::ModemDataToggle), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Plane, color::WARNING)), tr(lang, "md.tile.airplane"), &s.modem_operate_mode, Trailing::Switch(s.modem_airplane));
    out.hit(Intent::Act(Action::AirplaneToggle), r);
    y += r[3] + space::X1;

    let roam_on = s.modem_roam_enable == 1;
    let roam_sub = tr(lang, if roam_on { "md.net.roam_on_note" } else { "md.net.roam_off_note" });
    let r = components::list_row(c, x, y, w, Some((Icon::Globe, if roam_on { color::WARNING } else { color::ON_SURFACE_VARIANT })), tr(lang, "md.net.roam"), roam_sub, Trailing::Switch(roam_on));
    out.hit(Intent::Act(Action::RoamToggle), r);
    y += r[3] + space::X2;

    // Preferred cellular network mode.
    y = components::section_label(c, x, y + 10.0, tr(lang, "md.net.pref_mode")) + 4.0;
    let nm_labels: Vec<&str> = NET_MODES.iter().map(|(_, l)| *l).collect();
    let nm_idx = NET_MODES
        .iter()
        .position(|(k, _)| *k == s.modem_net_select || (*k == "4G_AND_5G" && s.modem_net_select == "LTE_AND_5G"))
        .unwrap_or(0);
    let boxes = components::segmented(c, x, y, w, 34.0, &nm_labels, nm_idx);
    for (i, b) in boxes.iter().enumerate() {
        out.hit(Intent::Act(Action::NetworkMode(NET_MODES[i].0.to_string())), *b);
    }
    y += 34.0 + space::X2;

    // Internet uplink mode.
    y = components::section_label(c, x, y + 10.0, tr(lang, "wifi.title")) + 4.0;
    let labels = [tr(lang, "wifi.mode.hotspot"), tr(lang, "wifi.mode.repeater"), tr(lang, "wifi.mode.client")];
    let boxes = components::segmented(c, x, y, w, 34.0, &labels, mode_index(&s.uplink_mode));
    for (i, b) in boxes.iter().enumerate() {
        out.hit(Intent::Act(Action::SetMode(MODES[i].to_string())), *b);
    }
    y += 34.0 + space::X3;

    // Privacy, DNS & Tunnels.
    y = components::section_label(c, x, y + 8.0, tr(lang, "md.section.privacy")) + 4.0;
    let ab_state = if !s.adblock.enabled {
        tr(lang, "adblock.state_off")
    } else if s.adblock.paused_until > 0 {
        tr(lang, "adblock.state_paused")
    } else if s.adblock.active {
        tr(lang, "adblock.state_active")
    } else if s.adblock.updating || s.adblock.domains == 0 {
        tr(lang, "adblock.state_updating")
    } else {
        tr(lang, "adblock.state_ready")
    };
    let ab_badge = s.adblock.blocked.to_string();
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::TERTIARY)), tr(lang, "adblock.title"), ab_state, Trailing::Badge(&ab_badge));
    out.hit(Intent::Detail(Detail::Adblock), r);
    y += r[3] + space::X1;

    if s.doh.supported != Some(false) && s.doh.loaded {
        let doh_sub = if s.doh.enabled {
            format!("{} · {} {}", tr(lang, "common.active"), s.doh.queries_total, tr(lang, "md.queries_short"))
        } else {
            tr(lang, "common.off").into()
        };
        let r = components::list_row(c, x, y, w, Some((Icon::Lock, color::SUCCESS)), "DNS-over-HTTPS", &doh_sub, Trailing::Chevron);
        out.hit(Intent::Detail(Detail::Doh), r);
        y += r[3] + space::X1;
    }

    if s.tailscale.supported != Some(false) && s.tailscale.loaded {
        let ts_sub = if !s.tailscale.installed {
            tr(lang, "md.not_installed").into()
        } else if !s.tailscale.ips.is_empty() {
            format!("{} · {}", s.tailscale.state, s.tailscale.ips[0])
        } else {
            s.tailscale.state.clone()
        };
        let r = components::list_row(c, x, y, w, Some((Icon::Globe, color::PRIMARY)), "Tailscale VPN", &ts_sub, Trailing::Chevron);
        out.hit(Intent::Detail(Detail::Tailscale), r);
        y += r[3] + space::X1;
    }

    if s.mihomo.supported != Some(false) && s.mihomo.loaded {
        let mh_sub = if !s.mihomo.installed {
            tr(lang, "md.not_installed").into()
        } else if s.mihomo.running {
            let cur = s.mihomo.groups.first().map(|g| g.now.as_str()).unwrap_or("");
            if cur.is_empty() { s.mihomo.mode.clone() } else { format!("{} · {}", s.mihomo.mode, cur) }
        } else {
            tr(lang, "common.off").into()
        };
        let r = components::list_row(c, x, y, w, Some((Icon::Layers, color::TERTIARY)), "Mihomo Proxy", &mh_sub, Trailing::Chevron);
        out.hit(Intent::Detail(Detail::Mihomo), r);
        y += r[3] + space::X1;
    }
    y += space::X2;

    // Radio & Diagnostics details.
    y = components::section_label(c, x, y + 8.0, tr(lang, "md.section.diag")) + 4.0;
    let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::PRIMARY)), tr(lang, "md.detail.signal"), &format!("{} · {:.0} MHz", band, s.bandwidth_mhz), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Signal), r);
    y += r[3] + space::X1;

    let sim_sub = if s.sim.loaded {
        format!("{} · {}", s.sim.operator, s.sim.state)
    } else {
        tr(lang, "md.loading").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::WARNING)), tr(lang, "md.detail.sim"), &sim_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Sim), r);
    y += r[3] + space::X1;

    let op_sub = if s.roaming {
        format!("{} · {}", if s.carrier.is_empty() { "—" } else { s.carrier.as_str() }, tr(lang, "network.roaming"))
    } else if s.carrier.is_empty() {
        tr(lang, "md.op.sub").into()
    } else {
        s.carrier.clone()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Globe, color::PRIMARY)), tr(lang, "md.detail.operators"), &op_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Operators), r);
    y += r[3] + space::X1;

    let band_sub = if s.band_lock.lte_custom || s.band_lock.nr_custom {
        format!("{} · LTE {} · NR {}", tr(lang, "md.bands.locked"), s.band_lock.lte.len(), s.band_lock.nr.len())
    } else if !s.band.is_empty() {
        format!("{} · {}", tr(lang, "md.bands.auto_short"), s.band)
    } else {
        tr(lang, "md.bands.sub").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::TERTIARY)), tr(lang, "md.detail.bands"), &band_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::BandLock), r);
    y += r[3] + space::X1;

    let apn_cur = s.apn.profiles.iter().find(|p| p.active).or_else(|| s.apn.auto_profiles.iter().find(|p| p.active));
    let apn_sub = if !s.apn.loaded {
        tr(lang, "md.loading").into()
    } else if let Some(p) = apn_cur {
        format!("{} · {}", tr(lang, if s.apn.manual { "md.apn.manual" } else { "md.bands.auto_short" }), if p.apn.is_empty() { p.name.as_str() } else { p.apn.as_str() })
    } else {
        tr(lang, if s.apn.manual { "md.apn.manual" } else { "md.bands.auto_short" }).into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.detail.apn"), &apn_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Apn), r);
    y += r[3] + space::X1;

    let st_sub = if matches!(s.speedtest.phase.as_str(), "latency" | "download" | "upload") {
        format!("{} · {}%", s.speedtest.phase, s.speedtest.progress)
    } else if let (Some(dl), Some(ul)) = (s.speedtest.download_mbps, s.speedtest.upload_mbps) {
        format!("↓ {:.1} · ↑ {:.1} Mbps", dl, ul)
    } else {
        tr(lang, "md.st.sub").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Signal, color::TERTIARY)), tr(lang, "md.detail.speedtest"), &st_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Speedtest), r);
    y += r[3] + space::X1;

    let wan_sub = if s.net_ifaces.wan_up {
        format!("WAN {} · LAN {}", s.net_ifaces.wan_ip, s.net_ifaces.lan_ip)
    } else {
        tr(lang, "md.net.ifaces_sub").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Globe, color::ON_SURFACE_VARIANT)), tr(lang, "md.detail.netdiag"), &wan_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::NetDiag), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.detail.router_cfg"), tr(lang, "md.router.sub"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::RouterCfg), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Phone, color::TERTIARY)), tr(lang, "md.detail.ussd"), tr(lang, "md.ussd.sub"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Ussd), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, Some((Icon::Phone, color::SUCCESS)), tr(lang, "md.detail.dialer"), tr(lang, "md.dialer.sub"), Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Dialer), r);
    y += r[3] + space::X1;

    let remote_sub = super::remote_link_text(lang, s);
    let remote_tint = if s.remote_mode.is_empty() { color::ON_SURFACE_VARIANT } else { color::SUCCESS };
    let r = components::list_row(c, x, y, w, Some((Icon::Qr, remote_tint)), tr(lang, "network.remote_title"), &remote_sub, Trailing::Chevron);
    out.hit(Intent::Detail(Detail::Pair), r);
    y += r[3] + space::X4;

    out.height = y - ctx.y0;
    out
}
