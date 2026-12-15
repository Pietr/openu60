pub mod call;
pub mod language;
pub mod sms;
pub mod usb;

use crate::gfx::{palette, Align, Canvas, FontId, Rgba};
use crate::i18n::{tr, Lang};
use crate::model::Status;

/// Something a tap on the screen asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Brightness(i32),
    Timeout(u32),
    StockUi,
    PowerMenu,
    /// Switch to "hotspot", "repeater" or "client".
    SetMode(String),
    RelayScan,
    RelayJoin(String, bool),
    ChargeLimitToggle,
    ChargeLimit(i32),
    PowerbankToggle,
    /// USB mode: "user", "debug" or "charging".
    UsbMode(String),
    /// Close the plug-in prompt without changing anything.
    UsbPromptClose,
    Hangup,
    AdblockToggle,
    /// Minutes; 0 means "until 7 tomorrow morning".
    AdblockPause(u32),
    AdblockResume,
    AdblockAllowDomain(String),
    AdblockRemoveAllow(String),
    AdblockClearAllow,
    AdblockSetSource(usize),
    ToggleWakeCover,
    WakeHomeDelay(u32),
    ToggleBatteryPct,
    ToggleSpeedUnit,
    Reboot,
    PowerOff,
    AdblockUpdate,
    DismissMissed,
    /// Automatic time zone on/off.
    TzAuto(bool),
    /// Manual time zone: move the offset by this many minutes.
    TzStep(i32),
    TimeAutoToggle,
    SyncNow,
    /// Mark these messages read on the router.
    SmsMarkRead(Vec<i64>),
    /// Select a language in the first-run setup screen.
    SelectLang(Lang),
    /// Confirm and save the language in the first-run setup screen.
    ConfirmLang(Lang),
    /// Switch language immediately from Settings -> Language.
    SetLang(Lang),
    // Extended Material Design actions
    ModemDataToggle,
    AirplaneToggle,
    NetworkMode(String),
    Wifi7Toggle,
    WifiGuestToggle,
    RelayDisconnect,
    DohToggle,
    DohClearCache,
    TailscaleToggle,
    MihomoStart,
    MihomoStop,
    MihomoRestart,
    MihomoPanic,
    MihomoSelectProxy(String, String),
    MihomoRefreshProxies,
    CellNeighborsScan,
    CellLockReset,
    CellBandReset,
    OosPolicyToggle,
    ConnWatchdogToggle,
    PowerSaveToggle,
    FastBootToggle,
    AutoSleepToggle,
    AutoSleepTimeout(String),
    KillBloat,
    RefreshTop,
    RefreshClients,
    UpdateCheck,
    UpdateApply,
    PushTest,
    CallAnswer,
    CallMuteToggle,
    SmsDelete(Vec<i64>),
    OperatorAuto,
    OperatorScan,
    OperatorRegister(String, String, String),
    WifiMasterToggle,
    WifiRadioToggle(bool), // true = 5G, false = 2.4G
    WifiTxPower(bool, String),
    WifiChannel(bool, String),
    WifiWidth(bool, String),
    WifiEnc(bool, String),
    WifiHiddenToggle(bool),
    WifiGuestHiddenToggle,
    WifiGuestIsolateToggle,
    WifiGuestDuration(String),
    BandLockTab(bool),
    BandSelectToggle(bool, String),
    BandSelectAll(bool),
    BandSelectClear(bool),
    BandApply(bool),
    RoamToggle,
    CellLockNeighbor(String, String, String),
    StcToggle,
    StcReset,
    SignalDetectStart,
    SignalDetectStop,
    SpeedtestSelectServer(Option<u64>),
    SpeedtestStart,
    SpeedtestStop,
    SpeedtestRefreshServers,
    ApnModeSet(bool),
    ApnActivate(String),
    VoiceUnlockToggle,
    FirewallToggle,
    UpnpToggle,
    QosToggle,
    SimPinKey(char),
    SimPinSubmit,
    DataPlanToggle,
    DataPlanQuota(u64),
    DataPlanDaily(u64),
    DataPlanResetDay(u8),
    // T9 universal input
    OpenT9(crate::t9::T9Field),
    T9Key(char),
    T9TabSymbols,
    T9TabLetters,
    T9TabDigits,
    T9CursorLeft,
    T9Backspace,
    T9Confirm,
    // Wi-Fi SSID / password & show toggle
    WifiToggleShowKeys,
    WifiSetSsid(bool, String),
    WifiSetKey(bool, String),
    WifiGuestSetSsid(String),
    WifiGuestSetKey(String),
    // Battery / System
    ChargeStopToggle,
    FactoryReset,
    // SMS & Forwarding
    SmsPrepareReply(String),
    SmsSendDraft,
    SmsForwardToggle,
    SmsForwardRuleToggle(u64, bool),
    SmsForwardClearLog,
    SmsForwardRetry(usize),
    SmsForwardTest(String),
    SmsForwardRefresh,
    // DoH & Mihomo
    DohSetUpstream(String),
    DohRefreshCache,
    MihomoClearLogs,
    MihomoClearSafeMode,
    // SIM, USSD, STK
    SimSubTab(u8),
    SimPinChangeSubmit,
    SimPukSubmit,
    SimPinModeToggle(String),
    UssdSend(String),
    UssdRespond(String),
    UssdCancel,
    StkRefresh,
    StkSelect(u64),
    StkBack,
    StkCancel,
    // Cell Lock, STC params, APN
    CellLockLteDraft,
    CellLockNrDraft,
    StcParamStep(u8, i32),
    StcParamsSave,
    ApnPdpCycle,
    ApnCreate,
    ApnDelete(String),
    // Router config (DNS, LAN, Firewall, DMZ, VPN, Domain Filter, LAN ping)
    RouterDnsModeToggle,
    RouterDnsSave,
    RouterLanSave,
    RouterDhcpToggle,
    RouterFwLevel(String),
    RouterNatToggle,
    RouterDmzToggle,
    RouterDmzSave,
    RouterVpnToggle(u8),
    RouterDomainFilterToggle,
    RouterDomainFilterMode,
    RouterDomainFilterAdd(String),
    RouterDomainFilterDel(String),
    LanPingRun,
    // AT Terminal & Scheduler
    AtRun(String),
    AtRefreshPort,
    SchedulerToggle(String, bool),
    SchedulerDelete(String),
    SchedulerPresetCycle,
    SchedulerCreatePreset,
    SchedulerRefresh,
    SchedulerDaysCycle,
    // Wi-Fi repeater T9 join
    RelayJoinPrompt(String),
    RelayJoinWithPsk(String, String),
    // Voice Dialer & DTMF
    DialKey(char),
    DialBackspace,
    DialClear,
    DialSubmit,
    DialMicCycle,
    DialVonrToggle,
    CallDtmf(char),
    // Port forwarding
    PortFwdSwitchToggle,
    PortFwdProtoCycle,
    PortFwdCreate,
    PortFwdDelete(String),
    // Tailscale, Mihomo, DoH, SIM NCK, LAN speed, SMS Forward rules, MMS
    TailscaleLoginUrl,
    TailscaleSetHostname(String),
    TailscaleLogout,
    MihomoSetMode(String),
    MihomoRefreshLogs,
    DohToggleCache,
    DohSetTimeout(u32),
    SimUnlockSubmit(String),
    LanSpeedRun,
    SmsFwdRuleTypeCycle,
    SmsFwdRuleCreate,
    SmsFwdRuleDelete(u64),
    MmsRefresh,
    MmsRetry(u64),
    MmsDelete(u64),
}

pub type Hits = Vec<(Action, [f32; 4])>;

pub fn net_type_label(s: &Status) -> &str {
    if s.net_type == "NO_SERVICE" || s.net_type.is_empty() {
        tr(s.lang, "common.no_service")
    } else {
        &s.net_type
    }
}

pub fn button(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, label: &str, fill: Rgba) -> [f32; 4] {
    c.rrect(x, y, w, h, 12.0, fill);
    c.text(FontId::Sans, label, x + w / 2.0, y + h / 2.0 + 5.0, 13.0, palette::WHITE, Align::Center);
    [x, y, w, h]
}
