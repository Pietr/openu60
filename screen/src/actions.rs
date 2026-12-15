//! Runs what a tap asked for against zte-agent, off the UI thread, then asks the data
//! thread to refresh at once and shows the outcome as a toast.

use std::collections::{HashMap, HashSet};
use std::mem::{discriminant, Discriminant};
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::data::{
    apply_data_plan_json, bump_gen, parse_register_result, parse_scan_operators, Api, AT_REFRESH,
    DOH_CACHE_REFRESH, EXTRA_NET_REFRESH, MIHOMO_LOGS_REFRESH, MMS_REFRESH, OPERATOR_SCAN_ACTIVE,
    REFRESH, ROUTER_CFG_REFRESH, SCHEDULER_REFRESH, SIGNAL_DETECT_ACTIVE, SMS_FWD_REFRESH,
    SMS_REFRESH, SPEEDTEST_ACTIVE, SPEEDTEST_LOCAL_CANCEL, SPEEDTEST_LOCAL_UPLOAD,
    SPEEDTEST_SERVERS_REFRESH,
};
use crate::i18n::{tr, tr_args};
use crate::model::Status;
use crate::pages::Action;

const MODE_FILE: &str = "/data/local/tmp/wifi_mode.conf";

/// (ssid, psk) of the last repeater network the router used.
pub fn last_relay() -> Option<(String, String)> {
    let text = std::fs::read_to_string(MODE_FILE).ok()?;
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
    let ssid = get("ssid");
    (!ssid.is_empty()).then(|| (ssid, get("psk")))
}

fn save_data_plan(api: &mut Api, status: &Arc<Mutex<Status>>, dp: &crate::model::DataPlanInfo, ok_msg: &str, fail: &str) -> String {
    let r = api.send("PUT", "/api/data-plan", json!({
        "enabled": dp.enabled,
        "quota_mb": dp.quota_mb,
        "reset_day": dp.reset_day.clamp(1, 28),
        "alerts": dp.alerts,
        "daily_mb": dp.daily_mb,
    }));
    if let Some(ref v) = r {
        apply_data_plan_json(&mut status.lock().unwrap(), v);
    }
    if r.is_some() { ok_msg.to_string() } else { fail.to_string() }
}

fn save_adblock_allow(api: &mut Api, status: &Arc<Mutex<Status>>, allow: Vec<String>, ok_msg: &str, fail: &str) -> String {
    let r = api.send("PUT", "/api/adblock/config", json!({"allow": &allow}));
    if r.is_some() {
        status.lock().unwrap().adblock.allow = allow;
        ok_msg.to_string()
    } else {
        fail.to_string()
    }
}

fn send_modem_data(api: &mut Api, status: &Arc<Mutex<Status>>, snapshot: &Status, enable: bool, roam: i64, ok_msg: &str, fail: &str) -> String {
    let mut base = json!({
        "cid": 1,
        "connect_mode": snapshot.modem_connect_mode.max(1),
        "roam_enable": roam,
        "enable": if enable { 1 } else { 0 }
    });
    if !enable {
        base["connect_status"] = json!("disconnected");
    }
    let mut with_internal = base.clone();
    with_internal["internal_roam_enable"] = json!(roam);
    let r = api
        .send("PUT", "/api/modem/data", with_internal)
        .or_else(|| api.send("PUT", "/api/modem/data", base));
    if r.is_some() {
        let mut s = status.lock().unwrap();
        s.modem_data_on = enable;
        s.modem_data_enable_raw = if enable { 1 } else { 0 };
        s.data_guard_armed = !enable;
        s.modem_roam_enable = roam;
        s.modem_internal_roam = roam;
    }
    result(r, ok_msg, fail)
}

fn toast(status: &Arc<Mutex<Status>>, text: impl Into<String>) {
    status.lock().unwrap().toast = Some((text.into(), Instant::now()));
}

fn result(v: Option<Value>, ok: &str, fail: &str) -> String {
    match v {
        Some(_) => ok.to_string(),
        None => fail.to_string(),
    }
}

fn encode_ucs2_hex(text: &str) -> String {
    text.encode_utf16().map(|u| format!("{u:04X}")).collect()
}

fn sms_encode_type(text: &str) -> &'static str {
    const GSM7: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞ ÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜabcdefghijklmnopqrstuvwxyzäöñüà§";
    if text.chars().all(|c| GSM7.contains(c)) {
        "GSM7_default"
    } else {
        "UNICODE"
    }
}

fn format_sms_time(tz_hours: f64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let off_h = tz_hours.round() as i64;
    let local = now + off_h * 3600;
    let days = local.div_euclid(86_400);
    let rem = local.rem_euclid(86_400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    // Howard Hinnant's civil-from-days formula.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = (if m <= 2 { y + 1 } else { y }).rem_euclid(100);
    let tz_s = if off_h >= 0 { format!("+{off_h}") } else { format!("{off_h}") };
    format!("{yr:02};{m:02};{d:02};{hh:02};{mm:02};{ss:02};{tz_s}")
}

fn apply_stk_resp(st: &mut crate::model::StkState, v: &Value, default_title: &str) {
    st.loaded = true;
    st.busy = false;
    if v["supported"].as_bool() == Some(false) {
        st.supported = false;
        st.reason = v["reason"].as_str().unwrap_or("").to_string();
        return;
    }
    st.supported = true;
    st.reason.clear();
    let kind = v["type"].as_str().unwrap_or("menu");
    if kind == "display" {
        st.display = v["data"].as_str().map(String::from).unwrap_or_else(|| v["data"].to_string());
    } else {
        st.display.clear();
        let title = v["title"].as_str().unwrap_or("");
        st.title = if title.is_empty() { default_title.to_string() } else { title.to_string() };
        st.items = v["items"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|it| {
                        let id = it["id"].as_u64()?;
                        let label = it["label"].as_str().or_else(|| it["text"].as_str()).unwrap_or("").to_string();
                        Some(crate::model::StkMenuEntry { id, label })
                    })
                    .collect()
            })
            .unwrap_or_default();
    }
}

const COOLDOWN_STANDARD: Duration = Duration::from_millis(700);
const COOLDOWN_HEAVY: Duration = Duration::from_millis(1500);
const MAX_QUEUED: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ActionKey(Discriminant<Action>, String);

fn action_key(a: &Action) -> ActionKey {
    let sub = match a {
        Action::SetMode(m) => m.clone(),
        Action::NetworkMode(m) => m.clone(),
        Action::BandLockTab(nr) | Action::BandSelectAll(nr) | Action::BandSelectClear(nr) | Action::BandApply(nr) => {
            if *nr { "nr".into() } else { "lte".into() }
        }
        Action::WifiRadioToggle(is_5g)
        | Action::WifiChannel(is_5g, _)
        | Action::WifiTxPower(is_5g, _)
        | Action::WifiWidth(is_5g, _)
        | Action::WifiEnc(is_5g, _)
        | Action::WifiHiddenToggle(is_5g)
        | Action::WifiSetSsid(is_5g, _)
        | Action::WifiSetKey(is_5g, _) => {
            if *is_5g { "5g".into() } else { "2g".into() }
        }
        Action::AdblockRemoveAllow(d) => d.clone(),
        Action::SchedulerToggle(id, _) | Action::SchedulerDelete(id) | Action::PortFwdDelete(id) | Action::RouterDomainFilterDel(id) => id.clone(),
        Action::SmsForwardRuleToggle(id, _) | Action::SmsFwdRuleDelete(id) | Action::MmsRetry(id) | Action::MmsDelete(id) => id.to_string(),
        _ => String::new(),
    };
    ActionKey(discriminant(a), sub)
}

/// Returns `None` when rapid repeated taps should queue without cooldown (e.g. DTMF digits).
fn action_cooldown(a: &Action) -> Option<Duration> {
    match a {
        Action::CallDtmf(_) | Action::SmsMarkRead(_) => None,
        Action::SetMode(_)
        | Action::RelayScan
        | Action::RelayJoin(..)
        | Action::RelayDisconnect
        | Action::RelayJoinWithPsk(..)
        | Action::ModemDataToggle
        | Action::AirplaneToggle
        | Action::RoamToggle
        | Action::NetworkMode(_)
        | Action::OperatorScan
        | Action::OperatorRegister(..)
        | Action::OperatorAuto
        | Action::BandApply(_)
        | Action::CellBandReset
        | Action::CellLockLteDraft
        | Action::CellLockNrDraft
        | Action::CellLockNeighbor(..)
        | Action::CellLockReset
        | Action::WifiMasterToggle
        | Action::WifiRadioToggle(_)
        | Action::WifiGuestToggle
        | Action::WifiTxPower(..)
        | Action::WifiChannel(..)
        | Action::WifiWidth(..)
        | Action::WifiEnc(..)
        | Action::WifiHiddenToggle(_)
        | Action::Wifi7Toggle
        | Action::WifiSetSsid(..)
        | Action::WifiSetKey(..)
        | Action::AdblockToggle
        | Action::AdblockUpdate
        | Action::DohToggle
        | Action::TailscaleToggle
        | Action::TailscaleLoginUrl
        | Action::TailscaleLogout
        | Action::MihomoStart
        | Action::MihomoStop
        | Action::MihomoRestart
        | Action::MihomoPanic
        | Action::MihomoSetMode(_)
        | Action::SpeedtestStart
        | Action::SpeedtestStop
        | Action::LanSpeedRun
        | Action::UpdateCheck
        | Action::UpdateApply
        | Action::Reboot
        | Action::PowerOff
        | Action::FactoryReset
        | Action::AtRun(_) => Some(COOLDOWN_HEAVY),
        _ => Some(COOLDOWN_STANDARD),
    }
}

fn is_heavy_action(a: &Action) -> bool {
    matches!(
        a,
        Action::RelayScan
            | Action::OperatorScan
            | Action::OperatorRegister(..)
            | Action::OperatorAuto
            | Action::LanSpeedRun
            | Action::LanPingRun
            | Action::AtRun(_)
            | Action::UpdateCheck
            | Action::UpdateApply
    )
}

struct ActionGate {
    in_flight: HashSet<ActionKey>,
    last_done: HashMap<ActionKey, Instant>,
    queued_len: usize,
}

impl ActionGate {
    fn new() -> Self {
        Self { in_flight: HashSet::new(), last_done: HashMap::new(), queued_len: 0 }
    }

    fn try_enqueue(&mut self, key: &ActionKey, cooldown: Option<Duration>, now: Instant) -> bool {
        if self.queued_len >= MAX_QUEUED {
            return false;
        }
        if let Some(cd) = cooldown {
            if self.in_flight.contains(key) {
                return false;
            }
            if self.last_done.get(key).is_some_and(|t| now.saturating_duration_since(*t) < cd) {
                return false;
            }
            self.in_flight.insert(key.clone());
        }
        self.queued_len += 1;
        true
    }

    fn cancel_queued(&mut self, key: &ActionKey, tracked: bool) {
        self.queued_len = self.queued_len.saturating_sub(1);
        if tracked {
            self.in_flight.remove(key);
        }
    }

    fn mark_started(&mut self) {
        self.queued_len = self.queued_len.saturating_sub(1);
    }

    fn mark_finished(&mut self, key: &ActionKey, tracked: bool, now: Instant) {
        if !tracked {
            return;
        }
        self.in_flight.remove(key);
        if self.last_done.len() > 64 {
            self.last_done.retain(|_, t| now.saturating_duration_since(*t) < Duration::from_secs(10));
        }
        self.last_done.insert(key.clone(), now);
    }
}

