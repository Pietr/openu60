//! Menu 8: voice calls on China-market units (experimental). Shows what the router reads,
//! turns the agent's voice-unlock switch on or off, and saves a test log to send in.
//! Everything goes through the agent on the router (zte-agent/src/voice_unlock.rs).

use serde_json::Value;

use crate::adb::Adb;
use crate::{i18n, push_helper, ui, Res};

fn api(a: &Adb, sub: &str) -> Result<Value, String> {
    push_helper(a)?;
    let o = a.helper(sub);
    let text = o.stdout.trim();
    if text.is_empty() {
        return Err(i18n::t("vu.noResp"));
    }
    let v: Value = serde_json::from_str(text).map_err(|_| {
        i18n::tr("vu.badResp", &[("text", &text.chars().take(200).collect::<String>())])
    })?;
    if v["ok"].as_bool() != Some(true) {
        let err = v["error"].as_str().unwrap_or("");
        if err.contains("not found") {
            return Err(i18n::t("vu.tooOld"));
        }
        return Err(i18n::tr("vu.err", &[("err", err)]));
    }
    Ok(v["data"].clone())
}

fn describe(v: &Value) {
    let m = &v["modem"];
    if let Some(fw) = v["firmware"].as_str().filter(|s| !s.is_empty()) {
        println!("{}", i18n::tr("vu.fw", &[("fw", fw)]));
    }
    match m["state"].as_str() {
        Some(state) if state != "error" => {
            let sms = match m["sms_only"].as_u64() {
                Some(b) => format!("{b:02x}"),
                None => i18n::t("vu.missing"),
            };
            println!("    sms_only: {sms}");
            println!("{}", i18n::tr("vu.nvHead", &[("val", m["nv5280_head"].as_str().unwrap_or("?"))]));
            match state {
                "unlocked" => ui::ok(&i18n::t("vu.unlocked")),
                "locked" => ui::warn(&i18n::t("vu.locked")),
                _ => ui::warn(&i18n::tr("vu.unknownVal", &[("detail", m["detail"].as_str().unwrap_or(""))])),
            }
        }
        _ => {
            let d = m["detail"].as_str().map(str::to_string).unwrap_or_else(|| i18n::t("vu.unknownReason"));
            ui::warn(&i18n::tr("vu.basebandFail", &[("detail", &d)]));
        }
    }
    println!(
        "{}",
        i18n::tr(
            "vu.switchState",
            &[("state", &i18n::t(if v["enabled"].as_bool() == Some(true) { "vu.on" } else { "vu.off" }))],
        )
    );
    if let Some(r) = v["last_result"].as_str().filter(|s| !s.is_empty()) {
        println!("{}", i18n::tr("vu.lastCheck", &[("res", r)]));
    }
}

fn status(a: &Adb) -> Res {
    ui::info(&i18n::t("vu.reading"));
    describe(&api(a, "vu-status")?);
    Ok(())
}

fn enable(a: &Adb) -> Res {
    let v = api(a, "vu-status")?;
    describe(&v);
    if v["modem"]["state"].as_str() != Some("locked") {
        ui::info(&i18n::t("vu.notLockedInfo"));
        if !ui::confirm(&i18n::t("vu.enableAnyway"), false) {
            return Ok(());
        }
    } else {
        println!();
        ui::warn(&i18n::t("vu.warn1"));
        ui::warn(&i18n::t("vu.warn2"));
        ui::warn(&i18n::t("vu.warn3"));
        if !ui::confirm(&i18n::t("vu.confirmEnable"), false) {
            return Ok(());
        }
    }
    api(a, "vu-on")?;
    ui::ok(&i18n::t("vu.enabledOk"));
    ui::info(&i18n::t("vu.next1"));
    ui::info(&i18n::t("vu.next2"));
    Ok(())
}

fn disable(a: &Adb) -> Res {
    api(a, "vu-off")?;
    ui::ok(&i18n::t("vu.disabledOk"));
    Ok(())
}

fn collect(a: &Adb) -> Res {
    ui::info(&i18n::t("vu.collectingLog"));
    let mut out = String::new();
    out.push_str(&i18n::tr("vu.logHeader", &[("ver", crate::VERSION)]));
    match api(a, "vu-status") {
        Ok(v) => out.push_str(&format!(
            "{}{}\n\n",
            i18n::t("vu.secStatus"),
            serde_json::to_string_pretty(&v).unwrap_or_default()
        )),
        Err(e) => out.push_str(&format!(
            "{}{}",
            i18n::t("vu.secStatus"),
            i18n::tr("vu.readFail", &[("err", &e)])
        )),
    }
    match api(a, "vu-log") {
        Ok(v) => {
            out.push_str(&format!(
                "{}{}\n\n",
                i18n::t("vu.secSettings"),
                serde_json::to_string_pretty(&v["settings"]).unwrap_or_default()
            ));
            out.push_str(&i18n::t("vu.secChecks"));
            out.push_str(v["log"].as_str().unwrap_or(""));
            out.push('\n');
        }
        Err(e) => out.push_str(&format!(
            "{}{}",
            i18n::t("vu.secChecks"),
            i18n::tr("vu.readFail", &[("err", &e)])
        )),
    }
    out.push_str(&i18n::t("vu.secLog"));
    out.push_str(&a.helper("vu-agentlog").stdout);
    let dir = crate::backup::home().join(i18n::t("diag.dirName"));
    std::fs::create_dir_all(&dir).map_err(|e| i18n::tr("diag.mkdirFail", &[("err", &e.to_string())]))?;
    let file = dir.join(format!("{}{}.txt", i18n::t("vu.logPrefix"), crate::backup::stamp()));
    std::fs::write(&file, out).map_err(|e| i18n::tr("diag.saveFail", &[("err", &e.to_string())]))?;
    ui::ok(&i18n::tr("vu.logSaved", &[("file", &file.display().to_string())]));
    ui::info(&i18n::t("vu.logPrivacy"));
    Ok(())
}

pub fn menu(a: &Adb) -> Res {
    loop {
        println!();
        println!("{}", i18n::t("vu.menuTitle"));
        println!("{}", i18n::t("vu.menu1"));
        println!("{}", i18n::t("vu.menu2"));
        println!("{}", i18n::t("vu.menu3"));
        println!("{}", i18n::t("vu.menu4"));
        println!("{}", i18n::t("vu.menu0"));
        let r = match ui::prompt(&i18n::t("menu.prompt")).as_str() {
            "1" => status(a),
            "2" => enable(a),
            "3" => disable(a),
            "4" => collect(a),
            "0" | "q" | "" => return Ok(()),
            _ => {
                ui::warn(&i18n::t("vu.menuBad"));
                continue;
            }
        };
        if let Err(e) = r {
            ui::fail(&e);
        }
    }
}
