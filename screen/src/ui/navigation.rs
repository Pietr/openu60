//! Where the panel can go: five tabs plus one level of detail pages.
//!
//! Switching is instant: the tab index and the detail slot change, the next frame draws the new
//! screen. There is no back stack deeper than one page and no transition state.

use crate::pages::Action;
use crate::ui::components::Icon;

/// Bottom navigation destinations.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Dashboard,
    Network,
    Wifi,
    System,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Dashboard, Tab::Network, Tab::Wifi, Tab::System, Tab::Settings];

    pub fn index(self) -> usize {
        match self {
            Tab::Dashboard => 0,
            Tab::Network => 1,
            Tab::Wifi => 2,
            Tab::System => 3,
            Tab::Settings => 4,
        }
    }

    pub fn from_index(i: usize) -> Tab {
        Tab::ALL[i.min(Tab::ALL.len() - 1)]
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Tab::Dashboard => "md.tab.home",
            Tab::Network => "md.tab.network",
            Tab::Wifi => "md.tab.wifi",
            Tab::System => "md.tab.system",
            Tab::Settings => "md.tab.settings",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tab::Dashboard => Icon::Home,
            Tab::Network => Icon::Signal,
            Tab::Wifi => Icon::Wifi,
            Tab::System => Icon::Cpu,
            Tab::Settings => Icon::Gear,
        }
    }

    pub fn next(self) -> Tab {
        Tab::from_index((self.index() + 1) % Tab::ALL.len())
    }

    pub fn prev(self) -> Tab {
        Tab::from_index((self.index() + Tab::ALL.len() - 1) % Tab::ALL.len())
    }
}

/// Pages opened from a row, one level below their tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    /// Radio measurements: RSRP, SINR, band, bandwidth, neighbors, STC.
    Signal,
    /// Battery, charger, USB power.
    Charging,
    /// Connected Wi-Fi / DHCP clients.
    Clients,
    /// SMS inbox threads.
    Sms,
    /// Single SMS conversation thread.
    SmsThread(u64),
    /// AdBlock statistics, pause controls, top domains.
    Adblock,
    /// DNS-over-HTTPS proxy status and cache.
    Doh,
    /// Tailscale VPN status and control.
    Tailscale,
    /// Mihomo proxy status and node selector.
    Mihomo,
    /// SIM card & modem identity.
    Sim,
    /// Manual/automatic operator selection (roaming).
    Operators,
    /// LTE / 5G NR band lock selection.
    BandLock,
    /// Interfaces, WatchLink, OOS policy & ConnWatchdog.
    NetDiag,
    /// Hotspot QR code and paired phones.
    Pair,
    /// Detailed Wi-Fi radio and guest settings.
    WifiSettings,
    /// Full Wi-Fi channel picker (false = 2.4 GHz, true = 5 GHz).
    WifiChannels(bool),
    /// Running processes, thermal sensors & bloat cleaner.
    Processes,
    /// Fork OTA firmware updates.
    Update,
    /// Version, hardware info, runtime.
    About,
    /// On-router speedtest tool.
    Speedtest,
    /// Signal detect sweep (best base station quality).
    SignalDetect,
    /// APN profile & Auto/Manual mode switcher.
    Apn,
    /// SIM PIN numeric keypad.
    SimPin,
    /// Monthly & daily data plan quota settings.
    DataPlan,
    /// Universal multi-tap T9 keyboard input screen.
    T9Input,
    /// SMS auto-forwarding rules & logs.
    SmsForward,
    /// Full router DNS, LAN, Firewall, DMZ, VPN & Domain Filter.
    RouterCfg,
    /// Carrier USSD dialer & interactive session.
    Ussd,
    /// SIM Toolkit (STK) menu browser.
    Stk,
    /// Modem AT command terminal.
    AtTerminal,
    /// Automated recurring/one-shot task scheduler.
    Scheduler,
    /// Outgoing voice dialer & call audio settings.
    Dialer,
    /// MMS messages list & attachments.
    Mms,
}

