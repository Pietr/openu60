//! OpenU60 router installer: the command-line counterpart of the Mac app "U60 刷机助手",
//! for Windows (and macOS / Linux). One file: the router payload is embedded at build time.
//!
//!   openu60-installer                 menu (what a double-click opens)
//!   openu60-installer enable-adb [gateway]
//!   openu60-installer status
//!   openu60-installer backup [dir]    configuration backup
//!   openu60-installer backup-full [dir]
//!   openu60-installer install [--new-password]
//!   openu60-installer uninstall
//!   openu60-installer usb-normal [gateway]   leave debug mode (USB network sharing works again)
//!   openu60-installer diag            read-only diagnostics report (no internet / no calls)

mod adb;
mod backup;
mod diag;
mod i18n;
mod ui;
mod voice_test;
mod web;

use adb::Adb;
use std::collections::HashMap;
use std::time::{Duration, Instant};

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

pub const DEVICE_HELPER: &str = "/data/local/tmp/openu60-device.sh";
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) type Res = Result<(), String>;

fn parse_args() -> (Option<String>, Vec<String>) {
    let mut cli_lang = None;
    let mut rest = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        if arg == "--lang" {
            if let Some(v) = it.next() {
                cli_lang = Some(v);
            }
        } else if let Some(v) = arg.strip_prefix("--lang=") {
            cli_lang = Some(v.to_string());
        } else {
            rest.push(arg);
        }
    }
    (cli_lang, rest)
}

fn main() {
    let (cli_lang, args) = parse_args();
    let configured = i18n::init(cli_lang.as_deref());
    if args.is_empty() && !configured {
        i18n::prompt_first_run();
    }
    println!("{}", i18n::tr("lang.banner", &[("ver", VERSION)]));
    if args.is_empty() {
        menu();
        return;
    }
    let r = match args[0].as_str() {
        "enable-adb" => enable_adb(args.get(1).map(String::as_str)),
        "status" => with_adb(|a| status(&a)),
        "backup" => with_adb(|a| backup::config(&a, args.get(1).map(String::as_str))),
        "backup-full" => with_adb(|a| backup::full(&a, args.get(1).map(String::as_str))),
        "install" => with_adb(|a| install(&a, args.iter().any(|x| x == "--new-password"), false)),
        "uninstall" => with_adb(|a| uninstall(&a, false)),
        "usb-normal" => usb_normal(args.get(1).map(String::as_str)),
        "diag" => with_adb(|a| diag::collect(&a)),
        "-h" | "--help" | "help" => {
            println!("{}", i18n::t("cli.usage"));
            Ok(())
        }
        other => Err(i18n::tr("cli.unknownCmd", &[("cmd", other)])),
    };
    if let Err(e) = r {
        ui::fail(&e);
        std::process::exit(1);
    }
}

fn menu() {
    loop {
        println!();
        println!("{}", i18n::t("menu.intro"));
        println!("{}", i18n::t("menu.1"));
        println!("{}", i18n::t("menu.2"));
        println!("{}", i18n::t("menu.3"));
        println!("{}", i18n::t("menu.4"));
        println!("{}", i18n::t("menu.5"));
        println!("{}", i18n::t("menu.6"));
        println!("{}", i18n::t("menu.7"));
        println!("{}", i18n::t("menu.8"));
        println!("{}", i18n::t("menu.9"));
        println!("{}", i18n::tr("menu.L", &[("lang", &i18n::t("lang.name"))]));
        println!("{}", i18n::t("menu.0"));
        let choice = ui::prompt(&i18n::t("menu.prompt"));
        let r = match choice.as_str() {
            "1" => enable_adb(None),
            "2" => with_adb(|a| backup::config(&a, None)),
            "3" => with_adb(|a| backup::full(&a, None)),
            "4" => with_adb(|a| install(&a, false, true)),
            "5" => with_adb(|a| status(&a)),
            "6" => with_adb(|a| uninstall(&a, true)),
            "7" => usb_normal(None),
            "8" => with_adb(|a| voice_test::menu(&a)),
            "9" => with_adb(|a| diag::collect(&a)),
            "l" | "L" => {
                i18n::choose_in_menu();
                continue;
            }
            "0" | "q" | "" => return,
            _ => {
                ui::warn(&i18n::t("menu.badChoice"));
                continue;
            }
        };
        if let Err(e) = r {
            ui::fail(&e);
        }
        ui::prompt(&i18n::t("menu.pause"));
    }
}

