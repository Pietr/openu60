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
    /// Radio measurements: RSRP, SINR, band, bandwidth.
    Signal,
    /// Battery, charger, USB power.
    Charging,
    /// Version, resources, where the panel talks to.
    About,
}

impl Detail {
    pub fn title_key(self) -> &'static str {
        match self {
            Detail::Signal => "md.detail.signal",
            Detail::Charging => "md.detail.charging",
            Detail::About => "md.detail.about",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Detail::Signal => Icon::Signal,
            Detail::Charging => Icon::Bolt,
            Detail::About => Icon::Info,
        }
    }

    /// Tab whose bar stays highlighted while the detail page is open.
    pub fn parent(self) -> Tab {
        match self {
            Detail::Signal => Tab::Network,
            Detail::Charging => Tab::System,
            Detail::About => Tab::Settings,
        }
    }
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
    /// Close the detail page.
    Back,
    /// Move the scroll offset by this many pixels (positive scrolls down).
    Scroll(f32),
}

/// Current position in the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nav {
    pub tab: Tab,
    pub detail: Option<Detail>,
}

impl Default for Nav {
    fn default() -> Self {
        Nav::new()
    }
}

impl Nav {
    pub const fn new() -> Self {
        Nav { tab: Tab::Dashboard, detail: None }
    }

    /// Switches tab and closes any detail page.
    pub fn select(&mut self, tab: Tab) {
        self.tab = tab;
        self.detail = None;
    }

    pub fn open(&mut self, detail: Detail) {
        self.detail = Some(detail);
    }

    /// Closes the detail page; false when there was none (the caller may exit the panel).
    pub fn back(&mut self) -> bool {
        self.detail.take().is_some()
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
}