struct ActionJob {
    action: Action,
    status: Arc<Mutex<Status>>,
    key: ActionKey,
    tracked: bool,
}

struct FinishGuard {
    key: ActionKey,
    tracked: bool,
}

impl Drop for FinishGuard {
    fn drop(&mut self) {
        gate().lock().unwrap().mark_finished(&self.key, self.tracked, Instant::now());
        bump_gen();
        REFRESH.store(true, Ordering::SeqCst);
    }
}

fn gate() -> &'static Mutex<ActionGate> {
    static GATE: OnceLock<Mutex<ActionGate>> = OnceLock::new();
    GATE.get_or_init(|| Mutex::new(ActionGate::new()))
}

fn spawn_worker(rx: mpsc::Receiver<ActionJob>) {
    std::thread::spawn(move || {
        let mut api = Api::new();
        while let Ok(job) = rx.recv() {
            gate().lock().unwrap().mark_started();
            let _guard = FinishGuard { key: job.key, tracked: job.tracked };
            execute_action(&mut api, job.action, &job.status);
        }
    });
}

fn fast_tx() -> &'static mpsc::SyncSender<ActionJob> {
    static TX: OnceLock<mpsc::SyncSender<ActionJob>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel(MAX_QUEUED);
        spawn_worker(rx);
        tx
    })
}

fn slow_tx() -> &'static mpsc::SyncSender<ActionJob> {
    static TX: OnceLock<mpsc::SyncSender<ActionJob>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel(MAX_QUEUED);
        spawn_worker(rx);
        tx
    })
}

/// Queues a router action through a serialized FIFO worker with per-action spam protection:
/// duplicate taps while an identical action is in flight or inside its cooldown window are dropped.
pub fn run(action: Action, status: Arc<Mutex<Status>>) {
    let key = action_key(&action);
    let cd = action_cooldown(&action);
    let tracked = cd.is_some();
    let heavy = is_heavy_action(&action);
    {
        let mut g = gate().lock().unwrap();
        if !g.try_enqueue(&key, cd, Instant::now()) {
            return;
        }
    }
    let job = ActionJob { action, status, key: key.clone(), tracked };
    let tx = if heavy { slow_tx() } else { fast_tx() };
    if tx.try_send(job).is_err() {
        gate().lock().unwrap().cancel_queued(&key, tracked);
    }
}

