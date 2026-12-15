//! Fills `Status` from zte-agent over loopback (local token in /tmp). Live throughput and the
//! clock run on their own one-second ticker, so a slow agent call never freezes the speed.
//! On mobile data the speed comes from the modem (`zwrt_data get_wwandst`), which counts the
//! traffic the IPA hardware forwards past the kernel; /proc/net/dev would miss it and lag a
//! speed test. On a Wi-Fi uplink it is that interface's kernel counters.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::model::Status;

const BASE: &str = "http://127.0.0.1:9090";
const TOKEN_FILE: &str = "/tmp/openu60-local.token";
const HISTORY: usize = 60;

/// Set by actions: poll everything on the next tick instead of waiting.
pub static REFRESH: AtomicBool = AtomicBool::new(false);
/// Read the messages on the next tick (a new message arrived, or the page asked).
pub static SMS_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh connected clients list on the next tick.
pub static CLIENTS_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh process list on the next tick.
pub static TOP_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh Mihomo proxy groups on the next tick.
pub static PROXIES_REFRESH: AtomicBool = AtomicBool::new(false);
/// Poll on-router speedtest progress every second while active or open.
pub static SPEEDTEST_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Local HTTP upload fallback active (runs when `zte-agent` returns 0.0 Mbps upload).
pub static SPEEDTEST_LOCAL_UPLOAD: AtomicBool = AtomicBool::new(false);
/// Cancel signal for local HTTP upload fallback.
pub static SPEEDTEST_LOCAL_CANCEL: AtomicBool = AtomicBool::new(false);
/// Re-fetch speedtest server list on the next tick.
pub static SPEEDTEST_SERVERS_REFRESH: AtomicBool = AtomicBool::new(false);
/// Poll Signal Detect progress/results while active or open.
pub static SIGNAL_DETECT_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Refresh APN profiles, router security switches & Voice Unlock immediately.
pub static EXTRA_NET_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh full Router config (DNS, LAN, Firewall level/NAT/DMZ, VPN, Domain filter).
pub static ROUTER_CFG_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh SMS forwarding config and logs.
pub static SMS_FWD_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh Scheduler jobs list.
pub static SCHEDULER_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh AT port info.
pub static AT_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh DoH cache entries.
pub static DOH_CACHE_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh Mihomo recent logs.
pub static MIHOMO_LOGS_REFRESH: AtomicBool = AtomicBool::new(false);
/// Refresh MMS list.
pub static MMS_REFRESH: AtomicBool = AtomicBool::new(false);
/// Pause background modem ubus polling while a manual PLMN operator scan is running.
pub static OPERATOR_SCAN_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Screen on: only then is the modem asked for its rate every second.
pub static AWAKE: AtomicBool = AtomicBool::new(true);
/// Monotonic generation bumped whenever Status changes in data/actions/UI.
pub static STATUS_GEN: AtomicU64 = AtomicU64::new(1);

pub fn bump_gen() {
    STATUS_GEN.fetch_add(1, Ordering::Relaxed);
}
/// Minutes from UTC to show the clock in; NO_TZ until known.
static TZ_MIN: AtomicI32 = AtomicI32::new(NO_TZ);
const NO_TZ: i32 = i32::MIN;
/// Interface of the Wi-Fi uplink when it carries the traffic; empty on mobile data.
static WAN_DEV: Mutex<String> = Mutex::new(String::new());

pub struct Api {
    agent: ureq::Agent,
    token: String,
}

impl Api {
    pub fn new() -> Self {
        Self::with_timeout(Duration::from_secs(45))
    }

    fn with_timeout(t: Duration) -> Self {
        let config = ureq::Agent::config_builder().timeout_global(Some(t)).http_status_as_error(false).build();
        Self { agent: config.into(), token: String::new() }
    }

    fn token(&mut self) -> Option<String> {
        if self.token.is_empty() {
            self.token = std::fs::read_to_string(TOKEN_FILE).ok()?.trim().to_string();
        }
        Some(format!("Bearer {}", self.token))
    }

    /// POST/PUT/DELETE with a JSON body; `Some(data)` when the agent answered ok.
    pub fn send(&mut self, method: &str, path: &str, body: Value) -> Option<Value> {
        let auth = self.token()?;
        let url = format!("{BASE}{path}");
        let mut resp = match method {
            "PUT" => self.agent.put(&url).header("Authorization", &auth).send_json(&body).ok()?,
            "DELETE" => self.agent.delete(&url).force_send_body().header("Authorization", &auth).send_json(&body).ok()?,
            _ => self.agent.post(&url).header("Authorization", &auth).send_json(&body).ok()?,
        };
        if resp.status().as_u16() == 401 {
            self.token.clear();
            return None;
        }
        let v: Value = resp.body_mut().read_json().ok()?;
        (v["ok"].as_bool() == Some(true)).then(|| v["data"].clone())
    }

    pub fn get(&mut self, path: &str) -> Option<Value> {
        self.get_status(path).1
    }

    pub fn get_status(&mut self, path: &str) -> (u16, Option<Value>) {
        let Some(auth) = self.token() else { return (0, None); };
        let Ok(mut resp) = self.agent.get(&format!("{BASE}{path}")).header("Authorization", &auth).call() else {
            return (0, None);
        };
        let code = resp.status().as_u16();
        if code == 401 {
            // The agent restarted with a new token.
            self.token.clear();
            return (401, None);
        }
        let Ok(v) = resp.body_mut().read_json::<Value>() else {
            return (code, None);
        };
        if v["ok"].as_bool() == Some(true) {
            (code, Some(v["data"].clone()))
        } else {
            (code, None)
        }
    }

    /// Streams `/api/lan/download` and `/api/lan/upload` to measure router LAN throughput (Mbps).
    pub fn benchmark_lan(&mut self) -> Option<(f32, f32)> {
        let auth = self.token()?;
        let t_dl = Instant::now();
        let mut resp = self
            .agent
            .get(&format!("{BASE}/api/lan/download?size=4194304"))
            .header("Authorization", &auth)
            .call()
            .ok()?;
        let dl_bytes = std::io::copy(&mut resp.body_mut().as_reader(), &mut std::io::sink()).ok()?;
        let dl_secs = t_dl.elapsed().as_secs_f64().max(0.001);
        let dl_mbps = (dl_bytes as f64 * 8.0 / (dl_secs * 1_000_000.0)) as f32;

        let buf = vec![0u8; 2 * 1024 * 1024];
        let t_ul = Instant::now();
        let mut up_resp = self
            .agent
            .post(&format!("{BASE}/api/lan/upload"))
            .header("Authorization", &auth)
            .header("Content-Type", "application/octet-stream")
            .send(&buf[..])
            .ok()?;
        let ul_secs = t_ul.elapsed().as_secs_f64().max(0.001);
        let ul_mbps = up_resp
            .body_mut()
            .read_json::<Value>()
            .ok()
            .and_then(|v| v["data"]["mbps"].as_f64())
            .map(|m| m as f32)
            .unwrap_or_else(|| (buf.len() as f64 * 8.0 / (ul_secs * 1_000_000.0)) as f32);
        Some((dl_mbps, ul_mbps))
    }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().trim_end_matches('.').parse().ok()))
}

/// Interface counters from /proc/net/dev: (rx_bytes, tx_bytes).
fn counters(pred: impl Fn(&str) -> bool) -> (u64, u64) {
    let text = std::fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let mut rx = 0u64;
    let mut tx = 0u64;
    for line in text.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else { continue };
        if !pred(name.trim()) {
            continue;
        }
        let cols: Vec<u64> = rest.split_whitespace().filter_map(|c| c.parse().ok()).collect();
        if cols.len() >= 9 {
            rx += cols[0];
            tx += cols[8];
        }
    }
    (rx, tx)
}

/// Local time at an offset from UTC (the system clock runs UTC).
fn local_time(offset_min: i32) -> (u32, u32, u32, u32, u32) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let t = now + offset_min as i64 * 60;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    let weekday = ((days + 4).rem_euclid(7)) as u32; // 1970-01-01 was a Thursday
    // Civil date from days since epoch (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((secs / 3600) as u32, ((secs % 3600) / 60) as u32, month, day, weekday)
}

/// Determine whether the modem is currently roaming using `simcard_roam` from
/// `nwinfo_get_netinfo` (`"Home"` -> false, `"Roaming"` / `"Roam"` -> true).
pub fn is_roaming_signal(sig: &Value) -> bool {
    let Some(s) = sig["simcard_roam"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    !s.eq_ignore_ascii_case("home")
        && !s.eq_ignore_ascii_case("no_service")
        && !s.eq_ignore_ascii_case("none")
}

/// Determine whether cellular mobile data is enabled.
///
/// Some MU5250 firmwares report `enable: 0` in `zwrt_data get_wwaniface` even while a cellular
/// data session (`connect_status`) is active. Trust `enable == 1`, fall back to an active
/// `connect_status` when the agent's `data_guard` is not armed, and always report `false` when
/// `data_guard` is armed (meaning the user explicitly disabled mobile data).
pub fn compute_modem_data_on(enable: i64, connect_status: &str, data_guard_armed: bool) -> bool {
    if data_guard_armed {
        return false;
    }
    if enable == 1 {
        return true;
    }
    let st = connect_status.trim();
    !st.starts_with("dis") && st.ends_with("connected")
}

/// Parse `zte_nwinfo_api nwinfo_m_netselect_result` into `Some(true)` on success,
/// `Some(false)` on failure, or `None` while still in progress (`"0"` / empty).
pub fn parse_register_result(v: &Value) -> Option<bool> {
    let s = v["m_netselect_result"]
        .as_str()
        .map(|s| s.trim().to_ascii_lowercase())
        .or_else(|| v["m_netselect_result"].as_i64().map(|n| n.to_string()))
        .unwrap_or_default();
    if s.is_empty() || s == "0" || s.contains("selecting") || s.contains("progress") {
        return None;
    }
    if matches!(s.as_str(), "manual_success" | "success" | "1" | "manual_selected" | "done") || s.contains("succ") {
        Some(true)
    } else if matches!(s.as_str(), "manual_fail" | "fail" | "failed" | "error" | "-1") || s.contains("fail") {
        Some(false)
    } else {
        None
    }
}

/// Parse `zte_nwinfo_api nwinfo_m_netselect_contents` into operator entries.
///
/// MU5250 firmware returns a semicolon-delimited string:
/// `"2,Orange,26003,7;1,Play,26006,7;1,Plus,26001,2;1,T-Mobile.pl,26002,7;"`
/// where status codes are `2` = current, `1` = available, `3` = forbidden.
/// Also falls back to JSON arrays for older/alternative builds.
pub fn parse_scan_operators(v: &Value) -> Vec<crate::model::OperatorEntry> {
    let raw = &v["m_netselect_contents"];
    if let Some(s) = raw.as_str() {
        return s
            .split(';')
            .map(str::trim)
            .filter(|seg| !seg.is_empty())
            .filter_map(|seg| {
                let p: Vec<&str> = seg.split(',').map(str::trim).collect();
                if p.len() < 3 {
                    return None;
                }
                let status = match p[0] {
                    "2" => "current",
                    "3" => "forbidden",
                    "1" => "available",
                    other if other.eq_ignore_ascii_case("current") => "current",
                    other if other.eq_ignore_ascii_case("forbidden") => "forbidden",
                    _ => "available",
                }
                .to_string();
                let mcc_mnc = p[2].to_string();
                if mcc_mnc.is_empty() && p[1].is_empty() {
                    return None;
                }
                let name = if p[1].is_empty() { mcc_mnc.clone() } else { p[1].to_string() };
                let rat = p.get(3).copied().unwrap_or("").to_string();
                Some(crate::model::OperatorEntry { name, mcc_mnc, rat, status })
            })
            .collect();
    }
    raw.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|it| {
            let str_f = |k: &str| it[k].as_str().map(str::trim).unwrap_or("").to_string();
            let mcc_mnc = {
                let a = str_f("mcc_mnc");
                if a.is_empty() { str_f("plmn") } else { a }
            };
            let name = {
                let a = str_f("name");
                let b = str_f("operator_name");
                if !a.is_empty() { a } else if !b.is_empty() { b } else { mcc_mnc.clone() }
            };
            let rat = str_f("rat");
            let st = str_f("status").to_ascii_lowercase();
            crate::model::OperatorEntry {
                name,
                mcc_mnc,
                rat,
                status: if st.is_empty() { "available".into() } else { st },
            }
        })
        .collect()
}