/// Finds adb (offering to download Google's), then checks a router is attached.
fn get_adb() -> Result<Adb, String> {
    if let Some(a) = adb::find() {
        return Ok(a);
    }
    ui::warn(&i18n::t("adb.missingWarn"));
    if !ui::confirm(&i18n::t("adb.downloadConfirm"), true) {
        return Err(i18n::t("adb.missingErr"));
    }
    adb::download()
}

/// Prints what adb itself sees, so a failed detection says why instead of only "not connected".
fn show_adb_state(a: &Adb) {
    let raw = a.run(&["devices", "-l"]);
    ui::warn(&i18n::tr("adb.rawTitle", &[("adb", &a.path.display().to_string())]));
    let lines: Vec<&str> = raw.stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() <= 1 {
        ui::info(&i18n::t("adb.rawEmpty"));
    } else {
        for l in lines.iter().skip(1) {
            println!("      {l}");
        }
        ui::info(&i18n::t("adb.rawHint"));
    }
    let err = raw.stderr.trim();
    if !err.is_empty() {
        println!("      {err}");
    }
}

fn with_adb<F: FnOnce(Adb) -> Res>(f: F) -> Res {
    let a = get_adb()?;
    let mut devices = a.devices();
    if devices.is_empty() {
        // A modem that left USB debug mode can still answer adb over the LAN.
        for gw in ["192.168.0.1", "192.168.1.1"] {
            let target = format!("{gw}:5555");
            let o = a.run(&["connect", &target]);
            let said = format!("{}{}", o.stdout, o.stderr).to_lowercase();
            if said.contains("connected to") && !said.contains("failed") && !said.contains("cannot") {
                ui::ok(&i18n::tr("adb.netConnected", &[("target", &target)]));
                break;
            }
        }
        devices = a.devices();
    }
    if devices.is_empty() {
        show_adb_state(&a);
        return Err(i18n::t("adb.notConnected"));
    }
    if devices.len() > 1 {
        show_adb_state(&a);
        return Err(i18n::t("adb.multiDevices"));
    }
    f(a)
}

pub(crate) fn push_helper(a: &Adb) -> Res {
    a.push_bytes(DEVICE_SCRIPT, DEVICE_HELPER)?;
    let _ = a.shell(&format!("chmod 700 {DEVICE_HELPER}"));
    Ok(())
}

/// A key is blank when the helper did not produce it, or produced "?".
fn blank(map: &HashMap<String, String>, k: &str) -> bool {
    map.get(k).map_or(true, |v| v.is_empty() || v == "?")
}

fn device_status(a: &Adb) -> Result<HashMap<String, String>, String> {
    push_helper(a)?;
    let o = a.helper("status");
    if !o.ok && o.stdout.is_empty() {
        return Err(i18n::tr("adb.statusReadFail", &[("err", o.stderr.trim())]));
    }
    let mut map: HashMap<String, String> = o.stdout
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    // Stock or older firmware may not answer the helper; read the UCI keys directly instead.
    for (key, uci) in [
        ("model", "zwrt_common_info.common_config.hardware_version"),
        ("firmware", "zwrt_common_info.common_config.integrate_version"),
    ] {
        if blank(&map, key) {
            let v = a.shell(&format!("uci -q get {uci}")).stdout.trim().to_string();
            if !v.is_empty() {
                map.insert(key.to_string(), v);
            }
        }
    }
    Ok(map)
}

