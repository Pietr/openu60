//! What the screen shows, filled from zte-agent (or mock data in previews).

use crate::i18n::{tr, tr_args, Lang};

/// How the battery is drawn in the status bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BatteryLook {
    /// On battery.
    Idle,
    /// Charging from a normal charger: blue.
    Charging,
    /// Charging from a weak source: amber.
    Slow,
    /// At the limit, running from the charger: blue with a shield.
    Bypass,
}

#[derive(Clone, Default)]
pub struct Status {
    pub hour: u32,
    pub minute: u32,
    pub month: u32,
    pub day: u32,
    pub weekday: u32, // 0 = Sunday
    pub carrier: String,
    pub net_type: String, // "4G", "5G", "无服务"
    pub band: String,     // "B3", "N78"
    pub bandwidth_mhz: f32,
    /// Every carrier in use, anchor first: the LTE primary plus its secondaries, and the NR ones
    /// when 5G is in play. Empty until the first signal poll.
    pub carriers: Vec<Carrier>,
    pub rsrp: f32,
    pub sinr: f32,
    pub bars: u8, // 0..=4
    pub roaming: bool,
    pub down_bps: f64,
    pub up_bps: f64,
    pub down_hist: Vec<f32>,
    pub up_hist: Vec<f32>,
    pub today_bytes: f64,
    pub month_bytes: f64,
    pub plan_bytes: Option<f64>,
    pub clients: u32,
    pub clients_band: String, // "5G" / "2.4G" / "混合"
    pub battery: u8,
    pub charging: bool,
    pub battery_hours: Option<f32>,
    pub memory_pct: f32,
    pub cpu_pct: f32,
    pub temp_c: f32,
    pub unread_sms: u32,
    pub missed_calls: u32,
    pub paired_phones: u32,
    pub remote_mode: String, // "局域网" / "远程·直连" / "远程·转发" / ""
    /// Uplink over Wi-Fi instead of the cellular network.
    pub wifi_uplink: bool,
    /// The router's internet mode: "hotspot" (SIM), "repeater" (home Wi-Fi + own hotspot),
    /// "client" (home Wi-Fi, own hotspot off).
    pub uplink_mode: String,
    pub wifi_uplink_signal: i32,
    /// Data received from the router at least once.
    pub live: bool,
    // Wi-Fi repeater
    pub relay_ssid: String,
    pub relay_freq: u32,
    pub relay_last_ssid: String,
    pub relay_connecting: bool,
    pub scan: Vec<Net>,
    pub scanning: bool,
    // Charging
    pub battery_temp_c: f32,
    pub battery_watts: f32,
    pub charge_limit_enabled: bool,
    pub charge_limit: u32,
    pub powerbank: bool,
    pub charger_connected: bool,
    /// Held at the charge limit on external power: the charger runs the router, the battery rests.
    pub bypass: bool,
    /// Charging from a weak source (a computer's USB port, a 5 V / 1 A adapter).
    pub slow_charge: bool,
    /// The firmware's USB mode: "user" (network sharing), "debug" (ADB) or "charging".
    pub usb_mode: String,
    /// Whether a USB cable is in (Type-C CC detected); None until the first reading.
    pub usb_cable: Option<bool>,
    /// Set when a cable is plugged in: show the USB choices for a while.
    pub usb_prompt: Option<std::time::Instant>,
    // Phone line
    pub call: Option<Call>,
    // Hotspot (for the pairing QR code)
    pub hotspot_ssid: String,
    pub hotspot_key: String,
    pub hotspot_enc: String,
    /// Last action result shown as a toast.
    pub toast: Option<(String, std::time::Instant)>,
    /// Hours from UTC the clock is shown in (agent's time-zone setting, else NITZ).
    pub tz_hours: f64,
    pub clock: ClockInfo,
    pub adblock: AdBlock,
    // Mirrored from the screen settings for the drawing code.
    pub speed_bytes: bool,
    pub battery_pct: bool,
    pub push_enabled: bool,
    pub push_devices: u32,
    pub missed: Vec<(String, u64)>,
    /// Messages, newest first (read for the 短信 page while the screen is on).
    pub sms: Vec<Sms>,
    pub sms_loaded: bool,
    pub lang: Lang,
    // Extended telemetry & controls for the Material Design panel
    pub rsrp_hist: Vec<f32>,
    pub modem_data_on: bool,
    pub modem_data_enable_raw: i64,
    pub data_guard_armed: bool,
    pub modem_conn_status: String,
    pub modem_connect_mode: i64,
    pub modem_roam_enable: i64,
    pub modem_internal_roam: i64,
    pub modem_airplane: bool,
    pub modem_operate_mode: String,
    pub modem_net_select: String,
    pub sim: SimInfo,
    pub wifi_ext: WifiExt,
    pub clients_list: Vec<ClientInfo>,
    pub clients_loaded: bool,
    pub net_ifaces: NetIfaces,
    pub cell_ext: CellExt,
    pub doh: DohInfo,
    pub tailscale: TailscaleInfo,
    pub mihomo: MihomoInfo,
    pub watchdog: WatchdogInfo,
    pub device_sys: DeviceSysInfo,
    pub update_info: UpdateInfo,
    pub call_muted: bool,
    pub op_scan: OperatorScanState,
    pub band_lock: BandLockState,
    pub signal_detect: SignalDetectState,
    pub speedtest: SpeedtestState,
    pub data_plan: DataPlanInfo,
    pub apn: ApnState,
    pub router_sec: RouterSecState,
    pub voice_unlock: VoiceUnlockState,
    pub pin_input: String,
    pub charging_stopped: bool,
    pub wifi_show_keys: bool,
    pub t9: crate::t9::T9State,
    pub draft: DraftForms,
    pub router_cfg: RouterCfgState,
    pub stc_params: StcParamsState,
    pub ussd: UssdState,
    pub stk: StkState,
    pub at: AtState,
    pub sms_fwd: SmsForwardState,
    pub scheduler: SchedulerState,
    pub mms: Vec<MmsEntry>,
    pub mms_loaded: bool,
}

#[derive(Clone, Debug)]
pub struct BandLockState {
    /// false = LTE (4G), true = NR (5G)
    pub tab_nr: bool,
    /// True when the modem's active NVRAM mask restricts bands vs the hardware default.
    pub lte_custom: bool,
    pub nr_custom: bool,
    /// User-editable band selection currently shown in the UI grid.
    pub lte: Vec<String>,
    pub nr: Vec<String>,
    /// Live NVRAM band lock lists parsed from `/api/network/signal` (`nwinfo_get_netinfo`).
    pub lte_locked: Vec<String>,
    pub nr_locked: Vec<String>,
    /// True while the user has unapplied edits on the Band Lock screen.
    pub dirty_lte: bool,
    pub dirty_nr: bool,
    pub hw_lte_synced: bool,
    pub hw_nr_synced: bool,
}

impl Default for BandLockState {
    fn default() -> Self {
        Self {
            tab_nr: false,
            lte_custom: false,
            nr_custom: false,
            lte: default_band_codes(false),
            nr: default_band_codes(true),
            lte_locked: Vec::new(),
            nr_locked: Vec::new(),
            dirty_lte: false,
            dirty_nr: false,
            hw_lte_synced: false,
            hw_nr_synced: false,
        }
    }
}

/// Verified EU/Global (`variant == "international"`) MU5250 LTE bands reported by `nwinfo_get_netinfo`.
pub const LTE_BANDS_INTL: &[&str] = &["1", "3", "7", "8", "20", "28", "32", "38", "40", "41", "42", "43"];

/// Verified EU/Global (`variant == "international"`) MU5250 5G NR bands reported by `nwinfo_get_netinfo`.
pub const NR_BANDS_INTL: &[&str] = &["1", "3", "7", "8", "20", "28", "38", "40", "41", "75", "77", "78"];

