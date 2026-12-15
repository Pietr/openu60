//! The tab screens and the detail pages of the Material panel.
//!
//! A screen paints into the shared canvas using absolute y coordinates that already include the
//! scroll offset, records hit boxes for whatever is tappable, and reports how tall its content
//! is. The panel crops the result to the band between the app bar and the navigation bar.

pub mod cover;
pub mod dashboard;
pub mod details;
pub mod details_comm;
pub mod details_net;
pub mod details_sys;
pub mod details_tools;
pub mod network;
pub mod settings;
pub mod system;
pub mod t9;
pub mod wifi;

use crate::gfx::{Align, Canvas, FontId, Rgba};
use crate::i18n::{tr, tr_args, Lang};
use crate::model::Status;
use crate::settings::Settings;
use crate::ui::components::{self, Icon};
use crate::ui::navigation::{Intent, Tab};
use crate::ui::theme::{self, color, type_scale};

/// Everything a screen may read while drawing.
pub struct Ctx<'a> {
    pub s: &'a Status,
    pub set: &'a Settings,
    pub lang: Lang,
    /// Left edge of the content column.
    pub x: f32,
    /// Width of the content column.
    pub w: f32,
    /// Canvas y of the first content row, already scrolled.
    pub y0: f32,
}

impl<'a> Ctx<'a> {
    pub fn new(s: &'a Status, set: &'a Settings, lang: Lang, y0: f32) -> Self {
        Ctx { s, set, lang, x: theme::MARGIN, w: theme::content_w(), y0 }
    }
}

/// Hit boxes plus the height the content needs without scrolling.
#[derive(Default)]
pub struct Out {
    pub hits: Vec<(Intent, [f32; 4])>,
    pub height: f32,
}

impl Out {
    pub fn new() -> Self {
        Out::default()
    }

    pub fn hit(&mut self, intent: Intent, rect: [f32; 4]) {
        self.hits.push((intent, rect));
    }
}

/// Draws one tab, or its detail page when `detail` is set.
pub fn draw(c: &mut Canvas, ctx: &Ctx, tab: Tab) -> Out {
    match tab {
        Tab::Dashboard => dashboard::draw(c, ctx),
        Tab::Network => network::draw(c, ctx),
        Tab::Wifi => wifi::draw(c, ctx),
        Tab::System => system::draw(c, ctx),
        Tab::Settings => settings::draw(c, ctx),
    }
}

/// Compact horizontal quick-action tile: icon badge on left, label and value on right. Returns its box.
pub fn tile(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, icon: Icon, label: &str, value: &str, tint: Rgba) -> [f32; 4] {
    components::card(c, x, y, w, h);
    let cy = y + h / 2.0;
    c.circle(x + 22.0, cy, 13.0, theme::blend(color::SURFACE_CONTAINER, tint.alpha(0.20)));
    components::draw_icon(c, x + 22.0, cy, 15.0, icon, tint);
    let tx = x + 42.0;
    let inner = (w - 50.0).max(0.0);
    let label = components::ellipsize(c, FontId::Sans, label, type_scale::LABEL, inner);
    c.text(FontId::Sans, &label, tx, y + 21.0, type_scale::LABEL, color::ON_SURFACE_VARIANT, Align::Left);
    let value = components::ellipsize(c, FontId::Sans, value, type_scale::BODY, inner);
    c.text(FontId::Sans, &value, tx, y + 39.0, type_scale::BODY, color::ON_SURFACE, Align::Left);
    [x, y, w, h]
}

/// A titled card that holds custom content: draws the card and the title, returns the body y.
pub fn titled_card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, title: &str) -> f32 {
    components::card(c, x, y, w, h);
    let t = components::ellipsize(c, FontId::Sans, title, type_scale::TITLE, (w - 2.0 * theme::CARD_PAD).max(0.0));
    c.text(FontId::Sans, &t, x + theme::CARD_PAD, y + 22.0, type_scale::TITLE, color::ON_SURFACE, Align::Left);
    y + 34.0
}

/// Draws a titled card populated with key/value rows; returns the next y.
pub fn spec_card(c: &mut Canvas, x: f32, y: f32, w: f32, title: &str, rows: &[(&str, String)]) -> f32 {
    let h = rows.len().max(1) as f32 * 22.0 + 40.0;
    let mut ly = titled_card(c, x, y, w, h, title) + 12.0;
    let inner = (w - 2.0 * theme::CARD_PAD).max(0.0);
    for (k, v) in rows {
        components::spec_row(c, x + theme::CARD_PAD, ly, inner, k, v, color::ON_SURFACE);
        ly += 22.0;
    }
    y + h
}

