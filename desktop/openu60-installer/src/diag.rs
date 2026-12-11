//! Menu 9: a read-only diagnostics report for "no internet" / "no calls" cases. The router
//! side (`openu60-device.sh diag`) only reads state and tries to reach the internet from the
//! router itself; nothing is changed. The report is saved on the computer to send in, and a
//! short reading of it is printed so that a photo of the window already says a lot.

use serde_json::Value;

use crate::adb::Adb;
use crate::{i18n, push_helper, ui, Res};

const END_MARK: &str = "===== end =====";

/// The text after the line that starts with `from`, up to the line that starts with `to`.
fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let Some(start) = text.find(from) else { return "" };
    let rest = &text[start + from.len()..];
    let rest = rest.split_once('\n').map(|(_, r)| r).unwrap_or("");
    match rest.find(to) {
        Some(end) => &rest[..end],
        None => rest,
    }
}

/// The first JSON object in a piece of the report.
fn json_in(part: &str) -> Option<Value> {
    let start = part.find('{')?;
    let end = part.rfind('}')?;
    serde_json::from_str(part.get(start..=end)?).ok()
}

fn text_or_number(lang: i18n::Lang, v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => i18n::lookup(lang, "diag.null"),
        other => other.to_string(),
    }
}

/// busybox ping: "2 packets transmitted, 2 packets received, 0% packet loss".
fn ping_ok(part: &str) -> Option<bool> {
    let line = part.lines().find(|l| l.contains("packets transmitted"))?;
    Some(!line.contains(" 0 packets received") && !line.contains(", 0 received"))
}

/// What the report says about the usual suspects, as lines for the terminal.
pub(crate) fn summary(text: &str) -> Vec<String> {
    summary_for(i18n::current(), text)
}

pub(crate) fn summary_for(lang: i18n::Lang, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let cid1 = json_in(between(text, "--- cid 1", "--- cid 2"));
    match &cid1 {
        Some(v) => out.push(i18n::tr_for(
            lang,
            "diag.dataFmt",
            &[
                ("enable", &text_or_number(lang, &v["enable"])),
                ("status", &text_or_number(lang, &v["connect_status"])),
                ("iface", &text_or_number(lang, &v["ipv4_dev_name"])),
            ],
        )),
        None => out.push(i18n::lookup(lang, "diag.dataMissing")),
    }
    let chain = between(text, "===== firewall", "--- filter (packet counters)");
    out.push(i18n::tr_for(
        lang,
        "diag.guardFmt",
        &[(
            "state",
            &i18n::lookup(lang, if chain.contains("DROP") { "diag.guardActive" } else { "diag.guardInactive" }),
        )],
    ));
    let reach = between(text, "===== reach the internet", "===== calls");
    let ping = ping_ok(between(reach, "--- ping 223.5.5.5", "--- ping 119.29.29.29"));
    out.push(i18n::tr_for(
        lang,
        "diag.pingFmt",
        &[(
            "state",
            &i18n::lookup(
                lang,
                match ping {
                    Some(true) => "diag.pingOk",
                    Some(false) => "diag.pingFail",
                    None => "diag.pingNone",
                },
            ),
        )],
    ));
    let web = between(reach, "--- http://www.baidu.com", "--- http by address").trim().to_string();
    let web_ok = web.starts_with("http 2") || web.starts_with("http 3");
    out.push(i18n::tr_for(
        lang,
        "diag.httpFmt",
        &[("state", &i18n::lookup(lang, if web_ok { "diag.httpOk" } else { "diag.httpFail" }))],
    ));
    let calls = json_in(between(text, "===== calls", "===== agent log"));
    let state = calls.as_ref().and_then(|v| v["data"]["modem"]["state"].as_str().map(str::to_string));
    out.push(i18n::tr_for(
        lang,
        "diag.callsFmt",
        &[(
            "state",
            &i18n::lookup(
                lang,
                match state.as_deref() {
                    Some("locked") => "diag.callsLocked",
                    Some("unlocked") => "diag.callsUnlocked",
                    Some(_) => "diag.callsUnknown",
                    None => "diag.callsNone",
                },
            ),
        )],
    ));
    out
}