/// SMS body: UCS-2 hex (UTF-16BE, 4 hex digits per unit), as the firmware stores it.
fn decode_ucs2(hex: &str) -> String {
    let units: Vec<u16> = hex
        .as_bytes()
        .chunks(4)
        .filter_map(|q| std::str::from_utf8(q).ok().filter(|q| q.len() == 4).and_then(|q| u16::from_str_radix(q, 16).ok()))
        .collect();
    String::from_utf16_lossy(&units)
}

/// "26,11,11,18,29,00,+32" (yy,MM,dd,HH,mm,ss,tz) -> "11-11 18:29".
fn sms_time(date: &str) -> String {
    let p: Vec<&str> = date.split(',').map(str::trim).collect();
    if p.len() >= 5 { format!("{}-{} {}:{}", p[1], p[2], p[3], p[4]) } else { date.to_string() }
}

fn parse_sms(v: &Value) -> Vec<crate::model::Sms> {
    let mut out: Vec<(String, crate::model::Sms)> = v["messages"]
        .as_array()
        .map(|a| a.iter().filter_map(|m| {
            let id = m["id"].as_i64().or_else(|| m["id"].as_str().and_then(|s| s.parse().ok()))?;
            let tag = m["tag"].as_str().map(str::to_string).or_else(|| m["tag"].as_i64().map(|t| t.to_string())).unwrap_or_default();
            if tag == "4" {
                return None; // draft
            }
            let raw = m["content"].as_str().unwrap_or("");
            let text = decode_ucs2(raw);
            // "YY,MM,DD,HH,MM,SS,TZ": the first 17 characters sort by time. Archived messages
            // (moved off the full modem store by the agent) have large ids, so ids alone
            // would put them first.
            let key: String = m["date"].as_str().unwrap_or("").chars().take(17).collect();
            Some((key, crate::model::Sms {
                id,
                number: m["number"].as_str().unwrap_or("").to_string(),
                text: if text.trim().is_empty() { raw.to_string() } else { text },
                time: sms_time(m["date"].as_str().unwrap_or("")),
                incoming: tag == "0" || tag == "1",
                unread: tag == "1",
            }))
        }).collect())
        .unwrap_or_default();
    out.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.id.cmp(&a.1.id)));
    out.into_iter().map(|(_, m)| m).collect()
}