impl Detail {
    pub fn title_key(self) -> &'static str {
        match self {
            Detail::Signal => "md.detail.signal",
            Detail::Charging => "md.detail.charging",
            Detail::Clients => "md.detail.clients",
            Detail::Sms | Detail::SmsThread(_) => "sms.title",
            Detail::Adblock => "adblock.title",
            Detail::Doh => "md.detail.doh",
            Detail::Tailscale => "md.detail.tailscale",
            Detail::Mihomo => "md.detail.mihomo",
            Detail::Sim => "md.detail.sim",
            Detail::Operators => "md.detail.operators",
            Detail::BandLock => "md.detail.bands",
            Detail::NetDiag => "md.detail.netdiag",
            Detail::Pair => "pair.title",
            Detail::WifiSettings => "md.detail.wifi_cfg",
            Detail::WifiChannels(false) => "md.detail.ch_2g",
            Detail::WifiChannels(true) => "md.detail.ch_5g",
            Detail::Processes => "md.detail.processes",
            Detail::Update => "md.detail.update",
            Detail::About => "md.detail.about",
            Detail::Speedtest => "md.detail.speedtest",
            Detail::SignalDetect => "md.detail.sigdetect",
            Detail::Apn => "md.detail.apn",
            Detail::SimPin => "md.detail.sim_pin",
            Detail::DataPlan => "md.detail.dataplan",
            Detail::T9Input => "md.detail.t9",
            Detail::SmsForward => "md.detail.sms_fwd",
            Detail::RouterCfg => "md.detail.router_cfg",
            Detail::Ussd => "md.detail.ussd",
            Detail::Stk => "md.detail.stk",
            Detail::AtTerminal => "md.detail.at",
            Detail::Scheduler => "md.detail.scheduler",
            Detail::Dialer => "md.detail.dialer",
            Detail::Mms => "md.detail.mms",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Detail::Signal => Icon::Signal,
            Detail::Charging => Icon::Bolt,
            Detail::Clients => Icon::Users,
            Detail::Sms | Detail::SmsThread(_) => Icon::Messages,
            Detail::Adblock => Icon::Shield,
            Detail::Doh => Icon::Lock,
            Detail::Tailscale => Icon::Globe,
            Detail::Mihomo => Icon::Layers,
            Detail::Sim => Icon::Tune,
            Detail::Operators => Icon::Globe,
            Detail::BandLock => Icon::Signal,
            Detail::NetDiag => Icon::Globe,
            Detail::Pair => Icon::Qr,
            Detail::WifiSettings | Detail::WifiChannels(_) => Icon::Wifi,
            Detail::Processes => Icon::Cpu,
            Detail::Update => Icon::Update,
            Detail::About => Icon::Info,
            Detail::Speedtest => Icon::Signal,
            Detail::SignalDetect => Icon::Signal,
            Detail::Apn => Icon::Tune,
            Detail::SimPin => Icon::Lock,
            Detail::DataPlan => Icon::Signal,
            Detail::T9Input => Icon::Tune,
            Detail::SmsForward => Icon::Messages,
            Detail::RouterCfg => Icon::Globe,
            Detail::Ussd => Icon::Phone,
            Detail::Stk => Icon::Layers,
            Detail::AtTerminal => Icon::Cpu,
            Detail::Scheduler => Icon::Tune,
            Detail::Dialer => Icon::Phone,
            Detail::Mms => Icon::Messages,
        }
    }

    /// Tab whose bar stays highlighted while the detail page is open.
    pub fn parent(self) -> Tab {
        match self {
            Detail::Signal | Detail::SignalDetect | Detail::Speedtest | Detail::Apn | Detail::SimPin | Detail::Adblock | Detail::Doh | Detail::Tailscale | Detail::Mihomo | Detail::Sim | Detail::Operators | Detail::BandLock | Detail::NetDiag | Detail::RouterCfg | Detail::Ussd | Detail::Stk | Detail::Dialer => Tab::Network,
            Detail::Charging | Detail::Processes | Detail::Update | Detail::AtTerminal | Detail::Scheduler => Tab::System,
            Detail::Clients | Detail::Pair | Detail::WifiSettings | Detail::WifiChannels(_) => Tab::Wifi,
            Detail::Sms | Detail::SmsThread(_) | Detail::SmsForward | Detail::Mms | Detail::DataPlan => Tab::Dashboard,
            Detail::About | Detail::T9Input => Tab::Settings,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConfirmReq {
    pub title_key: &'static str,
    pub body_key: &'static str,
    pub action: Action,
    pub danger: bool,
}

/// What a tap on the panel asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// An existing router action, run through `actions::run`.
    Act(Action),
    /// Show another tab.
    Tab(Tab),
    /// Open a detail page above the current tab.
    Detail(Detail),
    /// Open an SMS thread and mark any unread messages in it as read.
    OpenSmsThread(u64, Vec<i64>),
    /// Show an in-panel confirmation dialog before running a destructive action.
    AskConfirm(ConfirmReq),
    ConfirmAccept,
    ConfirmCancel,
    /// Close the detail page.
    Back,
    /// Move the scroll offset by this many pixels (positive scrolls down).
    Scroll(f32),
}

/// Current position in the panel, with a back stack for nested detail pages.
#[derive(Clone, Debug, PartialEq)]
pub struct Nav {
    pub tab: Tab,
    pub detail: Option<Detail>,
    pub history: Vec<Detail>,
}

impl Default for Nav {
    fn default() -> Self {
        Nav::new()
    }
}

impl Nav {
    pub const fn new() -> Self {
        Nav { tab: Tab::Dashboard, detail: None, history: Vec::new() }
    }

    /// Switches tab and closes any detail page hierarchy.
    pub fn select(&mut self, tab: Tab) {
        self.tab = tab;
        self.detail = None;
        self.history.clear();
    }

    pub fn open(&mut self, detail: Detail) {
        if let Some(cur) = self.detail {
            if cur != detail {
                self.history.push(cur);
            }
        }
        self.detail = Some(detail);
    }

    /// Steps back one level (child detail -> parent detail -> tab); false when already at root.
    pub fn back(&mut self) -> bool {
        if let Some(prev) = self.history.pop() {
            self.detail = Some(prev);
            true
        } else if self.detail.take().is_some() {
            true
        } else {
            false
        }
    }

    pub fn title_key(&self) -> &'static str {
        match self.detail {
            Some(d) => d.title_key(),
            None => self.tab.title_key(),
        }
    }

    /// Tab highlighted in the bottom bar, including while a child page is open.
    pub fn active_tab(&self) -> Tab {
        match self.detail {
            Some(Detail::T9Input) => self.history.first().map(|d| d.parent()).unwrap_or(self.tab),
            Some(d) => d.parent(),
            None => self.tab,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_cycle_in_both_directions() {
        assert_eq!(Tab::Dashboard.next(), Tab::Network);
        assert_eq!(Tab::Settings.next(), Tab::Dashboard);
        assert_eq!(Tab::Dashboard.prev(), Tab::Settings);
        assert_eq!(Tab::from_index(99), Tab::Settings);
        assert_eq!(Tab::from_index(0).index(), 0);
    }

    #[test]
    fn every_tab_has_its_own_title_and_icon_key() {
        let mut keys = Vec::new();
        for t in Tab::ALL {
            assert!(t.title_key().starts_with("md.tab."));
            assert!(!keys.contains(&t.title_key()));
            keys.push(t.title_key());
        }
        assert_eq!(keys.len(), 5);
    }

    #[test]
    fn selecting_a_tab_closes_the_detail_page() {
        let mut nav = Nav::new();
        nav.open(Detail::About);
        assert_eq!(nav.active_tab(), Tab::Settings);
        nav.select(Tab::Wifi);
        assert_eq!(nav.detail, None);
        assert_eq!(nav.tab, Tab::Wifi);
    }

    #[test]
    fn back_reports_whether_it_closed_anything() {
        let mut nav = Nav::new();
        assert!(!nav.back());
        nav.open(Detail::Signal);
        assert_eq!(nav.active_tab(), Tab::Network);
        assert!(nav.back());
        assert_eq!(nav.detail, None);
        // The tab itself was never changed, so closing returns to the one that was selected.
        assert_eq!(nav.active_tab(), Tab::Dashboard);
    }

    #[test]
    fn detail_pages_belong_to_a_tab() {
        assert_eq!(Detail::Signal.parent(), Tab::Network);
        assert_eq!(Detail::Charging.parent(), Tab::System);
        assert_eq!(Detail::About.parent(), Tab::Settings);
    }

    #[test]
    fn nested_detail_back_steps_one_level_at_a_time() {
        let mut nav = Nav::new();
        nav.select(Tab::Network);
        nav.open(Detail::Signal);
        nav.open(Detail::SignalDetect);
        assert_eq!(nav.detail, Some(Detail::SignalDetect));
        assert!(nav.back());
        assert_eq!(nav.detail, Some(Detail::Signal));
        assert!(nav.back());
        assert_eq!(nav.detail, None);
        assert_eq!(nav.tab, Tab::Network);
        assert!(!nav.back());

        // Also works for Signal -> BandLock, Sim -> SimPin, Sim -> Apn, Wifi -> WifiChannels, Sms -> Thread.
        for (parent, child) in [
            (Detail::Signal, Detail::BandLock),
            (Detail::Sim, Detail::SimPin),
            (Detail::Sim, Detail::Apn),
            (Detail::WifiSettings, Detail::WifiChannels(true)),
            (Detail::Sms, Detail::SmsThread(42)),
        ] {
            nav.select(parent.parent());
            nav.open(parent);
            nav.open(child);
            assert!(nav.back());
            assert_eq!(nav.detail, Some(parent));
            assert!(nav.back());
            assert_eq!(nav.detail, None);
        }
    }
}
