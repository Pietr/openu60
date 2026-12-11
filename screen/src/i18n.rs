//! Touchscreen localization (`en-US` default, `pl-PL`, `zh-CN`).
//!
//! Reads and writes `/data/openu60/language.json` (shared with `zte-agent` and `web-admin`),
//! so language selection persists across reboots and updates and stays synchronized across UIs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

pub const DEFAULT_PATH: &str = "/data/openu60/language.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    EnUs,
    PlPl,
    ZhCn,
}

impl Default for Lang {
    fn default() -> Self {
        Lang::EnUs
    }
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::EnUs, Lang::PlPl, Lang::ZhCn];

    pub fn code(self) -> &'static str {
        match self {
            Lang::EnUs => "en-US",
            Lang::PlPl => "pl-PL",
            Lang::ZhCn => "zh-CN",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::EnUs => "English",
            Lang::PlPl => "Polski",
            Lang::ZhCn => "简体中文",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Lang::EnUs => "EN",
            Lang::PlPl => "PL",
            Lang::ZhCn => "中文",
        }
    }

    pub fn parse_strict(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
        match norm.as_str() {
            "en" | "en-us" | "en-gb" => Some(Lang::EnUs),
            "pl" | "pl-pl" => Some(Lang::PlPl),
            "zh" | "zh-cn" | "zh-hans" => Some(Lang::ZhCn),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct LanguageFile {
    language: String,
    #[serde(default)]
    confirmed: bool,
}

pub fn state_path() -> PathBuf {
    std::env::var("OPENU60_LANGUAGE_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_PATH))
}

pub fn load_state_from(path: &Path) -> (Lang, bool) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (Lang::EnUs, false);
    };
    let Ok(parsed) = serde_json::from_str::<LanguageFile>(&text) else {
        return (Lang::EnUs, false);
    };
    match Lang::parse_strict(&parsed.language) {
        Some(lang) => (lang, parsed.confirmed),
        None => (Lang::EnUs, false),
    }
}

pub fn load_state() -> (Lang, bool) {
    load_state_from(&state_path())
}

pub fn save_to(path: &Path, lang: Lang) {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(&LanguageFile {
        language: lang.code().to_string(),
        confirmed: true,
    })
    .unwrap_or_default();
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o644);
    }
    if let Ok(mut f) = opts.open(&tmp) {
        if f.write_all(body.as_bytes()).is_ok() {
            let _ = f.sync_all();
            drop(f);
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

pub fn save(lang: Lang) {
    save_to(&state_path(), lang);
}

static EN_MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../locales/screen/en-US.json"))
        .expect("screen en-US.json")
});
static PL_MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../locales/screen/pl-PL.json"))
        .expect("screen pl-PL.json")
});
static ZH_MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../locales/screen/zh-CN.json"))
        .expect("screen zh-CN.json")
});

fn map_for(lang: Lang) -> &'static HashMap<String, String> {
    match lang {
        Lang::EnUs => &EN_MAP,
        Lang::PlPl => &PL_MAP,
        Lang::ZhCn => &ZH_MAP,
    }
}

fn lookup_with_fallback<'a>(
    primary: &'a HashMap<String, String>,
    fallback: &'a HashMap<String, String>,
    key: &str,
) -> &'a str {
    if let Some(v) = primary.get(key) {
        if !v.trim().is_empty() {
            return v.as_str();
        }
    }
    fallback.get(key).map(|s| s.as_str()).unwrap_or("")
}

pub fn tr(lang: Lang, key: &str) -> &'static str {
    lookup_with_fallback(map_for(lang), &EN_MAP, key)
}