/// Official ZTE U60 Pro (MU5250) LTE band table: (band_num, freq_label, duplex_mode).
pub const LTE_BANDS: &[(&str, &str, &str)] = &[
    ("1", "2100 MHz", "FDD"),
    ("2", "1900 MHz", "FDD"),
    ("3", "1800 MHz", "FDD"),
    ("4", "1700 MHz", "FDD"),
    ("5", "850 MHz", "FDD"),
    ("7", "2600 MHz", "FDD"),
    ("8", "900 MHz", "FDD"),
    ("18", "850 MHz", "FDD"),
    ("19", "850 MHz", "FDD"),
    ("20", "800 MHz", "FDD"),
    ("26", "850 MHz", "FDD"),
    ("28", "700 MHz", "FDD"),
    ("29", "700 MHz", "SDL"),
    ("32", "1500 MHz", "SDL"),
    ("34", "2000 MHz", "TDD"),
    ("38", "2600 MHz", "TDD"),
    ("39", "1900 MHz", "TDD"),
    ("40", "2300 MHz", "TDD"),
    ("41", "2500 MHz", "TDD"),
    ("42", "3500 MHz", "TDD"),
    ("43", "3700 MHz", "TDD"),
    ("48", "3500 MHz", "TDD"),
    ("66", "AWS3", "FDD"),
    ("71", "600 MHz", "FDD"),
];

/// Official ZTE U60 Pro (MU5250) 5G NR band table: (band_num, freq_label, duplex_mode).
pub const NR_BANDS: &[(&str, &str, &str)] = &[
    ("1", "2100 MHz", "FDD"),
    ("2", "1900 MHz", "FDD"),
    ("3", "1800 MHz", "FDD"),
    ("5", "850 MHz", "FDD"),
    ("7", "2600 MHz", "FDD"),
    ("8", "900 MHz", "FDD"),
    ("18", "850 MHz", "FDD"),
    ("20", "800 MHz", "FDD"),
    ("26", "850 MHz", "FDD"),
    ("28", "700 MHz", "FDD"),
    ("29", "700 MHz", "SDL"),
    ("38", "2600 MHz", "TDD"),
    ("40", "2300 MHz", "TDD"),
    ("41", "2500 MHz", "TDD"),
    ("48", "3500 MHz", "TDD"),
    ("66", "AWS3", "FDD"),
    ("71", "600 MHz", "FDD"),
    ("75", "1500 MHz", "SDL"),
    ("77", "3700 MHz", "TDD"),
    ("78", "3500 MHz", "TDD"),
    ("79", "4700 MHz", "TDD"),
];

/// Default enabled band codes for the ZTE U60 Pro (all hardware-supported bands).
pub fn default_band_codes(is_nr: bool) -> Vec<String> {
    let table = if is_nr { NR_BANDS } else { LTE_BANDS };
    table.iter().map(|(code, _, _)| (*code).to_string()).collect()
}

pub fn band_meta(is_nr: bool, code: &str) -> (&'static str, &'static str) {
    let table = if is_nr { NR_BANDS } else { LTE_BANDS };
    table
        .iter()
        .find(|(c, _, _)| *c == code)
        .map(|(_, f, d)| (*f, *d))
        .unwrap_or(("Live", ""))
}

/// Encode selected LTE band numbers (1..=128) as a base-10 decimal bitmask string
/// (`sum of 2^(band - 1)`), matching `nwinfo_set_gwl_bandlock`'s `lte_band_mask` parser.
pub fn lte_band_mask_dec(bands: &[String]) -> String {
    let mut mask: u128 = 0;
    for b in bands {
        if let Ok(n) = b.trim().parse::<u32>() {
            if (1..=128).contains(&n) {
                mask |= 1u128 << (n - 1);
            }
        }
    }
    mask.to_string()
}

/// Parse a comma/semicolon/plus separated band list (`"1,3,7,..."`) into sorted unique band codes.
pub fn parse_band_csv(raw: &str) -> Vec<String> {
    let mut nums: Vec<u32> = raw
        .split(|c: char| c == ',' || c == ';' || c == '+' || c.is_whitespace())
        .filter_map(|t| {
            let t = t.trim().trim_start_matches(['B', 'b', 'n', 'N']);
            t.parse::<u32>().ok().filter(|&n| (1..=512).contains(&n))
        })
        .collect();
    nums.sort_unstable();
    nums.dedup();
    nums.into_iter().map(|n| n.to_string()).collect()
}

/// Decode `lte_band_lock` hex bitmask (`"0x7a0880800c5"` -> bits `n - 1`), falling back to `lte_band` CSV.
pub fn parse_lte_band_mask(mask_hex: &str, fallback_csv: &str) -> Vec<String> {
    let trimmed = mask_hex.trim();
    let hex = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")).unwrap_or(trimmed);
    if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        if let Ok(val) = u128::from_str_radix(hex, 16) {
            if val != 0 {
                let mut out = Vec::new();
                for n in 1u32..=128 {
                    if (val >> (n - 1)) & 1 == 1 {
                        out.push(n.to_string());
                    }
                }
                return out;
            }
        }
    }
    parse_band_csv(fallback_csv)
}

/// Full U60 Pro (MU5250) hardware band table, augmented dynamically with any extra live
/// carrier or active NVRAM locked bands reported by the modem.
pub fn device_bands_for(is_nr: bool, s: &Status) -> Vec<(String, &'static str, &'static str)> {
    let table = if is_nr { NR_BANDS } else { LTE_BANDS };
    let mut out: Vec<(String, &'static str, &'static str)> = table
        .iter()
        .map(|(c, f, d)| ((*c).to_string(), *f, *d))
        .collect();

    let prefix = if is_nr { 'n' } else { 'B' };
    for car in &s.carriers {
        let b = car.band.trim();
        let Some(first) = b.chars().next() else { continue };
        if !first.eq_ignore_ascii_case(&prefix) {
            continue;
        }
        let code = &b[first.len_utf8()..];
        if !code.is_empty()
            && code.chars().all(|ch| ch.is_ascii_digit())
            && !out.iter().any(|(c, _, _)| c == code)
        {
            let (f, d) = band_meta(is_nr, code);
            out.push((code.to_string(), f, d));
        }
    }
    let locked = if is_nr { &s.band_lock.nr_locked } else { &s.band_lock.lte_locked };
    for code in locked {
        if !code.is_empty()
            && code.chars().all(|ch| ch.is_ascii_digit())
            && !out.iter().any(|(c, _, _)| c == code)
        {
            let (f, d) = band_meta(is_nr, code);
            out.push((code.clone(), f, d));
        }
    }
    out.sort_by_key(|(c, _, _)| c.parse::<u32>().unwrap_or(u32::MAX));
    out
}

/// Recompute `lte_custom` / `nr_custom` by comparing live modem NVRAM locks against
/// the variant's factory default band set.
pub fn recompute_band_lock_custom(s: &mut Status) {
    let is_intl = s.device_sys.variant == "international";
    if s.band_lock.hw_lte_synced {
        s.band_lock.lte_custom = if is_intl {
            LTE_BANDS_INTL.iter().any(|b| !s.band_lock.lte_locked.iter().any(|x| x == b))
        } else {
            LTE_BANDS.iter().any(|(b, _, _)| !s.band_lock.lte_locked.iter().any(|x| x == b))
        };
    }
    if s.band_lock.hw_nr_synced {
        s.band_lock.nr_custom = if is_intl {
            NR_BANDS_INTL.iter().any(|b| !s.band_lock.nr_locked.iter().any(|x| x == b))
        } else {
            NR_BANDS.iter().any(|(b, _, _)| !s.band_lock.nr_locked.iter().any(|x| x == b))
        };
    }
}

/// Supported bands for ZTE U60 Pro (MU5250), augmented with any extra band currently
/// reported live by the modem in `carriers`.
pub fn device_bands(is_nr: bool, carriers: &[Carrier]) -> Vec<(String, &'static str, &'static str)> {
    let table = if is_nr { NR_BANDS } else { LTE_BANDS };
    let mut out: Vec<(String, &'static str, &'static str)> =
        table.iter().map(|(c, f, d)| ((*c).to_string(), *f, *d)).collect();
    let prefix = if is_nr { 'n' } else { 'B' };
    for car in carriers {
        let b = car.band.trim();
        let Some(first) = b.chars().next() else { continue };
        if !first.eq_ignore_ascii_case(&prefix) {
            continue;
        }
        let code = &b[first.len_utf8()..];
        if !code.is_empty()
            && code.chars().all(|ch| ch.is_ascii_digit())
            && !out.iter().any(|(c, _, _)| c == code)
        {
            let (f, d) = band_meta(is_nr, code);
            out.push((code.to_string(), f, d));
        }
    }
    out.sort_by_key(|(c, _, _)| c.parse::<u32>().unwrap_or(u32::MAX));
    out
}

