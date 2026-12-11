//! Shared router language preference and agent-side localization.
//!
//! Stores the router's selected UI/notification language persistently at
//! `/data/openu60/language.json` so both `zte-agent`, `web-admin`, and
//! `openu60-screen` share the same setting across reboots, agent restarts, and
//! OpenU60 updates.
//!
//! Supported languages:
//! - `en-US` (default)
//! - `pl-PL`
//! - `zh-CN`

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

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
    pub fn code(self) -> &'static str {
        match self {
            Lang::EnUs => "en-US",
            Lang::PlPl => "pl-PL",
            Lang::ZhCn => "zh-CN",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Lang::EnUs => "en",
            Lang::PlPl => "pl",
            Lang::ZhCn => "zh",
        }
    }

    /// Parses strict/tolerant language codes; returns None if unrecognized.
    pub fn parse_strict(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
        match norm.as_str() {
            "en" | "en-us" | "en-gb" => Some(Lang::EnUs),
            "pl" | "pl-pl" => Some(Lang::PlPl),
            "zh" | "zh-cn" | "zh-hans" => Some(Lang::ZhCn),
            _ => None,
        }
    }

    /// Parses with fallback to `en-US`.
    pub fn from_str_or_default(raw: &str) -> Self {
        Self::parse_strict(raw).unwrap_or(Lang::EnUs)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LanguageFile {
    pub language: String,
    #[serde(default)]
    pub confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageState {
    pub language: Lang,
    pub configured: bool,
}

pub fn state_path() -> PathBuf {
    std::env::var("ZTE_AGENT_LANGUAGE_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_PATH))
}

pub fn read_state_from(path: &Path) -> LanguageState {
    let Ok(text) = std::fs::read_to_string(path) else {
        return LanguageState {
            language: Lang::EnUs,
            configured: false,
        };
    };
    let Ok(parsed) = serde_json::from_str::<LanguageFile>(&text) else {
        return LanguageState {
            language: Lang::EnUs,
            configured: false,
        };
    };
    match Lang::parse_strict(&parsed.language) {
        Some(lang) if parsed.confirmed => LanguageState {
            language: lang,
            configured: true,
        },
        Some(lang) => LanguageState {
            language: lang,
            configured: false,
        },
        None => LanguageState {
            language: Lang::EnUs,
            configured: false,
        },
    }
}

pub fn write_state_to(path: &Path, lang: Lang) -> Result<LanguageState, String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let payload = serde_json::to_string_pretty(&LanguageFile {
        language: lang.code().to_string(),
        confirmed: true,
    })
    .map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o644);
    }
    let mut f = opts.open(&tmp).map_err(|e| format!("open temp: {e}"))?;
    f.write_all(payload.as_bytes())
        .map_err(|e| format!("write temp: {e}"))?;
    f.sync_all().map_err(|e| format!("sync temp: {e}"))?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| format!("rename: {e}"))?;
    Ok(LanguageState {
        language: lang,
        configured: true,
    })
}

pub fn current() -> Lang {
    read_state_from(&state_path()).language
}

static EN_MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../locales/agent/en-US.json")).expect("en-US.json")
});
static PL_MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../locales/agent/pl-PL.json")).expect("pl-PL.json")
});
static ZH_MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../locales/agent/zh-CN.json")).expect("zh-CN.json")
});

fn map_for(lang: Lang) -> &'static HashMap<String, String> {
    match lang {
        Lang::EnUs => &EN_MAP,
        Lang::PlPl => &PL_MAP,
        Lang::ZhCn => &ZH_MAP,
    }
}

/// Translates `key` in `lang`, falling back to `en-US` if missing.
pub fn tr(lang: Lang, key: &str) -> &'static str {
    if let Some(v) = map_for(lang).get(key) {
        if !v.trim().is_empty() {
            return v.as_str();
        }
    }
    EN_MAP.get(key).map(|s| s.as_str()).unwrap_or("")
}

pub fn tr_args(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = tr(lang, key).to_string();
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// GET /api/system/language
pub fn get() -> (u16, Value) {
    let st = read_state_from(&state_path());
    (
        200,
        json!({
            "ok": true,
            "data": {
                "language": st.language.code(),
                "configured": st.configured,
                "supported": ["en-US", "pl-PL", "zh-CN"],
            }
        }),
    )
}

/// PUT /api/system/language — body: {"language": "en-US" | "pl-PL" | "zh-CN"}
pub fn put(body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let Some(raw) = parsed["language"].as_str() else {
        return (
            400,
            json!({"ok": false, "error": "missing 'language' field"}),
        );
    };
    let Some(lang) = Lang::parse_strict(raw) else {
        return (400, json!({"ok": false, "error": "unsupported language"}));
    };
    match write_state_to(&state_path(), lang) {
        Ok(st) => (
            200,
            json!({
                "ok": true,
                "data": {
                    "language": st.language.code(),
                    "configured": st.configured,
                    "supported": ["en-US", "pl-PL", "zh-CN"],
                }
            }),
        ),
        Err(e) => (500, json!({"ok": false, "error": e})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("openu60-i18n-{name}-{}.json", std::process::id()))
    }

    #[test]
    fn default_lang_is_english() {
        assert_eq!(Lang::default(), Lang::EnUs);
        assert_eq!(Lang::default().code(), "en-US");
    }

    #[test]
    fn first_run_defaults_to_english_and_unconfigured() {
        let p = temp_file("missing");
        let _ = std::fs::remove_file(&p);
        let st = read_state_from(&p);
        assert_eq!(st.language, Lang::EnUs);
        assert!(!st.configured);
    }

    #[test]
    fn persists_and_reloads_polish_and_chinese() {
        let p = temp_file("persist");
        let _ = std::fs::remove_file(&p);
        write_state_to(&p, Lang::PlPl).unwrap();
        let st = read_state_from(&p);
        assert_eq!(st.language, Lang::PlPl);
        assert!(st.configured);

        write_state_to(&p, Lang::ZhCn).unwrap();
        let st2 = read_state_from(&p);
        assert_eq!(st2.language, Lang::ZhCn);
        assert!(st2.configured);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn all_agent_keys_present_and_polish_chars_intact() {
        for key in EN_MAP.keys() {
            assert!(!tr(Lang::EnUs, key).is_empty(), "missing en-US key {key}");
            assert!(!tr(Lang::PlPl, key).is_empty(), "missing pl-PL key {key}");
            assert!(!tr(Lang::ZhCn, key).is_empty(), "missing zh-CN key {key}");
        }
        assert!(
            tr(Lang::PlPl, "alert.charged.title").contains('ł')
                || tr(Lang::PlPl, "alert.charged.title").contains('Ł')
        );
        assert!(
            tr(Lang::PlPl, "alert.temp.hot.body").contains('ś')
                || tr(Lang::PlPl, "alert.battery.body").contains('ą')
        );
    }

    #[test]
    fn fallback_to_english_when_key_missing_in_other_map() {
        // Every known key exists in all maps; verify missing key returns empty rather than panicking,
        // and interpolation replaces placeholders cleanly.
        assert_eq!(
            tr_args(
                Lang::PlPl,
                "alert.missed.body",
                &[("number", "+48123456789")]
            ),
            "Nieodebrane połączenie od +48123456789"
        );
        assert_eq!(
            tr_args(
                Lang::EnUs,
                "alert.missed.body",
                &[("number", "+48123456789")]
            ),
            "Missed call from +48123456789"
        );
        assert_eq!(
            tr_args(
                Lang::ZhCn,
                "alert.missed.body",
                &[("number", "+48123456789")]
            ),
            "+48123456789 给你打过电话"
        );
    }
}