fn enable_adb(gateway: Option<&str>) -> Res {
    let a = get_adb()?;
    if a.connected() {
        ui::ok(&i18n::t("enableAdb.already"));
        return Ok(());
    }
    println!("{}", i18n::t("enableAdb.intro1"));
    println!("{}", i18n::t("enableAdb.intro2"));
    let gw = match gateway {
        Some(g) => g.to_string(),
        None => ui::prompt_default(&i18n::t("enableAdb.gwPrompt"), "192.168.0.1"),
    };
    let pw = ui::secret(&i18n::t("enableAdb.pwPrompt"));
    if pw.is_empty() {
        return Err(i18n::t("enableAdb.noPw"));
    }
    web::enable_debug_mode(&gw, &pw)?;
    drop(pw);
    ui::ok(&i18n::t("enableAdb.waiting"));
    let _ = a.run(&["kill-server"]);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        if a.connected() {
            ui::ok(&i18n::t("enableAdb.connected"));
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    driver_help();
    Err(i18n::t("enableAdb.timeout"))
}

/// On Windows the router's ADB interface (USB\VID_19D2&PID_1404&MI_06) has no driver out of
/// the box: its descriptors do not ask for WinUSB, so Windows leaves it as an unknown device.
fn driver_help() {
    if !cfg!(windows) {
        ui::warn(&i18n::t("drv.replugMacLinux"));
        return;
    }
    let ps = "Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -like 'USB\\VID_19D2&PID_1404*' } | \
              ForEach-Object { $_.Status + '|' + $_.InstanceId + '|' + $_.FriendlyName }";
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let lines: Vec<&str> = out.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        ui::warn(&i18n::t("drv.winNoUsb"));
        return;
    }
    let adb_iface = lines.iter().find(|l| l.contains("MI_06"));
    if adb_iface.is_some_and(|l| l.starts_with("OK|")) {
        ui::warn(&i18n::t("drv.winReplug"));
        return;
    }
    let name = adb_iface.and_then(|l| l.split('|').nth(2)).filter(|n| !n.trim().is_empty()).unwrap_or("ADB Interface");
    ui::warn(&i18n::t("drv.winMissing"));
    // This 32-bit program sees "x86" in PROCESSOR_ARCHITECTURE; the real CPU is in ...W6432.
    let arm = ["PROCESSOR_ARCHITEW6432", "PROCESSOR_ARCHITECTURE"]
        .iter()
        .any(|k| std::env::var(k).is_ok_and(|v| v.eq_ignore_ascii_case("ARM64")));
    if arm {
        ui::warn(&i18n::t("drv.winArm1"));
        ui::warn(&i18n::t("drv.winArm2"));
    }
    if !ui::confirm(&i18n::t("drv.winDownload"), true) {
        return;
    }
    let inf = match adb::fetch_zip("https://dl.google.com/android/repository/usb_driver_r13-windows.zip", &i18n::t("drv.winDriverWhat")) {
        Ok(dir) => dir.join("usb_driver").join("android_winusb.inf"),
        Err(e) => {
            ui::warn(&e);
            return;
        }
    };
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", "devmgmt.msc"]).spawn();
    ui::info(&i18n::t("drv.winStep0"));
    ui::info(&i18n::tr("drv.winStep1", &[("name", name)]));
    ui::info(&i18n::t("drv.winStep2"));
    ui::info(&i18n::t("drv.winStep3"));
    ui::info(&format!("   {}", inf.display()));
    ui::info(&i18n::t("drv.winStep4"));
    ui::info(&i18n::t("drv.winStep5"));
}