/// Official frequency label for a band like `"B20"` (`"800 MHz"`) or `"n78"` (`"3500 MHz"`).
pub fn band_freq(band: &str) -> Option<&'static str> {
    let b = band.trim();
    let (table, code) = if let Some(rest) = b.strip_prefix('n').or_else(|| b.strip_prefix('N')) {
        (NR_BANDS, rest)
    } else if let Some(rest) = b.strip_prefix('B').or_else(|| b.strip_prefix('b')) {
        (LTE_BANDS, rest)
    } else {
        return None;
    };
    table.iter().find(|(c, _, _)| *c == code).map(|(_, freq, _)| *freq)
}

#[derive(Clone, Default, Debug)]
pub struct OperatorEntry {
    pub name: String,
    pub mcc_mnc: String,
    pub rat: String,
    pub status: String,
}

#[derive(Clone, Default, Debug)]
pub struct OperatorScanState {
    pub manual_mode: bool,
    pub scanning: bool,
    pub registering: String,
    pub loaded: bool,
    pub scan_status: String,
    pub last_error: String,
    pub operators: Vec<OperatorEntry>,
}

#[derive(Clone, Default, Debug)]
pub struct SimInfo {
    pub loaded: bool,
    pub state: String,
    pub modem_state: String,
    pub operator: String,
    pub iccid: String,
    pub imsi: String,
    pub msisdn: String,
    pub imei: String,
    pub pin_enabled: bool,
    pub pin_left: i64,
    pub puk_left: i64,
    pub lock_trials: i64,
}

#[derive(Clone, Default, Debug)]
pub struct WifiExt {
    pub wifi_on: bool,
    pub wifi7_enabled: bool,
    pub ssid_5g: String,
    pub key_5g: String,
    pub enc_2g: String,
    pub enc_5g: String,
    pub hidden_2g: bool,
    pub hidden_5g: bool,
    pub ch_2g: String,
    pub ch_5g: String,
    pub cfg_ch_2g: String,
    pub cfg_ch_5g: String,
    pub bw_2g: String,
    pub bw_5g: String,
    pub ht_2g: String,
    pub ht_5g: String,
    pub tx_2g: String,
    pub tx_5g: String,
    pub radio2_off: bool,
    pub radio5_off: bool,
    pub guest_on: bool,
    pub guest_ssid: String,
    pub guest_key: String,
    pub guest_hidden: bool,
    pub guest_isolate: bool,
    pub guest_active_time: String,
    pub guest_remaining_secs: i64,
    pub clients_2g: u32,
    pub clients_5g: u32,
}

#[derive(Clone, Default, Debug)]
pub struct ClientInfo {
    pub mac: String,
    pub name: String,
    pub ip: String,
    pub expires: u64,
}

#[derive(Clone, Default, Debug)]
pub struct NetIfaces {
    pub loaded: bool,
    pub lan_ip: String,
    pub wan_up: bool,
    pub wan_ip: String,
    pub wan_proto: String,
    pub wan6_up: bool,
    pub wan6_ip: String,
    pub rmnet_up: bool,
    pub rmnet_rx_bytes: u64,
    pub rmnet_tx_bytes: u64,
}

#[derive(Clone, Default, Debug)]
pub struct NeighborCell {
    pub rat: String, // "NR" or "LTE"
    pub pci: String,
    pub earfcn: String,
    pub band: String,
    pub rsrp: String,
}

#[derive(Clone, Default, Debug)]
pub struct CellExt {
    pub lte_pci: String,
    pub lte_earfcn: String,
    pub nr_pci: String,
    pub nr_earfcn: String,
    pub stc_enabled: bool,
    pub stc_available: bool,
    pub stc_lte_wl: u32,
    pub stc_nr_wl: u32,
    pub neighbors: Vec<NeighborCell>,
    pub neighbors_scanning: bool,
}

#[derive(Clone, Default, Debug)]
pub struct DohInfo {
    /// None until probed; Some(false) when the agent returns HTTP 404.
    pub supported: Option<bool>,
    pub loaded: bool,
    pub running: bool,
    pub enabled: bool,
    pub listen_addr: String,
    pub upstreams: Vec<String>,
    pub queries_total: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub cache_entries: u64,
    pub timeout_ms: u32,
    pub cache_enabled: bool,
    pub cache_list: Vec<(String, String, u64)>,
}

#[derive(Clone, Default, Debug)]
pub struct TailscaleInfo {
    pub supported: Option<bool>,
    pub loaded: bool,
    pub installed: bool,
    pub enabled: bool,
    pub state: String,
    pub backend_state: String,
    pub ips: Vec<String>,
    pub dns_name: String,
    pub relay: String,
    pub direct: bool,
    pub hostname: String,
    pub version: String,
    pub login_url: String,
    pub login_pending: bool,
}

#[derive(Clone, Default, Debug)]
pub struct ProxyGroup {
    pub name: String,
    pub kind: String,
    pub now: String,
    pub all: Vec<String>,
    pub selectable: bool,
}

#[derive(Clone, Default, Debug)]
pub struct MihomoInfo {
    pub supported: Option<bool>,
    pub loaded: bool,
    pub installed: bool,
    pub running: bool,
    pub safe_mode: bool,
    pub mode: String,
    pub version: String,
    pub uptime_secs: u64,
    pub memory_kb: u64,
    pub dns_override: bool,
    pub last_error: String,
    pub groups: Vec<ProxyGroup>,
    pub logs: Vec<String>,
}

#[derive(Clone, Default, Debug)]
pub struct WatchdogInfo {
    pub oos_supported: Option<bool>,
    pub oos_enabled: bool,
    pub oos_grace_min: u64,
    pub oos_state: String,
    pub cw_supported: Option<bool>,
    pub cw_enabled: bool,
    pub cw_allow_reboot: bool,
    pub cw_state: String,
}

#[derive(Clone, Default, Debug)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f32,
    pub rss_kb: u64,
}

#[derive(Clone, Default, Debug)]
pub struct DeviceSysInfo {
    pub loaded: bool,
    pub model: String,
    pub variant: String,
    pub modem_fw: String,
    pub firmware: String,
    pub kernel: String,
    pub hostname: String,
    pub uptime_secs: u64,
    pub load_1: f32,
    pub load_5: f32,
    pub mem_total_kb: u64,
    pub mem_free_kb: u64,
    pub power_save: bool,
    pub fast_boot: bool,
    pub auto_sleep_enabled: bool,
    pub auto_sleep_timeout: String,
    pub thermal_sensors: Vec<(String, f32)>,
    pub top_procs: Vec<ProcInfo>,
}

#[derive(Clone, Default, Debug)]
pub struct SignalDetectEntry {
    pub rat: String,
    pub band: String,
    pub earfcn: String,
    pub pci: String,
    pub rsrp: String,
    pub sinr: String,
}

#[derive(Clone, Default, Debug)]
pub struct SignalDetectState {
    pub running: bool,
    pub progress: u8,
    pub results: Vec<SignalDetectEntry>,
}

