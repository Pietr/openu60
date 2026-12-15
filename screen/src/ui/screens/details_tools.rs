//! Advanced technician & automation screens: Router config, USSD, STK, SMS Forward, AT Terminal, Scheduler.

use crate::gfx::{Align, Canvas, FontId};
use crate::i18n::{tr, tr_args};
use crate::pages::sms;
use crate::pages::Action;
use crate::t9::T9Field;
use crate::ui::components::{self, Icon, Trailing};
use crate::ui::navigation::{ConfirmReq, Intent};
use crate::ui::screens::{titled_card, Ctx, Out};
use crate::ui::theme::{self, color, space, type_scale};

fn text_box_card(c: &mut Canvas, x: f32, y: f32, w: f32, title: &str, body: &str, empty_msg: &str) -> f32 {
    let lines = if body.trim().is_empty() {
        vec![empty_msg.to_string()]
    } else {
        sms::wrap(&c.fonts, body, type_scale::BODY, (w - 24.0).max(40.0))
    };
    let show_lines = lines.len().min(10).max(1);
    let h = 38.0 + show_lines as f32 * 16.0 + 10.0;
    let by = titled_card(c, x, y, w, h, title) + 10.0;
    let fg = if body.trim().is_empty() { color::ON_SURFACE_VARIANT } else { color::ON_SURFACE };
    for (i, line) in lines.iter().take(10).enumerate() {
        c.text(FontId::Sans, line, x + theme::CARD_PAD, by + i as f32 * 16.0, type_scale::BODY, fg, Align::Left);
    }
    y + h
}