/// The modem's own rate for the data bearer, in bits per second (down, up),
/// reading through zte-agent's shared 800 ms cache to avoid forking `ubus` every second.
fn modem_rate(api: &mut Api) -> Option<(f64, f64)> {
    if let Some(v) = api.get("/api/network/speeds") {
        if let (Some(rx), Some(tx)) = (num(&v["real_rx_speed"]), num(&v["real_tx_speed"])) {
            return Some((rx * 8.0, tx * 8.0));
        }
    }
    let out = std::process::Command::new("ubus")
        .args(["call", "zwrt_data", "get_wwandst", r#"{"cid":1,"type":1}"#])
        .output()
        .ok()?;
    let v: Value = serde_json::from_slice(&out.stdout).ok()?;
    Some((num(&v["real_rx_speed"])? * 8.0, num(&v["real_tx_speed"])? * 8.0))
}

/// One-second ticker: throughput and the clock, independent of the agent polls.
fn ticker(status: Arc<Mutex<Status>>) {
    let mut api = Api::with_timeout(Duration::from_secs(2));
    let mut last: Option<(Instant, String, u64, u64)> = None;
    let mut next = Instant::now();
    let mut prev_hm: (u32, u32) = (u32::MAX, u32::MAX);
    loop {
        let awake = AWAKE.load(Ordering::Relaxed);
        let tz = TZ_MIN.load(Ordering::Relaxed);
        let tz = if tz == NO_TZ { 0 } else { tz };
        let (h, m, mo, d, wd) = local_time(tz);

        if awake {
            let dev = WAN_DEV.lock().unwrap().clone();
            let now = Instant::now();
            let (rx, tx) = if dev.is_empty() { counters(|n| n.starts_with("rmnet_data")) } else { counters(|n| n == dev) };
            let mut rate = None;
            if let Some((t0, dev0, rx0, tx0)) = &last {
                if *dev0 == dev {
                    let dt = now.duration_since(*t0).as_secs_f64().max(0.2);
                    rate = Some((rx.saturating_sub(*rx0) as f64 * 8.0 / dt, tx.saturating_sub(*tx0) as f64 * 8.0 / dt));
                }
            }
            last = Some((now, dev.clone(), rx, tx));
            if dev.is_empty() && !OPERATOR_SCAN_ACTIVE.load(Ordering::Relaxed) {
                rate = modem_rate(&mut api).or(rate);
            }
            let (down, up) = rate.unwrap_or((0.0, 0.0));
            {
                let mut s = status.lock().unwrap();
                s.hour = h;
                s.minute = m;
                s.month = mo;
                s.day = d;
                s.weekday = wd;
                s.tz_hours = tz as f64 / 60.0;
                s.down_bps = down;
                s.up_bps = up;
                s.down_hist.push(down as f32);
                s.up_hist.push(up as f32);
                if s.down_hist.len() > HISTORY {
                    s.down_hist.remove(0);
                    s.up_hist.remove(0);
                }
            }
            prev_hm = (h, m);
            bump_gen();
        } else {
            last = None;
            if prev_hm != (h, m) {
                prev_hm = (h, m);
                let mut s = status.lock().unwrap();
                s.hour = h;
                s.minute = m;
                s.month = mo;
                s.day = d;
                s.weekday = wd;
                s.tz_hours = tz as f64 / 60.0;
                bump_gen();
            }
        }
        next += Duration::from_secs(1);
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now; // fell behind (suspend, slow fork): start a fresh cadence
        }
    }
}

pub fn spawn(status: Arc<Mutex<Status>>) {
    let st = status.clone();
    std::thread::Builder::new()
        .name("screen-ticker".into())
        .spawn(move || ticker(st))
        .expect("ticker thread");
    std::thread::Builder::new()
        .name("screen-data".into())
        .spawn(move || run(status))
        .expect("data thread");
}

fn run(status: Arc<Mutex<Status>>) {
    let mut api = Api::with_timeout(Duration::from_secs(4));
    // The agent's time setting; until it answers (or on an agent without it), NITZ.
    let mut agent_clock = false;
    // Feature detection flags: None = unknown, Some(false) = HTTP 404 (absent on this firmware).
    let mut feat_doh: Option<bool> = None;
    let mut feat_ts: Option<bool> = None;
    let mut feat_mihomo: Option<bool> = None;
    let mut feat_oos: Option<bool> = None;
    let mut feat_cw: Option<bool> = None;
    let mut feat_update: Option<bool> = None;
    let mut feat_vu: Option<bool> = None;
    let mut st_servers_fetched = false;
    let mut tick: u64 = 0;
    loop {
        let started = Instant::now();

        // Everything else every 5 s (signal) or 15 s (slow-moving values); an action asks for
        // an immediate full refresh.
        if REFRESH.swap(false, Ordering::SeqCst) {
            tick = 0;
        }
        let awake = AWAKE.load(Ordering::Relaxed);
        let mut update: Vec<Box<dyn FnOnce(&mut Status)>> = Vec::new();
        if awake && tick % 5 == 0 {
            if let Some(m) = api.get("/api/call/missed") {
                let list: Vec<(String, u64)> = m["calls"].as_array().cloned().unwrap_or_default().iter()
                    .map(|c| (c["number"].as_str().unwrap_or("").to_string(), c["at"].as_u64().unwrap_or(0))).collect();
                update.push(Box::new(move |s: &mut Status| {
                    s.missed_calls = list.len() as u32;
                    s.missed = list;
                }));
            }
        }
        // The line: ringing, dialling or talking. Every 1 s while awake, every 2 s while asleep.
        if awake || tick % 2 == 0 {
            if let Some(cs) = api.get("/api/call/status") {
                // Only voice calls (mode 0): the modem also lists its data bearers (mode 1) as
                // "active", which are not calls.
                let calls: Vec<Value> = cs["calls"].as_array().cloned().unwrap_or_default()
                    .into_iter().filter(|c| c["mode"].as_i64() == Some(0)).collect();
                let pick = calls
                    .iter()
                    .find(|c| c["stat"] == "incoming" || c["stat"] == "waiting")
                    .or_else(|| calls.iter().find(|c| c["stat"] == "active"))
                    .or_else(|| calls.iter().find(|c| c["stat"] == "dialing" || c["stat"] == "alerting"))
                    .cloned();
                update.push(Box::new(move |s: &mut Status| {
                    s.call = pick.map(|c| {
                        let state = match c["stat"].as_str().unwrap_or("") {
                            "incoming" | "waiting" => crate::model::CallState::Incoming,
                            "active" | "held" => crate::model::CallState::Active,
                            _ => crate::model::CallState::Outgoing,
                        };
                        let number = c["number"].as_str().unwrap_or("").to_string();
                        let since = match &s.call {
                            Some(old) if old.state == state && old.number == number => old.since,
                            _ => Instant::now(),
                        };
                        crate::model::Call { number, state, since }
                    });
                }));
            }
        }
        // USB every 2 s while awake, every 6 s while asleep.
        if (awake && tick % 2 == 0) || (!awake && tick % 6 == 0) {
            if let Some(u) = api.get("/api/usb/status") {
                update.push(Box::new(move |s: &mut Status| {
                    if let Some(m) = u["mode"].as_str() {
                        s.usb_mode = if m == "factory" { "debug".into() } else { m.to_string() };
                    }
                    let cc = u["typec_cc"].as_str().unwrap_or("");
                    let cable = !cc.is_empty() && cc != "no_cc";
                    if s.usb_cable == Some(false) && cable {
                        s.usb_prompt = Some(Instant::now());
                    } else if !cable {
                        s.usb_prompt = None;
                    }
                    s.usb_cable = Some(cable);
                }));
            }
        }
        let op_scanning = OPERATOR_SCAN_ACTIVE.load(Ordering::Relaxed);
        if ((awake && tick % 5 == 0) || (!awake && tick % 60 == 0)) && !op_scanning {
            if let Some(sig) = api.get("/api/network/signal") {
                if let Some(h) = num(&sig["nitz_timezone"]) {
                    if !agent_clock {
                        TZ_MIN.store((h * 60.0).round() as i32, Ordering::Relaxed);
                    }
                }
                update.push(Box::new(move |s: &mut Status| {
                    s.carrier = sig["network_provider"].as_str().unwrap_or("").to_string();
                    let nt = sig["network_type"].as_str().unwrap_or("");
                    s.net_type = match nt {
                        "LTE" | "LTE-A" | "LTE_CA" => "4G".into(),
                        "NR" | "SA" | "NSA" | "ENDC" | "NR5G" => "5G".into(),
                        "" | "NO_SERVICE" | "NoService" => "NO_SERVICE".into(),
                        other if other.contains("NR") => "5G".into(),
                        other => other.to_string(),
                    };
                    let nr = num(&sig["nr5g_rsrp"]).unwrap_or(0.0);
                    if s.net_type == "5G" && nr != 0.0 {
                        s.rsrp = nr as f32;
                        s.sinr = num(&sig["nr5g_snr"]).unwrap_or(0.0) as f32;
                    } else {
                        s.rsrp = num(&sig["lte_rsrp"]).unwrap_or(0.0) as f32;
                        s.sinr = num(&sig["lte_snr"]).unwrap_or(0.0) as f32;
                    }
                    s.bars = num(&sig["signalbar"]).unwrap_or(0.0).clamp(0.0, 4.0) as u8;
                    s.roaming = is_roaming_signal(&sig);
                    let (carriers, band, bw_mhz) = parse_signal_carriers(&sig, &mut s.net_type);
                    s.band = band;
                    s.bandwidth_mhz = bw_mhz;
                    s.carriers = carriers;
                    let lte_live = crate::model::parse_lte_band_mask(
                        sig["lte_band_lock"].as_str().unwrap_or(""),
                        sig["lte_band"].as_str().unwrap_or(""),
                    );
                    if !lte_live.is_empty() {
                        s.band_lock.lte_locked = lte_live.clone();
                        s.band_lock.hw_lte_synced = true;
                        if !s.band_lock.dirty_lte {
                            s.band_lock.lte = lte_live;
                        }
                    }
                    let nr_nsa = crate::model::parse_band_csv(sig["nr5g_nsa_band_lock"].as_str().unwrap_or(""));
                    let nr_live = if !nr_nsa.is_empty() {
                        nr_nsa
                    } else {
                        crate::model::parse_band_csv(sig["nr5g_sa_band_lock"].as_str().unwrap_or(""))
                    };
                    if !nr_live.is_empty() {
                        s.band_lock.nr_locked = nr_live.clone();
                        s.band_lock.hw_nr_synced = true;
                        if !s.band_lock.dirty_nr {
                            s.band_lock.nr = nr_live;
                        }
                    }
                    crate::model::recompute_band_lock_custom(s);
                    if s.rsrp < 0.0 {
                        s.rsrp_hist.push(s.rsrp);
                        if s.rsrp_hist.len() > HISTORY {
                            s.rsrp_hist.remove(0);
                        }
                    }
                    s.modem_net_select = sig["net_select"].as_str().unwrap_or("").to_string();
                    if let Some(m) = sig["net_select_mode"].as_str() {
                        s.op_scan.manual_mode = m != "auto_select";
                    }
                    s.cell_ext.lte_pci = sig["lte_pci"].as_str().map(String::from).or_else(|| sig["lte_pci"].as_i64().map(|n| n.to_string())).unwrap_or_default();
                    s.cell_ext.lte_earfcn = sig["lte_earfcn"].as_str().or_else(|| sig["wan_active_channel"].as_str()).unwrap_or("").to_string();
                    s.cell_ext.nr_pci = sig["nr_pci"].as_str().or_else(|| sig["nr5g_pci"].as_str()).map(String::from).or_else(|| sig["nr5g_pci"].as_i64().map(|n| n.to_string())).unwrap_or_default();
                    s.cell_ext.nr_earfcn = sig["nr_earfcn"].as_str().or_else(|| sig["nr5g_earfcn"].as_str()).or_else(|| sig["nr5g_action_channel"].as_str()).unwrap_or("").to_string();
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && EXTRA_NET_REFRESH.load(Ordering::Relaxed) {
            if let Some(sp) = api.get("/api/cell/stc/params") {
                update.push(Box::new(move |s: &mut Status| {
                    s.stc_params = crate::model::StcParamsState {
                        loaded: true,
                        lte_timer: sp["lte_collect_timer"].as_u64().unwrap_or(30) as u32,
                        nrsa_timer: sp["nrsa_collect_timer"].as_u64().unwrap_or(30) as u32,
                        lte_max: sp["lte_whitelist_max"].as_u64().unwrap_or(8) as u32,
                        nrsa_max: sp["nrsa_whitelist_max"].as_u64().unwrap_or(8) as u32,
                    };
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && ROUTER_CFG_REFRESH.swap(false, Ordering::Relaxed) {
            let dns = api.get("/api/router/dns");
            let lan = api.get("/api/router/lan");
            let fw = api.get("/api/router/firewall");
            let vpn = api.get("/api/router/vpn");
            let df = api.get("/api/router/domain-filter");
            let pf = api.get("/api/router/firewall/port-forward");
            let fr = api.get("/api/router/firewall/filter-rules");
            update.push(Box::new(move |s: &mut Status| {
                s.router_cfg.loaded = true;
                if let Some(d) = dns {
                    s.router_cfg.dns_mode = d["dns_mode"].as_str().unwrap_or("auto").to_string();
                    s.router_cfg.dns_primary = d["prefer_dns_manual"].as_str().unwrap_or("").to_string();
                    s.router_cfg.dns_secondary = d["standby_dns_manual"].as_str().unwrap_or("").to_string();
                }
                if let Some(l) = lan {
                    s.router_cfg.lan_ip = l["lan_ipaddr"].as_str().unwrap_or("192.168.0.1").to_string();
                    s.router_cfg.lan_mask = l["lan_netmask"].as_str().unwrap_or("255.255.255.0").to_string();
                    s.router_cfg.dhcp_enabled = l["dhcp_enable"].as_str() == Some("1") || l["dhcp_enable"].as_i64() == Some(1);
                }
                if let Some(f) = fw {
                    s.router_sec.fw_enabled = f["firewall_switch"].as_str() == Some("1") || f["firewall_switch"].as_i64() == Some(1);
                    s.router_cfg.fw_level = f["firewall_level"].as_str().unwrap_or("medium").to_string();
                    s.router_cfg.nat_enabled = f["nat_switch"].as_str() == Some("1") || f["nat_switch"].as_i64() == Some(1);
                    s.router_cfg.dmz_enabled = f["dmz_enabled"].as_str() == Some("1") || f["dmz_enabled"].as_i64() == Some(1);
                    s.router_cfg.dmz_ip = f["dmz_ip"].as_str().unwrap_or("").to_string();
                    s.router_cfg.pf_enabled = f["port_forward_switch"].as_str() == Some("1") || f["port_forward_switch"].as_i64() == Some(1);
                }
                if let Some(p) = pf {
                    s.router_cfg.pf_rules = parse_port_forward(&p);
                }
                if let Some(r) = fr {
                    s.router_cfg.filter_rules_count = r["rule_list"].as_array().map(|a| a.len()).unwrap_or(0);
                }
                if let Some(v) = vpn {
                    let b = |k: &str| v[k].as_str() == Some("1") || v[k].as_i64() == Some(1);
                    s.router_cfg.vpn_ipsec = b("ipsec_passthrough");
                    s.router_cfg.vpn_pptp = b("pptp_passthrough");
                    s.router_cfg.vpn_l2tp = b("l2tp_passthrough");
                }
                if let Some(r) = df {
                    s.router_cfg.df_enabled = r["enable"].as_str() == Some("1") || r["enable"].as_i64() == Some(1);
                    s.router_cfg.df_mode = r["mode"].as_str().unwrap_or("blacklist").to_string();
                    s.router_cfg.df_rules = r["rule_list"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| {
                                    let id = x["id"].as_str().map(String::from).or_else(|| x["id"].as_i64().map(|n| n.to_string()))?;
                                    let dom = x["domain"].as_str().or_else(|| x["url"].as_str())?.to_string();
                                    Some((id, dom))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }
            }));
        }

        if AWAKE.load(Ordering::Relaxed) && SMS_FWD_REFRESH.swap(false, Ordering::Relaxed) {
            let cfg = api.get("/api/sms/forward/config");
            let log = api.get("/api/sms/forward/log");
            update.push(Box::new(move |s: &mut Status| {
                if let Some(c) = cfg {
                    let inner = &c["config"];
                    s.sms_fwd.loaded = true;
                    s.sms_fwd.enabled = inner["enabled"].as_bool().unwrap_or(false);
                    s.sms_fwd.interval_secs = inner["poll_interval_secs"].as_u64().unwrap_or(30);
                    s.sms_fwd.mark_read = inner["mark_read_after_forward"].as_bool().unwrap_or(false);
                    s.sms_fwd.delete_after = inner["delete_after_forward"].as_bool().unwrap_or(false);
                    s.sms_fwd.rules = inner["rules"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|r| {
                                    let id = r["id"].as_u64()?;
                                    let name = r["name"].as_str().unwrap_or("").to_string();
                                    let enabled = r["enabled"].as_bool().unwrap_or(false);
                                    let dest = r["destination"]["type"].as_str().unwrap_or("").to_string();
                                    Some(crate::model::SmsForwardRule { id, name, enabled, dest_summary: dest })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }
                if let Some(l) = log {
                    let arr = l["entries"].as_array().or_else(|| l.as_array());
                    s.sms_fwd.logs = arr
                        .map(|a| {
                            a.iter()
                                .rev()
                                .take(10)
                                .map(|e| crate::model::SmsForwardLog {
                                    sender: e["sender"].as_str().unwrap_or("").to_string(),
                                    preview: e["content_preview"].as_str().unwrap_or("").to_string(),
                                    rule_name: e["rule_name"].as_str().unwrap_or("").to_string(),
                                    success: e["success"].as_bool().unwrap_or(false),
                                    error: e["error"].as_str().unwrap_or("").to_string(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }
            }));
        }

        if AWAKE.load(Ordering::Relaxed) && SCHEDULER_REFRESH.swap(false, Ordering::Relaxed) {
            if let Some(j) = api.get("/api/scheduler/jobs") {
                update.push(Box::new(move |s: &mut Status| {
                    let arr = j["jobs"].as_array().or_else(|| j.as_array());
                    s.scheduler.loaded = true;
                    s.scheduler.jobs = arr
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| {
                                    let id = x["id"].as_str().map(String::from).or_else(|| x["id"].as_u64().map(|n| n.to_string()))?;
                                    let name = x["name"].as_str().unwrap_or("").to_string();
                                    let enabled = x["enabled"].as_bool().unwrap_or(false);
                                    let summary = x["schedule"]["time"]
                                        .as_str()
                                        .map(String::from)
                                        .unwrap_or_else(|| x["schedule"]["type"].as_str().unwrap_or("").to_string());
                                    let last_status = x["last_status"].as_str().unwrap_or("").to_string();
                                    Some(crate::model::SchedulerJob { id, name, enabled, summary, last_status })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && AT_REFRESH.swap(false, Ordering::Relaxed) {
            if let Some(p) = api.get("/api/at/port") {
                update.push(Box::new(move |s: &mut Status| {
                    s.at.port = p["port"].as_str().unwrap_or("").to_string();
                    s.at.available = p["available"].as_bool().unwrap_or(!s.at.port.is_empty());
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && DOH_CACHE_REFRESH.swap(false, Ordering::Relaxed) {
            if let Some(c) = api.get("/api/doh/cache") {
                update.push(Box::new(move |s: &mut Status| {
                    s.doh.cache_list = c
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .take(25)
                                .filter_map(|e| {
                                    Some((
                                        e["domain"].as_str()?.to_string(),
                                        e["type"].as_str().unwrap_or("A").to_string(),
                                        e["ttl"].as_u64().unwrap_or(0),
                                    ))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }));
            }
        }
        if (awake && tick % 15 == 0) || (!awake && tick % 60 == 0) {
            if let Some(b) = api.get("/api/battery") {
                update.push(Box::new(move |s: &mut Status| {
                    s.battery = num(&b["capacity"]).unwrap_or(0.0) as u8;
                    s.battery_temp_c = num(&b["temperature"]).unwrap_or(0.0) as f32 / 10.0;
                    s.battery_watts = (num(&b["current_ua"]).unwrap_or(0.0).abs() * num(&b["voltage_uv"]).unwrap_or(0.0) / 1e12) as f32;
                    s.charging = b["status"].as_str().map(|v| v == "Charging" || v == "Full").unwrap_or(false);
                    // Rough runtime from the present draw; the U60 Pro pack is about 38 Wh.
                    let ua = num(&b["current_ua"]).unwrap_or(0.0).abs();
                    let uv = num(&b["voltage_uv"]).unwrap_or(3.85e6);
                    let watts = ua * uv / 1e12;
                    s.battery_hours = (!s.charging && watts > 0.3).then(|| (38.0 * s.battery as f64 / 100.0 / watts) as f32);
                }));
            }
            if let Some(c) = api.get("/api/sms/capacity") {
                if awake && tick % 30 == 0 {
                    SMS_REFRESH.store(true, Ordering::Relaxed);
                }
                update.push(Box::new(move |s: &mut Status| {
                    s.unread_sms = (num(&c["sms_dev_unread_num"]).unwrap_or(0.0) + num(&c["sms_sim_unread_num"]).unwrap_or(0.0)) as u32;
                }));
            }
        }
        if awake && tick % 15 == 0 {
            if let Some(m) = api.get("/api/memory") {
                update.push(Box::new(move |s: &mut Status| s.memory_pct = num(&m["usage_pct"]).unwrap_or(0.0) as f32));
            }
            if let Some(c) = api.get("/api/cpu") {
                update.push(Box::new(move |s: &mut Status| s.cpu_pct = num(&c["overall"]).unwrap_or(0.0) as f32));
            }
            if let Some(t) = api.get("/api/device/thermal") {
                update.push(Box::new(move |s: &mut Status| {
                    s.temp_c = num(&t["cpuss_temp"]).unwrap_or(0.0) as f32;
                    if let Some(arr) = t["sensors"].as_array() {
                        s.device_sys.thermal_sensors = arr.iter().filter_map(|z| {
                            let name = z["name"].as_str()?.to_string();
                            let temp = z["temperature_c"].as_f64()? as f32;
                            Some((name, temp))
                        }).collect();
                    }
                }));
            }
            if let Some(p) = api.get("/api/data-plan") {
                update.push(Box::new(move |s: &mut Status| {
                    apply_data_plan_json(s, &p);
                }));
            }
            if let Some(cc) = api.get("/api/device/charge-control") {
                update.push(Box::new(move |s: &mut Status| {
                    s.charging_stopped = cc["charging_stopped"].as_bool().unwrap_or(false);
                    s.charge_limit_enabled = cc["charge_limit_enabled"].as_bool().unwrap_or(false);
                    s.charge_limit = num(&cc["charge_limit"]).unwrap_or(100.0) as u32;
                    s.bypass = cc["bypass"].as_bool().unwrap_or(false);
                    // Under 10 W negotiated (a computer port, a 5 V / 1 A adapter) counts as slow.
                    let max_mw = num(&cc["input_max_mw"]).unwrap_or(0.0);
                    s.slow_charge = cc["usb_online"].as_bool().unwrap_or(false) && max_mw > 0.0 && max_mw < 10_000.0;
                }));
            }
            if let Some(ch) = api.get("/api/device/charger") {
                update.push(Box::new(move |s: &mut Status| {
                    s.charger_connected = num(&ch["charger_connect"]).unwrap_or(0.0) > 0.0;
                    s.powerbank = num(&ch["otg_powerbank_state"]).unwrap_or(0.0) > 0.0;
                }));
            }
            let last_relay = crate::actions::last_relay().map(|(ssid, _)| ssid).unwrap_or_default();
            update.push(Box::new(move |s: &mut Status| s.relay_last_ssid = last_relay));
            if let Some(w) = api.get("/api/wifi/status") {
                let clients = num(&w["clients_total"]).unwrap_or(0.0) as u32;
                let (ssid, key, enc) = (
                    w["ssid_2g"].as_str().unwrap_or("").to_string(),
                    w["key_2g"].as_str().unwrap_or("").to_string(),
                    w["encryption_2g"].as_str().unwrap_or("").to_string(),
                );
                let c5 = num(&w["clients_5g"]).unwrap_or(0.0) as u32;
                let c2 = num(&w["clients_2g"]).unwrap_or(0.0) as u32;
                let guest_on = w["guest_disabled_2g"].as_str().unwrap_or("1") == "0" || w["guest_disabled_5g"].as_str().unwrap_or("1") == "0";
                let norm_ch = |k: &str| {
                    let s = w[k].as_str().unwrap_or("");
                    if s.is_empty() || s == "0" { "auto".to_string() } else { s.to_string() }
                };
                let wifi_on = w["wifi_onoff"].as_str().unwrap_or("1") != "0";
                let mut wifi_ext = crate::model::WifiExt {
                    wifi_on,
                    wifi7_enabled: w["wifi7_enabled"].as_bool().unwrap_or(false),
                    ssid_5g: w["ssid_5g"].as_str().unwrap_or("").to_string(),
                    key_5g: w["key_5g"].as_str().unwrap_or("").to_string(),
                    enc_2g: enc.clone(),
                    enc_5g: w["encryption_5g"].as_str().unwrap_or("").to_string(),
                    hidden_2g: w["hidden_2g"].as_str() == Some("1"),
                    hidden_5g: w["hidden_5g"].as_str() == Some("1"),
                    ch_2g: w["actual_channel_2g"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| w["channel_2g"].as_str().unwrap_or("")).to_string(),
                    ch_5g: w["actual_channel_5g"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| w["channel_5g"].as_str().unwrap_or("")).to_string(),
                    cfg_ch_2g: norm_ch("channel_2g"),
                    cfg_ch_5g: norm_ch("channel_5g"),
                    bw_2g: w["actual_bw_2g"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| w["htmode_2g"].as_str().unwrap_or("")).to_string(),
                    bw_5g: w["actual_bw_5g"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| w["htmode_5g"].as_str().unwrap_or("")).to_string(),
                    ht_2g: w["htmode_2g"].as_str().unwrap_or("").to_string(),
                    ht_5g: w["htmode_5g"].as_str().unwrap_or("").to_string(),
                    tx_2g: w["txpower_2g"].as_str().filter(|s| !s.is_empty()).unwrap_or("100").to_string(),
                    tx_5g: w["txpower_5g"].as_str().filter(|s| !s.is_empty()).unwrap_or("100").to_string(),
                    radio2_off: w["radio2_disabled"].as_str() == Some("1"),
                    radio5_off: w["radio5_disabled"].as_str() == Some("1"),
                    guest_on,
                    guest_ssid: w["guest_ssid"].as_str().unwrap_or("").to_string(),
                    guest_key: String::new(),
                    guest_hidden: false,
                    guest_isolate: false,
                    guest_active_time: "0".into(),
                    guest_remaining_secs: -1,
                    clients_2g: c2,
                    clients_5g: c5,
                };
                if AWAKE.load(Ordering::Relaxed) {
                    if let Some(g) = api.get("/api/wifi/guest") {
                        wifi_ext.guest_key = g["key"].as_str().unwrap_or("").to_string();
                        wifi_ext.guest_hidden = g["hidden"].as_str() == Some("1");
                        wifi_ext.guest_isolate = g["isolate"].as_str() == Some("1");
                        wifi_ext.guest_active_time = g["guest_active_time"].as_str().filter(|s| !s.is_empty()).unwrap_or("0").to_string();
                        wifi_ext.guest_remaining_secs = g["remaining_seconds"].as_i64().unwrap_or(-1);
                    }
                }
                update.push(Box::new(move |s: &mut Status| {
                    s.hotspot_ssid = ssid;
                    s.hotspot_key = key;
                    s.hotspot_enc = enc;
                    s.clients = clients;
                    s.clients_band = if c5 > 0 && c2 > 0 { "both".into() } else if c5 > 0 { "5 GHz".into() } else { "2.4 GHz".into() };
                    let prev_g = (s.wifi_ext.guest_key.clone(), s.wifi_ext.guest_hidden, s.wifi_ext.guest_isolate, s.wifi_ext.guest_active_time.clone(), s.wifi_ext.guest_remaining_secs);
                    s.wifi_ext = wifi_ext;
                    if !AWAKE.load(Ordering::Relaxed) {
                        s.wifi_ext.guest_key = prev_g.0;
                        s.wifi_ext.guest_hidden = prev_g.1;
                        s.wifi_ext.guest_isolate = prev_g.2;
                        s.wifi_ext.guest_active_time = prev_g.3;
                        s.wifi_ext.guest_remaining_secs = prev_g.4;
                    }
                }));
            }
            if let Some(w) = api.get("/api/wifi/wan/status") {
                let saved = w["mode"].as_str().unwrap_or("hotspot").to_string();
                let connected = w["connected"].as_bool() == Some(true) && saved != "hotspot";
                let hotspot_on = w["hotspot_2g"].as_str() == Some("on") || w["hotspot_5g"].as_str() == Some("on");
                // Show what the router really does: on Wi-Fi with its hotspot still up it is a
                // repeater, whatever mode was saved.
                let mode = match (saved.as_str(), connected, hotspot_on) {
                    ("client", true, true) => "repeater".to_string(),
                    ("repeater", true, false) => "client".to_string(),
                    _ => saved,
                };
                *WAN_DEV.lock().unwrap() = if connected { w["device"].as_str().unwrap_or("").to_string() } else { String::new() };
                let sig = w["station"]["signal"].as_i64().unwrap_or(0) as i32;
                let freq = w["station"]["freq"].as_u64().unwrap_or(0) as u32;
                let sta = w["station"]["sta_ssid"].as_str().unwrap_or("").to_string();
                let connecting = w["connecting"].as_bool() == Some(true);
                update.push(Box::new(move |s: &mut Status| {
                    s.uplink_mode = mode;
                    s.wifi_uplink = connected;
                    s.wifi_uplink_signal = sig;
                    s.relay_freq = freq;
                    s.relay_ssid = sta;
                    s.relay_connecting = connecting;
                }));
            }
            if let Some(a) = api.get("/api/adblock/status") {
                update.push(Box::new(move |s: &mut Status| {
                    let st = &a["stats"];
                    let hourly = st["hourly"].as_array().cloned().unwrap_or_default();
                    let dev_now = st["devices_now"].as_u64().unwrap_or(0) as u32;
                    let dev_24h = st["devices_24h"].as_u64().unwrap_or(0) as u32;
                    s.adblock = crate::model::AdBlock {
                        loaded: true,
                        enabled: a["enabled"].as_bool().unwrap_or(false),
                        active: a["active"].as_bool().unwrap_or(false),
                        paused_until: a["paused_until"].as_u64().unwrap_or(0),
                        queries: st["queries_24h"].as_u64().unwrap_or(0),
                        blocked: st["blocked_24h"].as_u64().unwrap_or(0),
                        rate: st["block_rate"].as_f64().unwrap_or(0.0) as f32,
                        devices: dev_24h.max(dev_now),
                        devices_now: dev_now,
                        domains: a["list"]["domains"].as_u64().unwrap_or(0),
                        list_updated_at: a["list"]["updated_at"].as_u64().unwrap_or(0),
                        list_source: a["list"]["source"].as_str().unwrap_or("").to_string(),
                        updating: a["list"]["updating"].as_bool().unwrap_or(false),
                        allow: a["allow"].as_array().cloned().unwrap_or_default().into_iter()
                            .filter_map(|v| v.as_str().map(str::to_string)).collect(),
                        last_error: a["last_error"].as_str().unwrap_or("").to_string(),
                        hourly_queries: hourly.iter().map(|h| h["queries"].as_f64().unwrap_or(0.0) as f32).collect(),
                        hourly_blocked: hourly.iter().map(|h| h["blocked"].as_f64().unwrap_or(0.0) as f32).collect(),
                        top: st["top"].as_array().cloned().unwrap_or_default().iter()
                            .filter_map(|t| Some((t["domain"].as_str()?.to_string(), t["count"].as_u64().unwrap_or(0)))).collect(),
                    };
                }));
            }
            if let Some(p) = api.get("/api/push/status") {
                update.push(Box::new(move |s: &mut Status| {
                    s.push_enabled = p["enabled"].as_bool().unwrap_or(false);
                    s.push_devices = p["devices"].as_array().map(|d| d.len() as u32).unwrap_or(0);
                }));
            }
            if let Some(t) = api.get("/api/tunnel/status") {
                update.push(Box::new(move |s: &mut Status| {
                    s.paired_phones = t["peers"].as_array().map(|a| a.len() as u32).unwrap_or(0);
                    let conns = t["connections"].as_array().cloned().unwrap_or_default();
                    s.remote_mode = if conns.is_empty() {
                        String::new()
                    } else if conns.iter().any(|c| c["path"].as_str() == Some("direct")) {
                        "direct".into()
                    } else {
                        "relay".into()
                    };
                }));
            }
            if !op_scanning {
                if let Some(md) = api.get("/api/modem/data") {
                    update.push(Box::new(move |s: &mut Status| {
                        let enable_raw = num(&md["enable"]).unwrap_or(0.0) as i64;
                        let conn = md["connect_status"].as_str().unwrap_or("").to_string();
                        s.modem_data_enable_raw = enable_raw;
                        s.modem_data_on = compute_modem_data_on(enable_raw, &conn, s.data_guard_armed);
                        s.modem_conn_status = conn;
                        s.modem_connect_mode = num(&md["connect_mode"]).unwrap_or(1.0) as i64;
                        let roam = num(&md["roam_enable"]).unwrap_or(0.0) as i64;
                        s.modem_roam_enable = roam;
                        s.modem_internal_roam = num(&md["internal_roam_enable"]).unwrap_or(roam as f64) as i64;
                    }));
                }
                if let Some(ms) = api.get("/api/modem/status") {
                    update.push(Box::new(move |s: &mut Status| {
                        let op = ms["operate_mode"].as_str().unwrap_or("").to_string();
                        s.modem_airplane = !op.is_empty() && op != "ONLINE";
                        s.modem_operate_mode = op;
                    }));
                }
            }

            if AWAKE.load(Ordering::Relaxed) {
                if feat_doh != Some(false) {
                    let (code, val) = api.get_status("/api/doh/status");
                    if code == 404 {
                        feat_doh = Some(false);
                        update.push(Box::new(|s: &mut Status| s.doh.supported = Some(false)));
                    } else if let Some(d) = val {
                        feat_doh = Some(true);
                        let cfg = &d["config"];
                        let st = &d["stats"];
                        let up = cfg["upstream_url"].as_str().map(|u| vec![u.to_string()]).unwrap_or_default();
                        let timeout_ms = cfg["timeout_ms"].as_u64().unwrap_or(3000) as u32;
                        let cache_enabled = cfg["cache_enabled"].as_bool().unwrap_or(true);
                        let info = crate::model::DohInfo {
                            supported: Some(true),
                            loaded: true,
                            running: d["running"].as_bool().unwrap_or(false),
                            enabled: cfg["enabled"].as_bool().unwrap_or(false),
                            listen_addr: cfg["listen_addr"].as_str().unwrap_or("").to_string(),
                            upstreams: up,
                            queries_total: st["queries_total"].as_u64().unwrap_or(0),
                            cache_hits: st["cache_hits"].as_u64().unwrap_or(0),
                            cache_misses: st["cache_misses"].as_u64().unwrap_or(0),
                            cache_entries: st["cache_entries"].as_u64().unwrap_or(0),
                            timeout_ms,
                            cache_enabled,
                            cache_list: Vec::new(),
                        };
                        update.push(Box::new(move |s: &mut Status| {
                            let old_cache = std::mem::take(&mut s.doh.cache_list);
                            s.doh = info;
                            s.doh.cache_list = old_cache;
                        }));
                    }
                }
                if feat_ts != Some(false) {
                    let (code, val) = api.get_status("/api/tailscale/status");
                    if code == 404 {
                        feat_ts = Some(false);
                        update.push(Box::new(|s: &mut Status| s.tailscale.supported = Some(false)));
                    } else if let Some(ts) = val {
                        feat_ts = Some(true);
                        let ips = ts["tailscale_ips"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
                        let login_url = ts["login_url"].as_str().unwrap_or("").to_string();
                        let info = crate::model::TailscaleInfo {
                            supported: Some(true),
                            loaded: true,
                            installed: ts["installed"].as_bool().unwrap_or(false),
                            enabled: ts["enabled"].as_bool().unwrap_or(false),
                            state: ts["state"].as_str().unwrap_or("").to_string(),
                            backend_state: ts["backend_state"].as_str().unwrap_or("").to_string(),
                            ips,
                            dns_name: ts["dns_name"].as_str().unwrap_or("").to_string(),
                            relay: ts["relay"].as_str().unwrap_or("").to_string(),
                            direct: ts["direct"].as_bool().unwrap_or(false),
                            hostname: ts["hostname"].as_str().unwrap_or("").to_string(),
                            version: ts["client_version"].as_str().unwrap_or("").to_string(),
                            login_url: login_url.clone(),
                            login_pending: false,
                        };
                        update.push(Box::new(move |s: &mut Status| {
                            let prev_url = std::mem::take(&mut s.tailscale.login_url);
                            s.tailscale = info;
                            if s.tailscale.login_url.is_empty() && s.tailscale.backend_state != "Running" {
                                s.tailscale.login_url = prev_url;
                            }
                        }));
                    }
                }
                if feat_mihomo != Some(false) {
                    let (code, val) = api.get_status("/api/mihomo/status");
                    if code == 404 {
                        feat_mihomo = Some(false);
                        update.push(Box::new(|s: &mut Status| s.mihomo.supported = Some(false)));
                    } else if let Some(mh) = val {
                        feat_mihomo = Some(true);
                        let running = mh["running"].as_bool().unwrap_or(false);
                        if running && (tick % 30 == 0 || PROXIES_REFRESH.swap(false, Ordering::Relaxed)) {
                            if let Some(pr) = api.get("/api/mihomo/proxies") {
                                let groups = parse_proxy_groups(&pr);
                                update.push(Box::new(move |s: &mut Status| s.mihomo.groups = groups));
                            }
                        }
                        if MIHOMO_LOGS_REFRESH.swap(false, Ordering::Relaxed) {
                            if let Some(lg) = api.get("/api/mihomo/logs?lines=25") {
                                let lines: Vec<String> = lg["lines"]
                                    .as_array()
                                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                                    .unwrap_or_default();
                                update.push(Box::new(move |s: &mut Status| s.mihomo.logs = lines));
                            }
                        }
                        let info = crate::model::MihomoInfo {
                            supported: Some(true),
                            loaded: true,
                            installed: mh["installed"].as_bool().unwrap_or(false),
                            running,
                            safe_mode: mh["safe_mode"].as_bool().unwrap_or(false),
                            mode: mh["effective_mode"].as_str().or_else(|| mh["requested_mode"].as_str()).unwrap_or("").to_string(),
                            version: mh["version"].as_str().unwrap_or("").to_string(),
                            uptime_secs: mh["uptime_secs"].as_u64().unwrap_or(0),
                            memory_kb: mh["memory_kb"].as_u64().unwrap_or(0),
                            dns_override: mh["network"]["dns_override"].as_bool().unwrap_or(false),
                            last_error: mh["last_error"].as_str().unwrap_or("").to_string(),
                            groups: Vec::new(),
                            logs: Vec::new(),
                        };
                        update.push(Box::new(move |s: &mut Status| {
                            let old_groups = std::mem::take(&mut s.mihomo.groups);
                            let old_logs = std::mem::take(&mut s.mihomo.logs);
                            s.mihomo = info;
                            s.mihomo.logs = old_logs;
                            if running {
                                s.mihomo.groups = old_groups;
                            }
                        }));
                    }
                }
            }
        }
        if AWAKE.load(Ordering::Relaxed) && MIHOMO_LOGS_REFRESH.swap(false, Ordering::Relaxed) {
            if let Some(lg) = api.get("/api/mihomo/logs?lines=25") {
                let lines: Vec<String> = lg["lines"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                update.push(Box::new(move |s: &mut Status| s.mihomo.logs = lines));
            }
        }
        if AWAKE.load(Ordering::Relaxed) && MMS_REFRESH.swap(false, Ordering::Relaxed) {
            if let Some(m) = api.get("/api/mms/list") {
                let list = parse_mms(&m);
                update.push(Box::new(move |s: &mut Status| {
                    s.mms = list;
                    s.mms_loaded = true;
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && (tick % 30 == 0 || CLIENTS_REFRESH.swap(false, Ordering::Relaxed)) {
            if let Some(cl) = api.get("/api/network/clients") {
                let list = parse_clients(&cl);
                update.push(Box::new(move |s: &mut Status| {
                    s.clients_list = list;
                    s.clients_loaded = true;
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && TOP_REFRESH.swap(false, Ordering::Relaxed) {
            if let Some(top) = api.get("/api/system/top") {
                let procs = parse_top_procs(&top);
                update.push(Box::new(move |s: &mut Status| s.device_sys.top_procs = procs));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && (tick % 30 == 0 || EXTRA_NET_REFRESH.swap(false, Ordering::Relaxed)) {
            if let Some(fw) = api.get("/api/router/firewall") {
                let upnp = api.get("/api/router/firewall/upnp");
                let qos = api.get("/api/router/qos");
                update.push(Box::new(move |s: &mut Status| {
                    s.router_sec.loaded = true;
                    s.router_sec.fw_enabled = fw["firewall_switch"].as_str() == Some("1") || fw["firewall_switch"].as_i64() == Some(1);
                    if let Some(u) = upnp {
                        s.router_sec.upnp_enabled = u["upnp_switch"].as_str() == Some("1") || u["enable_upnp"].as_str() == Some("1");
                    }
                    if let Some(q) = qos {
                        s.router_sec.qos_enabled = q["qos_switch"].as_str() == Some("1") || q["qos_smart_switch"].as_i64() == Some(1);
                    }
                }));
            }
            if let Some(am) = api.get("/api/router/apn/mode") {
                let profs = api.get("/api/router/apn/profiles").map(|v| parse_apn_profiles(&v)).unwrap_or_default();
                let autos = api.get("/api/router/apn/auto-profiles").map(|v| parse_apn_profiles(&v)).unwrap_or_default();
                let manual = am["apn_mode"].as_str() == Some("1") || am["apn_mode"].as_i64() == Some(1);
                update.push(Box::new(move |s: &mut Status| {
                    s.apn = crate::model::ApnState { loaded: true, manual, profiles: profs, auto_profiles: autos };
                }));
            }
            if feat_vu != Some(false) {
                let (code, val) = api.get_status("/api/modem/voice-unlock");
                if code == 404 {
                    feat_vu = Some(false);
                    update.push(Box::new(|s: &mut Status| s.voice_unlock.supported = Some(false)));
                } else if let Some(vu) = val {
                    feat_vu = Some(true);
                    let enabled = vu["enabled"].as_bool().unwrap_or(false);
                    let last_result = vu["last_result"].as_str().unwrap_or("").to_string();
                    let logs = api
                        .get("/api/modem/voice-unlock/log")
                        .and_then(|l| l.as_array().cloned())
                        .map(|arr| arr.iter().rev().take(6).map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect())
                        .unwrap_or_default();
                    update.push(Box::new(move |s: &mut Status| {
                        s.voice_unlock = crate::model::VoiceUnlockState {
                            supported: Some(true),
                            loaded: true,
                            enabled,
                            last_result,
                            logs,
                        };
                    }));
                }
            }
            if !st_servers_fetched || SPEEDTEST_SERVERS_REFRESH.swap(false, Ordering::Relaxed) {
                if let Some(srvs) = api.get("/api/speedtest/servers") {
                    st_servers_fetched = true;
                    let list = parse_speedtest_servers(&srvs);
                    update.push(Box::new(move |s: &mut Status| {
                        s.speedtest.servers = list;
                        s.speedtest.servers_loaded = true;
                        s.speedtest.servers_error.clear();
                    }));
                }
            }
            if let Some(rm) = api.get("/api/network/rmnet") {
                update.push(Box::new(move |s: &mut Status| {
                    s.net_ifaces.rmnet_up = rm["up"].as_bool().unwrap_or(false);
                    let st = &rm["statistics"];
                    s.net_ifaces.rmnet_rx_bytes = st["rx_bytes"].as_u64().or_else(|| rm["rx_bytes"].as_u64()).unwrap_or(0);
                    s.net_ifaces.rmnet_tx_bytes = st["tx_bytes"].as_u64().or_else(|| rm["tx_bytes"].as_u64()).unwrap_or(0);
                }));
            }
            if let Some(aud) = api.get("/api/call/audio/settings") {
                update.push(Box::new(move |s: &mut Status| {
                    if let Some(m) = aud["mic_mode"].as_str() {
                        s.draft.dial_mic_mode = m.to_string();
                    }
                    if let Some(v) = aud["vonr_experimental"].as_bool() {
                        s.draft.dial_vonr = v;
                    }
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && SPEEDTEST_ACTIVE.load(Ordering::Relaxed) {
            if let Some(p) = api.get("/api/speedtest/progress") {
                let phase = p["phase"].as_str().unwrap_or("idle").to_string();
                let running = matches!(phase.as_str(), "latency" | "download" | "upload");
                if !running {
                    SPEEDTEST_ACTIVE.store(false, Ordering::Relaxed);
                }
                let prog = p["progress"].as_u64().unwrap_or(0).min(100) as u8;
                let live_mbps = p["live_speed_mbps"].as_f64().unwrap_or(0.0) as f32;
                let ping_ms = p["ping_ms"].as_f64().map(|v| v as f32);
                let jitter_ms = p["jitter_ms"].as_f64().map(|v| v as f32);
                let download_mbps = p["download_mbps"].as_f64().map(|v| v as f32);
                let upload_mbps = p["upload_mbps"].as_f64().map(|v| v as f32);
                let server = p["server"].as_str().unwrap_or("").to_string();
                let error = p["error"].as_str().unwrap_or("").to_string();
                let need_ul_fallback = matches!(phase.as_str(), "complete" | "done")
                    && upload_mbps.unwrap_or(0.0) <= 0.01
                    && !SPEEDTEST_LOCAL_CANCEL.load(Ordering::Relaxed)
                    && SPEEDTEST_LOCAL_UPLOAD.compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed).is_ok();
                if need_ul_fallback {
                    let st_ref = Arc::clone(&status);
                    std::thread::spawn(move || run_upload_fallback(st_ref));
                }
                update.push(Box::new(move |s: &mut Status| {
                    s.speedtest.phase = if need_ul_fallback { "upload".into() } else { phase };
                    s.speedtest.progress = if need_ul_fallback { prog.min(62) } else { prog };
                    s.speedtest.live_mbps = live_mbps;
                    s.speedtest.ping_ms = ping_ms;
                    s.speedtest.jitter_ms = jitter_ms;
                    s.speedtest.download_mbps = download_mbps;
                    s.speedtest.upload_mbps = if need_ul_fallback { None } else { upload_mbps };
                    s.speedtest.server = server;
                    s.speedtest.error = error;
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && SIGNAL_DETECT_ACTIVE.load(Ordering::Relaxed) && tick % 2 == 0 {
            let pr = api.get("/api/cell/signal-detect/progress").and_then(|v| num(&v["progress"])).unwrap_or(0.0);
            let prog = pr.clamp(0.0, 100.0) as u8;
            let done = prog >= 100 || prog == 0;
            let results = if done {
                api.get("/api/cell/signal-detect/results").map(|v| parse_signal_detect(&v))
            } else {
                None
            };
            if done {
                SIGNAL_DETECT_ACTIVE.store(false, Ordering::Relaxed);
            }
            update.push(Box::new(move |s: &mut Status| {
                s.signal_detect.running = !done;
                s.signal_detect.progress = prog;
                if let Some(res) = results {
                    s.signal_detect.results = res;
                }
            }));
        }

        if AWAKE.load(Ordering::Relaxed) && tick % 15 == 0 {
            if let Some(diag) = api.get("/api/diag/status") {
                let variant = diag["variant"].as_str().unwrap_or("").to_string();
                let modem_fw = diag["firmware"].as_str().unwrap_or("").to_string();
                let dg_armed = diag["data_guard"]["armed"].as_bool();
                update.push(Box::new(move |s: &mut Status| {
                    s.device_sys.variant = variant;
                    s.device_sys.modem_fw = modem_fw;
                    crate::model::recompute_band_lock_custom(s);
                    if let Some(armed) = dg_armed {
                        s.data_guard_armed = armed;
                        s.modem_data_on = compute_modem_data_on(s.modem_data_enable_raw, &s.modem_conn_status, armed);
                    }
                }));
            }
        }

        if AWAKE.load(Ordering::Relaxed) && tick % 30 == 0 {
            if let Some(sys) = api.get("/api/device/system") {
                let dev = api.get("/api/device");
                update.push(Box::new(move |s: &mut Status| {
                    s.device_sys.loaded = true;
                    s.device_sys.model = sys["model"].as_str().or_else(|| sys["board_name"].as_str()).unwrap_or("ZTE U60 Pro").to_string();
                    let rel = &sys["release"];
                    s.device_sys.firmware = rel["description"].as_str().map(String::from).unwrap_or_else(|| {
                        let d = rel["distribution"].as_str().unwrap_or("");
                        let v = rel["version"].as_str().unwrap_or("");
                        format!("{d} {v}").trim().to_string()
                    });
                    s.device_sys.mem_total_kb = sys["total"].as_u64().unwrap_or(0) / 1024;
                    s.device_sys.mem_free_kb = sys["free"].as_u64().unwrap_or(0) / 1024;
                    s.device_sys.uptime_secs = sys["uptime"].as_u64().unwrap_or(0);
                    if let Some(d) = dev {
                        s.device_sys.hostname = d["hostname"].as_str().unwrap_or("").to_string();
                        s.device_sys.kernel = d["kernel"].as_str().unwrap_or("").to_string();
                        if s.device_sys.uptime_secs == 0 {
                            s.device_sys.uptime_secs = d["uptime_secs"].as_u64().unwrap_or(0);
                        }
                        if let Some(la) = d["load_avg"].as_array() {
                            s.device_sys.load_1 = la.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            s.device_sys.load_5 = la.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        }
                    }
                }));
            }
            if let Some(sim) = api.get("/api/sim/info") {
                let imei = api.get("/api/sim/imei");
                let trials = api.get("/api/sim/lock-trials");
                update.push(Box::new(move |s: &mut Status| {
                    s.sim.loaded = true;
                    s.sim.state = sim["sim_states"].as_str().unwrap_or("").to_string();
                    s.sim.modem_state = sim["modem_main_state"].as_str().unwrap_or("").to_string();
                    s.sim.operator = sim["network_provider"].as_str().or_else(|| sim["spn_name"].as_str()).unwrap_or("").to_string();
                    s.sim.iccid = sim["sim_iccid"].as_str().unwrap_or("").to_string();
                    s.sim.imsi = sim["sim_imsi"].as_str().unwrap_or("").to_string();
                    s.sim.msisdn = sim["msisdn"].as_str().unwrap_or("").to_string();
                    s.sim.pin_enabled = sim["pin_status"].as_str() == Some("1");
                    s.sim.pin_left = num(&sim["pinnumber"]).unwrap_or(-1.0) as i64;
                    s.sim.puk_left = num(&sim["puknumber"]).unwrap_or(-1.0) as i64;
                    if let Some(i) = imei {
                        s.sim.imei = i["imei"].as_str().unwrap_or("").to_string();
                    }
                    if let Some(t) = trials {
                        s.sim.lock_trials = num(&t["available_trials"]).unwrap_or(-1.0) as i64;
                    }
                }));
            }
            if let Some(lan) = api.get("/api/network/lan-status") {
                let wan = api.get("/api/network/wan");
                let wan6 = api.get("/api/network/wan6");
                update.push(Box::new(move |s: &mut Status| {
                    s.net_ifaces.loaded = true;
                    s.net_ifaces.lan_ip = lan["ipv4-address"].as_array().and_then(|a| a.first()).and_then(|x| x["address"].as_str()).unwrap_or("").to_string();
                    if let Some(w) = wan {
                        s.net_ifaces.wan_up = w["up"].as_bool().unwrap_or(false);
                        s.net_ifaces.wan_proto = w["proto"].as_str().unwrap_or("").to_string();
                        s.net_ifaces.wan_ip = w["ipv4-address"].as_array().and_then(|a| a.first()).and_then(|x| x["address"].as_str()).unwrap_or("").to_string();
                    }
                    if let Some(w6) = wan6 {
                        s.net_ifaces.wan6_up = w6["up"].as_bool().unwrap_or(false);
                        s.net_ifaces.wan6_ip = w6["ipv6-address"].as_array().and_then(|a| a.first()).and_then(|x| x["address"].as_str()).unwrap_or("").to_string();
                    }
                }));
            }
            if let Some(stc) = api.get("/api/cell/stc/status") {
                update.push(Box::new(move |s: &mut Status| {
                    s.cell_ext.stc_enabled = stc["stc_enable"].as_str() == Some("1");
                    s.cell_ext.stc_available = stc["available"].as_str() == Some("1");
                    s.cell_ext.stc_lte_wl = num(&stc["lte_whitelist_count"]).unwrap_or(0.0) as u32;
                    s.cell_ext.stc_nr_wl = num(&stc["nr_whitelist_count"]).unwrap_or(0.0) as u32;
                }));
            }
            if let Some(fb) = api.get("/api/device/fast-boot") {
                update.push(Box::new(move |s: &mut Status| {
                    s.device_sys.fast_boot = fb["fast_boot"].as_str() == Some("1");
                }));
            }
            if let Some(sl) = api.get("/api/device/auto-sleep") {
                update.push(Box::new(move |s: &mut Status| {
                    s.device_sys.auto_sleep_enabled = sl["enabled"].as_bool().unwrap_or(false);
                    s.device_sys.auto_sleep_timeout = sl["timeout"].as_str().unwrap_or("").to_string();
                }));
            }
            if let Some(ps) = api.send("POST", "/api/device/power-save", serde_json::json!({"deviceInfoList": ["power_saver_mode"]})) {
                update.push(Box::new(move |s: &mut Status| {
                    s.device_sys.power_save = ps["power_saver_mode"].as_str() == Some("1");
                }));
            }
            if feat_oos != Some(false) {
                let (code, val) = api.get_status("/api/modem/oos-policy");
                if code == 404 {
                    feat_oos = Some(false);
                    update.push(Box::new(|s: &mut Status| s.watchdog.oos_supported = Some(false)));
                } else if let Some(v) = val {
                    feat_oos = Some(true);
                    update.push(Box::new(move |s: &mut Status| {
                        s.watchdog.oos_supported = Some(true);
                        s.watchdog.oos_enabled = v["enabled"].as_bool().unwrap_or(false);
                        s.watchdog.oos_grace_min = v["grace_min"].as_u64().unwrap_or(0);
                        s.watchdog.oos_state = v["status"]["state"].as_str().unwrap_or("").to_string();
                    }));
                }
            }
            if feat_cw != Some(false) {
                let (code, val) = api.get_status("/api/modem/conn-watchdog");
                if code == 404 {
                    feat_cw = Some(false);
                    update.push(Box::new(|s: &mut Status| s.watchdog.cw_supported = Some(false)));
                } else if let Some(v) = val {
                    feat_cw = Some(true);
                    update.push(Box::new(move |s: &mut Status| {
                        s.watchdog.cw_supported = Some(true);
                        s.watchdog.cw_enabled = v["enabled"].as_bool().unwrap_or(false);
                        s.watchdog.cw_allow_reboot = v["allow_reboot"].as_bool().unwrap_or(false);
                        s.watchdog.cw_state = v["status"]["state"].as_str().unwrap_or("").to_string();
                    }));
                }
            }
            if feat_update != Some(false) {
                let (code, val) = api.get_status("/api/update/status");
                if code == 404 {
                    feat_update = Some(false);
                    update.push(Box::new(|s: &mut Status| s.update_info.supported = Some(false)));
                } else if let Some(u) = val {
                    feat_update = Some(true);
                    let info = parse_update(&u);
                    update.push(Box::new(move |s: &mut Status| s.update_info = info));
                }
            }
            if let Some(top) = api.get("/api/system/top") {
                let procs = parse_top_procs(&top);
                update.push(Box::new(move |s: &mut Status| s.device_sys.top_procs = procs));
            }
        }

        if SMS_REFRESH.swap(false, Ordering::Relaxed) {
            let body = serde_json::json!({"page": 0, "data_per_page": 300, "mem_store": 2, "tags": 10, "order_by": "order by id desc"});
            if let Some(v) = api.send("POST", "/api/sms/list", body) {
                let list = parse_sms(&v);
                update.push(Box::new(move |s: &mut Status| {
                    s.sms = list;
                    s.sms_loaded = true;
                }));
            }
        }

        // Time zone setting: once a minute, and right after a change from this screen.
        if tick % 60 == 0 {
            if let Some(t) = api.get("/api/system/time") {
                if let Some(off) = t["offset_minutes"].as_i64() {
                    agent_clock = true;
                    TZ_MIN.store(off as i32, Ordering::Relaxed);
                }
                update.push(Box::new(move |s: &mut Status| {
                    s.clock = crate::model::ClockInfo {
                        loaded: true,
                        offset_min: t["offset_minutes"].as_i64().unwrap_or(0) as i32,
                        source: t["source"].as_str().unwrap_or("").to_string(),
                        zone: t["zone"].as_str().unwrap_or("").to_string(),
                        manual: t["tz_mode"].as_str() == Some("manual"),
                        time_auto: t["time_auto"].as_bool().unwrap_or(true),
                        last_sync: t["last_sync"].as_u64().unwrap_or(0),
                        sync_error: t["last_sync_error"].as_str().unwrap_or("").to_string(),
                    };
                }));
            }
        }

        {
            let mut s = status.lock().unwrap();
            let any = !update.is_empty();
            for f in update {
                f(&mut s);
            }
            if any {
                s.live = true;
                bump_gen();
            }
        }
        tick += 1;
        std::thread::sleep(Duration::from_secs(1).saturating_sub(started.elapsed()));
    }
}

pub(crate) fn parse_proxy_groups(v: &Value) -> Vec<crate::model::ProxyGroup> {
    v["groups"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|g| {
                    let name = g["name"].as_str()?.to_string();
                    let kind = g["type"].as_str().unwrap_or("").to_string();
                    let now = g["now"].as_str().unwrap_or("").to_string();
                    let selectable = g["selectable"].as_bool().unwrap_or(false);
                    let all = g["all"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    Some(crate::model::ProxyGroup { name, kind, now, all, selectable })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn parse_clients(v: &Value) -> Vec<crate::model::ClientInfo> {
    let mut out = Vec::new();
    let leases = v["dhcp_leases"].as_array();
    if let Some(hosts) = v["hosts"].as_object() {
        for (mac, h) in hosts {
            let mac_up = mac.to_uppercase();
            let ip = h["ipaddrs"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|x| x.as_str())
                .or_else(|| h["ipv4"].as_str())
                .unwrap_or("")
                .to_string();
            let mut name = h["name"].as_str().unwrap_or("").to_string();
            let mut expires = 0u64;
            if let Some(ls) = leases {
                if let Some(l) = ls.iter().find(|l| l["macaddr"].as_str().is_some_and(|m| m.eq_ignore_ascii_case(mac))) {
                    if name.is_empty() {
                        name = l["hostname"].as_str().unwrap_or("").to_string();
                    }
                    expires = l["expires"].as_u64().unwrap_or(0);
                }
            }
            out.push(crate::model::ClientInfo { mac: mac_up, name, ip, expires });
        }
    }
    if out.is_empty() {
        if let Some(ls) = leases {
            for l in ls {
                out.push(crate::model::ClientInfo {
                    mac: l["macaddr"].as_str().unwrap_or("").to_uppercase(),
                    name: l["hostname"].as_str().unwrap_or("").to_string(),
                    ip: l["ipaddr"].as_str().unwrap_or("").to_string(),
                    expires: l["expires"].as_u64().unwrap_or(0),
                });
            }
        }
    }
    out.sort_by(|a, b| a.ip.cmp(&b.ip).then(a.mac.cmp(&b.mac)));
    out
}

pub(crate) fn parse_top_procs(v: &Value) -> Vec<crate::model::ProcInfo> {
    let mut procs: Vec<crate::model::ProcInfo> = v["processes"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    Some(crate::model::ProcInfo {
                        pid: p["pid"].as_u64()? as u32,
                        name: p["name"].as_str()?.to_string(),
                        cpu_pct: p["cpu_pct"].as_f64().unwrap_or(0.0) as f32,
                        rss_kb: p["rss_kb"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    procs.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal).then(b.rss_kb.cmp(&a.rss_kb)));
    procs.truncate(15);
    procs
}

pub(crate) fn parse_apn_profiles(v: &Value) -> Vec<crate::model::ApnProfile> {
    v["apnListArray"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    let id = p["profileId"].as_str().map(String::from).or_else(|| p["profileId"].as_i64().map(|n| n.to_string()))?;
                    let name = p["profilename"].as_str().unwrap_or("").to_string();
                    let apn = p["wanapn"].as_str().unwrap_or("").to_string();
                    if id.is_empty() || (name.is_empty() && apn.is_empty()) {
                        return None;
                    }
                    let pdp_type = num(&p["pdpType"]).unwrap_or(3.0) as u8;
                    let active = p["isEnable"].as_str() == Some("1") || p["isEnable"].as_i64() == Some(1) || p["isEnable"].as_bool() == Some(true);
                    Some(crate::model::ApnProfile { id, name, apn, pdp_type, active })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn apply_data_plan_json(s: &mut Status, p: &Value) {
    s.month_bytes = num(&p["usage"]["cycle_bytes"]).unwrap_or(0.0);
    s.today_bytes = num(&p["usage"]["today_bytes"]).unwrap_or(0.0);
    let quota = num(&p["usage"]["quota_bytes"]).unwrap_or(0.0);
    let enabled = p["plan"]["enabled"].as_bool().unwrap_or(false);
    s.plan_bytes = (enabled && quota > 0.0).then_some(quota);
    let alerts = p["plan"]["alerts"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u8)).collect())
        .unwrap_or_else(|| vec![80, 100]);
    s.data_plan = crate::model::DataPlanInfo {
        loaded: true,
        enabled,
        quota_mb: p["plan"]["quota_mb"].as_u64().unwrap_or(0),
        daily_mb: p["plan"]["daily_mb"].as_u64().unwrap_or(0),
        reset_day: p["plan"]["reset_day"].as_u64().unwrap_or(1).clamp(1, 28) as u8,
        alerts,
        days_left: p["usage"]["days_left"].as_u64().unwrap_or(0) as u32,
        percent: p["usage"]["percent"].as_f64().unwrap_or(0.0) as f32,
    };
}

fn parse_http_target(url: &str, host_hint: &str) -> Vec<(String, u16, String)> {
    let mut targets = Vec::new();
    let stripped = url
        .trim()
        .strip_prefix("https://")
        .or_else(|| url.trim().strip_prefix("http://"))
        .unwrap_or(url.trim());
    let (hp, path) = match stripped.find('/') {
        Some(i) => (&stripped[..i], if stripped[i..].is_empty() { "/speedtest/upload.php" } else { &stripped[i..] }),
        None => (stripped, "/speedtest/upload.php"),
    };
    let hp_use = if !hp.is_empty() { hp } else { host_hint.trim() };
    if let Some((h, p)) = hp_use.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            if !h.is_empty() {
                targets.push((h.to_string(), port, path.to_string()));
            }
        }
    } else if !hp_use.is_empty() {
        targets.push((hp_use.to_string(), 8080, path.to_string()));
        targets.push((hp_use.to_string(), 80, path.to_string()));
    }
    if let Some((h, p)) = host_hint.trim().rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            if !h.is_empty() && !targets.iter().any(|t| t.0 == h && t.1 == port) {
                targets.push((h.to_string(), port, "/speedtest/upload.php".to_string()));
            }
        }
    }
    targets
}

/// Direct HTTP `upload.php` fallback when `zte-agent`'s raw POST returns 0 Mbps upload.
fn run_upload_fallback(status: Arc<Mutex<Status>>) {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};

    let (servers, selected_id) = {
        let s = status.lock().unwrap();
        (s.speedtest.servers.clone(), s.speedtest.selected_server_id)
    };
    let mut ordered = Vec::new();
    if let Some(id) = selected_id {
        if let Some(srv) = servers.iter().find(|s| s.id == id) {
            ordered.push(srv);
        }
    }
    for srv in &servers {
        if Some(srv.id) != selected_id {
            ordered.push(srv);
        }
    }

    let mut chosen: Option<(std::net::SocketAddr, String, String)> = None;
    'pick: for srv in ordered {
        for (host, port, path) in parse_http_target(&srv.url, &srv.host) {
            let Ok(addrs) = (host.as_str(), port).to_socket_addrs() else { continue };
            for addr in addrs {
                if let Ok(mut sock) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
                    let _ = sock.set_read_timeout(Some(Duration::from_secs(3)));
                    let _ = sock.set_write_timeout(Some(Duration::from_secs(3)));
                    let probe = format!(
                        "POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 13\r\nConnection: close\r\n\r\ncontent0=0000"
                    );
                    if sock.write_all(probe.as_bytes()).is_ok() {
                        let mut head = [0u8; 64];
                        if let Ok(n) = sock.read(&mut head) {
                            let s = String::from_utf8_lossy(&head[..n]);
                            if s.starts_with("HTTP/1.") && (s.contains(" 200 ") || s.contains(" 204 ")) {
                                chosen = Some((addr, format!("{host}:{port}"), path));
                                break 'pick;
                            }
                        }
                    }
                }
            }
        }
    }

    let Some((addr, host_hdr, path)) = chosen else {
        SPEEDTEST_LOCAL_UPLOAD.store(false, Ordering::SeqCst);
        let mut s = status.lock().unwrap();
        s.speedtest.phase = "complete".into();
        s.speedtest.progress = 100;
        s.speedtest.live_mbps = 0.0;
        return;
    };

    const CHUNK_LEN: usize = 524_288;
    let mut payload = vec![b'0'; CHUNK_LEN];
    payload[..9].copy_from_slice(b"content0=");
    let header = format!(
        "POST {path} HTTP/1.1\r\nHost: {host_hdr}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {CHUNK_LEN}\r\nConnection: close\r\n\r\n"
    );

    let t0 = Instant::now();
    let max_dur = Duration::from_secs(6);
    let mut sent_bytes: u64 = 0;
    for _ in 0..10 {
        if SPEEDTEST_LOCAL_CANCEL.load(Ordering::Relaxed) || t0.elapsed() >= max_dur {
            break;
        }
        let Ok(mut sock) = TcpStream::connect_timeout(&addr, Duration::from_secs(3)) else { break };
        let _ = sock.set_write_timeout(Some(Duration::from_secs(5)));
        let _ = sock.set_read_timeout(Some(Duration::from_secs(3)));
        if sock.write_all(header.as_bytes()).is_err() {
            break;
        }
        let mut ok_chunk = true;
        for slice in payload.chunks(16_384) {
            if SPEEDTEST_LOCAL_CANCEL.load(Ordering::Relaxed) || t0.elapsed() >= max_dur {
                ok_chunk = false;
                break;
            }
            if sock.write_all(slice).is_err() {
                ok_chunk = false;
                break;
            }
            sent_bytes += slice.len() as u64;
            let el = t0.elapsed().as_secs_f64();
            if el > 0.15 {
                let mbps = ((sent_bytes as f64 * 8.0) / (el * 1_000_000.0)) as f32;
                let pct = (60.0 + (el / max_dur.as_secs_f64()) * 39.0).clamp(60.0, 99.0) as u8;
                let mut s = status.lock().unwrap();
                s.speedtest.phase = "upload".into();
                s.speedtest.live_mbps = (mbps * 100.0).round() / 100.0;
                s.speedtest.progress = pct;
            }
        }
        if ok_chunk {
            let mut resp = [0u8; 64];
            let _ = sock.read(&mut resp);
        }
    }

    let elapsed = t0.elapsed().as_secs_f64();
    let final_mbps = if elapsed > 0.05 && sent_bytes > 0 {
        Some((((sent_bytes as f64 * 8.0) / (elapsed * 1_000_000.0)) * 100.0).round() as f32 / 100.0)
    } else {
        None
    };
    SPEEDTEST_LOCAL_UPLOAD.store(false, Ordering::SeqCst);
    let mut s = status.lock().unwrap();
    if SPEEDTEST_LOCAL_CANCEL.swap(false, Ordering::Relaxed) {
        s.speedtest.phase = "cancelled".into();
    } else {
        s.speedtest.phase = "complete".into();
        s.speedtest.progress = 100;
        if final_mbps.is_some() {
            s.speedtest.upload_mbps = final_mbps;
        }
    }
    s.speedtest.live_mbps = 0.0;
}

pub(crate) fn parse_speedtest_servers(v: &Value) -> Vec<crate::model::SpeedtestServer> {
    v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    Some(crate::model::SpeedtestServer {
                        id: s["id"].as_u64()?,
                        sponsor: s["sponsor"].as_str().unwrap_or("").to_string(),
                        name: s["name"].as_str().unwrap_or("").to_string(),
                        country: s["country"].as_str().unwrap_or("").to_string(),
                        host: s["host"].as_str().unwrap_or("").to_string(),
                        url: s["url"].as_str().unwrap_or("").to_string(),
                    })
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn parse_signal_detect(v: &Value) -> Vec<crate::model::SignalDetectEntry> {
    let mut out: Vec<crate::model::SignalDetectEntry> = v["record_list"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|it| {
                    let pci = it["pci"].as_str().map(String::from).or_else(|| it["pci"].as_i64().map(|n| n.to_string())).unwrap_or_default();
                    let band = it["band"].as_str().unwrap_or("").to_string();
                    if pci.is_empty() && band.is_empty() {
                        return None;
                    }
                    let as_s = |k: &str| it[k].as_str().map(String::from).or_else(|| it[k].as_i64().map(|n| n.to_string())).unwrap_or_default();
                    Some(crate::model::SignalDetectEntry {
                        rat: it["type"].as_str().unwrap_or("--").to_string(),
                        band,
                        earfcn: as_s("earfcn"),
                        pci,
                        rsrp: as_s("rsrp"),
                        sinr: as_s("sinr"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| {
        let ra: i32 = a.rsrp.parse().unwrap_or(-999);
        let rb: i32 = b.rsrp.parse().unwrap_or(-999);
        rb.cmp(&ra)
    });
    out
}

/// Collects every active NR and LTE carrier from `/api/network/signal`, joining all bands
/// and summing their combined bandwidth (MHz) across both 5G NR and 4G LTE anchor/CA cells.
pub(crate) fn parse_signal_carriers(sig: &Value, net_type: &mut String) -> (Vec<crate::model::Carrier>, String, f32) {
    let lte = crate::model::lte_carriers(sig["lteca"].as_str().unwrap_or(""));
    let mut carriers = Vec::new();
    if *net_type == "5G" {
        let nr = crate::model::nr_carriers(
            sig["nr5g_action_band"].as_str().unwrap_or(""),
            num(&sig["nr5g_bandwidth"]).unwrap_or(0.0) as f32,
            num(&sig["nr5g_rsrp"]).unwrap_or(0.0) as f32,
            num(&sig["nr5g_snr"]).unwrap_or(0.0) as f32,
            sig["nrca"].as_str().unwrap_or(""),
        );
        if nr.len() > 1 {
            *net_type = "5G-A".into();
        }
        carriers = nr;
    }
    if !lte.is_empty() {
        carriers.extend(lte);
    }
    let band = crate::model::carrier_bands(&carriers);
    let bw_mhz = crate::model::carriers_bw(&carriers);
    (carriers, band, bw_mhz)
}

pub(crate) fn parse_port_forward(v: &Value) -> Vec<crate::model::PortForwardRule> {
    v["rule_list"]
        .as_array()
        .or_else(|| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    let id = r["id"].as_str().map(String::from).or_else(|| r["id"].as_i64().map(|n| n.to_string())).unwrap_or_default();
                    let name = r["name"].as_str().or_else(|| r["comment"].as_str()).unwrap_or("").to_string();
                    let protocol = r["protocol"].as_str().unwrap_or("tcp").to_string();
                    let wan_port = r["wan_port"].as_str().map(String::from).or_else(|| r["wan_port"].as_u64().map(|n| n.to_string())).unwrap_or_default();
                    let lan_ip = r["lan_ip"].as_str().unwrap_or("").to_string();
                    let lan_port = r["lan_port"].as_str().map(String::from).or_else(|| r["lan_port"].as_u64().map(|n| n.to_string())).unwrap_or_default();
                    if wan_port.is_empty() && lan_ip.is_empty() {
                        return None;
                    }
                    let enabled = r["enabled"].as_str() != Some("0") && r["enabled"].as_bool() != Some(false);
                    Some(crate::model::PortForwardRule { id, name, protocol, wan_port, lan_ip, lan_port, enabled })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn parse_mms(v: &Value) -> Vec<crate::model::MmsEntry> {
    v["messages"]
        .as_array()
        .or_else(|| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    let id = m["id"].as_u64()?;
                    let direction = m["direction"].as_str().unwrap_or("in").to_string();
                    let number = m["number"].as_str().unwrap_or("").to_string();
                    let subject = m["subject"].as_str().unwrap_or("").to_string();
                    let text = m["text"].as_str().unwrap_or("").to_string();
                    let date = m["date"].as_str().unwrap_or("").to_string();
                    let status = m["status"].as_str().unwrap_or("").to_string();
                    let parts_count = m["parts"].as_array().map(|a| a.len()).unwrap_or(0);
                    Some(crate::model::MmsEntry { id, direction, number, subject, text, date, status, parts_count })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn parse_update(u: &Value) -> crate::model::UpdateInfo {
    let latest = &u["latest"];
    let notes = latest["notes"]
        .as_str()
        .map(String::from)
        .or_else(|| {
            latest["notes"]
                .as_object()
                .and_then(|o| o.get("pl-PL").or_else(|| o.get("en-US")).or_else(|| o.values().next()))
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .unwrap_or_default();
    crate::model::UpdateInfo {
        supported: Some(true),
        loaded: true,
        channel: u["channel"].as_str().unwrap_or("").to_string(),
        version: u["version"].as_str().unwrap_or("").to_string(),
        build: u["build"].as_u64().unwrap_or(0) as u32,
        state: u["state"].as_str().unwrap_or("idle").to_string(),
        available: latest["available"].as_bool().unwrap_or(false),
        latest_version: latest["version"].as_str().unwrap_or("").to_string(),
        latest_build: latest["build"].as_u64().unwrap_or(0) as u32,
        latest_notes: notes,
        checking: false,
        error: u["error"].as_str().unwrap_or("").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_router_sms() {
        let v = serde_json::json!({"messages": [
            {"id": 83, "number": "10086", "content": "4F60597D002000F0009F00980080", "date": "26,11,11,18,29,00,+32", "tag": "1"},
            {"id": 90, "number": "+61412345678", "content": "00480069D83DDE00", "date": "26,11,12,09,05,00,+44", "tag": "2"},
            {"id": 91, "number": "x", "content": "", "date": "", "tag": "4"}
        ]});
        let list = parse_sms(&v);
        assert_eq!(list.len(), 2, "drafts are left out");
        assert_eq!(list[0].id, 90, "newest first");
        assert_eq!(list[0].text, "Hi😀");
        assert!(!list[0].incoming && !list[0].unread);
        assert_eq!(list[1].time, "11-11 18:29");
        assert!(list[1].incoming && list[1].unread);
        assert!(list[1].text.starts_with("你好"));
    }

    #[test]
    fn modem_data_on_handles_firmware_enable_zero_and_data_guard() {
        assert!(compute_modem_data_on(1, "disconnected", false));
        assert!(compute_modem_data_on(0, "ipv4_connected", false));
        assert!(compute_modem_data_on(0, "ipv4_ipv6_connected", false));
        assert!(!compute_modem_data_on(0, "ipv4_connected", true));
        assert!(!compute_modem_data_on(0, "disconnected", false));
        assert!(!compute_modem_data_on(0, "connecting", false));
    }

    #[test]
    fn parses_semicolon_operator_scan_contents() {
        let v = serde_json::json!({
            "m_netselect_contents": "2,Orange,26003,7;1,Play,26006,7;1,Plus,26001,2;3,T-Mobile.pl,26002,7;"
        });
        let ops = parse_scan_operators(&v);
        assert_eq!(ops.len(), 4);
        assert_eq!(ops[0].name, "Orange");
        assert_eq!(ops[0].mcc_mnc, "26003");
        assert_eq!(ops[0].rat, "7");
        assert_eq!(ops[0].status, "current");
        assert_eq!(ops[2].name, "Plus");
        assert_eq!(ops[2].rat, "2");
        assert_eq!(ops[2].status, "available");
        assert_eq!(ops[3].status, "forbidden");
    }

    #[test]
    fn register_result_treats_zero_as_pending_and_manual_states_as_terminal() {
        assert_eq!(parse_register_result(&serde_json::json!({"m_netselect_result": "0"})), None);
        assert_eq!(parse_register_result(&serde_json::json!({"m_netselect_result": 0})), None);
        assert_eq!(parse_register_result(&serde_json::json!({"m_netselect_result": "manual_success"})), Some(true));
        assert_eq!(parse_register_result(&serde_json::json!({"m_netselect_result": "manual_fail"})), Some(false));
    }

    #[test]
    fn roaming_detection_uses_simcard_roam_instead_of_hardcoded_mcc() {
        assert!(!is_roaming_signal(&serde_json::json!({"rmcc": 260, "simcard_roam": "Home"})));
        assert!(is_roaming_signal(&serde_json::json!({"rmcc": 260, "simcard_roam": "Roaming"})));
        assert!(!is_roaming_signal(&serde_json::json!({"rmcc": 260})));
    }

    #[test]
    fn parses_port_forward_and_mms_payloads() {
        let pf = serde_json::json!({"rule_list": [
            {"id": "1", "name": "SSH", "protocol": "tcp", "wan_port": "2222", "lan_ip": "192.168.0.10", "lan_port": "22", "enabled": "1"}
        ]});
        let rules = parse_port_forward(&pf);
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].name, "SSH");
        assert_eq!(rules[0].wan_port, "2222");
        assert!(rules[0].enabled);

        let mms = serde_json::json!({"messages": [
            {"id": 7, "direction": "in", "number": "+48123", "subject": "Foto", "text": "Hi", "date": "2026-12-15", "status": "received", "parts": [{"mime": "image/jpeg"}]}
        ]});
        let entries = parse_mms(&mms);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, 7);
        assert_eq!(entries[0].parts_count, 1);
    }

    #[test]
    fn sums_combined_5g_nsa_and_lte_carrier_bandwidth() {
        let sig = serde_json::json!({
            "nr5g_action_band": "n78",
            "nr5g_bandwidth": "100",
            "nr5g_rsrp": -90,
            "nr5g_snr": "20.0",
            "nrca": "",
            "lteca": "470,1,0,75,15;305,3,1,1725,20;74,7,2,3025,20;"
        });
        let mut net_type = "5G".to_string();
        let (carriers, band, bw) = parse_signal_carriers(&sig, &mut net_type);
        assert_eq!(net_type, "5G");
        assert_eq!(carriers.len(), 4);
        assert_eq!(band, "n78+B1+B3+B7");
        assert_eq!(bw, 155.0);
    }
}
