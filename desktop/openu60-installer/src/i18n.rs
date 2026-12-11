//! Localization support for `openu60-installer`: English (`en-US`, default), Polski (`pl-PL`),
//! and 简体中文 (`zh-CN`). Translation tables are embedded from `locales/installer/*.json`,
//! and user choice is persisted in `<data_dir>/language.txt`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

use crate::{adb, ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub fn code(self) -> &'static str {
        match self {
            Lang::EnUs => "en-US",
            Lang::PlPl => "pl-PL",
            Lang::ZhCn => "zh-CN",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "en" | "en-us" | "en_us" | "english" => Some(Lang::EnUs),
            "2" | "pl" | "pl-pl" | "pl_pl" | "polish" | "polski" => Some(Lang::PlPl),
            "3" | "zh" | "zh-cn" | "zh_cn" | "zh-hans" | "zh_hans" | "chinese" => Some(Lang::ZhCn),
            _ => None,
        }
    }
}

struct Catalogs {
    en: HashMap<String, String>,
    pl: HashMap<String, String>,
    zh: HashMap<String, String>,
}

fn parse_table(raw: &str) -> HashMap<String, String> {
    serde_json::from_str::<HashMap<String, String>>(raw).unwrap_or_default()
}

fn catalogs() -> &'static Catalogs {
    static CATS: OnceLock<Catalogs> = OnceLock::new();
    CATS.get_or_init(|| Catalogs {
        en: parse_table(include_str!("../../../locales/installer/en-US.json")),
        pl: parse_table(include_str!("../../../locales/installer/pl-PL.json")),
        zh: parse_table(include_str!("../../../locales/installer/zh-CN.json")),
    })
}

fn state() -> &'static RwLock<Lang> {
    static LANG: OnceLock<RwLock<Lang>> = OnceLock::new();
    LANG.get_or_init(|| RwLock::new(Lang::EnUs))
}

pub fn current() -> Lang {
    *state().read().unwrap_or_else(|e| e.into_inner())
}

pub fn set_lang(lang: Lang) {
    if let Ok(mut g) = state().write() {
        *g = lang;
    }
}

fn load_from_path(path: &Path) -> Option<Lang> {
    let raw = fs::read_to_string(path).ok()?;
    Lang::parse(&raw)
}

fn save_to_path(path: &Path, lang: Lang) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir failed: {e}"))?;
    }
    fs::write(path, format!("{}\n", lang.code())).map_err(|e| format!("write failed: {e}"))
}

/// Initializes language from CLI `--lang`, `OPENU60_LANG`, or persisted `language.txt`.
/// Returns `true` if a language preference was already configured (so first-run prompt is skipped).
pub fn init(cli_lang: Option<&str>) -> bool {
    if let Some(lang) = cli_lang.and_then(Lang::parse) {
        set_lang(lang);
        let _ = save_to_path(&adb::data_dir().join("language.txt"), lang);
        return true;
    }
    if let Ok(env_v) = std::env::var("OPENU60_LANG") {
        if let Some(lang) = Lang::parse(&env_v) {
            set_lang(lang);
            return true;
        }
    }
    if let Some(lang) = load_from_path(&adb::data_dir().join("language.txt")) {
        set_lang(lang);
        return true;
    }
    set_lang(Lang::EnUs);
    false
}

pub fn prompt_first_run() {
    println!();
    println!("{}", t("lang.firstRunTitle"));
    println!("{}", t("lang.optEn"));
    println!("{}", t("lang.optPl"));
    println!("{}", t("lang.optZh"));
    loop {
        let a = ui::prompt(&t("lang.firstRunPrompt"));
        let chosen = if a.is_empty() {
            Some(Lang::EnUs)
        } else {
            Lang::parse(&a)
        };
        if let Some(lang) = chosen {
            set_lang(lang);
            let _ = save_to_path(&adb::data_dir().join("language.txt"), lang);
            ui::ok(&tr("lang.saved", &[("lang", &t("lang.name"))]));
            return;
        }
        ui::warn(&t("lang.invalid"));
    }
}

