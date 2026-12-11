//! Device status notifications: things the owner should know about the router itself.
//!
//! Checked once a minute; each condition notifies once when it starts (after a short grace
//! period, so a blip does not buzz the phone) and once when it clears:
//!   - battery low (20 %, then 10 %) while discharging
//!   - no mobile service (no LTE/NR signal for 3 minutes: no SMS or calls can arrive)
//!   - VoLTE (IMS) not registered for 3 minutes while there is service: calls fail
//!   - Wi-Fi uplink lost in client/repeater mode for 3 minutes (traffic falls back to the SIM)
//!   - battery temperature 50 °C or more
//!   - charging finished (off by default)
//! Missed calls are reported from missed.rs through `missed_call`.
//!
//! "The router is offline" cannot come from the router: it sends a signed heartbeat with the
//! interested devices' tokens to the push gateway once a minute, and the gateway notifies them
//! when the heartbeats stop (and again when they resume).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::handlers::AppState;
use crate::push::{DeviceAlert, Kind};

const GRACE_CHECKS: u32 = 3;

#[derive(Default)]
struct Flag {
    bad_for: u32,
    alerted: bool,
}

impl Flag {
    /// Feeds one check; returns Some(true) when an alert should go out, Some(false) for "cleared".
    fn step(&mut self, bad: bool, grace: u32) -> Option<bool> {
        if bad {
            self.bad_for += 1;
            if !self.alerted && self.bad_for >= grace {
                self.alerted = true;
                return Some(true);
            }
        } else {
            self.bad_for = 0;
            if self.alerted {
                self.alerted = false;
                return Some(false);
            }
        }
        None
    }
}