/// Full Router Configuration: DNS, LAN/DHCP, Firewall/NAT/DMZ, VPN Passthrough, Domain Filter.
pub fn router_cfg(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let rc = &s.router_cfg;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // 1. DNS section.
    y = components::section_label(c, x, y + 6.0, "DNS") + 4.0;
    let dns_manual = rc.dns_mode == "manual";
    let r = components::list_row(
        c,
        x,
        y,
        w,
        Some((Icon::Globe, color::PRIMARY)),
        tr(lang, "md.router.dns_manual"),
        if dns_manual { tr(lang, "common.manual") } else { "Auto" },
        Trailing::Switch(dns_manual),
    );
    out.hit(Intent::Act(Action::RouterDnsModeToggle), r);
    y += r[3] + space::X1;

    if dns_manual {
        let p_val = if rc.dns_primary.is_empty() { "1.1.1.1".into() } else { rc.dns_primary.clone() };
        let r1 = components::list_row(c, x, y, w, None, "DNS 1", &p_val, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::RouterDnsPrimary)), r1);
        y += r1[3] + space::X1;

        let s_val = if rc.dns_secondary.is_empty() { "—" } else { rc.dns_secondary.as_str() };
        let r2 = components::list_row(c, x, y, w, None, "DNS 2", s_val, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::RouterDnsSecondary)), r2);
        y += r2[3] + space::X1;

        let rb = components::button(c, x, y, w, 34.0, tr(lang, "md.router.save_dns"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
        out.hit(Intent::Act(Action::RouterDnsSave), rb);
        y += 34.0 + space::X2;
    }

    // 2. LAN & DHCP.
    y = components::section_label(c, x, y + 8.0, "LAN & DHCP") + 4.0;
    let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::TERTIARY)), "LAN IP", &rc.lan_ip, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::RouterLanIp)), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, None, "DHCP", &rc.lan_mask, Trailing::Switch(rc.dhcp_enabled));
    out.hit(Intent::Act(Action::RouterDhcpToggle), r);
    y += r[3] + space::X1;

    let rb = components::button(c, x, y, w, 34.0, tr(lang, "md.router.save_lan"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::RouterLanSave), rb);
    y += 34.0 + space::X2;

    // 3. Firewall Level, NAT, UPnP, DMZ.
    y = components::section_label(c, x, y + 8.0, tr(lang, "md.net.sec_section")) + 4.0;
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::PRIMARY)), tr(lang, "md.net.firewall"), tr(lang, if s.router_sec.fw_enabled { "common.on" } else { "common.off" }), Trailing::Switch(s.router_sec.fw_enabled));
    out.hit(Intent::Act(Action::FirewallToggle), r);
    y += r[3] + space::X1;

    let lvls = [("low", tr(lang, "md.router.lvl_low")), ("medium", tr(lang, "md.router.lvl_med")), ("high", tr(lang, "md.router.lvl_high"))];
    let cw = (w - space::X2 * 2.0) / 3.0;
    for (i, (k, lbl)) in lvls.iter().enumerate() {
        let cx = x + i as f32 * (cw + space::X2);
        let rc_btn = components::chip(c, cx, y, cw, 30.0, lbl, rc.fw_level == *k);
        out.hit(Intent::Act(Action::RouterFwLevel((*k).into())), rc_btn);
    }
    y += 30.0 + space::X2;

    let r = components::list_row(c, x, y, w, None, "NAT", "", Trailing::Switch(rc.nat_enabled));
    out.hit(Intent::Act(Action::RouterNatToggle), r);
    y += r[3] + space::X1;

    let r = components::list_row(c, x, y, w, None, "UPnP", "", Trailing::Switch(s.router_sec.upnp_enabled));
    out.hit(Intent::Act(Action::UpnpToggle), r);
    y += r[3] + space::X1;

    let dmz_sub = if rc.dmz_ip.is_empty() { "—" } else { rc.dmz_ip.as_str() };
    let r = components::list_row(c, x, y, w, Some((Icon::Globe, color::WARNING)), "DMZ", dmz_sub, Trailing::Switch(rc.dmz_enabled));
    out.hit(Intent::Act(Action::RouterDmzToggle), r);
    y += r[3] + space::X1;

    let half = (w - space::X2) / 2.0;
    let r_ip = components::button(c, x, y, half, 32.0, tr(lang, "md.router.dmz_ip"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::OpenT9(T9Field::RouterDmzIp)), r_ip);
    let r_sv = components::button(c, x + half + space::X2, y, half, 32.0, tr(lang, "md.router.save_dmz"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::RouterDmzSave), r_sv);
    y += 32.0 + space::X2;

    // 4. VPN Passthrough.
    y = components::section_label(c, x, y + 8.0, "VPN Passthrough") + 4.0;
    for (idx, lbl, on) in [
        (0u8, "IPsec", rc.vpn_ipsec),
        (1u8, "PPTP", rc.vpn_pptp),
        (2u8, "L2TP", rc.vpn_l2tp),
    ] {
        let r = components::list_row(c, x, y, w, None, lbl, "", Trailing::Switch(on));
        out.hit(Intent::Act(Action::RouterVpnToggle(idx)), r);
        y += r[3] + space::X1;
    }

    // 5. Domain Filter.
    y = components::section_label(c, x, y + 10.0, tr(lang, "md.router.df_title")) + 4.0;
    let df_mode_lbl = if rc.df_mode == "whitelist" {
        tr(lang, "md.router.whitelist")
    } else {
        tr(lang, "md.router.blacklist")
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Shield, color::TERTIARY)), tr(lang, "md.router.df_enable"), df_mode_lbl, Trailing::Switch(rc.df_enabled));
    out.hit(Intent::Act(Action::RouterDomainFilterToggle), r);
    y += r[3] + space::X1;

    let r_m = components::button(c, x, y, half, 34.0, df_mode_lbl, color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::RouterDomainFilterMode), r_m);
    let r_add = components::button(c, x + half + space::X2, y, half, 34.0, tr(lang, "md.router.df_add"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::OpenT9(T9Field::RouterDomainFilterAdd)), r_add);
    y += 34.0 + space::X2;

    for (id, dom) in rc.df_rules.iter().take(10) {
        let r = components::list_row(c, x, y, w, Some((Icon::Trash, color::ERROR)), dom, tr(lang, "md.tap_remove"), Trailing::None);
        out.hit(Intent::Act(Action::RouterDomainFilterDel(id.clone())), r);
        y += r[3] + space::X1;
    }

    // 6. Port Forwarding & Filter rules count.
    y = components::section_label(c, x, y + 10.0, tr(lang, "md.pf.title")) + 4.0;
    let pf_sub = format!("{} · {}: {}", rc.pf_rules.len(), tr(lang, "md.pf.filter_rules"), rc.filter_rules_count);
    let r_pf = components::list_row(c, x, y, w, Some((Icon::Globe, color::PRIMARY)), tr(lang, "md.pf.enable"), &pf_sub, Trailing::Switch(rc.pf_enabled));
    out.hit(Intent::Act(Action::PortFwdSwitchToggle), r_pf);
    y += r_pf[3] + space::X1;

    for rule in rc.pf_rules.iter().take(8) {
        let title = if rule.name.is_empty() { format!("{} :{}", rule.protocol, rule.wan_port) } else { rule.name.clone() };
        let sub = format!("{} {} -> {}:{}", rule.protocol, rule.wan_port, rule.lan_ip, rule.lan_port);
        let r = components::list_row(c, x, y, w, Some((Icon::Trash, color::ERROR)), &title, &sub, Trailing::None);
        out.hit(Intent::Act(Action::PortFwdDelete(rule.id.clone())), r);
        y += r[3] + space::X1;
    }

    let d = &s.draft;
    let r_pn = components::list_row(c, x, y, w, None, tr(lang, "md.pf.name"), if d.pf_name.is_empty() { tr(lang, "md.t9.tap_enter") } else { d.pf_name.as_str() }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::PortFwdName)), r_pn);
    y += r_pn[3] + space::X1;
    let r_pp = components::list_row(c, x, y, w, None, tr(lang, "md.pf.proto"), &d.pf_proto.to_uppercase(), Trailing::Chevron);
    out.hit(Intent::Act(Action::PortFwdProtoCycle), r_pp);
    y += r_pp[3] + space::X1;
    let r_pw = components::list_row(c, x, y, w, None, tr(lang, "md.pf.wan_port"), if d.pf_wan_port.is_empty() { tr(lang, "md.t9.tap_enter") } else { d.pf_wan_port.as_str() }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::PortFwdWanPort)), r_pw);
    y += r_pw[3] + space::X1;
    let r_pi = components::list_row(c, x, y, w, None, tr(lang, "md.pf.lan_ip"), if d.pf_lan_ip.is_empty() { tr(lang, "md.t9.tap_enter") } else { d.pf_lan_ip.as_str() }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::PortFwdLanIp)), r_pi);
    y += r_pi[3] + space::X1;
    let r_pl = components::list_row(c, x, y, w, None, tr(lang, "md.pf.lan_port"), if d.pf_lan_port.is_empty() { tr(lang, "md.t9.tap_enter") } else { d.pf_lan_port.as_str() }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::PortFwdLanPort)), r_pl);
    y += r_pl[3] + space::X1;
    let r_padd = components::button(c, x, y, w, 34.0, tr(lang, "md.pf.add"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::PortFwdCreate), r_padd);
    y += 34.0 + space::X2;

    y += space::X3;
    out.height = y - ctx.y0;
    out
}

