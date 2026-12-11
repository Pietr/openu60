//! Runs what a tap asked for against zte-agent, off the UI thread, then asks the data
//! thread to refresh at once and shows the outcome as a toast.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::{json, Value};

use crate::data::{Api, REFRESH};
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

fn toast(status: &Arc<Mutex<Status>>, text: impl Into<String>) {
    status.lock().unwrap().toast = Some((text.into(), Instant::now()));
}

fn result(v: Option<Value>, ok: &str, fail: &str) -> String {
    match v {
        Some(_) => ok.to_string(),
        None => fail.to_string(),
    }
}

pub fn run(action: Action, status: Arc<Mutex<Status>>) {
    std::thread::spawn(move || {
        let mut api = Api::new();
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
            Action::AdblockUpdate => result(api.send("POST", "/api/adblock/update", json!({})), tr(lang, "toast.adblock.updating"), tr(lang, "toast.adblock.update_fail")),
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
            _ => String::new(),
        };
        if !msg.is_empty() {
            toast(&status, msg);
        }
        REFRESH.store(true, Ordering::SeqCst);
    });
}