pub fn collect(a: &Adb) -> Res {
    ui::info(&i18n::t("diag.collecting"));
    push_helper(a)?;
    let o = a.helper("diag");
    if o.stdout.trim().is_empty() {
        return Err(i18n::tr("diag.noOutput", &[("err", o.stderr.trim())]));
    }
    let complete = o.stdout.contains(END_MARK);
    let mut report = i18n::tr("diag.header", &[("ver", crate::VERSION)]);
    report.push_str(&o.stdout);
    if !o.stderr.trim().is_empty() {
        report.push_str("\n===== adb stderr =====\n");
        report.push_str(&o.stderr);
    }
    let dir = crate::backup::home().join(i18n::t("diag.dirName"));
    std::fs::create_dir_all(&dir).map_err(|e| i18n::tr("diag.mkdirFail", &[("err", &e.to_string())]))?;
    let file = dir.join(format!("{}{}.txt", i18n::t("diag.filePrefix"), crate::backup::stamp()));
    std::fs::write(&file, report).map_err(|e| i18n::tr("diag.saveFail", &[("err", &e.to_string())]))?;
    println!();
    for line in summary(&o.stdout) {
        println!("    {line}");
    }
    println!();
    if !complete {
        ui::warn(&i18n::t("diag.incomplete"));
    }
    ui::ok(&i18n::tr("diag.saved", &[("file", &file.display().to_string())]));
    ui::info(&i18n::t("diag.privacy"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "OpenU60 diagnostics v1\n\
===== data sessions (cid 1-4): enable, connect_status, interface =====\n\
--- cid 1\n{\n\t\"enable\": 0,\n\t\"connect_status\": \"ipv4_ipv6_connected\",\n\t\"ipv4_dev_name\": \"rmnet_data0\"\n}\n\
--- cid 2\n{\n\t\"enable\": 0,\n\t\"connect_status\": \"disconnected\"\n}\n\
===== firewall: our chain, then filter / nat / mangle rules =====\n\
Chain openu60_data_off (2 references)\n pkts bytes target prot opt in out source destination\n  12 900 DROP all -- * rmnet_data0 0.0.0.0/0 0.0.0.0/0\n\
--- filter (packet counters)\nChain FORWARD (policy DROP 0 packets, 0 bytes)\n\
===== reach the internet from the router itself =====\n\
--- ping 223.5.5.5\n2 packets transmitted, 0 packets received, 100% packet loss\n\
--- ping 119.29.29.29\n2 packets transmitted, 0 packets received, 100% packet loss\n\
--- http://www.baidu.com\nhttp 000 in 8.001s from \n--- http by address (no DNS)\nhttp 000 in 8.0s\n\
===== calls: SMS-only lock values (read only) and IMS =====\n\
{\"ok\":true,\"data\":{\"enabled\":false,\"modem\":{\"state\":\"locked\",\"sms_only\":1}}}\n\
===== agent log (this run) =====\n[data-guard] mobile data is off\n===== end =====\n";

    #[test]
    fn reads_a_blocked_router() {
        let s_zh = summary_for(i18n::Lang::ZhCn, SAMPLE);
        assert!(s_zh[0].contains("enable=0") && s_zh[0].contains("ipv4_ipv6_connected") && s_zh[0].contains("rmnet_data0"), "{}", s_zh[0]);
        assert!(s_zh[1].ends_with("正在拦截"), "{}", s_zh[1]);
        assert!(s_zh[2].ends_with("不通"), "{}", s_zh[2]);
        assert!(s_zh[3].ends_with("打不开"), "{}", s_zh[3]);
        assert!(s_zh[4].contains("锁着"), "{}", s_zh[4]);

        let s_pl = summary_for(i18n::Lang::PlPl, SAMPLE);
        assert_eq!(s_pl[1], "Ochrona danych komórkowych OpenU60: BLOKUJE (reguła zapory DROP aktywna)");
        assert_eq!(s_pl[2], "Ping routera do internetu (223.5.5.5): brak odpowiedzi");
        assert_eq!(s_pl[3], "Test HTTP routera: błąd");
        assert!(s_pl[4].contains("ZABLOKOWANE"), "{}", s_pl[4]);

        let s_en = summary_for(i18n::Lang::EnUs, SAMPLE);
        assert_eq!(s_en[1], "OpenU60 Cellular Data Guard: BLOCKING (data-off firewall drop active)");
        assert_eq!(s_en[2], "Router public ping (223.5.5.5): unreachable");
    }

    #[test]
    fn reads_a_healthy_router() {
        let ok = SAMPLE
            .replace("\"enable\": 0,\n\t\"connect_status\": \"ipv4", "\"enable\": 1,\n\t\"connect_status\": \"ipv4")
            .replace("  12 900 DROP all -- * rmnet_data0 0.0.0.0/0 0.0.0.0/0\n", "")
            .replace("--- ping 223.5.5.5\n2 packets transmitted, 0 packets received, 100%", "--- ping 223.5.5.5\n2 packets transmitted, 2 packets received, 0%")
            .replace("http 000 in 8.001s from ", "http 200 in 0.210s from 110.242.68.4")
            .replace("\"state\":\"locked\"", "\"state\":\"unlocked\"");
        let s = summary_for(i18n::Lang::EnUs, &ok);
        assert!(s[0].contains("enable=1"), "{}", s[0]);
        assert!(s[1].ends_with("not blocking"), "{}", s[1]);
        assert!(s[2].ends_with("OK"), "{}", s[2]);
        assert!(s[3].ends_with("OK"), "{}", s[3]);
        assert!(s[4].ends_with("unlocked"), "{}", s[4]);

        let s_pl = summary_for(i18n::Lang::PlPl, &ok);
        assert_eq!(s_pl[1], "Ochrona danych komórkowych OpenU60: nie blokuje");
        assert_eq!(s_pl[2], "Ping routera do internetu (223.5.5.5): OK");
        assert_eq!(s_pl[3], "Test HTTP routera: OK");
        assert_eq!(s_pl[4], "Blokada połączeń (tryb tylko SMS): odblokowane");
    }

    #[test]
    fn an_empty_report_says_so_in_polish() {
        let s = summary_for(i18n::Lang::PlPl, "nothing useful");
        assert_eq!(s[0], "Dane mobilne (firmware): brak danych");
        assert_eq!(s[1], "Ochrona danych komórkowych OpenU60: nie blokuje");
        assert_eq!(s[2], "Ping routera do internetu (223.5.5.5): brak wyniku");
        assert_eq!(s[3], "Test HTTP routera: błąd");
        assert_eq!(s[4], "Blokada połączeń (tryb tylko SMS): brak danych");
    }
}