/// USSD Dialer & Interactive Session.
pub fn ussd(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let u = &s.ussd;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Presets.
    y = components::section_label(c, x, y + 6.0, tr(lang, "md.ussd.presets")) + 4.0;
    let presets = ["*100#", "*101#", "*121#", "*111#"];
    let cw = (w - space::X2 * 3.0) / 4.0;
    for (i, code) in presets.iter().enumerate() {
        let cx = x + i as f32 * (cw + space::X2);
        let rc = components::chip(c, cx, y, cw, 32.0, code, u.code == *code);
        if !u.busy {
            out.hit(Intent::Act(Action::UssdSend((*code).into())), rc);
        }
    }
    y += 32.0 + space::X2;

    // Custom T9 USSD input.
    let code_sub = if u.code.is_empty() { tr(lang, "md.t9.tap_enter") } else { u.code.as_str() };
    let r = components::list_row(c, x, y, w, Some((Icon::Phone, color::PRIMARY)), tr(lang, "md.ussd.custom"), code_sub, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::UssdCode)), r);
    y += r[3] + space::X2;

    // Response box.
    y = text_box_card(
        c,
        x,
        y,
        w,
        tr(lang, "md.ussd.response"),
        &u.response,
        if u.busy { tr(lang, "md.loading") } else { tr(lang, "md.ussd.empty") },
    ) + space::X2;

    if u.session_active {
        let half = (w - space::X2) / 2.0;
        let r1 = components::button(c, x, y, half, 38.0, tr(lang, "md.ussd.reply"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
        out.hit(Intent::Act(Action::OpenT9(T9Field::UssdReply)), r1);
        let r2 = components::button(c, x + half + space::X2, y, half, 38.0, tr(lang, "md.ussd.cancel"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::Act(Action::UssdCancel), r2);
        y += 38.0 + space::X2;
    }

    y += space::X3;
    out.height = y - ctx.y0;
    out
}

/// SIM Toolkit (STK) menu browser.
pub fn stk(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let stk = &s.stk;
    let mut out = Out::new();
    let mut y = ctx.y0;

    let title = if stk.title.is_empty() { tr(lang, "md.detail.stk") } else { stk.title.as_str() };
    components::card(c, x, y, w, 46.0);
    let t_fit = components::ellipsize(c, FontId::Sans, title, type_scale::TITLE, w - 96.0);
    c.text(FontId::Sans, &t_fit, x + 12.0, y + 29.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    let r_ref = components::button(c, x + w - 82.0, y + 8.0, 72.0, 30.0, tr(lang, "md.refresh"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::StkRefresh), r_ref);
    y += 46.0 + space::X2;

    if !stk.loaded || stk.busy {
        c.text(FontId::Sans, tr(lang, "md.loading"), x + w / 2.0, y + 26.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 48.0;
    } else if !stk.supported {
        let msg = if stk.reason.is_empty() { tr(lang, "md.stk.unsupported") } else { stk.reason.as_str() };
        y = text_box_card(c, x, y, w, tr(lang, "md.detail.stk"), msg, msg) + space::X2;
    } else if !stk.display.is_empty() {
        y = text_box_card(c, x, y, w, title, &stk.display, "") + space::X2;
        let half = (w - space::X2) / 2.0;
        let rb = components::button(c, x, y, half, 36.0, tr(lang, "md.stk.back"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
        out.hit(Intent::Act(Action::StkBack), rb);
        let rc = components::button(c, x + half + space::X2, y, half, 36.0, tr(lang, "power.cancel"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
        out.hit(Intent::Act(Action::StkCancel), rc);
        y += 36.0 + space::X2;
    } else if stk.items.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.stk.empty"), x + w / 2.0, y + 26.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 48.0;
    } else {
        for item in &stk.items {
            let lbl = format!("{}. {}", item.id, item.label);
            let r = components::list_row(c, x, y, w, Some((Icon::Layers, color::PRIMARY)), &lbl, "", Trailing::Chevron);
            out.hit(Intent::Act(Action::StkSelect(item.id)), r);
            y += r[3] + space::X1;
        }
        let half = (w - space::X2) / 2.0;
        y += space::X1;
        let rb = components::button(c, x, y, half, 36.0, tr(lang, "md.stk.back"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
        out.hit(Intent::Act(Action::StkBack), rb);
        let rc = components::button(c, x + half + space::X2, y, half, 36.0, tr(lang, "power.cancel"), color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::Act(Action::StkCancel), rc);
        y += 36.0 + space::X2;
    }

    out.height = y - ctx.y0;
    out
}

/// SMS Forwarding config, rules & recent log.
pub fn sms_forward(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let sf = &s.sms_fwd;
    let mut out = Out::new();
    let mut y = ctx.y0;

    let sub = if sf.loaded {
        format!("{}s · {} {}", sf.interval_secs, sf.rules.len(), tr(lang, "md.sms_fwd.rules_short"))
    } else {
        tr(lang, "md.loading").into()
    };
    let r = components::list_row(c, x, y, w, Some((Icon::Messages, color::PRIMARY)), tr(lang, "md.sms_fwd.enable"), &sub, Trailing::Switch(sf.enabled));
    out.hit(Intent::Act(Action::SmsForwardToggle), r);
    y += r[3] + space::X2;

    let half = (w - space::X2) / 2.0;
    let r_test = components::button(c, x, y, half, 34.0, tr(lang, "md.sms_fwd.test"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::OpenT9(T9Field::SmsForwardTestDest)), r_test);
    let r_ref = components::button(c, x + half + space::X2, y, half, 34.0, tr(lang, "md.refresh"), color::SURFACE_HIGH, color::ON_SURFACE);
    out.hit(Intent::Act(Action::SmsForwardRefresh), r_ref);
    y += 34.0 + space::X2;

    y = components::section_label(c, x, y + 6.0, tr(lang, "md.sms_fwd.rules")) + 4.0;
    if sf.rules.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.sms_fwd.no_rules"), x + w / 2.0, y + 18.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 32.0;
    } else {
        for rule in &sf.rules {
            let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::TERTIARY)), &rule.name, &rule.dest_summary, Trailing::Switch(rule.enabled));
            out.hit(Intent::Act(Action::SmsForwardRuleToggle(rule.id, !rule.enabled)), r);
            y += r[3] + space::X1;
            let r_del = components::button(c, x, y, w, 26.0, tr(lang, "md.sms_fwd.del_rule"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
            out.hit(Intent::Act(Action::SmsFwdRuleDelete(rule.id)), r_del);
            y += 26.0 + space::X1;
        }
    }

    // Add SMS Forward rule.
    y = components::section_label(c, x, y + 6.0, tr(lang, "md.sms_fwd.new_rule")) + 4.0;
    let d = &s.draft;
    let type_lbl = match d.sms_fwd_rule_type % 5 {
        0 => "SMS",
        1 => "Ntfy",
        2 => "Webhook",
        3 => "Discord",
        _ => "Slack",
    };
    let r_rn = components::list_row(c, x, y, w, None, tr(lang, "md.sms_fwd.rule_name"), if d.sms_fwd_rule_name.is_empty() { tr(lang, "md.t9.tap_enter") } else { d.sms_fwd_rule_name.as_str() }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::SmsFwdRuleName)), r_rn);
    y += r_rn[3] + space::X1;
    let r_rt = components::list_row(c, x, y, w, None, tr(lang, "md.sms_fwd.rule_type"), type_lbl, Trailing::Chevron);
    out.hit(Intent::Act(Action::SmsFwdRuleTypeCycle), r_rt);
    y += r_rt[3] + space::X1;
    let r_rd = components::list_row(c, x, y, w, None, tr(lang, "md.sms_fwd.rule_target"), if d.sms_fwd_rule_target.is_empty() { tr(lang, "md.t9.tap_enter") } else { d.sms_fwd_rule_target.as_str() }, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::SmsFwdRuleTarget)), r_rd);
    y += r_rd[3] + space::X1;
    if d.sms_fwd_rule_type % 5 == 1 {
        let r_rp = components::list_row(c, x, y, w, None, "Topic", &d.sms_fwd_rule_topic, Trailing::Chevron);
        out.hit(Intent::Act(Action::OpenT9(T9Field::SmsFwdRuleTopic)), r_rp);
        y += r_rp[3] + space::X1;
    }
    let r_add = components::button(c, x, y, w, 34.0, tr(lang, "md.sms_fwd.create_rule"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::SmsFwdRuleCreate), r_add);
    y += 34.0 + space::X2;

    y = components::section_label(c, x, y + 8.0, tr(lang, "md.sms_fwd.logs")) + 4.0;
    if sf.logs.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.sms_fwd.no_logs"), x + w / 2.0, y + 18.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 32.0;
    } else {
        for (idx, log) in sf.logs.iter().enumerate() {
            let title = format!("{} · {}", log.sender, log.rule_name);
            let sub = if log.success {
                log.preview.clone()
            } else if log.error.is_empty() {
                tr(lang, "md.sms_fwd.retry").into()
            } else {
                log.error.clone()
            };
            let tint = if log.success { color::SUCCESS } else { color::ERROR };
            let trail = if log.success { Trailing::None } else { Trailing::Chevron };
            let r = components::list_row(c, x, y, w, Some((Icon::Messages, tint)), &title, &sub, trail);
            if !log.success {
                out.hit(Intent::Act(Action::SmsForwardRetry(idx)), r);
            }
            y += r[3] + space::X1;
        }
        let r_clr = components::button(c, x, y + space::X1, w, 34.0, tr(lang, "md.sms_fwd.clear_logs"), color::SURFACE_HIGH, color::ON_SURFACE);
        out.hit(Intent::Act(Action::SmsForwardClearLog), r_clr);
        y += 34.0 + space::X2;
    }

    y += space::X3;
    out.height = y - ctx.y0;
    out
}

/// AT Command Terminal.
pub fn at_terminal(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let at = &s.at;
    let mut out = Out::new();
    let mut y = ctx.y0;

    let port_lbl = if at.port.is_empty() { tr(lang, "md.at.no_port") } else { at.port.as_str() };
    let r_port = components::list_row(
        c,
        x,
        y,
        w,
        Some((Icon::Cpu, if at.available { color::SUCCESS } else { color::WARNING })),
        "AT Port",
        port_lbl,
        Trailing::Chevron,
    );
    out.hit(Intent::Act(Action::AtRefreshPort), r_port);
    y += r_port[3] + space::X2;

    // Preset commands (2 rows of 3).
    y = components::section_label(c, x, y + 4.0, tr(lang, "md.at.presets")) + 4.0;
    let presets = ["ATI", "AT+CSQ", "AT+CPIN?", "AT+CIMI", "AT+CFUN?", "AT+QENG=\"servingcell\""];
    let cw = (w - space::X2 * 2.0) / 3.0;
    for row in 0..2 {
        for col in 0..3 {
            let cmd = presets[row * 3 + col];
            let lbl = if cmd.len() > 10 { "AT+QENG" } else { cmd };
            let cx = x + col as f32 * (cw + space::X2);
            let rc = components::chip(c, cx, y, cw, 30.0, lbl, at.last_cmd == cmd);
            if !at.busy {
                out.hit(Intent::Act(Action::AtRun(cmd.into())), rc);
            }
        }
        y += 30.0 + space::X1;
    }
    y += space::X1;

    // Custom AT command via T9.
    let cmd_lbl = if at.last_cmd.is_empty() { tr(lang, "md.t9.tap_enter") } else { at.last_cmd.as_str() };
    let r_cmd = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.at.custom"), cmd_lbl, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::AtCommand)), r_cmd);
    y += r_cmd[3] + space::X2;

    // Output card.
    y = text_box_card(
        c,
        x,
        y,
        w,
        tr(lang, "md.at.output"),
        &at.output,
        if at.busy { tr(lang, "md.loading") } else { tr(lang, "md.at.empty") },
    ) + space::X3;

    out.height = y - ctx.y0;
    out
}

/// Automated Task Scheduler.
pub fn scheduler(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let sch = &s.scheduler;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Quick add recurring job card.
    y = components::section_label(c, x, y + 6.0, tr(lang, "md.sched.new_title")) + 4.0;
    let preset_name = match s.draft.sched_preset_idx % 5 {
        0 => tr(lang, "md.sched.preset_reboot"),
        1 => tr(lang, "md.sched.preset_wifi_off"),
        2 => tr(lang, "md.sched.preset_wifi_on"),
        3 => tr(lang, "md.sched.preset_band_reset"),
        _ => tr(lang, "md.sched.preset_data_off"),
    };
    let r_p = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), tr(lang, "md.sched.action"), preset_name, Trailing::Chevron);
    out.hit(Intent::Act(Action::SchedulerPresetCycle), r_p);
    y += r_p[3] + space::X1;

    let days_lbl = tr(lang, match s.draft.sched_days_mode % 3 {
        1 => "md.sched.days_work",
        2 => "md.sched.days_wknd",
        _ => "md.sched.days_all",
    });
    let r_d = components::list_row(c, x, y, w, Some((Icon::Layers, color::PRIMARY)), tr(lang, "md.sched.days"), days_lbl, Trailing::Chevron);
    out.hit(Intent::Act(Action::SchedulerDaysCycle), r_d);
    y += r_d[3] + space::X1;

    let r_t = components::list_row(c, x, y, w, Some((Icon::Power, color::TERTIARY)), tr(lang, "md.sched.time"), &s.draft.sched_time, Trailing::Chevron);
    out.hit(Intent::Act(Action::OpenT9(T9Field::SchedulerNewTime)), r_t);
    y += r_t[3] + space::X1;

    let r_add = components::button(c, x, y, w, 36.0, tr(lang, "md.sched.add"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
    out.hit(Intent::Act(Action::SchedulerCreatePreset), r_add);
    y += 36.0 + space::X2;

    // Active jobs list.
    y = components::section_label(c, x, y + 6.0, tr(lang, "md.sched.jobs")) + 4.0;
    if !sch.loaded {
        c.text(FontId::Sans, tr(lang, "md.loading"), x + w / 2.0, y + 20.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 36.0;
    } else if sch.jobs.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.sched.empty"), x + w / 2.0, y + 20.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 36.0;
    } else {
        for job in &sch.jobs {
            let sub = if job.last_status.is_empty() {
                job.summary.clone()
            } else {
                format!("{} · {}", job.summary, job.last_status)
            };
            let r = components::list_row(c, x, y, w, Some((Icon::Tune, color::PRIMARY)), &job.name, &sub, Trailing::Switch(job.enabled));
            out.hit(Intent::Act(Action::SchedulerToggle(job.id.clone(), !job.enabled)), r);
            y += r[3] + space::X1;

            let r_del = components::button(c, x, y, w, 28.0, &tr_args(lang, "md.sched.delete_named", &[("name", &job.name)]), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
            out.hit(Intent::AskConfirm(ConfirmReq {
                title_key: "md.sched.delete",
                body_key: "md.confirm.sched_delete",
                action: Action::SchedulerDelete(job.id.clone()),
                danger: true,
            }), r_del);
            y += 28.0 + space::X2;
        }
    }

    let r_ref = components::button(c, x, y, w, 34.0, tr(lang, "md.refresh"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::SchedulerRefresh), r_ref);
    y += 34.0 + space::X3;

    out.height = y - ctx.y0;
    out
}

/// Voice Call Dialer & Call Audio Settings (Mic mode, experimental VoNR).
pub fn dialer(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let d = &s.draft;
    let mut out = Out::new();
    let mut y = ctx.y0;

    // Number display card.
    components::hero_card(c, x, y, w, 54.0);
    let disp = if d.dial_number.is_empty() { tr(lang, "md.dialer.hint") } else { d.dial_number.as_str() };
    let disp_col = if d.dial_number.is_empty() { color::ON_SURFACE_VARIANT } else { color::ON_SURFACE };
    let fit = components::ellipsize(c, FontId::Digits, disp, type_scale::HEADLINE, w - 28.0);
    c.text(FontId::Digits, &fit, x + w / 2.0, y + 36.0, type_scale::HEADLINE, disp_col, Align::Center);
    y += 54.0 + space::X2;

    // 3x4 keypad.
    let keys = [['1', '2', '3'], ['4', '5', '6'], ['7', '8', '9'], ['*', '0', '#']];
    let kw = (w - 2.0 * space::X2) / 3.0;
    let kh = 38.0;
    for row in keys {
        for (col_i, ch) in row.iter().enumerate() {
            let kx = x + col_i as f32 * (kw + space::X2);
            let rk = components::button(c, kx, y, kw, kh, &ch.to_string(), color::SURFACE_HIGH, color::ON_SURFACE);
            out.hit(Intent::Act(Action::DialKey(*ch)), rk);
        }
        y += kh + space::X1;
    }

    // Bottom utility row: [+], [C], [<-]
    let r_plus = components::button(c, x, y, kw, 32.0, "+", color::SURFACE_CONTAINER, color::ON_SURFACE);
    out.hit(Intent::Act(Action::DialKey('+')), r_plus);
    let r_clr = components::button(c, x + kw + space::X2, y, kw, 32.0, "C", color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
    out.hit(Intent::Act(Action::DialClear), r_clr);
    let r_bs = components::button(c, x + 2.0 * (kw + space::X2), y, kw, 32.0, "<-", color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::DialBackspace), r_bs);
    y += 32.0 + space::X2;

    let r_call = components::button(c, x, y, w, 40.0, tr(lang, "md.dialer.call_btn"), color::SUCCESS_CONTAINER, color::SUCCESS);
    out.hit(Intent::Act(Action::DialSubmit), r_call);
    y += 40.0 + space::X2;

    // Call audio settings.
    y = components::section_label(c, x, y + 4.0, tr(lang, "md.dialer.audio")) + 4.0;
    let r_mic = components::list_row(c, x, y, w, Some((Icon::Phone, color::PRIMARY)), tr(lang, "md.dialer.mic"), &d.dial_mic_mode, Trailing::Chevron);
    out.hit(Intent::Act(Action::DialMicCycle), r_mic);
    y += r_mic[3] + space::X1;

    let r_vonr = components::list_row(c, x, y, w, Some((Icon::Signal, color::TERTIARY)), "VoNR (5G)", tr(lang, "md.dialer.vonr_note"), Trailing::Switch(d.dial_vonr));
    out.hit(Intent::Act(Action::DialVonrToggle), r_vonr);
    y += r_vonr[3] + space::X3;

    out.height = y - ctx.y0;
    out
}

/// MMS Inbox & Retry/Delete Management.
pub fn mms(c: &mut Canvas, ctx: &Ctx) -> Out {
    let (s, lang, x, w) = (ctx.s, ctx.lang, ctx.x, ctx.w);
    let mut out = Out::new();
    let mut y = ctx.y0;

    let r_ref = components::button(c, x, y, w, 34.0, tr(lang, "md.refresh"), color::SECONDARY_CONTAINER, color::ON_SECONDARY_CONTAINER);
    out.hit(Intent::Act(Action::MmsRefresh), r_ref);
    y += 34.0 + space::X2;

    if !s.mms_loaded {
        c.text(FontId::Sans, tr(lang, "md.loading"), x + w / 2.0, y + 24.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 48.0;
    } else if s.mms.is_empty() {
        c.text(FontId::Sans, tr(lang, "md.mms.empty"), x + w / 2.0, y + 24.0, type_scale::BODY, color::ON_SURFACE_VARIANT, Align::Center);
        y += 48.0;
    } else {
        for m in s.mms.iter().take(20) {
            let head = format!("{} ({})", if m.number.is_empty() { tr(lang, "common.unknown") } else { m.number.as_str() }, m.direction);
            let sub = format!("{} · {} · {} att", m.status, m.date, m.parts_count);
            let body = if !m.subject.is_empty() { &m.subject } else { &m.text };
            let preview = if body.is_empty() { sub } else { format!("{body} · {sub}") };
            let r = components::list_row(c, x, y, w, Some((Icon::Messages, color::PRIMARY)), &head, &preview, Trailing::None);
            let _ = r;
            y += r[3] + space::X1;
            let half = (w - space::X2) / 2.0;
            if m.status != "received" && m.status != "sent" {
                let r_re = components::button(c, x, y, half, 26.0, tr(lang, "md.sms_fwd.retry"), color::PRIMARY_CONTAINER, color::ON_PRIMARY_CONTAINER);
                out.hit(Intent::Act(Action::MmsRetry(m.id)), r_re);
            }
            let del_x = if m.status != "received" && m.status != "sent" { x + half + space::X2 } else { x };
            let del_w = if m.status != "received" && m.status != "sent" { half } else { w };
            let r_del = components::button(c, del_x, y, del_w, 26.0, tr(lang, "md.mms.delete"), color::ERROR_CONTAINER, color::ON_ERROR_CONTAINER);
            out.hit(Intent::Act(Action::MmsDelete(m.id)), r_del);
            y += 26.0 + space::X2;
        }
    }
    y += space::X2;

    out.height = y - ctx.y0;
    out
}