fn status(a: &Adb) -> Res {
    let s = device_status(a)?;
    let g = |k: &str| s.get(k).map(String::as_str).unwrap_or("?");
    println!();
    ui::info(&i18n::tr("status.modelFw", &[("model", g("model")), ("fw", g("firmware"))]));
    ui::info(&i18n::tr(
        "status.agent",
        &[
            ("installed", &i18n::t(if g("agent") == "installed" { "status.installed" } else { "status.absent" })),
            ("running", &i18n::t(if g("agent_running") == "yes" { "status.running" } else { "status.stopped" })),
        ],
    ));
    if g("agent") == "installed" {
        ui::info(&i18n::tr("status.agentPath", &[("path", g("agent_path"))]));
    }
    ui::info(&i18n::tr(
        "status.screenScript",
        &[("screen", &i18n::t(if g("screen") == "installed" { "status.installed" } else { "status.absent" })),
          ("script", &i18n::t(if g("start_script") == "yes" { "status.yes" } else { "status.no" }))],
    ));
    ui::info(&i18n::tr(
        "status.bootFota",
        &[
            ("boot", &i18n::t(if g("boot_hook") == "yes" { "status.yes" } else { "status.no" })),
            ("fota", &i18n::t(if g("fota") == "on" { "status.fotaOn" } else { "status.fotaOff" })),
        ],
    ));
    Ok(())
}

fn new_password() -> String {
    let chars: Vec<char> = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789".chars().collect();
    let mut buf = [0u8; 20];
    getrandom::getrandom(&mut buf).expect("random");
    buf.iter().map(|b| chars[*b as usize % chars.len()]).collect()
}

fn start_script(password: &str) -> String {
    let safe = password.replace('\'', "'\\''");
    format!(
        "#!/bin/sh\n# Starts the zte-agent supervisor detached from whatever shell launched it (adb, rc.local).\n\
         export ZTE_AGENT_PASSWORD='{safe}'\n\
         [ -f /data/zte-agent-apns.json ] && export ZTE_AGENT_LIVE_ACTIVITY_CONFIG=/data/zte-agent-apns.json\n\
         cd /data\nstart-stop-daemon -S -b -x /data/local/tmp/zte-agent-run.sh\n"
    )
}