fn num(v: &Value, key: &str) -> Option<f64> {
    match &v[key] {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

pub fn start(state: Arc<AppState>) {
    {
        let state = Arc::clone(&state);
        crate::missed::set_hook(Box::new(move |number: &str| {
            state.push.notify_device_key(
                Kind::Missed,
                "alert.missed.title",
                Some("alert.missed.body"),
                &[("number", number)],
                "openu60-missed",
            );
        }));
    }
    let monitor = Arc::clone(&state);
    crate::system::spawn_named("device-alerts", move || monitor_loop(monitor));
    crate::system::spawn_named("gw-heartbeat", move || heartbeat_loop(state));
}

fn monitor_loop(state: Arc<AppState>) {
    // Let the modem, IMS and the uplink settle after a (re)start before judging anything.
    std::thread::sleep(Duration::from_secs(180));
    let (mut service, mut volte, mut uplink, mut heat) = (Flag::default(), Flag::default(), Flag::default(), Flag::default());
    let mut low_level = 100u8; // lowest level already announced (20 or 10)
    let mut was_charging = false;
    let mut charged_sent = false;
    let push = &state.push;
    loop {
        // Battery.
        if let Some(b) = crate::system::read_battery() {
            let b = serde_json::to_value(b).unwrap_or(Value::Null);
            let capacity = num(&b, "capacity").unwrap_or(-1.0);
            let status = b["status"].as_str().unwrap_or("");
            let discharging = status == "Discharging";
            if discharging && capacity >= 0.0 {
                for level in [10u8, 20] {
                    if capacity <= level as f64 && level < low_level {
                        low_level = level;
                        let pct = (capacity as i64).to_string();
                        push.notify_device_key(
                            Kind::Device(DeviceAlert::Battery),
                            "alert.battery.title",
                            Some("alert.battery.body"),
                            &[("pct", &pct)],
                            "openu60-battery",
                        );
                        break;
                    }
                }
            } else if !discharging || capacity >= 30.0 {
                low_level = 100;
            }
            // Charging finished: was charging, now full or held at the charge limit.
            // While the limit holds the battery on external power the kernel
            // still says "Charging"; that is the end of the charge, not a charge.
            let held = status == "Charging" && crate::charge_policy::bypass_engaged();
            if status == "Charging" && !held {
                was_charging = true;
                charged_sent = false;
            } else if was_charging && !charged_sent && (held || status == "Full" || (status == "Not charging" && capacity >= 60.0)) {
                charged_sent = true;
                was_charging = false;
                let pct = (capacity as i64).to_string();
                push.notify_device_key(
                    Kind::Device(DeviceAlert::Charged),
                    "alert.charged.title",
                    Some("alert.charged.body"),
                    &[("pct", &pct)],
                    "openu60-charged",
                );
            } else if discharging {
                was_charging = false;
            }
            // Temperature (tenths of a degree in sysfs).
            if let Some(t) = num(&b, "temperature").map(|t| t / 10.0) {
                let bad = if heat.alerted { t >= 45.0 } else { t >= 50.0 };
                match heat.step(bad, 2) {
                    Some(true) => {
                        let temp = format!("{t:.0}");
                        push.notify_device_key(
                            Kind::Device(DeviceAlert::Temperature),
                            "alert.temp.hot.title",
                            Some("alert.temp.hot.body"),
                            &[("temp", &temp)],
                            "openu60-temp",
                        );
                    }
                    Some(false) => push.notify_device_key(
                        Kind::Device(DeviceAlert::Temperature),
                        "alert.temp.cool.title",
                        None,
                        &[],
                        "openu60-temp",
                    ),
                    None => {}
                }
            }
        }

        // Mobile service and VoLTE.
        let (_, sig) = crate::handlers::network_signal(&state);
        let sig = sig.get("data").cloned().unwrap_or(sig);
        let has_service = num(&sig, "nr5g_rsrp").map(|v| v != 0.0).unwrap_or(false)
            || num(&sig, "lte_rsrp").map(|v| v != 0.0).unwrap_or(false);
        match service.step(!has_service, GRACE_CHECKS) {
            Some(true) => push.notify_device_key(
                Kind::Device(DeviceAlert::Service),
                "alert.service.lost.title",
                Some("alert.service.lost.body"),
                &[],
                "openu60-service",
            ),
            Some(false) => push.notify_device_key(
                Kind::Device(DeviceAlert::Service),
                "alert.service.back.title",
                Some("alert.service.back.body"),
                &[],
                "openu60-service",
            ),
            None => {}
        }
        if has_service {
            let ims = crate::ims_guard::ims_registered();
            match volte.step(ims == Some(false), GRACE_CHECKS) {
                Some(true) => push.notify_device_key(
                    Kind::Device(DeviceAlert::Volte),
                    "alert.volte.lost.title",
                    Some("alert.volte.lost.body"),
                    &[],
                    "openu60-volte",
                ),
                Some(false) => push.notify_device_key(
                    Kind::Device(DeviceAlert::Volte),
                    "alert.volte.back.title",
                    Some("alert.volte.back.body"),
                    &[],
                    "openu60-volte",
                ),
                None => {}
            }
        }

        // Wi-Fi uplink (only meaningful in client/repeater mode).
        let down = crate::wifi_wan::uplink_state() == Some(false);
        match uplink.step(down, GRACE_CHECKS) {
            Some(true) => push.notify_device_key(
                Kind::Device(DeviceAlert::Uplink),
                "alert.uplink.lost.title",
                Some("alert.uplink.lost.body"),
                &[],
                "openu60-uplink",
            ),
            Some(false) => push.notify_device_key(
                Kind::Device(DeviceAlert::Uplink),
                "alert.uplink.back.title",
                None,
                &[],
                "openu60-uplink",
            ),
            None => {}
        }

        std::thread::sleep(Duration::from_secs(60));
    }
}

/// Tells the push gateway "still here" once a minute, with the devices to warn if that stops.
fn heartbeat_loop(state: Arc<AppState>) {
    let Some(base) = crate::push::gateway_url().map(|u| u.trim_end_matches('/').trim_end_matches("/v1/push").to_string()) else {
        return;
    };
    let Ok(client) = reqwest::blocking::Client::builder()
        .https_only(true)
        .no_proxy()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(15))
        .build()
    else {
        return;
    };
    std::thread::sleep(Duration::from_secs(30));
    loop {
        if let Some(tunnel) = state.tunnel.as_ref() {
            let watchers = state.push.offline_watchers();
            let body = json!({"watchers": watchers}).to_string();
            if let Err(e) = crate::watch_link::signed_post(&client, tunnel.identity(), &format!("{base}/v1/heartbeat"), &body) {
                eprintln!("[device-alerts] heartbeat: {e}");
            }
        }
        std::thread::sleep(Duration::from_secs(60));
    }
}