/// Human-readable relative age ("przed chwilą", "12 min temu", ...).
pub fn ago_text(lang: Lang, unix_ts: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let d = now.saturating_sub(unix_ts);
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

/// Localized summary of paired phones & active QUIC remote link ("direct" / "relay" / standby).
pub fn remote_link_text(lang: Lang, s: &Status) -> String {
    if s.paired_phones == 0 {
        tr(lang, "network.no_phones").to_string()
    } else {
        let st = match s.remote_mode.as_str() {
            "direct" => tr(lang, "remote.direct"),
            "relay" => tr(lang, "remote.relay"),
            "" => tr(lang, "remote.standby"),
            other => other,
        };
        tr_args(lang, "network.phones_status", &[("n", &s.paired_phones.to_string()), ("status", st)])
    }
}

/// Shared battery status label for Dashboard and System.
pub fn battery_state_text(lang: Lang, s: &Status) -> &'static str {
    if s.bypass {
        tr(lang, "network.bat_bypass")
    } else if s.powerbank {
        tr(lang, "network.bat_powerbank")
    } else if s.charging && s.slow_charge {
        tr(lang, "network.bat_slow")
    } else if s.charging {
        tr(lang, "network.bat_charging")
    } else {
        tr(lang, "network.bat_idle")
    }
}

/// Colour tint matching `model::quality` level (0..=3).
pub fn quality_tint(level: u8) -> Rgba {
    match level {
        0 => color::SUCCESS,
        1 => color::TERTIARY,
        2 => color::WARNING,
        _ => color::ERROR,
    }
}