#[derive(Clone, Default, Debug)]
pub struct SpeedtestServer {
    pub id: u64,
    pub sponsor: String,
    pub name: String,
    pub country: String,
    pub host: String,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct DataPlanInfo {
    pub loaded: bool,
    pub enabled: bool,
    pub quota_mb: u64,
    pub daily_mb: u64,
    pub reset_day: u8,
    pub alerts: Vec<u8>,
    pub days_left: u32,
    pub percent: f32,
}

impl Default for DataPlanInfo {
    fn default() -> Self {
        Self {
            loaded: false,
            enabled: false,
            quota_mb: 0,
            daily_mb: 0,
            reset_day: 1,
            alerts: vec![80, 100],
            days_left: 0,
            percent: 0.0,
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct SpeedtestState {
    pub servers: Vec<SpeedtestServer>,
    pub selected_server_id: Option<u64>,
    pub servers_loaded: bool,
    pub servers_error: String,
    pub phase: String,
    pub progress: u8,
    pub live_mbps: f32,
    pub ping_ms: Option<f32>,
    pub jitter_ms: Option<f32>,
    pub download_mbps: Option<f32>,
    pub upload_mbps: Option<f32>,
    pub server: String,
    pub error: String,
}

#[derive(Clone, Default, Debug)]
pub struct ApnProfile {
    pub id: String,
    pub name: String,
    pub apn: String,
    pub pdp_type: u8,
    pub active: bool,
}

#[derive(Clone, Default, Debug)]
pub struct ApnState {
    pub loaded: bool,
    pub manual: bool,
    pub profiles: Vec<ApnProfile>,
    pub auto_profiles: Vec<ApnProfile>,
}

#[derive(Clone, Default, Debug)]
pub struct RouterSecState {
    pub loaded: bool,
    pub fw_enabled: bool,
    pub upnp_enabled: bool,
    pub qos_enabled: bool,
}

#[derive(Clone, Default, Debug)]
pub struct VoiceUnlockState {
    pub supported: Option<bool>,
    pub loaded: bool,
    pub enabled: bool,
    pub last_result: String,
    pub logs: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct DraftForms {
    pub sms_to: String,
    pub sms_body: String,
    pub sms_reply_to: String,
    pub sms_sending: bool,
    pub apn_name: String,
    pub apn_apn: String,
    pub apn_pdp: u8,
    pub apn_user: String,
    pub apn_pass: String,
    pub cell_lte_pci: String,
    pub cell_lte_earfcn: String,
    pub cell_nr_pci: String,
    pub cell_nr_arfcn: String,
    pub cell_nr_band: String,
    pub sim_old_pin: String,
    pub sim_new_pin: String,
    pub sim_puk: String,
    pub sim_puk_new_pin: String,
    pub sim_sub_tab: u8, // 0 = status, 1 = PIN tools
    pub sched_time: String,
    pub sched_preset_idx: usize,
    pub sched_days_mode: u8,
    pub sms_fwd_test_dest: String,
    pub sms_fwd_rule_name: String,
    pub sms_fwd_rule_type: u8,
    pub sms_fwd_rule_target: String,
    pub sms_fwd_rule_topic: String,
    pub relay_target_ssid: String,
    pub dial_number: String,
    pub dial_mic_mode: String,
    pub dial_vonr: bool,
    pub pf_name: String,
    pub pf_proto: String,
    pub pf_wan_port: String,
    pub pf_lan_ip: String,
    pub pf_lan_port: String,
}

impl Default for DraftForms {
    fn default() -> Self {
        Self {
            sms_to: String::new(),
            sms_body: String::new(),
            sms_reply_to: String::new(),
            sms_sending: false,
            apn_name: String::new(),
            apn_apn: String::new(),
            apn_pdp: 3,
            apn_user: String::new(),
            apn_pass: String::new(),
            cell_lte_pci: String::new(),
            cell_lte_earfcn: String::new(),
            cell_nr_pci: String::new(),
            cell_nr_arfcn: String::new(),
            cell_nr_band: String::new(),
            sim_old_pin: String::new(),
            sim_new_pin: String::new(),
            sim_puk: String::new(),
            sim_puk_new_pin: String::new(),
            sim_sub_tab: 0,
            sched_time: "04:00".into(),
            sched_preset_idx: 0,
            sched_days_mode: 0,
            sms_fwd_test_dest: String::new(),
            sms_fwd_rule_name: String::new(),
            sms_fwd_rule_type: 0,
            sms_fwd_rule_target: String::new(),
            sms_fwd_rule_topic: "u60-sms".into(),
            relay_target_ssid: String::new(),
            dial_number: String::new(),
            dial_mic_mode: "auto".into(),
            dial_vonr: false,
            pf_name: String::new(),
            pf_proto: "tcp".into(),
            pf_wan_port: String::new(),
            pf_lan_ip: String::new(),
            pf_lan_port: String::new(),
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct PortForwardRule {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub wan_port: String,
    pub lan_ip: String,
    pub lan_port: String,
    pub enabled: bool,
}

#[derive(Clone, Default, Debug)]
pub struct MmsEntry {
    pub id: u64,
    pub direction: String,
    pub number: String,
    pub subject: String,
    pub text: String,
    pub date: String,
    pub status: String,
    pub parts_count: usize,
}

#[derive(Clone, Debug)]
pub struct RouterCfgState {
    pub loaded: bool,
    pub dns_mode: String,
    pub dns_primary: String,
    pub dns_secondary: String,
    pub lan_ip: String,
    pub lan_mask: String,
    pub dhcp_enabled: bool,
    pub fw_level: String,
    pub nat_enabled: bool,
    pub dmz_enabled: bool,
    pub dmz_ip: String,
    pub vpn_ipsec: bool,
    pub vpn_pptp: bool,
    pub vpn_l2tp: bool,
    pub df_enabled: bool,
    pub df_mode: String,
    pub df_rules: Vec<(String, String)>,
    pub pf_enabled: bool,
    pub pf_rules: Vec<PortForwardRule>,
    pub filter_rules_count: usize,
    pub lan_ping_ms: Option<f32>,
    pub lan_ping_host: String,
    pub lan_dl_mbps: Option<f32>,
    pub lan_ul_mbps: Option<f32>,
    pub lan_testing: bool,
}

impl Default for RouterCfgState {
    fn default() -> Self {
        Self {
            loaded: false,
            dns_mode: "auto".into(),
            dns_primary: String::new(),
            dns_secondary: String::new(),
            lan_ip: "192.168.0.1".into(),
            lan_mask: "255.255.255.0".into(),
            dhcp_enabled: true,
            fw_level: "medium".into(),
            nat_enabled: true,
            dmz_enabled: false,
            dmz_ip: String::new(),
            vpn_ipsec: true,
            vpn_pptp: true,
            vpn_l2tp: true,
            df_enabled: false,
            df_mode: "blacklist".into(),
            df_rules: Vec::new(),
            pf_enabled: false,
            pf_rules: Vec::new(),
            filter_rules_count: 0,
            lan_ping_ms: None,
            lan_ping_host: String::new(),
            lan_dl_mbps: None,
            lan_ul_mbps: None,
            lan_testing: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StcParamsState {
    pub loaded: bool,
    pub lte_timer: u32,
    pub nrsa_timer: u32,
    pub lte_max: u32,
    pub nrsa_max: u32,
}

impl Default for StcParamsState {
    fn default() -> Self {
        Self { loaded: false, lte_timer: 30, nrsa_timer: 30, lte_max: 8, nrsa_max: 8 }
    }
}

#[derive(Clone, Default, Debug)]
pub struct UssdState {
    pub busy: bool,
    pub code: String,
    pub response: String,
    pub session_active: bool,
}

#[derive(Clone, Default, Debug)]
pub struct StkMenuEntry {
    pub id: u64,
    pub label: String,
}

#[derive(Clone, Default, Debug)]
pub struct StkState {
    pub loaded: bool,
    pub supported: bool,
    pub busy: bool,
    pub title: String,
    pub items: Vec<StkMenuEntry>,
    pub display: String,
    pub reason: String,
}

#[derive(Clone, Default, Debug)]
pub struct AtState {
    pub port: String,
    pub available: bool,
    pub busy: bool,
    pub last_cmd: String,
    pub output: String,
    pub ok: bool,
}

#[derive(Clone, Default, Debug)]
pub struct SmsForwardRule {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub dest_summary: String,
}

#[derive(Clone, Default, Debug)]
pub struct SmsForwardLog {
    pub sender: String,
    pub preview: String,
    pub rule_name: String,
    pub success: bool,
    pub error: String,
}

#[derive(Clone, Debug)]
pub struct SmsForwardState {
    pub loaded: bool,
    pub enabled: bool,
    pub interval_secs: u64,
    pub mark_read: bool,
    pub delete_after: bool,
    pub rules: Vec<SmsForwardRule>,
    pub logs: Vec<SmsForwardLog>,
}

impl Default for SmsForwardState {
    fn default() -> Self {
        Self {
            loaded: false,
            enabled: false,
            interval_secs: 30,
            mark_read: false,
            delete_after: false,
            rules: Vec::new(),
            logs: Vec::new(),
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct SchedulerJob {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub summary: String,
    pub last_status: String,
}

#[derive(Clone, Default, Debug)]
pub struct SchedulerState {
    pub loaded: bool,
    pub jobs: Vec<SchedulerJob>,
}

#[derive(Clone, Default, Debug)]
pub struct UpdateInfo {
    pub supported: Option<bool>,
    pub loaded: bool,
    pub channel: String,
    pub version: String,
    pub build: u32,
    pub state: String,
    pub available: bool,
    pub latest_version: String,
    pub latest_build: u32,
    pub latest_notes: String,
    pub checking: bool,
    pub error: String,
}

/// One radio carrier the modem is using: the anchor cell plus every aggregated one. The band
/// string carries the radio access technology ("B3" for LTE, "n78" for NR), so a list of these is
/// the full picture behind a 5G NSA or carrier-aggregation connection.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Carrier {
    pub band: String,
    pub bw_mhz: f32,
    /// Physical cell id; 0 when the firmware did not report one.
    pub pci: u16,
    pub rsrp: f32,
    pub sinr: f32,
    /// True for the cell the connection is anchored on.
    pub primary: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Sms {
    pub id: i64,
    pub number: String,
    pub text: String,
    /// "11-11 18:29" as the network stamped it.
    pub time: String,
    pub incoming: bool,
    pub unread: bool,
}

/// The agent's time settings (GET /api/system/time).
#[derive(Clone, Default)]
pub struct ClockInfo {
    pub loaded: bool,
    pub offset_min: i32,
    /// "network", "phone", "manual" or "utc".
    pub source: String,
    pub zone: String,
    pub manual: bool,
    pub time_auto: bool,
    pub last_sync: u64,
    pub sync_error: String,
}

#[derive(Clone, Default)]
pub struct AdBlock {
    pub loaded: bool,
    pub enabled: bool,
    pub active: bool,
    pub paused_until: u64,
    pub queries: u64,
    pub blocked: u64,
    pub rate: f32,
    pub devices: u32,
    pub devices_now: u32,
    pub domains: u64,
    pub list_updated_at: u64,
    pub list_source: String,
    pub updating: bool,
    pub allow: Vec<String>,
    pub last_error: String,
    pub hourly_queries: Vec<f32>,
    pub hourly_blocked: Vec<f32>,
    pub top: Vec<(String, u64)>,
}

/// Built-in https:// dnsmasq filter list presets supported by `zte-agent`.
/// Entry 0 (`urls = &[]`) restores `zte-agent`'s default anti-AD sources.
pub const ADBLOCK_SOURCES: &[(&str, &str, &[&str])] = &[
    ("anti-AD", "anti-ad", &[]),
    ("HaGeZi Norm", "normal.txt", &["https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/dnsmasq/normal.txt"]),
    ("HaGeZi Pro", "pro.txt", &["https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/dnsmasq/pro.txt"]),
];

#[derive(Clone, Default)]
pub struct Net {
    pub ssid: String,
    pub signal: i32,
    pub secure: bool,
    pub freq: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CallState {
    Incoming,
    Active,
    Outgoing,
}

#[derive(Clone, PartialEq)]
pub struct Call {
    pub number: String,
    pub state: CallState,
    pub since: std::time::Instant,
}

impl Status {
    pub fn battery_look(&self) -> BatteryLook {
        if self.bypass {
            BatteryLook::Bypass
        } else if self.charging && self.slow_charge {
            BatteryLook::Slow
        } else if self.charging {
            BatteryLook::Charging
        } else {
            BatteryLook::Idle
        }
    }

    pub fn mock() -> Self {
        let down: Vec<f32> = (0..60)
            .map(|i| {
                let t = i as f32;
                let base = 420_000.0 + 180_000.0 * (t / 5.0).sin().abs();
                if i == 41 { base * 5.0 } else if i == 42 { base * 2.2 } else { base }
            })
            .collect();
        let up: Vec<f32> = (0..60).map(|i| 40_000.0 + 25_000.0 * ((i as f32) / 3.0).cos().abs()).collect();
        Self {
            hour: 13,
            minute: 49,
            month: 11,
            day: 7,
            weekday: 6,
            carrier: "中国移动".into(),
            net_type: "5G".into(),
            band: "n78+n1+B3".into(),
            bandwidth_mhz: 140.0,
            // A 5G NSA link as the modem reports it: an NR anchor, an NR secondary and the LTE
            // anchor cell that carries the signalling.
            carriers: vec![
                Carrier { band: "n78".into(), bw_mhz: 100.0, pci: 366, rsrp: -79.0, sinr: 12.0, primary: true },
                Carrier { band: "n1".into(), bw_mhz: 20.0, pci: 892, rsrp: -80.5, sinr: 9.5, primary: false },
                Carrier { band: "B3".into(), bw_mhz: 20.0, pci: 265, rsrp: -98.0, sinr: 7.0, primary: false },
            ],
            rsrp: -79.0,
            sinr: 12.0,
            bars: 2,
            roaming: true,
            down_bps: 1_430_000.0,
            up_bps: 60_000.0,
            down_hist: down,
            up_hist: up,
            today_bytes: 6.35e9,
            month_bytes: 28.8e9,
            plan_bytes: Some(100e9),
            clients: 2,
            clients_band: "5 GHz".into(),
            battery: 74,
            charging: false,
            battery_hours: Some(12.0),
            memory_pct: 70.0,
            cpu_pct: 56.0,
            temp_c: 52.0,
            unread_sms: 2,
            missed_calls: 1,
            paired_phones: 2,
            remote_mode: "relay".into(),
            wifi_uplink: true,
            uplink_mode: "repeater".into(),
            wifi_uplink_signal: -56,
            live: true,
            relay_ssid: "Home-5G".into(),
            relay_freq: 5180,
            relay_last_ssid: "Home-5G".into(),
            relay_connecting: false,
            scan: vec![
                Net { ssid: "Home-5G".into(), signal: -52, secure: true, freq: 5180 },
                Net { ssid: "Cafe Free WiFi".into(), signal: -67, secure: false, freq: 2437 },
                Net { ssid: "Office".into(), signal: -74, secure: true, freq: 2412 },
            ],
            scanning: false,
            battery_temp_c: 28.0,
            battery_watts: 1.2,
            charge_limit_enabled: true,
            charge_limit: 80,
            powerbank: false,
            charger_connected: false,
            bypass: false,
            slow_charge: false,
            usb_mode: "user".into(),
            usb_cable: None,
            usb_prompt: None,
            call: None,
            hotspot_ssid: "U60Pro-8A2F".into(),
            hotspot_key: "12345678".into(),
            hotspot_enc: "psk2".into(),
            toast: None,
            tz_hours: 11.0,
            clock: ClockInfo {
                loaded: true,
                offset_min: 660,
                source: "network".into(),
                zone: "UTC+11:00".into(),
                manual: false,
                time_auto: true,
                last_sync: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0).saturating_sub(3 * 3600),
                sync_error: String::new(),
            },
            adblock: AdBlock {
                loaded: true,
                enabled: true,
                active: true,
                paused_until: 0,
                queries: 11548,
                blocked: 1485,
                rate: 0.129,
                devices: 3,
                devices_now: 2,
                domains: 103_266,
                list_updated_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0).saturating_sub(7200),
                list_source: "https://anti-ad.net/anti-ad-for-dnsmasq.conf".into(),
                updating: false,
                allow: vec!["metrics.icloud.com".into()],
                last_error: String::new(),
                hourly_queries: (0..24).map(|i| [80.0, 60.0, 40.0, 30.0, 20.0, 20.0, 30.0, 120.0, 900.0, 600.0, 300.0, 200.0, 150.0, 180.0, 220.0, 260.0, 300.0, 700.0, 500.0, 350.0, 420.0, 380.0, 260.0, 160.0][i]).collect(),
                hourly_blocked: (0..24).map(|i| [10.0, 8.0, 5.0, 4.0, 2.0, 2.0, 4.0, 20.0, 160.0, 90.0, 40.0, 25.0, 18.0, 22.0, 30.0, 35.0, 40.0, 110.0, 70.0, 45.0, 60.0, 50.0, 30.0, 20.0][i]).collect(),
                top: vec![("adashx.ut.amap.com".into(), 153), ("mtalk.google.com".into(), 98), ("cn-hangzhou.log.aliyuncs.com".into(), 61)],
            },
            speed_bytes: false,
            battery_pct: true,
            push_enabled: true,
            push_devices: 2,
            missed: vec![("138 0013 8000".into(), 0)],
            sms_loaded: true,
            lang: Lang::EnUs,
            sms: vec![
                Sms { id: 6, number: "10086".into(), text: "【中国移动】尊敬的客户，您本月套餐内国内流量已使用 80%，剩余 4.0GB。".into(), time: "11-12 09:12".into(), incoming: true, unread: true },
                Sms { id: 5, number: "+61 412 345 678".into(), text: "马上到，大概十分钟".into(), time: "11-11 21:42".into(), incoming: false, unread: false },
                Sms { id: 4, number: "+61 412 345 678".into(), text: "到了吗？我在门口等你".into(), time: "11-11 21:40".into(), incoming: true, unread: false },
                Sms { id: 3, number: "1069 0000 1234".into(), text: "【银行】验证码 482913，5 分钟内有效，请勿泄露。".into(), time: "11-11 18:29".into(), incoming: true, unread: false },
                Sms { id: 2, number: "+61 412 345 678".into(), text: "晚上一起吃饭吗".into(), time: "11-11 17:05".into(), incoming: true, unread: false },
            ],
            rsrp_hist: (0..30).map(|i| -84.0 + ((i as f32 * 0.4).sin() * 5.0)).collect(),
            modem_data_on: true,
            modem_data_enable_raw: 1,
            data_guard_armed: false,
            modem_conn_status: "connected".into(),
            modem_connect_mode: 1,
            modem_roam_enable: 0,
            modem_internal_roam: 0,
            modem_airplane: false,
            modem_operate_mode: "ONLINE".into(),
            modem_net_select: "WL_AND_5G".into(),
            sim: SimInfo {
                loaded: true,
                state: "ready".into(),
                modem_state: "modem_init_complete".into(),
                operator: "Play".into(),
                iccid: "8948060000012345678".into(),
                imsi: "260060001234567".into(),
                msisdn: "+48 500 123 456".into(),
                imei: "861234050001234".into(),
                pin_enabled: false,
                pin_left: 3,
                puk_left: 10,
                lock_trials: 5,
            },
            wifi_ext: WifiExt {
                wifi_on: true,
                wifi7_enabled: true,
                ssid_5g: "U60Pro-8A2F-5G".into(),
                key_5g: "12345678".into(),
                enc_2g: "psk2+ccmp".into(),
                enc_5g: "sae-mixed".into(),
                hidden_2g: false,
                hidden_5g: false,
                ch_2g: "6".into(),
                ch_5g: "36".into(),
                cfg_ch_2g: "auto".into(),
                cfg_ch_5g: "auto".into(),
                bw_2g: "40 MHz".into(),
                bw_5g: "160 MHz".into(),
                ht_2g: "EHT40".into(),
                ht_5g: "EHT160".into(),
                tx_2g: "100".into(),
                tx_5g: "100".into(),
                radio2_off: false,
                radio5_off: false,
                guest_on: false,
                guest_ssid: "U60Pro-Guest".into(),
                guest_key: "87654321".into(),
                guest_hidden: false,
                guest_isolate: true,
                guest_active_time: "0".into(),
                guest_remaining_secs: -1,
                clients_2g: 1,
                clients_5g: 1,
            },
            clients_list: vec![
                ClientInfo { mac: "AA:BB:CC:11:22:33".into(), name: "Pixel-9-Pro".into(), ip: "192.168.0.104".into(), expires: 38200 },
                ClientInfo { mac: "DC:A6:32:44:55:66".into(), name: "MacBook-Air".into(), ip: "192.168.0.118".into(), expires: 41200 },
            ],
            clients_loaded: true,
            net_ifaces: NetIfaces {
                loaded: true,
                lan_ip: "192.168.0.1".into(),
                wan_up: true,
                wan_ip: "10.142.88.14".into(),
                wan_proto: "qmi".into(),
                wan6_up: true,
                wan6_ip: "2001:db8:40::1a".into(),
                rmnet_up: true,
                rmnet_rx_bytes: 12_400_000,
                rmnet_tx_bytes: 2_100_000,
            },
            cell_ext: CellExt {
                lte_pci: "265".into(),
                lte_earfcn: "1775".into(),
                nr_pci: "366".into(),
                nr_earfcn: "636672".into(),
                stc_enabled: true,
                stc_available: true,
                stc_lte_wl: 3,
                stc_nr_wl: 2,
                neighbors: vec![
                    NeighborCell { rat: "NR".into(), pci: "366".into(), earfcn: "636672".into(), band: "n78".into(), rsrp: "-79".into() },
                    NeighborCell { rat: "LTE".into(), pci: "265".into(), earfcn: "1775".into(), band: "B3".into(), rsrp: "-95".into() },
                ],
                neighbors_scanning: false,
            },
            doh: DohInfo {
                supported: Some(true),
                loaded: true,
                running: true,
                enabled: true,
                listen_addr: "127.0.0.1:5353".into(),
                upstreams: vec!["https://cloudflare-dns.com/dns-query".into()],
                queries_total: 4210,
                cache_hits: 1840,
                cache_misses: 2370,
                cache_entries: 312,
                timeout_ms: 3000,
                cache_enabled: true,
                cache_list: vec![
                    ("cloudflare.com".into(), "A".into(), 240),
                    ("api.github.com".into(), "AAAA".into(), 55),
                ],
            },
            tailscale: TailscaleInfo {
                supported: Some(true),
                loaded: true,
                installed: true,
                enabled: true,
                state: "healthy".into(),
                backend_state: "Running".into(),
                ips: vec!["100.88.12.5".into()],
                dns_name: "u60pro.tailnet.ts.net".into(),
                relay: "waw".into(),
                direct: true,
                hostname: "u60pro".into(),
                version: "1.78.1".into(),
                login_url: String::new(),
                login_pending: false,
            },
            mihomo: MihomoInfo {
                supported: Some(true),
                loaded: true,
                installed: true,
                running: true,
                safe_mode: false,
                mode: "redirect".into(),
                version: "v1.19.0".into(),
                uptime_secs: 14_520,
                memory_kb: 24_800,
                dns_override: true,
                last_error: String::new(),
                groups: vec![ProxyGroup {
                    name: "PROXY".into(),
                    kind: "Selector".into(),
                    now: "WAW-01".into(),
                    all: vec!["WAW-01".into(), "FRA-02".into(), "DIRECT".into()],
                    selectable: true,
                }],
                logs: vec!["INFO [proxy] started".into()],
            },
            watchdog: WatchdogInfo {
                oos_supported: Some(true),
                oos_enabled: true,
                oos_grace_min: 10,
                oos_state: "idle".into(),
                cw_supported: Some(true),
                cw_enabled: true,
                cw_allow_reboot: false,
                cw_state: "ok".into(),
            },
            device_sys: DeviceSysInfo {
                loaded: true,
                model: "ZTE U60 Pro".into(),
                variant: "international".into(),
                modem_fw: "BD_STDPLMU5250V1.0.0B02".into(),
                firmware: "OpenU60 Intl".into(),
                kernel: "5.15.73".into(),
                hostname: "U60Pro".into(),
                uptime_secs: 86_420,
                load_1: 0.42,
                load_5: 0.38,
                mem_total_kb: 980_000,
                mem_free_kb: 294_000,
                power_save: false,
                fast_boot: true,
                auto_sleep_enabled: false,
                auto_sleep_timeout: "30".into(),
                thermal_sensors: vec![("cpuss-0".into(), 52.0), ("modem".into(), 47.0), ("pmic".into(), 41.0)],
                top_procs: vec![
                    ProcInfo { pid: 1420, name: "zte-agent".into(), cpu_pct: 1.8, rss_kb: 14_200 },
                    ProcInfo { pid: 1680, name: "openu60-screen".into(), cpu_pct: 1.2, rss_kb: 11_400 },
                    ProcInfo { pid: 2104, name: "mihomo".into(), cpu_pct: 0.9, rss_kb: 24_800 },
                ],
            },
            update_info: UpdateInfo {
                supported: Some(true),
                loaded: true,
                channel: "intl".into(),
                version: "0.2.0".into(),
                build: 42,
                state: "idle".into(),
                available: false,
                latest_version: "0.2.0".into(),
                latest_build: 42,
                latest_notes: String::new(),
                checking: false,
                error: String::new(),
            },
            call_muted: false,
            op_scan: OperatorScanState {
                manual_mode: false,
                scanning: false,
                registering: String::new(),
                loaded: true,
                scan_status: String::new(),
                last_error: String::new(),
                operators: vec![
                    OperatorEntry { name: "Play".into(), mcc_mnc: "26006".into(), rat: "5G".into(), status: "current".into() },
                    OperatorEntry { name: "Orange PL".into(), mcc_mnc: "26003".into(), rat: "5G".into(), status: "available".into() },
                    OperatorEntry { name: "T-Mobile PL".into(), mcc_mnc: "26002".into(), rat: "4G".into(), status: "available".into() },
                    OperatorEntry { name: "Plus".into(), mcc_mnc: "26001".into(), rat: "4G".into(), status: "forbidden".into() },
                ],
            },
            band_lock: BandLockState::default(),
            signal_detect: SignalDetectState {
                running: false,
                progress: 100,
                results: vec![
                    SignalDetectEntry { rat: "NR".into(), band: "n78".into(), earfcn: "634080".into(), pci: "108".into(), rsrp: "-86".into(), sinr: "18".into() },
                    SignalDetectEntry { rat: "LTE".into(), band: "B3".into(), earfcn: "1500".into(), pci: "214".into(), rsrp: "-92".into(), sinr: "14".into() },
                ],
            },
            speedtest: SpeedtestState {
                servers: vec![
                    SpeedtestServer { id: 1, sponsor: "Orange".into(), name: "Warsaw".into(), country: "PL".into(), host: "speedtest.orange.pl:8080".into(), url: "http://speedtest.orange.pl:8080/speedtest/upload.php".into() },
                    SpeedtestServer { id: 2, sponsor: "Play".into(), name: "Warsaw".into(), country: "PL".into(), host: "speedtest.play.pl:8080".into(), url: "http://speedtest.play.pl:8080/speedtest/upload.php".into() },
                ],
                selected_server_id: None,
                servers_loaded: true,
                servers_error: String::new(),
                phase: "complete".into(),
                progress: 100,
                live_mbps: 0.0,
                ping_ms: Some(18.0),
                jitter_ms: Some(2.4),
                download_mbps: Some(245.6),
                upload_mbps: Some(48.2),
                server: "Orange (Warsaw)".into(),
                error: String::new(),
            },
            data_plan: DataPlanInfo {
                loaded: true,
                enabled: true,
                quota_mb: 100 * 1024,
                daily_mb: 10 * 1024,
                reset_day: 1,
                alerts: vec![80, 100],
                days_left: 17,
                percent: 28.8,
            },
            apn: ApnState {
                loaded: true,
                manual: false,
                profiles: vec![
                    ApnProfile { id: "1".into(), name: "Internet".into(), apn: "internet".into(), pdp_type: 3, active: true },
                    ApnProfile { id: "2".into(), name: "Public IP".into(), apn: "pro.plusgsm.pl".into(), pdp_type: 1, active: false },
                ],
                auto_profiles: vec![
                    ApnProfile { id: "0".into(), name: "Auto Play".into(), apn: "internet".into(), pdp_type: 3, active: true },
                ],
            },
            router_sec: RouterSecState { loaded: true, fw_enabled: true, upnp_enabled: true, qos_enabled: false },
            voice_unlock: VoiceUnlockState {
                supported: Some(true),
                loaded: true,
                enabled: true,
                last_result: "ok".into(),
                logs: vec!["12:04 Voice unlock OK".into()],
            },
            pin_input: String::new(),
            charging_stopped: false,
            wifi_show_keys: false,
            t9: crate::t9::T9State::default(),
            draft: DraftForms::default(),
            router_cfg: RouterCfgState {
                loaded: true,
                dns_mode: "auto".into(),
                dns_primary: "1.1.1.1".into(),
                dns_secondary: "8.8.8.8".into(),
                lan_ip: "192.168.0.1".into(),
                lan_mask: "255.255.255.0".into(),
                dhcp_enabled: true,
                fw_level: "medium".into(),
                nat_enabled: true,
                dmz_enabled: false,
                dmz_ip: "192.168.0.50".into(),
                vpn_ipsec: true,
                vpn_pptp: true,
                vpn_l2tp: true,
                df_enabled: false,
                df_mode: "blacklist".into(),
                df_rules: vec![("1".into(), "ads.example.com".into())],
                pf_enabled: false,
                pf_rules: vec![PortForwardRule {
                    id: "1".into(),
                    name: "SSH".into(),
                    protocol: "tcp".into(),
                    wan_port: "2222".into(),
                    lan_ip: "192.168.0.10".into(),
                    lan_port: "22".into(),
                    enabled: true,
                }],
                filter_rules_count: 0,
                lan_ping_ms: Some(0.4),
                lan_ping_host: "127.0.0.1".into(),
                lan_dl_mbps: None,
                lan_ul_mbps: None,
                lan_testing: false,
            },
            stc_params: StcParamsState { loaded: true, lte_timer: 30, nrsa_timer: 30, lte_max: 8, nrsa_max: 8 },
            ussd: UssdState::default(),
            stk: StkState {
                loaded: true,
                supported: true,
                busy: false,
                title: "SIM Toolkit".into(),
                items: vec![StkMenuEntry { id: 1, label: "Balance".into() }],
                display: String::new(),
                reason: String::new(),
            },
            at: AtState {
                port: "/dev/smd7".into(),
                available: true,
                busy: false,
                last_cmd: "ATI".into(),
                output: "Manufacturer: ZTE\nModel: MU5250".into(),
                ok: true,
            },
            sms_fwd: SmsForwardState {
                loaded: true,
                enabled: false,
                interval_secs: 30,
                mark_read: true,
                delete_after: false,
                rules: vec![SmsForwardRule {
                    id: 1,
                    name: "Telegram".into(),
                    enabled: true,
                    dest_summary: "telegram".into(),
                }],
                logs: Vec::new(),
            },
            scheduler: SchedulerState {
                loaded: true,
                jobs: vec![SchedulerJob {
                    id: "1".into(),
                    name: "Night reboot".into(),
                    enabled: false,
                    summary: "04:00".into(),
                    last_status: "ok".into(),
                }],
            },
            mms: vec![MmsEntry {
                id: 1,
                direction: "in".into(),
                number: "+48500123456".into(),
                subject: "MMS Photo".into(),
                text: "Wiadomość MMS".into(),
                date: "12-14 18:10".into(),
                status: "downloaded".into(),
                parts_count: 1,
            }],
            mms_loaded: true,
        }
    }
}

/// The three internet modes as shown everywhere.
pub fn mode_name(lang: Lang, mode: &str) -> &'static str {
    match mode {
        "repeater" => tr(lang, "wifi.mode.repeater"),
        "client" => tr(lang, "wifi.mode.client"),
        _ => tr(lang, "wifi.mode.hotspot"),
    }
}

pub fn weekday_name(lang: Lang, d: u32) -> &'static str {
    let key = match d % 7 {
        0 => "weekday.0",
        1 => "weekday.1",
        2 => "weekday.2",
        3 => "weekday.3",
        4 => "weekday.4",
        5 => "weekday.5",
        _ => "weekday.6",
    };
    tr(lang, key)
}

pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn format_rules_short(lang: Lang, domains: u64) -> String {
    let (threshold, div) = if lang == Lang::ZhCn { (10_000, 10_000.0) } else { (1_000, 1_000.0) };
    if domains >= threshold {
        tr_args(lang, "adblock.rules_k", &[("n", &format!("{:.1}", domains as f32 / div))])
    } else {
        domains.to_string()
    }
}

/// Speed in the unit the user picked: bits (Mbps) or bytes (MB/s).
pub fn speed(bps: f64, bytes: bool) -> (String, &'static str) {
    if !bytes {
        return rate(bps);
    }
    let b = bps / 8.0;
    if b >= 1e6 {
        (format!("{:.1}", b / 1e6), "MB/s")
    } else if b >= 1e3 {
        (format!("{:.0}", b / 1e3), "KB/s")
    } else {
        (format!("{:.0}", b), "B/s")
    }
}

/// "1.4" + "Mbps" style split for big numbers.
pub fn rate(bps: f64) -> (String, &'static str) {
    if bps >= 1e9 {
        (format!("{:.2}", bps / 1e9), "Gbps")
    } else if bps >= 1e6 {
        (format!("{:.1}", bps / 1e6), "Mbps")
    } else if bps >= 1e3 {
        (format!("{:.0}", bps / 1e3), "Kbps")
    } else {
        (format!("{:.0}", bps), "bps")
    }
}

pub fn bytes(b: f64) -> (String, &'static str) {
    let (v, unit) = if b >= 1e12 { (b / 1e12, "TB") } else if b >= 1e9 { (b / 1e9, "GB") } else if b >= 1e6 { (b / 1e6, "MB") } else { (b / 1e3, "KB") };
    // Three significant digits at most: 6.35, 28.8, 100.
    let s = if v >= 100.0 { format!("{v:.0}") } else if v >= 10.0 { format!("{v:.1}") } else { format!("{v:.2}") };
    (s, unit)
}

/// Signal quality word and colour key from RSRP/SINR.
pub fn quality(lang: Lang, rsrp: f32, sinr: f32) -> (&'static str, u8) {
    if rsrp >= -90.0 && sinr >= 13.0 {
        (tr(lang, "quality.great"), 0)
    } else if rsrp >= -100.0 && sinr >= 5.0 {
        (tr(lang, "quality.good"), 1)
    } else if rsrp >= -110.0 {
        (tr(lang, "quality.fair"), 2)
    } else {
        (tr(lang, "quality.poor"), 3)
    }
}

/// NR channel bandwidths (TS 38.101), in MHz.
const NR_BW: [u32; 17] = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 70, 80, 90, 100, 200, 400];

/// A band number without the leading "n"/"N" and without padding.
fn nr_band(raw: &str) -> String {
    raw.trim().trim_start_matches(['n', 'N']).to_string()
}

/// LTE carriers from the agent's `lteca`: one row per cell, "pci,band,scell,earfcn,bw;...". The
/// firmware lists the primary cell first and repeats a secondary row now and then; rows with a
/// zero or impossible band (padding, a truncated write) are dropped instead of guessed at.
pub fn lte_carriers(lteca: &str) -> Vec<Carrier> {
    let mut out: Vec<Carrier> = Vec::new();
    for row in lteca.split(';') {
        let f: Vec<&str> = row.split(',').map(str::trim).collect();
        if f.len() < 5 {
            continue;
        }
        let pci = f[0].parse::<u16>().unwrap_or(u16::MAX);
        let band = f[1].parse::<u16>().unwrap_or(0);
        if band == 0 || pci > 503 {
            continue;
        }
        let name = format!("B{band}");
        if out.iter().any(|c| c.pci == pci && c.band == name) {
            continue;
        }
        let bw = f[4].parse::<f32>().unwrap_or(0.0);
        let primary = out.is_empty();
        out.push(Carrier { band: name, bw_mhz: bw, pci, primary, ..Carrier::default() });
    }
    out
}

/// NR carriers: the primary cell from `nr5g_action_band` plus every secondary in the agent's
/// `nrca` ("SCC, PCI, state, band, ARFCN, bw, UL, RSRP, RSRQ, SINR, RSSI" per secondary). A
/// bandwidth that is not a real NR channel width counts as 0 rather than a made-up figure. When
/// the primary band is missing the first secondary becomes the anchor, so one cell is always
/// marked as primary.
pub fn nr_carriers(pcc_band: &str, pcc_bw: f32, pcc_rsrp: f32, pcc_sinr: f32, nrca: &str) -> Vec<Carrier> {
    let mut out: Vec<Carrier> = Vec::new();
    let pcc = nr_band(pcc_band);
    if !pcc.is_empty() && pcc != "0" {
        out.push(Carrier { band: format!("n{pcc}"), bw_mhz: pcc_bw, rsrp: pcc_rsrp, sinr: pcc_sinr, primary: true, ..Carrier::default() });
    }
    for row in nrca.split(';') {
        let f: Vec<&str> = row.split(',').map(str::trim).collect();
        if f.len() < 11 {
            continue;
        }
        let band = nr_band(f[3]);
        if band.is_empty() || band == "0" {
            continue;
        }
        let name = format!("n{band}");
        let pci = f[1].parse::<u16>().unwrap_or(0);
        if out.iter().any(|c| c.pci == pci && c.band == name) {
            continue;
        }
        let bw = f[5].trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().ok().filter(|v| NR_BW.contains(v)).unwrap_or(0);
        let primary = out.is_empty();
        out.push(Carrier {
            band: name,
            bw_mhz: bw as f32,
            pci,
            rsrp: f[7].parse::<f32>().unwrap_or(0.0),
            sinr: f[9].parse::<f32>().unwrap_or(0.0),
            primary,
        });
    }
    out
}

/// "n78+n1" from a carrier list, in list order.
pub fn carrier_bands(list: &[Carrier]) -> String {
    list.iter().map(|c| c.band.as_str()).collect::<Vec<_>>().join("+")
}

/// Total bandwidth of a carrier list, in MHz.
pub fn carriers_bw(list: &[Carrier]) -> f32 {
    list.iter().map(|c| c.bw_mhz).sum()
}

#[cfg(test)]
mod carrier_tests {
    use super::*;

    #[test]
    fn lte_ca_lists_every_cell_once() {
        let v = lte_carriers("265,3,0,1775,15;265,1,2,150,20;265,1,2,150,20;bad;");
        assert_eq!(v.len(), 2, "one duplicated row and one junk row dropped");
        assert_eq!(v[0].band, "B3");
        assert_eq!(v[0].bw_mhz, 15.0);
        assert_eq!(v[0].pci, 265);
        assert!(v[0].primary);
        assert_eq!(v[1].band, "B1");
        assert!(!v[1].primary);
        assert!(lte_carriers("").is_empty());
        assert!(lte_carriers("0,0,0,0,0;").is_empty());
    }

    #[test]
    fn nr_ca_has_the_primary_first_then_the_secondaries() {
        let v = nr_carriers("78", 100.0, -79.0, 12.0, "0, 892,1,1,428910,20,0,-80.5,-11.0,9.5,-70.0;1, 366,1,3,185000,20,0,-82.0,-10.5,8.0,-68.0;");
        assert_eq!(v.len(), 3, "primary plus two secondaries");
        assert_eq!(v[0].band, "n78");
        assert_eq!(v[0].bw_mhz, 100.0);
        assert!(v[0].primary);
        assert_eq!(v[1].band, "n1");
        assert_eq!(v[1].bw_mhz, 20.0);
        assert_eq!(v[1].rsrp, -80.5);
        assert!(!v[1].primary);
        assert_eq!(v[2].band, "n3");
        assert_eq!(carrier_bands(&v), "n78+n1+n3");
        assert_eq!(carriers_bw(&v), 140.0);
    }

    #[test]
    fn a_missing_primary_band_still_marks_an_anchor() {
        let v = nr_carriers("", 0.0, 0.0, 0.0, "0, 892,1,1,428910,20,0,-80.5,-11.0,9.5,-70.0;");
        assert_eq!(v.len(), 1);
        assert!(v[0].primary);
        assert_eq!(v[0].band, "n1");
    }

    #[test]
    fn a_bad_bandwidth_is_not_invented() {
        let v = nr_carriers("78", 100.0, -79.0, 12.0, "0, 892,1,1,428910,17,0,-80.5,-11.0,9.5,-70.0;");
        assert_eq!(v[1].bw_mhz, 0.0, "17 MHz is not an NR channel width");
        assert!(nr_carriers("78", 100.0, -79.0, 12.0, "").len() == 1, "primary alone");
        assert!(nr_carriers("", 0.0, 0.0, 0.0, "").is_empty());
    }
}