fn install(a: &Adb, force_new: bool, interactive: bool) -> Res {
    const TOTAL: usize = 6;
    ui::step(1, TOTAL, &i18n::t("install.step1"));
    let s = device_status(a)?;
    let g = |k: &str| s.get(k).cloned().unwrap_or_default();
    if g("arch") != "aarch64" {
        return Err(i18n::tr("install.badArch", &[("arch", &g("arch"))]));
    }
    ui::info(&i18n::tr("install.hw", &[("model", &g("model"))]));
    if g("free_kb").parse::<u64>().unwrap_or(0) < 40_000 {
        return Err(i18n::t("install.noSpace"));
    }
    let existing = if g("password") == "set" { a.helper("password").stdout.trim().to_string() } else { String::new() };
    let keep = !existing.is_empty()
        && !force_new
        && (!interactive || ui::confirm(&i18n::t("install.keepPwConfirm"), true));
    let password = if keep { existing } else { new_password() };
    if keep {
        ui::info(&i18n::t("install.keepPwInfo"));
    }

    ui::step(2, TOTAL, &i18n::t("install.step2"));
    a.helper("disable-cloud");
    ui::ok(&i18n::t("install.step2Done"));

    ui::step(3, TOTAL, &i18n::t("install.step3"));
    a.helper("stop-agent");

    ui::step(4, TOTAL, &i18n::t("install.step4"));
    let _ = a.shell("rm -rf /data/local/tmp/openu60-new; mkdir -p /data/local/tmp/openu60-new");
    for (name, data) in PAYLOAD {
        ui::info(&format!("{name} ({} KB)", data.len() / 1024));
        a.push_bytes(data, &format!("/data/local/tmp/openu60-new/{name}"))?;
    }
    if !keep {
        a.push_bytes(start_script(&password).as_bytes(), "/data/local/tmp/openu60-new/start_zte_agent.sh")?;
    }
    let o = a.helper("place-files");
    if !o.stdout.contains("ok") {
        return Err(i18n::tr("install.placeFail", &[("out", o.stdout.trim()), ("err", o.stderr.trim())]));
    }
    if o.stdout.contains("screen=installed") {
        ui::ok(&i18n::t("install.screenOk"));
    }

    ui::step(5, TOTAL, &i18n::t("install.step5"));
    if !a.helper("boot-hooks").stdout.contains("ok") {
        return Err(i18n::t("install.bootFail"));
    }
    ui::ok(&i18n::t("install.bootOk"));

    ui::step(6, TOTAL, &i18n::t("install.step6"));
    a.helper("start");
    let _ = a.run(&["forward", "tcp:19091", "tcp:9090"]);
    let start = Instant::now();
    let mut info = None;
    while start.elapsed() < Duration::from_secs(45) {
        if let Ok(v) = web::agent_login(19091, &password) {
            info = Some(v);
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    let _ = a.run(&["forward", "--remove", "tcp:19091"]);
    let Some(info) = info else {
        println!("{}", a.helper("log").stdout);
        return Err(i18n::t("install.noResp"));
    };
    if let Some(id) = web::find_str(&info, "device_id") {
        ui::info(&i18n::tr("install.devId", &[("id", &id)]));
    }
    ui::ok(&i18n::t("install.done"));
    println!();
    if keep {
        println!("{}", i18n::t("install.keepNext"));
    } else {
        println!("============================================================");
        println!("{}", i18n::tr("install.newPwLine", &[("pw", &password)]));
        println!("============================================================");
        println!("{}", i18n::t("install.newPwWarn1"));
        println!("{}", i18n::t("install.newPwWarn2"));
    }
    if interactive {
        println!();
        ui::info(&i18n::t("install.usbWarn"));
        if ui::confirm(&i18n::t("install.usbAsk"), true) {
            usb_normal_adb(a)?;
        }
    }
    Ok(())
}

/// Leaves debug mode: back to the firmware's normal USB mode, where USB network sharing
/// (computers, iPhone USB tethering) works. Debug mode is the factory composition (stored as
/// "factory").
fn usb_normal(gateway: Option<&str>) -> Res {
    if let Some(a) = adb::find().filter(|a| a.connected() && a.devices().len() == 1) {
        return usb_normal_adb(&a);
    }
    println!("{}", i18n::t("usb.fallback"));
    println!("{}", i18n::t("usb.fallbackReq"));
    let gw = match gateway {
        Some(g) => g.to_string(),
        None => ui::prompt_default(&i18n::t("enableAdb.gwPrompt"), "192.168.0.1"),
    };
    let pw = ui::secret(&i18n::t("enableAdb.pwPrompt"));
    if pw.is_empty() {
        return Err(i18n::t("enableAdb.noPw"));
    }
    web::set_usb_mode(&gw, &pw, "user")?;
    drop(pw);
    ui::ok(&i18n::t("usb.normalOk"));
    ui::warn(&i18n::t("usb.oldWarn1"));
    ui::warn(&i18n::t("usb.oldWarn2"));
    Ok(())
}

fn usb_normal_adb(a: &Adb) -> Res {
    push_helper(a)?;
    if !a.helper("usb-normal").stdout.contains("ok") {
        return Err(i18n::t("usb.fail"));
    }
    ui::ok(&i18n::t("usb.adbOk"));
    ui::info(&i18n::t("usb.adbInfo"));
    Ok(())
}

fn uninstall(a: &Adb, interactive: bool) -> Res {
    if interactive && !ui::confirm(&i18n::t("uninstall.confirm"), false) {
        return Ok(());
    }
    push_helper(a)?;
    ui::step(1, 1, &i18n::t("uninstall.step"));
    if !a.helper("uninstall").stdout.contains("ok") {
        return Err(i18n::t("uninstall.fail"));
    }
    ui::ok(&i18n::t("uninstall.ok"));
    Ok(())
}