fn execute_action(mut api: &mut Api, action: Action, status: &Arc<Mutex<Status>>) {
    let snapshot = status.lock().unwrap().clone();
    let lang = snapshot.lang;
    let fail = tr(lang, "toast.fail");
    let msg = match action {
            Action::SetMode(mode) => {
                if mode == "hotspot" {
                    result(api.send("PUT", "/api/wifi/wan/mode", json!({"mode": "hotspot"})), tr(lang, "toast.mode.hotspot"), fail)
                } else {
                    // Keep the network in use; otherwise the last one the router joined.
                    let target = if snapshot.wifi_uplink && !snapshot.relay_ssid.is_empty() {
                        last_relay().filter(|(s, _)| *s == snapshot.relay_ssid).or_else(|| Some((snapshot.relay_ssid.clone(), String::new())))
                    } else {
                        last_relay()
                    };
                    match target {
                        Some((ssid, psk)) => {
                            status.lock().unwrap().relay_connecting = true;
                            let r = api.send("PUT", "/api/wifi/wan/mode", json!({"mode": mode, "ssid": ssid, "psk": psk}));
                            status.lock().unwrap().relay_connecting = false;
                            let ok = if mode == "client" {
                                tr_args(lang, "toast.mode.client", &[("ssid", &ssid)])
                            } else {
                                tr_args(lang, "toast.mode.repeater", &[("ssid", &ssid)])
                            };
                            result(r, &ok, tr(lang, "toast.mode.fail"))
                        }
                        None => tr(lang, "toast.mode.need_wifi").to_string(),
                    }
                }
            }
            Action::RelayScan => {
                status.lock().unwrap().scanning = true;
                let _ = api.send("POST", "/api/wifi/wan/scan", json!({}));
                std::thread::sleep(std::time::Duration::from_secs(4));
                let nets = api.get("/api/wifi/wan/scan");
                let mut s = status.lock().unwrap();
                s.scanning = false;
                if let Some(list) = nets.as_ref().and_then(|v| v["networks"].as_array().cloned()) {
                    let mut seen = std::collections::HashSet::new();
                    s.scan = list
                        .iter()
                        .filter_map(|n| {
                            let ssid = n["ssid"].as_str()?.to_string();
                            (!ssid.is_empty() && seen.insert(ssid.clone())).then(|| crate::model::Net {
                                ssid,
                                signal: n["signal"].as_i64().unwrap_or(-90) as i32,
                                secure: n["security"].as_str().map(|v| !v.is_empty() && v != "open" && v != "none").unwrap_or(true),
                                freq: n["freq"].as_u64().unwrap_or(0) as u32,
                            })
                        })
                        .collect();
                    s.scan.sort_by(|a, b| b.signal.cmp(&a.signal));
                    String::new()
                } else {
                    tr(lang, "toast.scan.fail").to_string()
                }
            }
            Action::RelayJoin(ssid, known) => {
                if !known {
                    tr_args(lang, "toast.join.need_pass", &[("ssid", &ssid)])
                } else {
                    let psk = last_relay().filter(|(s, _)| *s == ssid).map(|(_, p)| p).unwrap_or_default();
                    let mode = if snapshot.uplink_mode == "client" { "client" } else { "repeater" };
                    status.lock().unwrap().relay_connecting = true;
                    let r = api.send("PUT", "/api/wifi/wan/mode", json!({"mode": mode, "ssid": ssid, "psk": psk}));
                    status.lock().unwrap().relay_connecting = false;
                    result(r, &tr_args(lang, "toast.join.ok", &[("ssid", &ssid)]), tr(lang, "toast.join.fail"))
                }
            }
            Action::ChargeLimitToggle => {
                let on = !snapshot.charge_limit_enabled;
                let r = api.send("PUT", "/api/device/charge-control", json!({"charge_limit_enabled": on, "charge_limit": snapshot.charge_limit.max(50)}));
                if r.is_some() { status.lock().unwrap().charge_limit_enabled = on; }
                result(r, tr(lang, if on { "toast.charge.limit_on" } else { "toast.charge.limit_off" }), fail)
            }
            Action::ChargeLimit(delta) => {
                let limit = (snapshot.charge_limit as i32 + delta).clamp(50, 100) as u32;
                status.lock().unwrap().charge_limit = limit;
                let r = api.send("PUT", "/api/device/charge-control", json!({"charge_limit": limit, "charge_limit_enabled": snapshot.charge_limit_enabled}));
                if r.is_none() { fail.to_string() } else { String::new() }
            }
            Action::PowerbankToggle => {
                let on = !snapshot.powerbank;
                let r = api.send("PUT", "/api/usb/powerbank", json!({"state": if on { 1 } else { 0 }}));
                if r.is_some() { status.lock().unwrap().powerbank = on; }
                result(r, tr(lang, if on { "toast.powerbank.on" } else { "toast.powerbank.off" }), fail)
            }
            Action::UsbPromptClose => {
                status.lock().unwrap().usb_prompt = None;
                String::new()
            }
            Action::UsbMode(mode) => {
                let r = api.send("PUT", "/api/usb/mode", json!({"mode": mode}));
                {
                    let mut st = status.lock().unwrap();
                    st.usb_prompt = None;
                    if r.is_some() { st.usb_mode = mode.clone(); }
                }
                let done = match mode.as_str() {
                    "debug" => tr(lang, "toast.usb.debug"),
                    "charging" => tr(lang, "toast.usb.charging"),
                    _ => tr(lang, "toast.usb.user"),
                };
                result(r, done, fail)
            }
            Action::AdblockToggle => {
                let on = !snapshot.adblock.enabled;
                let r = api.send("PUT", "/api/adblock/config", json!({"enabled": on}));
                if r.is_some() { status.lock().unwrap().adblock.enabled = on; }
                result(r, tr(lang, if on { "toast.adblock.on" } else { "toast.adblock.off" }), fail)
            }
            Action::AdblockPause(minutes) => {
                let body = if minutes == 0 {
                    // Until 07:00 local time tomorrow (or today, if it is still before 7).
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                    let off = (snapshot.tz_hours * 3600.0) as i64;
                    let local = now + off;
                    let mut target = local - local.rem_euclid(86_400) + 7 * 3600;
                    if target <= local { target += 86_400; }
                    json!({"until": (target - off) as u64})
                } else {
                    json!({"minutes": minutes})
                };
                let r = api.send("POST", "/api/adblock/pause", body);
                let label = if minutes == 0 {
                    tr(lang, "toast.adblock.pause_morning").to_string()
                } else if minutes >= 60 {
                    tr_args(lang, "toast.adblock.pause_hours", &[("n", &(minutes / 60).to_string())])
                } else {
                    tr_args(lang, "toast.adblock.pause_mins", &[("n", &minutes.to_string())])
                };
                result(r, &label, tr(lang, "toast.adblock.pause_fail"))
            }
            Action::AdblockResume => result(api.send("POST", "/api/adblock/resume", json!({})), tr(lang, "toast.adblock.resumed"), tr(lang, "toast.adblock.resume_fail")),
            Action::AdblockUpdate => {
                let r = api.send("POST", "/api/adblock/update", json!({}));
                if r.is_some() { status.lock().unwrap().adblock.updating = true; }
                result(r, tr(lang, "toast.adblock.updating"), tr(lang, "toast.adblock.update_fail"))
            }
            Action::AdblockAllowDomain(domain) => {
                let mut allow = snapshot.adblock.allow.clone();
                let clean = domain.trim().to_ascii_lowercase();
                if !clean.is_empty() && !allow.iter().any(|d| d == &clean) {
                    allow.push(clean.clone());
                }
                let msg = tr_args(lang, "md.adblock.toast_allowed", &[("d", &clean)]);
                save_adblock_allow(&mut api, &status, allow, &msg, fail)
            }
            Action::AdblockRemoveAllow(domain) => {
                let mut allow = snapshot.adblock.allow.clone();
                allow.retain(|d| !d.eq_ignore_ascii_case(&domain));
                let msg = tr_args(lang, "md.adblock.toast_removed", &[("d", &domain)]);
                save_adblock_allow(&mut api, &status, allow, &msg, fail)
            }
            Action::AdblockClearAllow => {
                save_adblock_allow(&mut api, &status, Vec::new(), tr(lang, "md.adblock.toast_cleared"), fail)
            }
            Action::AdblockSetSource(idx) => {
                if let Some((label, _, urls)) = crate::model::ADBLOCK_SOURCES.get(idx) {
                    let list: Vec<&str> = urls.to_vec();
                    let cfg = api.send("PUT", "/api/adblock/config", json!({"sources": list}));
                    if cfg.is_some() {
                        let upd = api.send("POST", "/api/adblock/update", json!({}));
                        if upd.is_some() { status.lock().unwrap().adblock.updating = true; }
                        tr_args(lang, "md.adblock.toast_source", &[("s", label)])
                    } else {
                        fail.to_string()
                    }
                } else {
                    fail.to_string()
                }
            }
            Action::DismissMissed => {
                let r = api.send("POST", "/api/call/missed/clear", json!({}));
                if r.is_some() { status.lock().unwrap().missed.clear(); }
                String::new()
            }
            Action::Hangup => result(api.send("POST", "/api/call/hangup", json!({})), tr(lang, "toast.call.hangup"), tr(lang, "toast.call.hangup_fail")),
            Action::SmsMarkRead(ids) => {
                let id = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(";") + ";";
                if api.send("POST", "/api/sms/read", json!({"id": id, "tag": 0})).is_some() {
                    let mut s = status.lock().unwrap();
                    for m in s.sms.iter_mut().filter(|m| ids.contains(&m.id)) {
                        m.unread = false;
                    }
                }
                String::new()
            }
            Action::TzAuto(on) => {
                // Turning automatic off starts from the offset shown now.
                let body = if on {
                    json!({"tz_mode": "auto"})
                } else {
                    json!({"tz_mode": "manual", "zone": crate::clock_label(snapshot.clock.offset_min)})
                };
                let r = api.send("PUT", "/api/system/time", body);
                result(r, tr(lang, if on { "toast.tz.auto" } else { "toast.tz.manual" }), fail)
            }
            Action::TzStep(step) => {
                let off = (snapshot.clock.offset_min + step).clamp(-12 * 60, 14 * 60);
                status.lock().unwrap().clock.offset_min = off;
                let r = api.send("PUT", "/api/system/time", json!({"tz_mode": "manual", "zone": crate::clock_label(off)}));
                if r.is_none() { fail.to_string() } else { String::new() }
            }
            Action::TimeAutoToggle => {
                let on = !snapshot.clock.time_auto;
                let r = api.send("PUT", "/api/system/time", json!({"time_auto": on}));
                result(r, tr(lang, if on { "toast.time.auto_on" } else { "toast.time.auto_off" }), fail)
            }
            Action::SyncNow => {
                let r = api.send("PUT", "/api/system/time", json!({"sync_now": true}));
                match r {
                    Some(v) if v["last_sync_error"].as_str().map(|e| e.is_empty()).unwrap_or(true) => tr(lang, "toast.time.synced").to_string(),
                    Some(_) => tr(lang, "toast.time.sync_net").to_string(),
                    None => tr(lang, "toast.time.sync_fail").to_string(),
                }
            }
            Action::ModemDataToggle => {
                let on = !snapshot.modem_data_on;
                send_modem_data(&mut api, &status, &snapshot, on, snapshot.modem_roam_enable, tr(lang, if on { "md.toast.data_on" } else { "md.toast.data_off" }), fail)
            }
            Action::RoamToggle => {
                let roam = if snapshot.modem_roam_enable == 1 { 0 } else { 1 };
                send_modem_data(&mut api, &status, &snapshot, snapshot.modem_data_on, roam, tr(lang, if roam == 1 { "md.toast.roam_on" } else { "md.toast.roam_off" }), fail)
            }
            Action::AirplaneToggle => {
                let on = !snapshot.modem_airplane;
                let mode = if on { "LPM" } else { "ONLINE" };
                let r = api.send("POST", "/api/modem/airplane", json!({"operate_mode": mode}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.modem_airplane = on;
                    s.modem_operate_mode = mode.into();
                }
                result(r, tr(lang, if on { "md.toast.air_on" } else { "md.toast.air_off" }), fail)
            }
            Action::NetworkMode(mode) => {
                let r = api.send("PUT", "/api/modem/network-mode", json!({"net_select": mode}));
                if r.is_some() {
                    status.lock().unwrap().modem_net_select = mode;
                }
                result(r, tr(lang, "md.toast.net_mode"), fail)
            }
            Action::Wifi7Toggle => {
                let on = !snapshot.wifi_ext.wifi7_enabled;
                let r = api.send("PUT", "/api/wifi/settings", json!({"wifi7": on}));
                if r.is_some() {
                    status.lock().unwrap().wifi_ext.wifi7_enabled = on;
                }
                result(r, tr(lang, if on { "md.toast.wifi7_on" } else { "md.toast.wifi7_off" }), fail)
            }
            Action::WifiGuestToggle => {
                let on = !snapshot.wifi_ext.guest_on;
                let r = api.send("PUT", "/api/wifi/guest", json!({"guest_disabled": if on { "0" } else { "1" }}));
                if r.is_some() {
                    status.lock().unwrap().wifi_ext.guest_on = on;
                }
                result(r, tr(lang, if on { "md.toast.guest_on" } else { "md.toast.guest_off" }), fail)
            }
            Action::RelayDisconnect => {
                let r = api.send("POST", "/api/wifi/wan/disconnect", json!({}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.wifi_uplink = false;
                    s.relay_ssid.clear();
                }
                result(r, tr(lang, "md.toast.wifi_disc"), fail)
            }
            Action::DohToggle => {
                let on = !snapshot.doh.enabled;
                let path = if on { "/api/doh/enable" } else { "/api/doh/disable" };
                let r = api.send("POST", path, json!({}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.doh.enabled = on;
                    s.doh.running = on;
                }
                result(r, tr(lang, if on { "md.toast.doh_on" } else { "md.toast.doh_off" }), fail)
            }
            Action::DohClearCache => {
                let r = api.send("POST", "/api/doh/cache/clear", json!({}));
                if r.is_some() {
                    status.lock().unwrap().doh.cache_entries = 0;
                }
                result(r, tr(lang, "md.toast.doh_cleared"), fail)
            }
            Action::TailscaleToggle => {
                let on = !snapshot.tailscale.enabled;
                let path = if on { "/api/tailscale/enable" } else { "/api/tailscale/disable" };
                let r = api.send("POST", path, json!({}));
                if r.is_some() {
                    status.lock().unwrap().tailscale.enabled = on;
                }
                result(r, tr(lang, if on { "md.toast.ts_on" } else { "md.toast.ts_off" }), fail)
            }
            Action::MihomoStart => result(api.send("POST", "/api/mihomo/start", json!({})), tr(lang, "md.toast.mh_start"), fail),
            Action::MihomoStop => result(api.send("POST", "/api/mihomo/stop", json!({})), tr(lang, "md.toast.mh_stop"), fail),
            Action::MihomoRestart => result(api.send("POST", "/api/mihomo/restart", json!({})), tr(lang, "md.toast.mh_restart"), fail),
            Action::MihomoPanic => result(api.send("POST", "/api/mihomo/panic", json!({})), tr(lang, "md.toast.mh_panic"), fail),
            Action::MihomoSelectProxy(group, name) => {
                let r = api.send("PUT", "/api/mihomo/proxies", json!({"group": group, "name": name}));
                if r.is_some() {
                    if let Some(pr) = api.get("/api/mihomo/proxies") {
                        let groups = crate::data::parse_proxy_groups(&pr);
                        status.lock().unwrap().mihomo.groups = groups;
                    }
                }
                result(r, &tr_args(lang, "md.toast.mh_proxy", &[("name", &name)]), fail)
            }
            Action::MihomoRefreshProxies => {
                let r = api.get("/api/mihomo/proxies");
                if let Some(pr) = r.as_ref() {
                    status.lock().unwrap().mihomo.groups = crate::data::parse_proxy_groups(pr);
                }
                if r.is_some() { String::new() } else { fail.to_string() }
            }
            Action::CellNeighborsScan => {
                status.lock().unwrap().cell_ext.neighbors_scanning = true;
                let _ = api.send("POST", "/api/cell/neighbors/scan", json!({}));
                std::thread::sleep(std::time::Duration::from_secs(3));
                let mut out = Vec::new();
                for (path, rat) in [("/api/cell/neighbors/nr", "NR"), ("/api/cell/neighbors/lte", "LTE")] {
                    if let Some(v) = api.get(path) {
                        if let Some(list) = v["cell_list"].as_array() {
                            for c in list {
                                let str_f = |k: &str| {
                                    c[k].as_str().map(String::from).or_else(|| c[k].as_i64().map(|n| n.to_string())).unwrap_or_default()
                                };
                                out.push(crate::model::NeighborCell {
                                    rat: rat.into(),
                                    pci: str_f("pci"),
                                    earfcn: str_f("earfcn"),
                                    band: str_f("band"),
                                    rsrp: str_f("rsrp"),
                                });
                            }
                        }
                    }
                }
                let count = out.len();
                let mut s = status.lock().unwrap();
                s.cell_ext.neighbors = out;
                s.cell_ext.neighbors_scanning = false;
                tr_args(lang, "md.toast.nbrs", &[("n", &count.to_string())])
            }
            Action::CellLockReset => result(api.send("POST", "/api/cell/lock/reset", json!({})), tr(lang, "md.toast.cell_reset"), fail),
            Action::CellBandReset => {
                let r = api.send("POST", "/api/cell/band/reset", json!({}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.band_lock.dirty_lte = false;
                    s.band_lock.dirty_nr = false;
                    s.band_lock.lte_custom = false;
                    s.band_lock.nr_custom = false;
                    let lte_codes: Vec<String> = crate::model::device_bands_for(false, &s)
                        .into_iter()
                        .map(|(b, _, _)| b)
                        .collect();
                    let nr_codes: Vec<String> = crate::model::device_bands_for(true, &s)
                        .into_iter()
                        .map(|(b, _, _)| b)
                        .collect();
                    s.band_lock.lte = lte_codes.clone();
                    s.band_lock.lte_locked = lte_codes;
                    s.band_lock.nr = nr_codes.clone();
                    s.band_lock.nr_locked = nr_codes;
                    crate::settings::clear_band_lock();
                }
                result(r, tr(lang, "md.toast.band_reset"), fail)
            }
            Action::OosPolicyToggle => {
                let on = !snapshot.watchdog.oos_enabled;
                let r = api.send("PUT", "/api/modem/oos-policy", json!({"enabled": on}));
                if r.is_some() {
                    status.lock().unwrap().watchdog.oos_enabled = on;
                }
                result(r, tr(lang, if on { "md.toast.oos_on" } else { "md.toast.oos_off" }), fail)
            }
            Action::ConnWatchdogToggle => {
                let on = !snapshot.watchdog.cw_enabled;
                let r = api.send("PUT", "/api/modem/conn-watchdog", json!({"enabled": on}));
                if r.is_some() {
                    status.lock().unwrap().watchdog.cw_enabled = on;
                }
                result(r, tr(lang, if on { "md.toast.cw_on" } else { "md.toast.cw_off" }), fail)
            }
            Action::PowerSaveToggle => {
                let on = !snapshot.device_sys.power_save;
                let r = api.send("PUT", "/api/device/power-save", json!({"deviceInfoList": {"power_saver_mode": if on { "1" } else { "0" }}}));
                if r.is_some() {
                    status.lock().unwrap().device_sys.power_save = on;
                }
                result(r, tr(lang, if on { "md.toast.ps_on" } else { "md.toast.ps_off" }), fail)
            }
            Action::FastBootToggle => {
                let on = !snapshot.device_sys.fast_boot;
                let r = api.send("PUT", "/api/device/fast-boot", json!({"fast_boot": if on { "1" } else { "0" }}));
                if r.is_some() {
                    status.lock().unwrap().device_sys.fast_boot = on;
                }
                result(r, tr(lang, if on { "md.toast.fb_on" } else { "md.toast.fb_off" }), fail)
            }
            Action::AutoSleepToggle => {
                let on = !snapshot.device_sys.auto_sleep_enabled;
                let r = api.send("PUT", "/api/device/auto-sleep", json!({"enabled": on}));
                if r.is_some() {
                    status.lock().unwrap().device_sys.auto_sleep_enabled = on;
                }
                result(r, tr(lang, if on { "md.toast.as_on" } else { "md.toast.as_off" }), fail)
            }
            Action::AutoSleepTimeout(t) => {
                let r = api.send("PUT", "/api/device/auto-sleep", json!({"timeout": t}));
                if r.is_some() {
                    status.lock().unwrap().device_sys.auto_sleep_timeout = t;
                }
                result(r, tr(lang, "md.toast.as_saved"), fail)
            }
            Action::KillBloat => {
                let r = api.send("POST", "/api/system/kill-bloat", json!({"all": true}));
                if let Some(top) = api.get("/api/system/top") {
                    status.lock().unwrap().device_sys.top_procs = crate::data::parse_top_procs(&top);
                }
                match r {
                    Some(v) => {
                        let n = v["killed"].as_array().map(|a| a.len()).unwrap_or(0);
                        let kb = v["freed_rss_kb"].as_u64().unwrap_or(0);
                        tr_args(lang, "md.toast.bloat", &[("n", &n.to_string()), ("mb", &format!("{:.1}", kb as f32 / 1024.0))])
                    }
                    None => fail.to_string(),
                }
            }
            Action::RefreshTop => {
                if let Some(top) = api.get("/api/system/top") {
                    status.lock().unwrap().device_sys.top_procs = crate::data::parse_top_procs(&top);
                }
                String::new()
            }
            Action::RefreshClients => {
                if let Some(cl) = api.get("/api/network/clients") {
                    let mut s = status.lock().unwrap();
                    s.clients_list = crate::data::parse_clients(&cl);
                    s.clients_loaded = true;
                }
                String::new()
            }
            Action::UpdateCheck => {
                status.lock().unwrap().update_info.checking = true;
                let r = api.send("POST", "/api/update/check", json!({}));
                let mut s = status.lock().unwrap();
                s.update_info.checking = false;
                if let Some(u) = r {
                    let info = crate::data::parse_update(&u);
                    let avail = info.available;
                    let ver = info.latest_version.clone();
                    s.update_info = info;
                    if avail {
                        tr_args(lang, "md.toast.upd_avail", &[("v", &ver)])
                    } else {
                        tr(lang, "md.toast.upd_none").to_string()
                    }
                } else {
                    fail.to_string()
                }
            }
            Action::UpdateApply => result(api.send("POST", "/api/update/apply", json!({})), tr(lang, "md.toast.upd_apply"), fail),
            Action::PushTest => result(api.send("POST", "/api/push/test", json!({})), tr(lang, "md.toast.push_sent"), fail),
            Action::CallAnswer => result(api.send("POST", "/api/call/answer", json!({})), tr(lang, "md.toast.call_ans"), fail),
            Action::CallMuteToggle => {
                let on = !snapshot.call_muted;
                let r = api.send("POST", "/api/call/mute", json!({"enabled": on}));
                if r.is_some() {
                    status.lock().unwrap().call_muted = on;
                }
                result(r, tr(lang, if on { "md.toast.muted" } else { "md.toast.unmuted" }), fail)
            }
            Action::SmsDelete(ids) => {
                let id = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(";") + ";";
                let r = api.send("POST", "/api/sms/delete", json!({"id": id}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.sms.retain(|m| !ids.contains(&m.id));
                }
                result(r, tr(lang, "md.toast.sms_deleted"), fail)
            }
            Action::OperatorAuto => {
                // On MU5250, `nwinfo_set_netselect` only accepts `net_select` (passing `net_select_mode`
                // alone fails with ubus error). Setting `net_select` restores `auto_select` mode.
                let mode = if snapshot.modem_net_select.is_empty() {
                    "WL_AND_5G"
                } else {
                    snapshot.modem_net_select.as_str()
                };
                let r = api
                    .send("PUT", "/api/modem/network-mode", json!({"net_select": mode}))
                    .or_else(|| api.send("PUT", "/api/modem/network-mode", json!({"net_select": "WL_AND_5G"})));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.op_scan.manual_mode = false;
                    s.op_scan.last_error.clear();
                }
                result(r, tr(lang, "md.toast.op_auto"), fail)
            }
            Action::OperatorScan => {
                if snapshot.op_scan.scanning {
                    return;
                }
                struct ScanActiveGuard;
                impl Drop for ScanActiveGuard {
                    fn drop(&mut self) {
                        OPERATOR_SCAN_ACTIVE.store(false, Ordering::SeqCst);
                    }
                }
                OPERATOR_SCAN_ACTIVE.store(true, Ordering::SeqCst);
                let _scan_guard = ScanActiveGuard;
                {
                    let mut s = status.lock().unwrap();
                    s.op_scan.scanning = true;
                    s.op_scan.scan_status.clear();
                    s.op_scan.last_error.clear();
                    s.op_scan.operators.clear();
                    s.op_scan.loaded = false;
                }
                if api.send("POST", "/api/modem/scan", json!({})).is_none() {
                    let mut s = status.lock().unwrap();
                    s.op_scan.scanning = false;
                    s.op_scan.scan_status.clear();
                    s.op_scan.last_error = "/api/modem/scan -> 503".into();
                    toast(&status, fail);
                    return;
                }
                let mut done = false;
                let mut failed = false;
                let mut last_st = String::new();
                let mut saw_scanning = false;
                for _ in 0..40 {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    if let Some(st) = api.get("/api/modem/scan/status") {
                        let v = st["m_netselect_status"]
                            .as_str()
                            .or_else(|| st["status"].as_str())
                            .map(|s| s.trim().to_ascii_lowercase())
                            .or_else(|| st["m_netselect_status"].as_i64().map(|n| n.to_string()))
                            .unwrap_or_default();
                        if !v.is_empty() {
                            last_st = v.clone();
                            status.lock().unwrap().op_scan.scan_status = v.clone();
                        }
                        if matches!(
                            v.as_str(),
                            "manual_selected" | "done" | "complete" | "completed" | "finished" | "scan_done" | "manual_done" | "2"
                        ) {
                            done = true;
                            break;
                        }
                        if matches!(
                            v.as_str(),
                            "manual_select_fail" | "manual_fail" | "scan_fail" | "fail" | "failed" | "error" | "3" | "-1"
                        ) {
                            failed = true;
                            break;
                        }
                        if matches!(v.as_str(), "manual_selecting" | "1" | "scanning" | "searching") {
                            saw_scanning = true;
                        } else if v == "0" && saw_scanning {
                            // Only stop early on status "0" if results have already landed.
                            let has_results = api
                                .get("/api/modem/scan/results")
                                .map(|r| !parse_scan_operators(&r).is_empty())
                                .unwrap_or(false);
                            if has_results {
                                done = true;
                                break;
                            }
                        }
                    }
                }
                let ops: Vec<crate::model::OperatorEntry> = if done && !failed {
                    api.get("/api/modem/scan/results")
                        .map(|r| parse_scan_operators(&r))
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                if (!done || failed) && ops.is_empty() {
                    let mut s = status.lock().unwrap();
                    s.op_scan.scanning = false;
                    s.op_scan.scan_status.clear();
                    s.op_scan.last_error = if last_st.is_empty() { "timeout".into() } else { format!("status: {last_st}") };
                    toast(&status, tr(lang, "md.toast.op_scan_fail"));
                    return;
                }
                let count = ops.len();
                {
                    let mut s = status.lock().unwrap();
                    s.op_scan.operators = ops;
                    s.op_scan.loaded = true;
                    s.op_scan.scanning = false;
                    s.op_scan.scan_status.clear();
                    s.op_scan.last_error.clear();
                }
                tr_args(lang, "md.toast.op_scan_done", &[("n", &count.to_string())])
            }
            Action::OperatorRegister(mcc_mnc, rat, name) => {
                if !snapshot.op_scan.registering.is_empty() || mcc_mnc.is_empty() {
                    return;
                }
                struct RegGuard;
                impl Drop for RegGuard {
                    fn drop(&mut self) {
                        OPERATOR_SCAN_ACTIVE.store(false, Ordering::SeqCst);
                    }
                }
                OPERATOR_SCAN_ACTIVE.store(true, Ordering::SeqCst);
                let _reg_guard = RegGuard;
                status.lock().unwrap().op_scan.registering = mcc_mnc.clone();
                if api.send("POST", "/api/modem/register", json!({"m_mcc_mnc": &mcc_mnc, "m_rat": &rat})).is_none() {
                    status.lock().unwrap().op_scan.registering.clear();
                    toast(&status, fail);
                    return;
                }
                let mut outcome: Option<bool> = None;
                for _ in 0..35 {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    if let Some(r) = api.get("/api/modem/register/result") {
                        if let Some(done) = parse_register_result(&r) {
                            outcome = Some(done);
                            break;
                        }
                    }
                }
                {
                    let mut s = status.lock().unwrap();
                    s.op_scan.registering.clear();
                    if outcome == Some(true) {
                        s.op_scan.manual_mode = true;
                        for op in &mut s.op_scan.operators {
                            if op.mcc_mnc == mcc_mnc && op.rat == rat {
                                op.status = "current".into();
                            } else if op.status == "current" {
                                op.status = "available".into();
                            }
                        }
                    }
                }
                // Preserve data roaming flags if firmware reset `roam_enable` on manual PLMN switch.
                if snapshot.modem_roam_enable == 1 || snapshot.modem_internal_roam == 1 {
                    if let Some(md) = api.get("/api/modem/data") {
                        let cur_roam = md["roam_enable"].as_i64().or_else(|| md["roam_enable"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
                        let cur_iroam = md["internal_roam_enable"].as_i64().or_else(|| md["internal_roam_enable"].as_str().and_then(|s| s.parse().ok())).unwrap_or(cur_roam);
                        if cur_roam == 0 || cur_iroam == 0 {
                            let _ = send_modem_data(&mut api, &status, &snapshot, snapshot.modem_data_on, 1, "", fail);
                        }
                    }
                }
                match outcome {
                    Some(true) => tr_args(lang, "md.toast.op_reg_ok", &[("name", &name)]),
                    Some(false) => tr(lang, "md.toast.op_reg_fail").into(),
                    None => tr(lang, "md.toast.op_scan_fail").into(),
                }
            }
            Action::WifiMasterToggle => {
                let on = !snapshot.wifi_ext.wifi_on;
                let r = api.send("PUT", "/api/wifi/settings", json!({"wifi_onoff": if on { "1" } else { "0" }}));
                if r.is_some() {
                    status.lock().unwrap().wifi_ext.wifi_on = on;
                }
                result(r, tr(lang, if on { "md.toast.wifi_on" } else { "md.toast.wifi_off" }), fail)
            }
            Action::WifiRadioToggle(is_5g) => {
                let was_off = if is_5g { snapshot.wifi_ext.radio5_off } else { snapshot.wifi_ext.radio2_off };
                let enable = was_off;
                let key = if is_5g { "radio5_disabled" } else { "radio2_disabled" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: if enable { "0" } else { "1" }}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g { s.wifi_ext.radio5_off = !enable; } else { s.wifi_ext.radio2_off = !enable; }
                }
                result(r, tr(lang, if enable { "md.toast.radio_on" } else { "md.toast.radio_off" }), fail)
            }
            Action::WifiTxPower(is_5g, val) => {
                let key = if is_5g { "txpower_5g" } else { "txpower_2g" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: &val}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g { s.wifi_ext.tx_5g = val.clone(); } else { s.wifi_ext.tx_2g = val.clone(); }
                }
                result(r, &tr_args(lang, "md.toast.txpower", &[("v", &val)]), fail)
            }
            Action::WifiChannel(is_5g, ch) => {
                let key = if is_5g { "channel_5g" } else { "channel_2g" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: &ch}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g { s.wifi_ext.cfg_ch_5g = ch; } else { s.wifi_ext.cfg_ch_2g = ch; }
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiWidth(is_5g, width) => {
                let ht = if width == "auto" {
                    "auto".to_string()
                } else {
                    format!("{}{}", if snapshot.wifi_ext.wifi7_enabled { "EHT" } else { "HE" }, width)
                };
                let key = if is_5g { "htmode_5g" } else { "htmode_2g" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: &ht}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g { s.wifi_ext.ht_5g = ht; } else { s.wifi_ext.ht_2g = ht; }
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiEnc(is_5g, enc) => {
                let key = if is_5g { "encryption_5g" } else { "encryption_2g" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: &enc}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g { s.wifi_ext.enc_5g = enc; } else { s.wifi_ext.enc_2g = enc.clone(); s.hotspot_enc = enc; }
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiHiddenToggle(is_5g) => {
                let on = !if is_5g { snapshot.wifi_ext.hidden_5g } else { snapshot.wifi_ext.hidden_2g };
                let key = if is_5g { "hidden_5g" } else { "hidden_2g" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: if on { "1" } else { "0" }}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g { s.wifi_ext.hidden_5g = on; } else { s.wifi_ext.hidden_2g = on; }
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiGuestHiddenToggle => {
                let on = !snapshot.wifi_ext.guest_hidden;
                let r = api.send("PUT", "/api/wifi/guest", json!({"guest_hidden": if on { "1" } else { "0" }}));
                if r.is_some() { status.lock().unwrap().wifi_ext.guest_hidden = on; }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiGuestIsolateToggle => {
                let on = !snapshot.wifi_ext.guest_isolate;
                let r = api.send("PUT", "/api/wifi/guest", json!({"guest_isolate": if on { "1" } else { "0" }}));
                if r.is_some() { status.lock().unwrap().wifi_ext.guest_isolate = on; }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiGuestDuration(mins) => {
                let r = api.send("PUT", "/api/wifi/guest", json!({"guest_active_time": &mins}));
                if r.is_some() { status.lock().unwrap().wifi_ext.guest_active_time = mins; }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::BandApply(is_nr) => {
                let mut sel = if is_nr { snapshot.band_lock.nr.clone() } else { snapshot.band_lock.lte.clone() };
                if sel.is_empty() {
                    toast(&status, tr(lang, "md.toast.band_need"));
                    return;
                }
                sel.sort_by_key(|b| b.parse::<u32>().unwrap_or(u32::MAX));
                sel.dedup();
                let ok = if is_nr {
                    let csv = sel.join(",");
                    // On MU5250, `nwinfo_set_nrbandlock` parses `nr5g_type` numerically (`atoi`):
                    // `"1"` updates `nr5g_nsa_band_lock` and `"0"` updates `nr5g_sa_band_lock`
                    // (strings `"nsa"`/`"sa"` both parse as `0` and never touch NSA!).
                    let a = api.send("POST", "/api/cell/band/nr", json!({"nr5g_type": "1", "nr5g_band": &csv})).is_some();
                    let b = api.send("POST", "/api/cell/band/nr", json!({"nr5g_type": "0", "nr5g_band": &csv})).is_some();
                    a && b
                } else {
                    let dec_mask = crate::model::lte_band_mask_dec(&sel);
                    api.send("POST", "/api/cell/band/lte", json!({
                        "is_lte_band": "1",
                        "lte_band_mask": dec_mask,
                        "is_gw_band": "0",
                        "gw_band_mask": ""
                    })).is_some()
                };
                if ok {
                    {
                        let mut s = status.lock().unwrap();
                        if is_nr {
                            s.band_lock.nr = sel.clone();
                            s.band_lock.nr_locked = sel.clone();
                            s.band_lock.dirty_nr = false;
                            s.band_lock.hw_nr_synced = true;
                        } else {
                            s.band_lock.lte = sel.clone();
                            s.band_lock.lte_locked = sel.clone();
                            s.band_lock.dirty_lte = false;
                            s.band_lock.hw_lte_synced = true;
                        }
                        crate::model::recompute_band_lock_custom(&mut s);
                    }
                    crate::settings::clear_band_lock();
                    let prefix = if is_nr { "n" } else { "B" };
                    let list = sel.iter().map(|b| format!("{prefix}{b}")).collect::<Vec<_>>().join(" / ");
                    tr_args(lang, "md.toast.band_applied", &[("bands", &list)])
                } else {
                    fail.to_string()
                }
            }
            Action::CellLockNeighbor(rat, pci, earfcn) => {
                let is_nr = rat.contains("5G") || rat.eq_ignore_ascii_case("NR");
                let path = if is_nr { "/api/cell/lock/nr" } else { "/api/cell/lock/lte" };
                let r = api.send("POST", path, json!({"pci": pci.trim(), "earfcn": earfcn.trim()}));
                let msg = tr_args(lang, "md.toast.cell_locked", &[("pci", &pci)]);
                result(r, &msg, fail)
            }
            Action::StcToggle => {
                let want = !snapshot.cell_ext.stc_enabled;
                let path = if want { "/api/cell/stc/enable" } else { "/api/cell/stc/disable" };
                let r = api.send("POST", path, json!({}));
                if r.is_some() { status.lock().unwrap().cell_ext.stc_enabled = want; }
                result(r, tr(lang, if want { "md.toast.stc_on" } else { "md.toast.stc_off" }), fail)
            }
            Action::StcReset => {
                let r = api.send("POST", "/api/cell/stc/reset", json!({}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.cell_ext.stc_lte_wl = 0;
                    s.cell_ext.stc_nr_wl = 0;
                }
                result(r, tr(lang, "md.toast.stc_reset"), fail)
            }
            Action::SignalDetectStart => {
                let r = api.send("POST", "/api/cell/signal-detect/start", json!({}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.signal_detect.running = true;
                    s.signal_detect.progress = 0;
                    s.signal_detect.results.clear();
                    SIGNAL_DETECT_ACTIVE.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.sigdetect_start"), fail)
            }
            Action::SignalDetectStop => {
                let r = api.send("POST", "/api/cell/signal-detect/stop", json!({}));
                SIGNAL_DETECT_ACTIVE.store(false, Ordering::Relaxed);
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.signal_detect.running = false;
                    if let Some(v) = api.get("/api/cell/signal-detect/results") {
                        s.signal_detect.results = crate::data::parse_signal_detect(&v);
                    }
                }
                result(r, tr(lang, "md.toast.sigdetect_stop"), fail)
            }
            Action::SpeedtestStart => {
                SPEEDTEST_LOCAL_CANCEL.store(false, Ordering::Relaxed);
                SPEEDTEST_LOCAL_UPLOAD.store(false, Ordering::Relaxed);
                let body = match snapshot.speedtest.selected_server_id {
                    Some(id) => json!({"server_id": id}),
                    None => json!({}),
                };
                let r = api.send("POST", "/api/speedtest/start", body);
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.speedtest.phase = "latency".into();
                    s.speedtest.progress = 0;
                    s.speedtest.live_mbps = 0.0;
                    s.speedtest.download_mbps = None;
                    s.speedtest.upload_mbps = None;
                    s.speedtest.ping_ms = None;
                    s.speedtest.jitter_ms = None;
                    s.speedtest.error.clear();
                    SPEEDTEST_ACTIVE.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.st_started"), fail)
            }
            Action::SpeedtestStop => {
                SPEEDTEST_LOCAL_CANCEL.store(true, Ordering::Relaxed);
                let r = api.send("POST", "/api/speedtest/stop", json!({}));
                SPEEDTEST_ACTIVE.store(true, Ordering::Relaxed);
                result(r, tr(lang, "md.toast.st_stopped"), fail)
            }
            Action::SpeedtestRefreshServers => {
                SPEEDTEST_SERVERS_REFRESH.store(true, Ordering::Relaxed);
                tr(lang, "md.refresh").to_string()
            }
            Action::ApnModeSet(manual) => {
                let r = api.send("PUT", "/api/router/apn/mode", json!({"apn_mode": if manual { 1 } else { 0 }}));
                if r.is_some() {
                    status.lock().unwrap().apn.manual = manual;
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.apn_saved"), fail)
            }
            Action::ApnActivate(id) => {
                let r = api.send("POST", "/api/router/apn/profiles/activate", json!({"profileId": id}));
                if r.is_some() {
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.apn_saved"), fail)
            }
            Action::VoiceUnlockToggle => {
                let on = !snapshot.voice_unlock.enabled;
                let r = api.send("PUT", "/api/modem/voice-unlock", json!({"enabled": on}));
                if r.is_some() { status.lock().unwrap().voice_unlock.enabled = on; }
                result(r, tr(lang, if on { "md.toast.vu_on" } else { "md.toast.vu_off" }), fail)
            }
            Action::FirewallToggle => {
                let on = !snapshot.router_sec.fw_enabled;
                let r = api.send("PUT", "/api/router/firewall/switch", json!({"firewall_switch": if on { "1" } else { "0" }}));
                if r.is_some() { status.lock().unwrap().router_sec.fw_enabled = on; }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::UpnpToggle => {
                let on = !snapshot.router_sec.upnp_enabled;
                let r = api.send("PUT", "/api/router/firewall/upnp", json!({"upnp_switch": if on { "1" } else { "0" }}));
                if r.is_some() { status.lock().unwrap().router_sec.upnp_enabled = on; }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::QosToggle => {
                let on = !snapshot.router_sec.qos_enabled;
                let r = api.send("PUT", "/api/router/qos", json!({"qos_switch": if on { "1" } else { "0" }}));
                if r.is_some() { status.lock().unwrap().router_sec.qos_enabled = on; }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::SimPinSubmit => {
                let pin = snapshot.pin_input.clone();
                if pin.len() < 4 {
                    toast(&status, tr(lang, "md.toast.pin_short"));
                    return;
                }
                let r = api.send("POST", "/api/sim/pin/verify", json!({"pin_num": pin, "puk_num": "", "pin_encode_flag": "0"}));
                status.lock().unwrap().pin_input.clear();
                if r.is_some() {
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.pin_ok"), tr(lang, "md.toast.pin_fail"))
            }
            Action::DataPlanToggle => {
                let mut dp = snapshot.data_plan.clone();
                dp.enabled = !dp.enabled;
                save_data_plan(&mut api, &status, &dp, tr(lang, "md.toast.dp_saved"), fail)
            }
            Action::DataPlanQuota(mb) => {
                let mut dp = snapshot.data_plan.clone();
                dp.quota_mb = mb;
                if mb > 0 { dp.enabled = true; }
                save_data_plan(&mut api, &status, &dp, tr(lang, "md.toast.dp_saved"), fail)
            }
            Action::DataPlanDaily(mb) => {
                let mut dp = snapshot.data_plan.clone();
                dp.daily_mb = mb;
                if mb > 0 { dp.enabled = true; }
                save_data_plan(&mut api, &status, &dp, tr(lang, "md.toast.dp_saved"), fail)
            }
            Action::DataPlanResetDay(day) => {
                let dp = snapshot.data_plan.clone();
                let mut next = dp;
                next.reset_day = day.clamp(1, 28);
                save_data_plan(&mut api, &status, &next, tr(lang, "md.toast.dp_saved"), fail)
            }
            Action::WifiSetSsid(is_5g, ssid) => {
                let key = if is_5g { "ssid_5g" } else { "ssid_2g" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: &ssid}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g {
                        s.wifi_ext.ssid_5g = ssid;
                    } else {
                        s.hotspot_ssid = ssid;
                    }
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiSetKey(is_5g, pass) => {
                let key = if is_5g { "key_5g" } else { "key_2g" };
                let r = api.send("PUT", "/api/wifi/settings", json!({key: &pass}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if is_5g {
                        s.wifi_ext.key_5g = pass;
                    } else {
                        s.hotspot_key = pass;
                    }
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiGuestSetSsid(ssid) => {
                let r = api.send("PUT", "/api/wifi/guest", json!({"guest_ssid": &ssid}));
                if r.is_some() {
                    status.lock().unwrap().wifi_ext.guest_ssid = ssid;
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::WifiGuestSetKey(pass) => {
                let r = api.send("PUT", "/api/wifi/guest", json!({"guest_key": &pass}));
                if r.is_some() {
                    status.lock().unwrap().wifi_ext.guest_key = pass;
                }
                result(r, tr(lang, "md.toast.wifi_saved"), fail)
            }
            Action::ChargeStopToggle => {
                let stop = !snapshot.charging_stopped;
                let r = api.send("PUT", "/api/device/charge-control", json!({"charging_stopped": stop}));
                if r.is_some() {
                    status.lock().unwrap().charging_stopped = stop;
                }
                result(r, tr(lang, if stop { "md.toast.charge_stopped" } else { "md.toast.charge_resumed" }), fail)
            }
            Action::FactoryReset => {
                let r = api.send("POST", "/api/device/factory-reset", json!({}));
                result(r, tr(lang, "md.toast.factory_reset"), fail)
            }
            Action::SmsSendDraft => {
                let to = snapshot.draft.sms_to.trim().to_string();
                let body_txt = snapshot.draft.sms_body.trim().to_string();
                if to.is_empty() || body_txt.is_empty() {
                    toast(&status, tr(lang, "md.toast.sms_need_fields"));
                    return;
                }
                status.lock().unwrap().draft.sms_sending = true;
                let payload = json!({
                    "number": to,
                    "sms_time": format_sms_time(snapshot.tz_hours),
                    "message_body": encode_ucs2_hex(&body_txt),
                    "id": "-1",
                    "encode_type": sms_encode_type(&body_txt),
                });
                let r = api.send("POST", "/api/sms/send", payload);
                {
                    let mut s = status.lock().unwrap();
                    s.draft.sms_sending = false;
                    if r.is_some() {
                        s.draft.sms_body.clear();
                    }
                }
                if r.is_some() {
                    SMS_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.sms_sent"), fail)
            }
            Action::SmsForwardToggle => {
                let en = !snapshot.sms_fwd.enabled;
                let r = api.send("PUT", "/api/sms/forward/config", json!({
                    "enabled": en,
                    "poll_interval_secs": snapshot.sms_fwd.interval_secs.max(10),
                    "mark_read_after_forward": snapshot.sms_fwd.mark_read,
                    "delete_after_forward": snapshot.sms_fwd.delete_after,
                }));
                if r.is_some() {
                    status.lock().unwrap().sms_fwd.enabled = en;
                    SMS_FWD_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, if en { "md.toast.sms_fwd_on" } else { "md.toast.sms_fwd_off" }), fail)
            }
            Action::SmsForwardRuleToggle(id, enabled) => {
                let r = api.send("PUT", "/api/sms/forward/rules/toggle", json!({"id": id, "enabled": enabled}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if let Some(rule) = s.sms_fwd.rules.iter_mut().find(|r| r.id == id) {
                        rule.enabled = enabled;
                    }
                    SMS_FWD_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::SmsForwardClearLog => {
                let r = api.send("POST", "/api/sms/forward/log/clear", json!({}));
                if r.is_some() {
                    status.lock().unwrap().sms_fwd.logs.clear();
                }
                result(r, tr(lang, "md.toast.logs_cleared"), fail)
            }
            Action::SmsForwardRetry(idx) => {
                let r = api.send("POST", "/api/sms/forward/retry", json!({"index": idx}));
                if r.is_some() {
                    SMS_FWD_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.sms_fwd_retry"), fail)
            }
            Action::SmsForwardTest(dest) => {
                let clean = dest.trim().to_string();
                let body = json!({"destination": {"type": "sms", "forward_number": clean}});
                let r = api.send("POST", "/api/sms/forward/test", body);
                result(r, tr(lang, "md.toast.sms_fwd_test_ok"), fail)
            }
            Action::SmsForwardRefresh => {
                SMS_FWD_REFRESH.store(true, Ordering::Relaxed);
                tr(lang, "md.refresh").to_string()
            }
            Action::DohSetUpstream(url) => {
                let u = url.trim().to_string();
                let r = api.send("PUT", "/api/doh/config", json!({
                    "upstream_url": &u,
                    "timeout_ms": snapshot.doh.timeout_ms.max(500),
                    "cache_enabled": snapshot.doh.cache_enabled,
                    "cache_max_entries": 512,
                }));
                if r.is_some() {
                    status.lock().unwrap().doh.upstreams = vec![u];
                }
                result(r, tr(lang, "md.toast.doh_saved"), fail)
            }
            Action::DohRefreshCache => {
                DOH_CACHE_REFRESH.store(true, Ordering::Relaxed);
                tr(lang, "md.refresh").to_string()
            }
            Action::MihomoClearLogs => {
                let r = api.send("POST", "/api/mihomo/logs/clear", json!({}));
                result(r, tr(lang, "md.toast.logs_cleared"), fail)
            }
            Action::MihomoClearSafeMode => {
                let r = api.send("POST", "/api/mihomo/safe-mode/clear", json!({}));
                if r.is_some() {
                    status.lock().unwrap().mihomo.safe_mode = false;
                }
                result(r, tr(lang, "md.toast.mihomo_safe_cleared"), fail)
            }
            Action::SimPinChangeSubmit => {
                let old_pin = snapshot.draft.sim_old_pin.clone();
                let new_pin = snapshot.draft.sim_new_pin.clone();
                if old_pin.len() < 4 || new_pin.len() < 4 {
                    toast(&status, tr(lang, "md.toast.pin_short"));
                    return;
                }
                let r = api.send("POST", "/api/sim/pin/change", json!({
                    "pin_num": old_pin,
                    "new_pin_num": new_pin,
                    "pin_encode_flag": "0",
                }));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.draft.sim_old_pin.clear();
                    s.draft.sim_new_pin.clear();
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.pin_changed"), tr(lang, "md.toast.pin_fail"))
            }
            Action::SimPukSubmit => {
                let puk = snapshot.draft.sim_puk.clone();
                let new_pin = snapshot.draft.sim_puk_new_pin.clone();
                if puk.len() < 8 || new_pin.len() < 4 {
                    toast(&status, tr(lang, "md.toast.puk_short"));
                    return;
                }
                let r = api.send("POST", "/api/sim/pin/verify", json!({
                    "pin_num": new_pin,
                    "puk_num": puk,
                    "pin_encode_flag": "0",
                }));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.draft.sim_puk.clear();
                    s.draft.sim_puk_new_pin.clear();
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.puk_ok"), tr(lang, "md.toast.pin_fail"))
            }
            Action::SimPinModeToggle(pin) => {
                if pin.len() < 4 {
                    toast(&status, tr(lang, "md.toast.pin_short"));
                    return;
                }
                let target = if snapshot.sim.pin_enabled { 0 } else { 1 };
                let r = api.send("POST", "/api/sim/pin/mode", json!({
                    "pin_num_m": pin,
                    "pin_mode": target,
                    "pin_encode_flag": "0",
                }));
                if r.is_some() {
                    status.lock().unwrap().sim.pin_enabled = target == 1;
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), tr(lang, "md.toast.pin_fail"))
            }
            Action::UssdSend(code) => {
                let clean = code.trim().to_string();
                if clean.is_empty() {
                    return;
                }
                {
                    let mut s = status.lock().unwrap();
                    s.ussd.busy = true;
                    s.ussd.code = clean.clone();
                }
                let r = api.send("POST", "/api/ussd/send", json!({"code": &clean}));
                {
                    let mut s = status.lock().unwrap();
                    s.ussd.busy = false;
                    if let Some(ref v) = r {
                        s.ussd.response = v["response"].as_str().unwrap_or("").to_string();
                        s.ussd.session_active = v["session_active"].as_bool().unwrap_or(false);
                    }
                }
                result(r, tr(lang, "md.toast.ussd_sent"), fail)
            }
            Action::UssdRespond(reply) => {
                status.lock().unwrap().ussd.busy = true;
                let r = api.send("POST", "/api/ussd/respond", json!({"reply": reply.trim()}));
                {
                    let mut s = status.lock().unwrap();
                    s.ussd.busy = false;
                    if let Some(ref v) = r {
                        s.ussd.response = v["response"].as_str().unwrap_or("").to_string();
                        s.ussd.session_active = v["session_active"].as_bool().unwrap_or(false);
                    }
                }
                result(r, tr(lang, "md.toast.ussd_sent"), fail)
            }
            Action::UssdCancel => {
                let r = api.send("POST", "/api/ussd/cancel", json!({}));
                {
                    let mut s = status.lock().unwrap();
                    s.ussd.busy = false;
                    s.ussd.session_active = false;
                }
                result(r, tr(lang, "md.toast.ussd_cancelled"), fail)
            }
            Action::StkRefresh => {
                status.lock().unwrap().stk.busy = true;
                let r = api.get("/api/stk/menu");
                let mut s = status.lock().unwrap();
                if let Some(v) = r {
                    apply_stk_resp(&mut s.stk, &v, tr(lang, "md.detail.stk"));
                    String::new()
                } else {
                    s.stk.busy = false;
                    fail.to_string()
                }
            }
            Action::StkSelect(id) => {
                status.lock().unwrap().stk.busy = true;
                let r = api.send("POST", "/api/stk/select", json!({"item_id": id}));
                let mut s = status.lock().unwrap();
                if let Some(v) = r {
                    apply_stk_resp(&mut s.stk, &v, tr(lang, "md.detail.stk"));
                    String::new()
                } else {
                    s.stk.busy = false;
                    fail.to_string()
                }
            }
            Action::StkBack => {
                status.lock().unwrap().stk.busy = true;
                let r = api.send("POST", "/api/stk/back", json!({}));
                let mut s = status.lock().unwrap();
                if let Some(v) = r {
                    apply_stk_resp(&mut s.stk, &v, tr(lang, "md.detail.stk"));
                    String::new()
                } else {
                    s.stk.busy = false;
                    fail.to_string()
                }
            }
            Action::StkCancel => {
                let r = api.send("POST", "/api/stk/cancel", json!({}));
                let mut s = status.lock().unwrap();
                s.stk.busy = false;
                s.stk.display.clear();
                result(r, tr(lang, "md.toast.ussd_cancelled"), fail)
            }
            Action::CellLockLteDraft => {
                let pci = snapshot.draft.cell_lte_pci.trim().to_string();
                let earfcn = snapshot.draft.cell_lte_earfcn.trim().to_string();
                if pci.is_empty() || earfcn.is_empty() {
                    toast(&status, tr(lang, "md.toast.cell_need_fields"));
                    return;
                }
                let r = api.send("POST", "/api/cell/lock/lte", json!({"pci": &pci, "earfcn": &earfcn}));
                result(r, &tr_args(lang, "md.toast.cell_locked", &[("pci", &pci)]), fail)
            }
            Action::CellLockNrDraft => {
                let pci = snapshot.draft.cell_nr_pci.trim().to_string();
                let arfcn = snapshot.draft.cell_nr_arfcn.trim().to_string();
                if pci.is_empty() || arfcn.is_empty() {
                    toast(&status, tr(lang, "md.toast.cell_need_fields"));
                    return;
                }
                let mut body = json!({"pci": &pci, "earfcn": &arfcn});
                let band = snapshot.draft.cell_nr_band.trim();
                if !band.is_empty() {
                    body["band"] = json!(band);
                }
                let r = api.send("POST", "/api/cell/lock/nr", body);
                result(r, &tr_args(lang, "md.toast.cell_locked", &[("pci", &pci)]), fail)
            }
            Action::StcParamsSave => {
                let p = &snapshot.stc_params;
                let r = api.send("PUT", "/api/cell/stc/params", json!({
                    "lte_collect_timer": p.lte_timer,
                    "nrsa_collect_timer": p.nrsa_timer,
                    "lte_whitelist_max": p.lte_max,
                    "nrsa_whitelist_max": p.nrsa_max,
                }));
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::ApnCreate => {
                let name = snapshot.draft.apn_name.trim().to_string();
                let apn = snapshot.draft.apn_apn.trim().to_string();
                if name.is_empty() || apn.is_empty() {
                    toast(&status, tr(lang, "md.toast.apn_need_fields"));
                    return;
                }
                let r = api.send("POST", "/api/router/apn/profiles", json!({
                    "profilename": name,
                    "wanapn": apn,
                    "pdpType": snapshot.draft.apn_pdp,
                    "pppAuthMode": "0",
                    "username": snapshot.draft.apn_user.trim(),
                    "password": snapshot.draft.apn_pass.trim(),
                }));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.draft.apn_name.clear();
                    s.draft.apn_apn.clear();
                    s.draft.apn_user.clear();
                    s.draft.apn_pass.clear();
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.apn_saved"), fail)
            }
            Action::ApnDelete(id) => {
                let r = api.send("POST", "/api/router/apn/profiles/delete", json!({"profileId": id}));
                if r.is_some() {
                    EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.apn_deleted"), fail)
            }
            Action::RouterDnsModeToggle | Action::RouterDnsSave => {
                let manual = match action {
                    Action::RouterDnsModeToggle => snapshot.router_cfg.dns_mode != "manual",
                    _ => snapshot.router_cfg.dns_mode == "manual",
                };
                let mode = if manual { "manual" } else { "auto" };
                let r = api.send("PUT", "/api/router/dns", json!({
                    "dns_mode": mode,
                    "prefer_dns_manual": if manual { snapshot.router_cfg.dns_primary.trim() } else { "" },
                    "standby_dns_manual": if manual { snapshot.router_cfg.dns_secondary.trim() } else { "" },
                }));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.dns_mode = mode.into();
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::RouterLanSave | Action::RouterDhcpToggle => {
                let dhcp = match action {
                    Action::RouterDhcpToggle => !snapshot.router_cfg.dhcp_enabled,
                    _ => snapshot.router_cfg.dhcp_enabled,
                };
                let r = api.send("PUT", "/api/router/lan", json!({
                    "lan_ipaddr": snapshot.router_cfg.lan_ip.trim(),
                    "lan_netmask": snapshot.router_cfg.lan_mask.trim(),
                    "dhcp_enable": if dhcp { "1" } else { "0" },
                }));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.dhcp_enabled = dhcp;
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::RouterFwLevel(lvl) => {
                let r = api.send("PUT", "/api/router/firewall/level", json!({"firewall_level": &lvl}));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.fw_level = lvl;
                }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::RouterNatToggle => {
                let on = !snapshot.router_cfg.nat_enabled;
                let r = api.send("PUT", "/api/router/firewall/nat", json!({"nat_switch": if on { "1" } else { "0" }}));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.nat_enabled = on;
                }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::RouterDmzToggle | Action::RouterDmzSave => {
                let on = match action {
                    Action::RouterDmzToggle => !snapshot.router_cfg.dmz_enabled,
                    _ => snapshot.router_cfg.dmz_enabled,
                };
                let r = api.send("PUT", "/api/router/firewall/dmz", json!({
                    "dmz_enabled": if on { "1" } else { "0" },
                    "dmz_ip": snapshot.router_cfg.dmz_ip.trim(),
                }));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.dmz_enabled = on;
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::RouterVpnToggle(which) => {
                let (mut ipsec, mut pptp, mut l2tp) = (
                    snapshot.router_cfg.vpn_ipsec,
                    snapshot.router_cfg.vpn_pptp,
                    snapshot.router_cfg.vpn_l2tp,
                );
                match which {
                    0 => ipsec = !ipsec,
                    1 => pptp = !pptp,
                    _ => l2tp = !l2tp,
                }
                let r = api.send("PUT", "/api/router/vpn", json!({
                    "ipsec_passthrough": if ipsec { "1" } else { "0" },
                    "pptp_passthrough": if pptp { "1" } else { "0" },
                    "l2tp_passthrough": if l2tp { "1" } else { "0" },
                }));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.router_cfg.vpn_ipsec = ipsec;
                    s.router_cfg.vpn_pptp = pptp;
                    s.router_cfg.vpn_l2tp = l2tp;
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::RouterDomainFilterToggle => {
                let on = !snapshot.router_cfg.df_enabled;
                let r = api.send("PUT", "/api/router/domain-filter", json!({"enable": if on { "1" } else { "0" }}));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.df_enabled = on;
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::RouterDomainFilterMode => {
                let mode = if snapshot.router_cfg.df_mode == "whitelist" { "blacklist" } else { "whitelist" };
                let r = api.send("PUT", "/api/router/domain-filter", json!({"mode": mode}));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.df_mode = mode.into();
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::RouterDomainFilterAdd(domain) => {
                let clean = domain.trim().to_ascii_lowercase();
                let r = api.send("PUT", "/api/router/domain-filter", json!({"action": "add", "domain": &clean, "enabled": "1"}));
                if r.is_some() {
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::RouterDomainFilterDel(id) => {
                let r = api.send("PUT", "/api/router/domain-filter", json!({"action": "delete", "id": &id}));
                if r.is_some() {
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::LanPingRun => {
                let mut sum_ms = 0.0f32;
                let mut ok_cnt = 0u32;
                for _ in 0..5 {
                    let t0 = Instant::now();
                    if api.get("/api/lan/ping").is_some() {
                        sum_ms += t0.elapsed().as_secs_f32() * 1000.0;
                        ok_cnt += 1;
                    }
                }
                if ok_cnt > 0 {
                    let avg = sum_ms / ok_cnt as f32;
                    let mut s = status.lock().unwrap();
                    s.router_cfg.lan_ping_ms = Some(avg);
                    s.router_cfg.lan_ping_host = "127.0.0.1".into();
                    format!("LAN Ping: {avg:.2} ms ({ok_cnt}/5)")
                } else {
                    fail.to_string()
                }
            }
            Action::AtRun(cmd) => {
                let clean = cmd.trim().to_string();
                if clean.is_empty() {
                    return;
                }
                {
                    let mut s = status.lock().unwrap();
                    s.at.busy = true;
                    s.at.last_cmd = clean.clone();
                }
                let r = api.send("POST", "/api/at/send", json!({"command": &clean, "timeout": 8}));
                let mut s = status.lock().unwrap();
                s.at.busy = false;
                if let Some(ref v) = r {
                    s.at.ok = true;
                    s.at.output = v["response"].as_str().unwrap_or("").to_string();
                    if let Some(p) = v["port"].as_str() {
                        s.at.port = p.to_string();
                        s.at.available = true;
                    }
                    tr(lang, "md.toast.at_ok").to_string()
                } else {
                    s.at.ok = false;
                    s.at.output = tr(lang, "toast.fail").to_string();
                    fail.to_string()
                }
            }
            Action::AtRefreshPort => {
                AT_REFRESH.store(true, Ordering::Relaxed);
                tr(lang, "md.refresh").to_string()
            }
            Action::SchedulerToggle(id, enabled) => {
                let r = api.send("PUT", "/api/scheduler/jobs/toggle", json!({"id": &id, "enabled": enabled}));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    if let Some(j) = s.scheduler.jobs.iter_mut().find(|j| j.id == id) {
                        j.enabled = enabled;
                    }
                    SCHEDULER_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::SchedulerDelete(id) => {
                let r = api.send("DELETE", "/api/scheduler/jobs", json!({"id": &id}));
                if r.is_some() {
                    SCHEDULER_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.sched_deleted"), fail)
            }
            Action::SchedulerCreatePreset => {
                let time = if snapshot.draft.sched_time.len() == 5 { snapshot.draft.sched_time.clone() } else { "04:00".into() };
                let days = match snapshot.draft.sched_days_mode % 3 {
                    1 => vec![0, 1, 2, 3, 4],
                    2 => vec![5, 6],
                    _ => vec![0, 1, 2, 3, 4, 5, 6],
                };
                let (name, method, path, body_val) = match snapshot.draft.sched_preset_idx % 5 {
                    0 => (format!("Reboot {time}"), "POST", "/api/device/reboot", None),
                    1 => (format!("Wi-Fi Off {time}"), "PUT", "/api/wifi/settings", Some(json!({"wifi_onoff": "0"}))),
                    2 => (format!("Wi-Fi On {time}"), "PUT", "/api/wifi/settings", Some(json!({"wifi_onoff": "1"}))),
                    3 => (format!("Band Reset {time}"), "POST", "/api/cell/band/reset", None),
                    _ => (format!("Data Off {time}"), "POST", "/api/modem/data", Some(json!({"enable": 0}))),
                };
                let mut act_obj = json!({"method": method, "path": path});
                if let Some(b) = body_val {
                    act_obj["body"] = b;
                }
                let payload = json!({
                    "name": name,
                    "schedule": { "type": "recurring", "time": time, "days": days },
                    "action": act_obj,
                });
                let r = api.send("POST", "/api/scheduler/jobs", payload);
                if r.is_some() {
                    SCHEDULER_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.sched_created"), fail)
            }
            Action::SchedulerRefresh => {
                SCHEDULER_REFRESH.store(true, Ordering::Relaxed);
                tr(lang, "md.refresh").to_string()
            }
            Action::RelayJoinWithPsk(ssid, psk) => {
                let mode = if snapshot.uplink_mode == "client" { "client" } else { "repeater" };
                status.lock().unwrap().relay_connecting = true;
                let r = api.send("PUT", "/api/wifi/wan/mode", json!({"mode": mode, "ssid": &ssid, "psk": &psk}));
                status.lock().unwrap().relay_connecting = false;
                let ok = tr_args(lang, "toast.mode.repeater", &[("ssid", &ssid)]);
                result(r, &ok, tr(lang, "toast.mode.fail"))
            }
            Action::DialSubmit => {
                let num = snapshot.draft.dial_number.trim().to_string();
                if num.is_empty() {
                    return;
                }
                let r = api.send("POST", "/api/call/dial", json!({"number": &num}));
                if r.is_some() {
                    status.lock().unwrap().draft.dial_number.clear();
                }
                result(r, tr(lang, "md.toast.dialing"), fail)
            }
            Action::DialMicCycle => {
                let next = match snapshot.draft.dial_mic_mode.as_str() {
                    "auto" => "builtin",
                    "builtin" => "usb",
                    _ => "auto",
                };
                let r = api.send("PUT", "/api/call/audio/settings", json!({"mic_mode": next}));
                if r.is_some() {
                    status.lock().unwrap().draft.dial_mic_mode = next.to_string();
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::DialVonrToggle => {
                let next = !snapshot.draft.dial_vonr;
                let r = api.send("PUT", "/api/call/audio/settings", json!({"vonr_experimental": next}));
                if r.is_some() {
                    status.lock().unwrap().draft.dial_vonr = next;
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::CallDtmf(ch) => {
                let d = ch.to_string();
                let r = api.send("POST", "/api/call/dtmf", json!({"digits": d}));
                result(r, &format!("DTMF {ch}"), fail)
            }
            Action::PortFwdSwitchToggle => {
                let next = !snapshot.router_cfg.pf_enabled;
                let r = api.send("PUT", "/api/router/firewall/port-forward/switch", json!({
                    "port_forward_switch": if next { "1" } else { "0" }
                }));
                if r.is_some() {
                    status.lock().unwrap().router_cfg.pf_enabled = next;
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.netsec_saved"), fail)
            }
            Action::PortFwdCreate => {
                let d = &snapshot.draft;
                if d.pf_wan_port.is_empty() || d.pf_lan_ip.is_empty() {
                    toast(&status, tr(lang, "md.t9.err_empty"));
                    return;
                }
                let lan_port = if d.pf_lan_port.is_empty() { d.pf_wan_port.clone() } else { d.pf_lan_port.clone() };
                let name = if d.pf_name.is_empty() { format!("Rule {}", d.pf_wan_port) } else { d.pf_name.clone() };
                let r = api.send("POST", "/api/router/firewall/port-forward", json!({
                    "action": "add",
                    "name": name,
                    "protocol": d.pf_proto,
                    "wan_port": d.pf_wan_port,
                    "lan_ip": d.pf_lan_ip,
                    "lan_port": lan_port,
                    "enabled": "1",
                }));
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.draft.pf_name.clear();
                    s.draft.pf_wan_port.clear();
                    s.draft.pf_lan_port.clear();
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::PortFwdDelete(id) => {
                let r = api.send("POST", "/api/router/firewall/port-forward", json!({"action": "delete", "id": &id}));
                if r.is_some() {
                    ROUTER_CFG_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::TailscaleLoginUrl => {
                status.lock().unwrap().tailscale.login_pending = true;
                let r = api.send("POST", "/api/tailscale/login-url", json!({}));
                let mut s = status.lock().unwrap();
                s.tailscale.login_pending = false;
                if let Some(ref v) = r {
                    if let Some(url) = v["login_url"].as_str() {
                        if !url.is_empty() {
                            s.tailscale.login_url = url.to_string();
                        }
                    }
                    tr(lang, "md.toast.ts_login_ready").to_string()
                } else {
                    fail.to_string()
                }
            }
            Action::TailscaleSetHostname(h) => {
                let clean = h.trim().to_string();
                let r = api.send("PUT", "/api/tailscale/config", json!({"hostname": &clean}));
                if r.is_some() {
                    status.lock().unwrap().tailscale.hostname = clean;
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::TailscaleLogout => {
                let r = api.send("POST", "/api/tailscale/logout", json!({}));
                if r.is_some() {
                    status.lock().unwrap().tailscale.login_url.clear();
                }
                result(r, tr(lang, "md.toast.ts_off"), fail)
            }
            Action::MihomoSetMode(mode) => {
                let r = api.send("PUT", "/api/mihomo/settings", json!({"transparent_mode": &mode}));
                if r.is_some() {
                    status.lock().unwrap().mihomo.mode = mode;
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::MihomoRefreshLogs => {
                MIHOMO_LOGS_REFRESH.store(true, Ordering::Relaxed);
                tr(lang, "md.refresh").to_string()
            }
            Action::DohToggleCache => {
                let next = !snapshot.doh.cache_enabled;
                let up = snapshot.doh.upstreams.first().cloned().unwrap_or_else(|| "https://1.1.1.1/dns-query".into());
                let r = api.send("PUT", "/api/doh/config", json!({
                    "upstream_url": up,
                    "timeout_ms": snapshot.doh.timeout_ms.max(500),
                    "cache_enabled": next,
                    "cache_max_entries": 512,
                }));
                if r.is_some() {
                    status.lock().unwrap().doh.cache_enabled = next;
                }
                result(r, tr(lang, "md.toast.doh_saved"), fail)
            }
            Action::DohSetTimeout(ms) => {
                let ms_clamped = ms.clamp(500, 30_000);
                let up = snapshot.doh.upstreams.first().cloned().unwrap_or_else(|| "https://1.1.1.1/dns-query".into());
                let r = api.send("PUT", "/api/doh/config", json!({
                    "upstream_url": up,
                    "timeout_ms": ms_clamped,
                    "cache_enabled": snapshot.doh.cache_enabled,
                    "cache_max_entries": 512,
                }));
                if r.is_some() {
                    status.lock().unwrap().doh.timeout_ms = ms_clamped;
                }
                result(r, tr(lang, "md.toast.doh_saved"), fail)
            }
            Action::SimUnlockSubmit(nck) => {
                let r = api.send("POST", "/api/sim/unlock", json!({"nck": nck.trim()}));
                EXTRA_NET_REFRESH.store(true, Ordering::Relaxed);
                result(r, tr(lang, "md.toast.sim_unlocked"), fail)
            }
            Action::LanSpeedRun => {
                status.lock().unwrap().router_cfg.lan_testing = true;
                let res = api.benchmark_lan();
                let mut s = status.lock().unwrap();
                s.router_cfg.lan_testing = false;
                if let Some((dl, ul)) = res {
                    s.router_cfg.lan_dl_mbps = Some(dl);
                    s.router_cfg.lan_ul_mbps = Some(ul);
                    format!("LAN ↓{dl:.0} / ↑{ul:.0} Mbps")
                } else {
                    fail.to_string()
                }
            }
            Action::SmsFwdRuleCreate => {
                let d = &snapshot.draft;
                if d.sms_fwd_rule_target.is_empty() {
                    toast(&status, tr(lang, "md.t9.err_empty"));
                    return;
                }
                let name = if d.sms_fwd_rule_name.is_empty() {
                    format!("Reguła {}", d.sms_fwd_rule_target)
                } else {
                    d.sms_fwd_rule_name.clone()
                };
                let dest = match d.sms_fwd_rule_type % 5 {
                    0 => json!({"type": "sms", "to": d.sms_fwd_rule_target}),
                    1 => {
                        let topic = if d.sms_fwd_rule_topic.is_empty() { "u60-sms".into() } else { d.sms_fwd_rule_topic.clone() };
                        json!({"type": "ntfy", "server": d.sms_fwd_rule_target, "topic": topic})
                    }
                    2 => json!({"type": "webhook", "url": d.sms_fwd_rule_target}),
                    3 => json!({"type": "discord", "webhook_url": d.sms_fwd_rule_target}),
                    _ => json!({"type": "slack", "webhook_url": d.sms_fwd_rule_target}),
                };
                let payload = json!({
                    "name": name,
                    "enabled": true,
                    "filter": {"type": "all"},
                    "destination": dest,
                });
                let r = api.send("POST", "/api/sms/forward/rules", payload);
                if r.is_some() {
                    let mut s = status.lock().unwrap();
                    s.draft.sms_fwd_rule_name.clear();
                    s.draft.sms_fwd_rule_target.clear();
                    SMS_FWD_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::SmsFwdRuleDelete(id) => {
                let r = api.send("DELETE", "/api/sms/forward/rules", json!({"id": id}));
                if r.is_some() {
                    SMS_FWD_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::MmsRefresh => {
                MMS_REFRESH.store(true, Ordering::Relaxed);
                tr(lang, "md.refresh").to_string()
            }
            Action::MmsRetry(id) => {
                let r = api.send("POST", &format!("/api/mms/{id}/retry"), json!({}));
                if r.is_some() {
                    MMS_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.saved"), fail)
            }
            Action::MmsDelete(id) => {
                let r = api.send("DELETE", &format!("/api/mms/{id}"), json!({}));
                if r.is_some() {
                    MMS_REFRESH.store(true, Ordering::Relaxed);
                }
                result(r, tr(lang, "md.toast.sms_deleted"), fail)
            }
            _ => String::new(),
        };
    if !msg.is_empty() {
        toast(status, msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_gate_blocks_in_flight_and_cooldown_duplicates() {
        let mut g = ActionGate::new();
        let k = action_key(&Action::ModemDataToggle);
        let cd = action_cooldown(&Action::ModemDataToggle);
        let t0 = Instant::now();

        assert!(g.try_enqueue(&k, cd, t0));
        // Duplicate while still queued / in-flight is rejected.
        assert!(!g.try_enqueue(&k, cd, t0 + Duration::from_millis(50)));

        g.mark_started();
        // Still rejected while running before mark_finished.
        assert!(!g.try_enqueue(&k, cd, t0 + Duration::from_millis(100)));

        let t_fin = t0 + Duration::from_millis(200);
        g.mark_finished(&k, true, t_fin);
        // Inside 1500ms cooldown -> blocked.
        assert!(!g.try_enqueue(&k, cd, t_fin + Duration::from_millis(300)));
        // Past cooldown -> accepted again.
        assert!(g.try_enqueue(&k, cd, t_fin + Duration::from_millis(1600)));
    }

    #[test]
    fn dtmf_queues_without_cooldown_and_respects_max_queued() {
        let mut g = ActionGate::new();
        let k = action_key(&Action::CallDtmf('1'));
        let cd = action_cooldown(&Action::CallDtmf('1'));
        assert!(cd.is_none());
        let t0 = Instant::now();
        for _ in 0..MAX_QUEUED {
            assert!(g.try_enqueue(&k, cd, t0));
        }
        assert!(!g.try_enqueue(&k, cd, t0), "queue cap protects worker");
    }

    #[test]
    fn distinct_target_ids_do_not_block_each_other() {
        let mut g = ActionGate::new();
        let k1 = action_key(&Action::SchedulerToggle("job1".into(), true));
        let k2 = action_key(&Action::SchedulerToggle("job2".into(), true));
        let cd = action_cooldown(&Action::SchedulerToggle("job1".into(), true));
        let t0 = Instant::now();
        assert!(g.try_enqueue(&k1, cd, t0));
        assert!(g.try_enqueue(&k2, cd, t0));
    }
}