pub fn choose_in_menu() {
    println!();
    println!("{}", t("lang.optEn"));
    println!("{}", t("lang.optPl"));
    println!("{}", t("lang.optZh"));
    let a = ui::prompt(&t("lang.menuPrompt"));
    let chosen = if a.is_empty() {
        Some(Lang::EnUs)
    } else {
        Lang::parse(&a)
    };
    if let Some(lang) = chosen {
        set_lang(lang);
        let _ = save_to_path(&adb::data_dir().join("language.txt"), lang);
        ui::ok(&tr("lang.saved", &[("lang", &t("lang.name"))]));
    } else {
        ui::warn(&t("lang.invalid"));
    }
}

pub fn lookup(lang: Lang, key: &str) -> String {
    let cats = catalogs();
    let primary = match lang {
        Lang::EnUs => &cats.en,
        Lang::PlPl => &cats.pl,
        Lang::ZhCn => &cats.zh,
    };
    if let Some(v) = primary.get(key) {
        return v.clone();
    }
    if let Some(v) = cats.en.get(key) {
        return v.clone();
    }
    key.to_string()
}

pub fn t(key: &str) -> String {
    lookup(current(), key)
}

pub fn tr_for(lang: Lang, key: &str, vars: &[(&str, &str)]) -> String {
    let mut s = lookup(lang, key);
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

pub fn tr(key: &str, vars: &[(&str, &str)]) -> String {
    tr_for(current(), key, vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_english_and_switching_works() {
        assert_eq!(Lang::default(), Lang::EnUs);
        assert_eq!(Lang::default().code(), "en-US");
        assert_eq!(
            lookup(Lang::EnUs, "menu.4"),
            "  4. Install / Update OpenU60"
        );
        assert!(lookup(Lang::PlPl, "menu.4").contains("Zainstaluj"));
        assert!(lookup(Lang::ZhCn, "menu.4").contains("安装"));
    }

    #[test]
    fn polish_and_chinese_scripts_preserved() {
        assert_eq!(
            lookup(Lang::PlPl, "menu.3"),
            "  3. Wykonaj pełną kopię pamięci eMMC (~7.6 GB, ~30 min, opcjonalnie)"
        );
        assert_eq!(lookup(Lang::PlPl, "menu.0"), "  0. Wyjście");
        assert_eq!(
            lookup(Lang::PlPl, "menu.8"),
            "  8. Odblokowanie połączeń głosowych dla wersji CN (eksperymentalne)"
        );

        let all_pl: String = catalogs()
            .pl
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        for ch in ['ą', 'ć', 'ę', 'ł', 'ń', 'ó', 'ś', 'ź', 'ż'] {
            assert!(
                all_pl.contains(ch),
                "pl-PL installer catalog missing Polish diacritic '{ch}'"
            );
        }

        assert_eq!(lookup(Lang::ZhCn, "lang.name"), "简体中文");
        assert_eq!(
            lookup(Lang::ZhCn, "menu.3"),
            "  3. 完整备份整块存储（约 7.6 GB，要半小时左右，可跳过）"
        );
    }

    #[test]
    fn missing_key_falls_back_to_english_or_key() {
        assert_eq!(lookup(Lang::PlPl, "nonexistent.key"), "nonexistent.key");
    }

    #[test]
    fn all_three_catalogs_have_identical_keys() {
        let c = catalogs();
        assert_eq!(c.en.len(), c.pl.len(), "pl key count mismatch");
        assert_eq!(c.en.len(), c.zh.len(), "zh key count mismatch");
        for k in c.en.keys() {
            assert!(c.pl.contains_key(k), "pl missing key {k}");
            assert!(c.zh.contains_key(k), "zh missing key {k}");
        }
    }

    #[test]
    fn save_and_load_persists_language() {
        let dir = std::env::temp_dir().join(format!("openu60-i18n-test-{}", std::process::id()));
        let file = dir.join("language.txt");
        save_to_path(&file, Lang::PlPl).unwrap();
        assert_eq!(load_from_path(&file), Some(Lang::PlPl));
        save_to_path(&file, Lang::ZhCn).unwrap();
        assert_eq!(load_from_path(&file), Some(Lang::ZhCn));
        let _ = fs::remove_dir_all(&dir);
    }
}