pub fn tr_args(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = tr(lang, key).to_string();
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_defaults_to_english_and_unconfirmed() {
        let p = std::env::temp_dir().join(format!(
            "openu60-screen-lang-missing-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&p);
        assert_eq!(load_state_from(&p), (Lang::EnUs, false));
    }

    #[test]
    fn saves_and_reloads_language_state() {
        let p = std::env::temp_dir().join(format!(
            "openu60-screen-lang-save-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&p);
        save_to(&p, Lang::PlPl);
        assert_eq!(load_state_from(&p), (Lang::PlPl, true));
        save_to(&p, Lang::ZhCn);
        assert_eq!(load_state_from(&p), (Lang::ZhCn, true));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn default_lang_is_english() {
        assert_eq!(Lang::default(), Lang::EnUs);
        assert_eq!(Lang::default().code(), "en-US");
        assert_eq!(Lang::default().native_name(), "English");
        assert_eq!(crate::model::Status::default().lang, Lang::EnUs);
    }

    #[test]
    fn polish_translations_and_diacritics_work() {
        assert_eq!(tr(Lang::PlPl, "settings.language"), "Język");
        assert_eq!(tr(Lang::PlPl, "lang.setup.title"), "Wybierz język");
        assert_eq!(tr(Lang::PlPl, "lang.setup.confirm"), "Zatwierdź");
        assert_eq!(tr(Lang::PlPl, "power.reboot"), "Uruchom ponownie");
        assert_eq!(tr(Lang::PlPl, "sms.title"), "Wiadomości");
        assert_eq!(tr(Lang::PlPl, "charge.title"), "Ładowanie");
        assert_eq!(tr(Lang::PlPl, "pair.title"), "Połączenie i parowanie");
        assert_eq!(tr(Lang::PlPl, "time.src_network"), "Sieć komórkowa");
        assert_ne!(
            tr(Lang::PlPl, "power.reboot"),
            tr(Lang::EnUs, "power.reboot")
        );

        assert!(tr(Lang::PlPl, "common.connecting").contains('ą'));
        assert!(tr(Lang::PlPl, "time.src_network").contains('ć'));
        assert!(tr(Lang::PlPl, "settings.language").contains('ę'));
        assert!(tr(Lang::PlPl, "power.shutdown").contains('ł'));
        assert!(tr(Lang::PlPl, "pair.title").contains('ń'));
        assert!(tr(Lang::PlPl, "exit.stock").contains('ó'));
        assert!(tr(Lang::PlPl, "sms.title").contains('ś'));
        assert!(tr(Lang::PlPl, "lang.setup.confirm").contains('ź'));
    }

    #[test]
    fn chinese_translations_work() {
        assert_eq!(tr(Lang::ZhCn, "settings.language"), "语言");
        assert_eq!(tr(Lang::ZhCn, "power.reboot"), "重启");
        assert_eq!(tr(Lang::ZhCn, "sms.title"), "短信");
        assert_eq!(tr(Lang::ZhCn, "charge.title"), "充电");
        assert_eq!(tr(Lang::ZhCn, "network.unit_devices"), "台");
        assert_eq!(tr(Lang::ZhCn, "adblock.unit_times"), "次");
    }

    #[test]
    fn missing_or_empty_key_falls_back_to_english() {
        let mut partial = HashMap::new();
        partial.insert("settings.language".to_string(), "Język".to_string());
        partial.insert("power.reboot".to_string(), "   ".to_string());

        assert_eq!(
            lookup_with_fallback(&partial, &EN_MAP, "settings.language"),
            "Język"
        );
        assert_eq!(
            lookup_with_fallback(&partial, &EN_MAP, "power.reboot"),
            "Reboot"
        );
        assert_eq!(
            lookup_with_fallback(&partial, &EN_MAP, "common.back"),
            tr(Lang::EnUs, "common.back")
        );
        assert_eq!(
            lookup_with_fallback(&partial, &EN_MAP, "missing.unknown.key"),
            ""
        );
    }

    #[test]
    fn screen_bundles_have_no_missing_keys() {
        let optional_empty = ["adblock.unit_times", "network.unit_devices"];
        for key in EN_MAP.keys() {
            assert!(PL_MAP.contains_key(key), "pl-PL missing key {key}");
            assert!(ZH_MAP.contains_key(key), "zh-CN missing key {key}");
            if !optional_empty.contains(&key.as_str()) {
                assert!(!tr(Lang::EnUs, key).is_empty(), "en-US empty {key}");
                assert!(!tr(Lang::PlPl, key).is_empty(), "pl-PL empty {key}");
                assert!(!tr(Lang::ZhCn, key).is_empty(), "zh-CN empty {key}");
            }
        }
    }
}