/// Compact uptime string ("1d 4h", "3h 12m", "45m").
pub fn uptime_str(secs: u64) -> String {
    let d = secs / 86_400;
    let h = (secs % 86_400) / 3600;
    let m = (secs % 3600) / 60;
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Fonts;

    fn fonts() -> Fonts {
        let f = include_bytes!("../../../assets/latin-ext-fallback.ttf");
        Fonts::load(f, f).expect("fallback font")
    }

    fn ctx<'a>(s: &'a Status, set: &'a Settings) -> Ctx<'a> {
        Ctx::new(s, set, s.lang, theme::content_top())
    }

    #[test]
    fn every_tab_draws_and_reports_a_height() {
        let fonts = fonts();
        let s = Status::mock();
        let set = Settings::default();
        for tab in Tab::ALL {
            let mut c = Canvas::new(&fonts);
            let out = draw(&mut c, &ctx(&s, &set), tab);
            assert!(out.height > 0.0, "{tab:?} reported no height");
            assert!(!out.hits.is_empty(), "{tab:?} has nothing tappable");
        }
    }

    #[test]
    fn hit_boxes_stay_inside_the_panel_width() {
        let fonts = fonts();
        let s = Status::mock();
        let set = Settings::default();
        for tab in Tab::ALL {
            let mut c = Canvas::new(&fonts);
            for (intent, r) in draw(&mut c, &ctx(&s, &set), tab).hits {
                assert!(r[0] >= 0.0 && r[0] + r[2] <= 320.5, "{tab:?} {intent:?} is off the panel: {r:?}");
                assert!(r[3] > 0.0 && r[2] > 0.0, "{tab:?} {intent:?} has an empty box");
            }
        }
    }

    #[test]
    fn every_detail_page_draws_in_every_language() {
        use crate::i18n::Lang;
        use crate::pages::sms::thread_key;
        use crate::ui::navigation::Detail;

        let fonts = fonts();
        let set = Settings::default();
        let details = [
            Detail::Signal,
            Detail::Charging,
            Detail::Clients,
            Detail::Sms,
            Detail::SmsThread(thread_key("+61 412 345 678")),
            Detail::Adblock,
            Detail::Doh,
            Detail::Tailscale,
            Detail::Mihomo,
            Detail::Sim,
            Detail::Operators,
            Detail::BandLock,
            Detail::Speedtest,
            Detail::SignalDetect,
            Detail::Apn,
            Detail::SimPin,
            Detail::DataPlan,
            Detail::NetDiag,
            Detail::Pair,
            Detail::WifiSettings,
            Detail::WifiChannels(false),
            Detail::WifiChannels(true),
            Detail::Processes,
            Detail::Update,
            Detail::About,
            Detail::T9Input,
            Detail::SmsForward,
            Detail::RouterCfg,
            Detail::Ussd,
            Detail::Stk,
            Detail::AtTerminal,
            Detail::Scheduler,
            Detail::Dialer,
            Detail::Mms,
        ];
        for lang in Lang::ALL {
            let mut s = Status::mock();
            s.lang = lang;
            for d in details {
                let mut c = Canvas::new(&fonts);
                let out = details::draw(&mut c, &ctx(&s, &set), d);
                assert!(out.height > 0.0, "{d:?} ({lang:?}) reported no height");
                for (intent, r) in out.hits {
                    assert!(r[0] >= 0.0 && r[0] + r[2] <= 320.5, "{d:?} {intent:?} overflows width: {r:?}");
                    assert!(r[3] > 0.0 && r[2] > 0.0, "{d:?} {intent:?} has empty hitbox");
                }
            }
        }
    }

    #[test]
    fn band_lock_defaults_preselect_all_and_merge_live_carriers() {
        use crate::model::{
            device_bands, device_bands_for, lte_band_mask_dec, parse_band_csv,
            parse_lte_band_mask, recompute_band_lock_custom, BandLockState, Carrier, LTE_BANDS,
            LTE_BANDS_INTL, NR_BANDS, NR_BANDS_INTL, Status,
        };

        let def = BandLockState::default();
        assert!(!def.lte_custom && !def.nr_custom);
        assert_eq!(def.lte.len(), LTE_BANDS.len());
        assert_eq!(def.nr.len(), NR_BANDS.len());

        let carriers = vec![
            Carrier { band: "B20".into(), ..Default::default() },
            Carrier { band: "B30".into(), ..Default::default() },
            Carrier { band: "n75".into(), ..Default::default() },
        ];
        let lte = device_bands(false, &carriers);
        assert_eq!(lte.iter().filter(|(c, _, _)| c == "20").count(), 1);
        assert!(lte.iter().any(|(c, _, _)| c == "30"));
        assert_eq!(crate::model::band_freq("B20"), Some("800 MHz"));
        assert_eq!(crate::model::band_freq("n78"), Some("3500 MHz"));

        // Verify decimal encoding (nwinfo_set_gwl_bandlock) & hex decoding (nwinfo_get_netinfo).
        let intl_lte: Vec<String> = LTE_BANDS_INTL.iter().map(|s| (*s).to_string()).collect();
        assert_eq!(lte_band_mask_dec(&["1".into(), "3".into(), "7".into()]), "69");
        assert_eq!(lte_band_mask_dec(&intl_lte), "8386058387653");
        assert_eq!(0x7a0880800c5_u128.to_string(), "8386058387653");
        assert_eq!(parse_lte_band_mask("0x7a0880800c5", ""), intl_lte);
        assert_eq!(parse_lte_band_mask("0x000000045", ""), vec!["1", "3", "7"]);
        assert_eq!(parse_lte_band_mask("0x000000001", "1"), vec!["1".to_string()]);
        assert_eq!(
            parse_band_csv("1,3,7,8,20,28,38,40,41,75,77,78"),
            NR_BANDS_INTL.iter().map(|s| (*s).to_string()).collect::<Vec<_>>()
        );

        let mut st = Status::mock();
        st.device_sys.variant = "international".into();
        st.carriers.clear();
        assert_eq!(device_bands_for(false, &st).len(), LTE_BANDS.len());
        assert_eq!(device_bands_for(true, &st).len(), NR_BANDS.len());

        st.band_lock.hw_lte_synced = true;
        st.band_lock.lte_locked = intl_lte;
        recompute_band_lock_custom(&mut st);
        assert!(!st.band_lock.lte_custom);

        st.band_lock.lte_locked = vec!["1".into(), "3".into()];
        recompute_band_lock_custom(&mut st);
        assert!(st.band_lock.lte_custom);
    }

    #[test]
    fn cover_draws_in_every_language_with_bounded_hits() {
        use crate::i18n::Lang;

        let fonts = fonts();
        for lang in Lang::ALL {
            let mut s = Status::mock();
            s.lang = lang;
            let mut c = Canvas::new(&fonts);
            let out = cover::draw(&mut c, &s);
            assert!(out.height >= 480.0);
            assert!(!out.hits.is_empty());
            for (intent, r) in out.hits {
                assert!(r[0] >= 0.0 && r[0] + r[2] <= 320.5, "cover {intent:?} overflows width: {r:?}");
                assert!(r[2] > 0.0 && r[3] > 0.0, "cover {intent:?} empty hitbox");
            }
        }
    }

    #[test]
    fn operators_detail_draws_scanning_and_error_states() {
        use crate::pages::Action;
        use crate::ui::Detail;

        let fonts = fonts();
        let set = Settings::default();
        let mut s = Status::mock();
        // Current operator must stay tappable so user can lock manually onto home network.
        let mut c0 = Canvas::new(&fonts);
        let out0 = details::draw(&mut c0, &ctx(&s, &set), Detail::Operators);
        assert!(out0.hits.iter().any(|(i, _)| matches!(i, Intent::Act(Action::OperatorRegister(plmn, _, _)) if plmn == "26006")));

        s.op_scan.scanning = true;
        s.op_scan.scan_status = "searching".into();
        let mut c = Canvas::new(&fonts);
        assert!(details::draw(&mut c, &ctx(&s, &set), Detail::Operators).height > 0.0);

        s.op_scan.scanning = false;
        s.op_scan.loaded = false;
        s.op_scan.operators.clear();
        s.op_scan.last_error = "timeout".into();
        let mut c2 = Canvas::new(&fonts);
        assert!(details::draw(&mut c2, &ctx(&s, &set), Detail::Operators).height > 0.0);
    }

    #[test]
    fn splash_and_exit_draw_in_every_language() {
        use crate::i18n::Lang;

        let fonts = fonts();
        for lang in Lang::ALL {
            for p in [0.0f32, 0.5, 1.0] {
                let mut c = Canvas::new(&fonts);
                cover::draw_splash(&mut c, lang, p);
            }
            for act in ["stock", "reboot", "poweroff"] {
                let mut c = Canvas::new(&fonts);
                cover::draw_exit(&mut c, lang, act);
            }
        }
    }
}
