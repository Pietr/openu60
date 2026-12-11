//! Online update of the router software (agent, touchscreen program, device scripts).
//!
//! A release publishes `manifest.json` and `manifest.json.sig` (Ed25519 over the exact bytes)
//! next to the files. The agent only trusts a manifest signed with the key below, only writes
//! the five files it knows, and checks every file's SHA-256 before anything is replaced.
//!
//! Applying: download into /data/openu60/update/staging, keep the current files in
//! .../previous, move the new ones in, then exit so the supervisor (zte-agent-run.sh) starts
//! the new agent. A detached watchdog restores the previous files if the new agent has not
//! confirmed itself after two minutes (it confirms after 60 s of uptime), so a bad release
//! cannot leave the router without an agent.
//!
//! Sources: every release is on GitHub, and a build may also name mirrors that carry the same
//! files (OPENU60_UPDATE_MIRRORS, comma-separated https base URLs) for places where GitHub is
//! slow or blocked. A check asks all of them at once and takes the newest correctly signed
//! manifest; files are then fetched from whichever sources answered, quickest first. A mirror
//! needs no trust: it can only serve the signed manifest and files with the listed SHA-256.
//!
//! Builds say which release line they follow at compile time: OPENU60_CHANNEL ("public" or
//! "relay"; anything else, e.g. a developer's own build, never updates itself) and
//! OPENU60_BUILD (a number that only grows).
//!
//! GET /api/update/status, POST /api/update/check, POST /api/update/apply.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Where upstream releases are published (used only for `public` / `relay` channels).
const GITHUB_BASE: &str = "https://github.com/Yakultt-t/openu60/releases/download/router-update";
/// Fork repository for OpenU60 International (`intl` channel).
pub const FORK_REPO: &str = match option_env!("OPENU60_FORK_REPO") {
    Some(r) => r,
    None => "Pietr/openu60",
};
/// Optional Ed25519 public key (hex) for fork manifests (`OPENU60_FORK_PUBLIC_KEY`).
const FORK_PUBLIC_KEY_HEX: Option<&str> = option_env!("OPENU60_FORK_PUBLIC_KEY");
/// A test build is pointed at one server (plain http allowed) and uses nothing else.
const TEST_URL: Option<&str> = option_env!("OPENU60_UPDATE_URL");

/// Base URLs to look for releases at: the build's mirrors first, GitHub last.
pub fn sources() -> Vec<String> {
    sources_from(TEST_URL, option_env!("OPENU60_UPDATE_MIRRORS"))
}

fn sources_from(test_url: Option<&str>, mirrors: Option<&str>) -> Vec<String> {
    if let Some(u) = test_url {
        return vec![u.trim_end_matches("/manifest.json").trim_end_matches('/').to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    for m in mirrors.unwrap_or("").split(',').map(|m| m.trim().trim_end_matches('/')) {
        if m.starts_with("https://") && m.len() > "https://".len() && !out.iter().any(|o| o == m) {
            out.push(m.to_string());
        }
    }
    if !out.iter().any(|o| o == GITHUB_BASE) {
        out.push(GITHUB_BASE.to_string());
    }
    out
}

fn http_allowed() -> bool {
    TEST_URL.is_some_and(|u| u.starts_with("http://"))
}
/// Ed25519 public key of the release signing key (the private half never leaves the
/// maintainer's machine).
const PUBLIC_KEY_HEX: &str = "25e01f9701de4c7031122fa4981555a5c8fc184b477bafeb7a836f31cc76004f";

pub const CHANNEL: &str = match option_env!("OPENU60_CHANNEL") {
    Some(c) => c,
    None => "dev",
};

/// Release version ("0.2.0"); OPENU60_VERSION is set by the release script.
pub fn version() -> &'static str {
    option_env!("OPENU60_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

pub fn build() -> u32 {
    option_env!("OPENU60_BUILD").and_then(|b| b.parse().ok()).unwrap_or(0)
}

const DIR: &str = "/data/openu60/update";

/// Files a release may replace, and where they live.
fn target(name: &str) -> Option<&'static str> {
    Some(match name {
        "zte-agent" => "/data/zte-agent",
        "openu60-screen" => "/data/openu60/screen/openu60-screen",
        "zte-agent-run.sh" => "/data/local/tmp/zte-agent-run.sh",
        "wifi_uplink.sh" => "/data/local/tmp/wifi_uplink.sh",
        "wifi_uplink_dhcp.sh" => "/data/local/tmp/wifi_uplink_dhcp.sh",
        _ => return None,
    })
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct FileEntry {
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Manifest {
    pub build: u32,
    pub version: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub upstream_version: String,
    #[serde(default)]
    pub upstream_sha: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub notes: Value,
    pub channels: std::collections::HashMap<String, Vec<FileEntry>>,
}

/// Parses `intl-v0.2.22-r1`, `pl-v0.2.22-r2`, `0.2.22-r1`, or `0.2.22` into
/// `(major, minor, patch, rev)` for numeric comparison (never lexicographic string compare).
pub fn parse_intl_version(raw: &str) -> Option<(u64, u64, u64, u64)> {
    let s = raw
        .trim()
        .strip_prefix("intl-v")
        .or_else(|| raw.trim().strip_prefix("pl-v"))
        .or_else(|| raw.trim().strip_prefix('v'))
        .unwrap_or(raw.trim());
    let (base, rev) = match s.split_once("-r") {
        Some((b, r)) => (b, r.parse::<u64>().ok()?),
        None => (s, 0),
    };
    let mut parts = base.split('.');
    let maj: u64 = parts.next()?.parse().ok()?;
    let min: u64 = parts.next()?.parse().ok()?;
    let pat: u64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((maj, min, pat, rev))
}

fn is_newer_fork_version(candidate: &str, current: &str, candidate_build: u32, current_build: u32) -> bool {
    match (parse_intl_version(candidate), parse_intl_version(current)) {
        (Some(c), Some(cur)) => {
            if c != cur {
                return c > cur;
            }
            candidate_build > 0 && current_build > 0 && candidate_build > current_build
        }
        _ => candidate_build > current_build,
    }
}

#[derive(Clone, Default, Serialize)]
struct State {
    /// idle, checking, downloading, installing, restarting, failed
    state: String,
    done: u64,
    total: u64,
    error: String,
    checked_at: u64,
    #[serde(skip)]
    latest: Option<Manifest>,
    /// Sources that served `latest`, quickest first.
    #[serde(skip)]
    latest_from: Vec<String>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { state: "idle".into(), ..Default::default() }));

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn is_valid_pub_key_hex(key: Option<&str>) -> bool {
    key.map(str::trim)
        .is_some_and(|k| k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn supported_for(channel: &str, key: Option<&str>) -> bool {
    match channel {
        "intl" => is_valid_pub_key_hex(key),
        "public" | "relay" => true,
        _ => false,
    }
}

pub fn supported() -> bool {
    supported_for(CHANNEL, FORK_PUBLIC_KEY_HEX)
}

fn http(connect: Duration, whole: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(connect)).timeout_global(Some(whole)).build().into()
}

fn fetch_small(url: &str) -> Result<Vec<u8>, String> {
    let agent = http(Duration::from_secs(10), Duration::from_secs(20));
    let mut r = agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    let mut buf = Vec::new();
    r.body_mut().as_reader().take(1024 * 1024).read_to_end(&mut buf).map_err(|e| format!("{url}: {e}"))?;
    Ok(buf)
}

/// Downloads and checks the signed manifest from one source.
fn fetch_manifest_from(base: &str) -> Result<Manifest, String> {
    let url = format!("{base}/manifest.json");
    let body = fetch_small(&url)?;
    let sig_b64 = fetch_small(&format!("{url}.sig"))?;
    verify(&body, &sig_b64).map_err(|e| format!("{url}: {e}"))?;
    serde_json::from_slice(&body).map_err(|e| format!("{url}: manifest: {e}"))
}

/// One source's answer to a check, in the order the answers came in.
pub struct SourceResult {
    pub base: String,
    pub result: Result<Manifest, String>,
    pub ms: u128,
}

/// Once one source has given a valid manifest, how long the slower ones still get.
const CHECK_GRACE: Duration = Duration::from_secs(6);

/// Asks every source at once. Returns when all have answered, or `CHECK_GRACE` after the
/// first good answer: a blocked source then cannot hold the check up for its full timeout.
pub fn ask_sources(bases: &[String]) -> Vec<SourceResult> {
    let (tx, rx) = std::sync::mpsc::channel();
    let started = std::time::Instant::now();
    for base in bases.iter().cloned() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let result = fetch_manifest_from(&base);
            let _ = tx.send(SourceResult { base, result, ms: started.elapsed().as_millis() });
        });
    }
    drop(tx);
    let mut out: Vec<SourceResult> = Vec::new();
    let mut deadline: Option<std::time::Instant> = None;
    while out.len() < bases.len() {
        let got = match deadline {
            Some(d) => rx.recv_timeout(d.saturating_duration_since(std::time::Instant::now())).ok(),
            None => rx.recv().ok(),
        };
        let Some(r) = got else { break };
        if r.result.is_ok() && deadline.is_none() {
            deadline = Some(std::time::Instant::now() + CHECK_GRACE);
        }
        out.push(r);
    }
    out
}

/// The newest manifest among the answers and the sources that served that build, quickest
/// first. A mirror that lags behind is simply not used for this release.
fn newest(results: &[SourceResult]) -> Result<(Manifest, Vec<String>), String> {
    let best = results.iter().filter_map(|r| r.result.as_ref().ok()).max_by_key(|m| m.build);
    let Some(best) = best else {
        let errors: Vec<String> = results.iter().filter_map(|r| r.result.as_ref().err().cloned()).collect();
        return Err(if errors.is_empty() { "no update server answered".into() } else { errors.join("; ") });
    };
    let from = results
        .iter()
        .filter(|r| r.result.as_ref().is_ok_and(|m| m.build == best.build))
        .map(|r| r.base.clone())
        .collect();
    Ok((best.clone(), from))
}

fn fetch_small_ua(url: &str) -> Result<Vec<u8>, String> {
    let agent = http(Duration::from_secs(10), Duration::from_secs(20));
    let mut r = agent
        .get(url)
        .header("User-Agent", "OpenU60-Agent")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("{url}: {e}"))?;
    let mut buf = Vec::new();
    r.body_mut().as_reader().take(2 * 1024 * 1024).read_to_end(&mut buf).map_err(|e| format!("{url}: {e}"))?;
    Ok(buf)
}

fn is_fork_release_tag(tag: &str) -> bool {
    (tag.starts_with("intl-v") || tag.starts_with("pl-v")) && parse_intl_version(tag).is_some()
}

fn verify_with_key(body: &[u8], sig_b64: &[u8], key_hex: &str) -> Result<(), String> {
    let trimmed_hex = key_hex.trim();
    if !is_valid_pub_key_hex(Some(trimmed_hex)) {
        return Err("bad key: must be 64 hex chars".to_string());
    }
    let sig_str = std::str::from_utf8(sig_b64)
        .map_err(|_| "signature is not valid UTF-8".to_string())?
        .trim();
    if sig_str.is_empty() {
        return Err("empty signature".to_string());
    }
    let sig = base64::engine::general_purpose::STANDARD
        .decode(sig_str)
        .map_err(|_| "signature is not base64".to_string())?;
    if sig.len() != 64 {
        return Err("invalid Ed25519 signature length".to_string());
    }
    let key = hex::decode(trimmed_hex).map_err(|_| "bad key".to_string())?;
    if key.len() != 32 {
        return Err("bad key length".to_string());
    }
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(body, &sig)
        .map_err(|_| "update signature is not valid".to_string())
}

fn verify_sha256sums(sums_text: &str, files: &[FileEntry]) -> Result<(), String> {
    let mut map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for line in sums_text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        if let (Some(hash), Some(name)) = (parts.next(), parts.next()) {
            if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                let clean = name.trim_start_matches('*');
                map.insert(clean.to_string(), hash.to_ascii_lowercase());
            }
        }
    }
    for f in files {
        let fname = f.url.rsplit('/').next().unwrap_or(&f.name);
        let Some(expected) = map.get(fname) else {
            return Err(format!("SHA256SUMS missing entry for {fname}"));
        };
        if expected != &f.sha256.to_ascii_lowercase() {
            return Err(format!("checksum mismatch between manifest and SHA256SUMS for {fname}"));
        }
    }
    Ok(())
}

fn validate_channel_files(
    m: &Manifest,
    channel: &str,
    required_https_prefix: Option<&str>,
    allow_plain_http: bool,
) -> Result<Vec<FileEntry>, String> {
    let files = m.channels.get(channel).cloned().ok_or_else(|| format!("no files for channel {channel}"))?;
    if files.is_empty() {
        return Err(format!("empty file list for channel {channel}"));
    }
    for f in &files {
        if target(&f.name).is_none() {
            return Err(format!("unexpected file {}", f.name));
        }
        let scheme_ok = f.url.starts_with("https://") || (allow_plain_http && f.url.starts_with("http://"));
        let sha_ok = f.sha256.len() == 64 && f.sha256.bytes().all(|b| b.is_ascii_hexdigit());
        if !scheme_ok || !sha_ok || f.size == 0 {
            return Err(format!("bad entry for {}", f.name));
        }
        if let Some(prefix) = required_https_prefix {
            let Some(tail) = f.url.strip_prefix(prefix) else {
                return Err(format!("refusing non-fork URL for {}: {}", f.name, f.url));
            };
            if tail.is_empty()
                || tail.contains('/')
                || tail.contains('\\')
                || tail.contains("..")
                || tail.contains(['?', '#'])
            {
                return Err(format!("refusing malformed asset URL for {}: {}", f.name, f.url));
            }
        }
    }
    if !files.iter().any(|f| f.name == "zte-agent") {
        return Err("release has no agent".into());
    }
    Ok(files)
}

/// Fail-closed verification of a downloaded fork manifest, its detached Ed25519 signature,
/// metadata consistency (`channel`, `build`, `tag`/`version`), asset URLs, and `SHA256SUMS`.
fn validate_and_decode_fork_manifest(
    body: &[u8],
    sig_b64: Option<&[u8]>,
    sums_text: Option<&str>,
    expected_tag: &str,
    expected_prefix: &str,
    expected_channel: &str,
    pub_hex: Option<&str>,
) -> Result<Manifest, String> {
    let key_hex = pub_hex
        .map(str::trim)
        .filter(|k| is_valid_pub_key_hex(Some(k)))
        .ok_or_else(|| "fork public key missing or invalid; refusing unverified OTA".to_string())?;
    let sig = sig_b64.ok_or_else(|| "fork-manifest.json.sig missing in release; refusing unverified OTA".to_string())?;
    verify_with_key(body, sig, key_hex)?;

    let mut m: Manifest = serde_json::from_slice(body).map_err(|e| format!("fork-manifest.json: {e}"))?;
    m.tag = expected_tag.to_string();
    if m.build == 0 {
        return Err("manifest build number must be > 0".into());
    }
    if m.channel != expected_channel {
        return Err(format!("unexpected manifest channel '{}' (expected '{expected_channel}')", m.channel));
    }
    match (parse_intl_version(&m.version), parse_intl_version(expected_tag)) {
        (Some(mv), Some(tv)) if mv == tv => {}
        _ => return Err(format!("manifest version '{}' does not match release tag '{expected_tag}'", m.version)),
    }
    let files = validate_channel_files(&m, expected_channel, Some(expected_prefix), false)?;
    let sums = sums_text.ok_or_else(|| "SHA256SUMS missing in release; refusing unverified OTA".to_string())?;
    verify_sha256sums(sums, &files)?;
    Ok(m)
}

/// Checks the fork's GitHub Releases API for the newest `intl-v*` / `pl-v*` release.
fn fetch_fork_manifest() -> Result<(Manifest, Vec<String>), String> {
    if !is_valid_pub_key_hex(FORK_PUBLIC_KEY_HEX) {
        return Err("fork Ed25519 public key not configured in this build; OTA disabled".into());
    }
    let api_url = format!("https://api.github.com/repos/{FORK_REPO}/releases?per_page=15");
    let raw = fetch_small_ua(&api_url)?;
    let releases: Vec<Value> = serde_json::from_slice(&raw).map_err(|e| format!("releases JSON: {e}"))?;

    let mut candidates_rel: Vec<((u64, u64, u64, u64), &Value)> = Vec::new();
    for r in &releases {
        if r["draft"].as_bool() == Some(true) || r["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let tag = r["tag_name"].as_str().unwrap_or("");
        if !is_fork_release_tag(tag) {
            continue;
        }
        if let Some(ver) = parse_intl_version(tag) {
            candidates_rel.push((ver, r));
        }
    }
    candidates_rel.sort_by(|a, b| b.0.cmp(&a.0));
    let Some((_, rel)) = candidates_rel.first() else {
        return Err(format!("no OpenU60 International release found on {FORK_REPO}"));
    };

    let tag = rel["tag_name"].as_str().unwrap_or("").to_string();
    let expected_prefix = format!("https://github.com/{FORK_REPO}/releases/download/{tag}/");
    let assets = rel["assets"].as_array().ok_or("release has no assets")?;
    let find_asset = |name: &str| -> Option<String> {
        assets.iter().find(|a| a["name"].as_str() == Some(name)).and_then(|a| a["browser_download_url"].as_str()).map(String::from)
    };
    let manifest_url = find_asset("fork-manifest.json").ok_or("fork-manifest.json missing in release")?;
    if !manifest_url.starts_with(&expected_prefix) {
        return Err("refusing manifest from unexpected URL".into());
    }
    let sig_url = find_asset("fork-manifest.json.sig").ok_or("fork-manifest.json.sig missing in release; refusing unverified OTA")?;
    if !sig_url.starts_with(&expected_prefix) {
        return Err("refusing signature from unexpected URL".into());
    }
    let sums_url = find_asset("SHA256SUMS").ok_or("SHA256SUMS missing in release; refusing unverified OTA")?;
    if !sums_url.starts_with(&expected_prefix) {
        return Err("refusing SHA256SUMS from unexpected URL".into());
    }

    let body = fetch_small(&manifest_url)?;
    let sig = fetch_small(&sig_url)?;
    let sums_bytes = fetch_small(&sums_url)?;
    let sums_text = String::from_utf8(sums_bytes).map_err(|_| "SHA256SUMS is not valid UTF-8".to_string())?;
    let m = validate_and_decode_fork_manifest(
        &body,
        Some(&sig),
        Some(&sums_text),
        &tag,
        &expected_prefix,
        CHANNEL,
        FORK_PUBLIC_KEY_HEX,
    )?;
    let base = expected_prefix.trim_end_matches('/').to_string();
    Ok((m, vec![base]))
}

/// Downloads and checks the signed manifest: the newest one any source has.
pub fn fetch_manifest() -> Result<(Manifest, Vec<String>), String> {
    if CHANNEL == "intl" && TEST_URL.is_none() {
        return fetch_fork_manifest();
    }
    let results = ask_sources(&sources());
    for r in &results {
        match &r.result {
            Ok(m) => eprintln!("[update] {} has build {} ({} ms)", r.base, m.build, r.ms),
            Err(e) => eprintln!("[update] {e} ({} ms)", r.ms),
        }
    }
    newest(&results)
}

/// Addresses to try for one file: the sources that served the manifest (quickest first), the
/// remaining sources, then the address in the manifest itself.
fn candidates(f: &FileEntry, preferred: &[String], all: &[String]) -> Vec<String> {
    let name = f.url.rsplit('/').next().unwrap_or("");
    // Only a plain file name can be looked up elsewhere; an address with a query stays as it is.
    let plain = !name.is_empty()
        && !f.url.contains(['?', '#'])
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    let mut out: Vec<String> = Vec::new();
    if plain {
        for base in preferred.iter().chain(all.iter()) {
            let url = format!("{base}/{name}");
            if !out.contains(&url) {
                out.push(url);
            }
        }
    }
    if !out.contains(&f.url) {
        out.push(f.url.clone());
    }
    out
}

fn verify(body: &[u8], sig_b64: &[u8]) -> Result<(), String> {
    verify_with_key(body, sig_b64, PUBLIC_KEY_HEX)
}

fn files_for(m: &Manifest) -> Result<Vec<FileEntry>, String> {
    let required_prefix = if CHANNEL == "intl" && TEST_URL.is_none() {
        Some(if m.tag.is_empty() {
            format!("https://github.com/{FORK_REPO}/releases/download/")
        } else {
            format!("https://github.com/{FORK_REPO}/releases/download/{}/", m.tag)
        })
    } else {
        None
    };
    validate_channel_files(m, CHANNEL, required_prefix.as_deref(), http_allowed())
}

#[derive(Serialize, Deserialize, Default)]
struct LastResult {
    build: u32,
    ok: bool,
    at: u64,
    message: String,
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &str) -> Option<T> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

pub fn status() -> (u16, Value) {
    let s = STATE.lock().unwrap().clone();
    let latest = s.latest.as_ref().map(|m| {
        let size: u64 = m.channels.get(CHANNEL).map(|f| f.iter().map(|x| x.size).sum()).unwrap_or(0);
        let available = if !supported() {
            false
        } else if CHANNEL == "intl" {
            is_newer_fork_version(&m.version, version(), m.build, build())
        } else {
            m.build > build()
        };
        json!({
            "build": m.build,
            "version": m.version,
            "upstream_version": m.upstream_version,
            "upstream_sha": m.upstream_sha,
            "tag": m.tag,
            "date": m.date,
            "notes": m.notes,
            "size": size,
            "available": available,
        })
    });
    let last: Option<LastResult> = read_json(&format!("{DIR}/result.json"));
    (200, json!({"ok": true, "data": {
        "channel": CHANNEL,
        "fork_repo": FORK_REPO,
        "build": build(),
        "version": version(),
        "supported": supported(),
        "state": s.state,
        "done": s.done,
        "total": s.total,
        "error": s.error,
        "checked_at": s.checked_at,
        "latest": latest,
        "latest_from": s.latest_from,
        "last_result": last.map(|l| json!({"build": l.build, "ok": l.ok, "at": l.at, "message": l.message})),
    }}))
}

/// `zte-agent update-check`: what each update source answers, for support.
pub fn print_check() {
    println!("this build: channel {CHANNEL}, build {}, version {}", build(), version());
    let results = ask_sources(&sources());
    for r in &results {
        match &r.result {
            Ok(m) => println!("ok    {} -> build {} ({}) in {} ms", r.base, m.build, m.version, r.ms),
            Err(e) => println!("fail  {e} ({} ms)", r.ms),
        }
    }
    for base in sources().iter().filter(|b| !results.iter().any(|r| &r.base == *b)) {
        println!("slow  {base}: no answer yet when the check ended");
    }
    match newest(&results) {
        Ok((m, from)) => {
            println!("newest: build {} ({}), from {}", m.build, m.version, from.join(", "));
            if let Ok(files) = files_for(&m) {
                for f in &files {
                    println!("  {} <- {}", f.name, candidates(f, &from, &sources()).join(" | "));
                }
            }
        }
        Err(e) => println!("no usable manifest: {e}"),
    }
}

pub fn check() -> (u16, Value) {
    if !supported() {
        return status();
    }
    {
        let mut s = STATE.lock().unwrap();
        if matches!(s.state.as_str(), "downloading" | "installing" | "restarting") {
            drop(s);
            return status();
        }
        s.state = "checking".into();
        s.error.clear();
    }
    let r = fetch_manifest();
    {
        let mut s = STATE.lock().unwrap();
        s.state = "idle".into();
        s.checked_at = now();
        match r {
            Ok((m, from)) => {
                s.latest = Some(m);
                s.latest_from = from;
            }
            Err(e) => {
                eprintln!("[update] check failed: {e}");
                s.error = e;
            }
        }
    }
    status()
}

pub fn apply() -> (u16, Value) {
    if !supported() {
        return (400, json!({"ok": false, "error": "this build does not update itself"}));
    }
    let (manifest, from) = {
        let mut s = STATE.lock().unwrap();
        if matches!(s.state.as_str(), "downloading" | "installing" | "restarting") {
            drop(s);
            return status();
        }
        let Some(m) = s.latest.clone() else {
            return (409, json!({"ok": false, "error": "check for updates first"}));
        };
        let up_to_date = if CHANNEL == "intl" {
            !is_newer_fork_version(&m.version, version(), m.build, build())
        } else {
            m.build <= build()
        };
        if up_to_date {
            return (409, json!({"ok": false, "error": "already up to date"}));
        }
        s.state = "downloading".into();
        s.error.clear();
        s.done = 0;
        s.total = 0;
        (m, s.latest_from.clone())
    };
    crate::system::spawn_named("update-apply", move || {
        if let Err(e) = run(&manifest, &from) {
            eprintln!("[update] failed: {e}");
            let mut s = STATE.lock().unwrap();
            s.state = "failed".into();
            s.error = e;
        }
    });
    status()
}

fn set_progress(done: u64, total: u64) {
    let mut s = STATE.lock().unwrap();
    s.done = done;
    s.total = total;
}

/// Fetches one file, trying each address in turn. All but the last get a shorter time limit,
/// so a source that connects but crawls gives way to the next one.
fn download(f: &FileEntry, urls: &[String], to: &Path, base: u64, total: u64) -> Result<(), String> {
    let mut last = format!("{}: no address to download from", f.name);
    for (i, url) in urls.iter().enumerate() {
        let limit = Duration::from_secs(if i + 1 < urls.len() { 240 } else { 600 });
        match download_from(f, url, limit, to, base, total) {
            Ok(()) => return Ok(()),
            Err(e) => {
                eprintln!("[update] {e}");
                set_progress(base, total);
                last = e;
            }
        }
    }
    Err(last)
}

fn download_from(f: &FileEntry, url: &str, limit: Duration, to: &Path, base: u64, total: u64) -> Result<(), String> {
    let mut r = http(Duration::from_secs(15), limit).get(url).call().map_err(|e| format!("{url}: {e}"))?;
    let mut reader = r.body_mut().as_reader().take(f.size + 1);
    let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut n_total = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("{url}: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        n_total += n as u64;
        set_progress(base + n_total, total);
    }
    out.sync_all().map_err(|e| e.to_string())?;
    if n_total != f.size || hex::encode(hasher.finalize()) != f.sha256.to_ascii_lowercase() {
        return Err(format!("{url}: {} did not download correctly", f.name));
    }
    Ok(())
}

fn run(m: &Manifest, from: &[String]) -> Result<(), String> {
    let files = files_for(m)?;
    // On `intl`, never fall back to upstream sources(); fetch only from the verified fork release assets.
    let all = if CHANNEL == "intl" { Vec::new() } else { sources() };
    let staging = PathBuf::from(DIR).join("staging");
    let previous = PathBuf::from(DIR).join("previous");
    // Root-only: rollback.sh in here runs as root.
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(DIR).map_err(|e| e.to_string())?;
        let _ = std::fs::set_permissions(DIR, std::fs::Permissions::from_mode(0o700));
    }
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let total: u64 = files.iter().map(|f| f.size).sum();
    let mut base = 0;
    for f in &files {
        download(f, &candidates(f, from, &all), &staging.join(&f.name), base, total)?;
        base += f.size;
    }

    STATE.lock().unwrap().state = "installing".into();
    // Keep what runs now, and a script that puts it back.
    let _ = std::fs::remove_dir_all(&previous);
    std::fs::create_dir_all(&previous).map_err(|e| e.to_string())?;
    let mut restore = String::from("#!/bin/sh\n# Puts back the router software that ran before the last update.\n");
    for f in &files {
        let dest = target(&f.name).unwrap();
        if Path::new(dest).exists() {
            std::fs::copy(dest, previous.join(&f.name)).map_err(|e| format!("backup {}: {e}", f.name))?;
            restore.push_str(&format!("cp {p}/{n} {d}.restore && mv {d}.restore {d}\n", p = previous.display(), n = f.name, d = dest));
        }
    }
    // Back up persistent configuration (language preference, screen settings) alongside previous binaries
    // and ensure rollback restores them only if somehow missing, preserving user changes.
    let lang_file = crate::i18n::state_path();
    if lang_file.exists() && std::fs::copy(&lang_file, previous.join("language.json")).is_ok() {
        restore.push_str(&format!(
            "[ -f \"{d}\" ] || cp \"{p}/language.json\" \"{d}\"\n",
            p = previous.display(),
            d = lang_file.display()
        ));
    }
    let screen_cfg = Path::new("/data/openu60/screen/settings.json");
    if screen_cfg.exists() && std::fs::copy(screen_cfg, previous.join("screen-settings.json")).is_ok() {
        restore.push_str(&format!(
            "[ -f \"{d}\" ] || cp \"{p}/screen-settings.json\" \"{d}\"\n",
            p = previous.display(),
            d = screen_cfg.display()
        ));
    }
    restore.push_str(&restore_tail(m.build));
    std::fs::write(format!("{DIR}/rollback.sh"), restore).map_err(|e| e.to_string())?;

    // Move the new files in (same filesystem, so each swap is atomic).
    let screen_changed = files.iter().any(|f| f.name == "openu60-screen");
    for f in &files {
        let dest = target(&f.name).unwrap();
        let tmp = format!("{dest}.new");
        if let Some(parent) = Path::new(dest).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::copy(staging.join(&f.name), &tmp).map_err(|e| format!("{}: {e}", f.name))?;
        let mode = if f.name.ends_with(".sh") { 0o700 } else { 0o755 };
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(mode));
        std::fs::rename(&tmp, dest).map_err(|e| format!("{}: {e}", f.name))?;
    }
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::write(format!("{DIR}/pending"), m.build.to_string()).map_err(|e| e.to_string())?;

    if screen_changed {
        crate::screen_watch::restart_for_update();
    }

    // Watchdog, detached from the agent: undo the update unless the new agent confirms itself.
    // Only for this update (a later update writes its own build into `pending`): every 10 s,
    // stop once the new agent has confirmed itself; roll back when no agent has been running
    // for 30 s (a crash loop) or after 150 s without confirmation.
    let watchdog = watchdog_script(m.build);
    std::fs::write(format!("{DIR}/watchdog.sh"), watchdog).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("sh").arg("-c").arg(format!("(sh {DIR}/watchdog.sh) >/dev/null 2>&1 &")).status();

    eprintln!("[update] installed build {}; restarting", m.build);
    STATE.lock().unwrap().state = "restarting".into();
    std::thread::sleep(Duration::from_secs(2));
    // The supervisor starts the new binary a few seconds after this exit.
    std::process::exit(0);
}

/// End of rollback.sh: record the failure and restart the supervisor at once.
fn restore_tail(b: u32) -> String {
    format!(
        "echo '{{\"build\":{b},\"ok\":false,\"at\":'$(date +%s)',\"message\":\"rolled back: the new version did not start\"}}' > {DIR}/result.json\n\
         rm -f {DIR}/pending\n\
         # Restart the supervisor at once: after repeated crashes it waits 60 s between tries.\n\
         touch /tmp/zte-agent.stop\n\
         for d in /proc/[0-9]*; do [ \"$(tr '\\0' '\\n' < $d/cmdline 2>/dev/null | sed -n 2p)\" = /data/local/tmp/zte-agent-run.sh ] && kill ${{d#/proc/}} 2>/dev/null; done\n\
         killall zte-agent 2>/dev/null\nsleep 2\nrm -f /tmp/zte-agent.stop\nsh /data/local/tmp/start_zte_agent.sh\n"
    )
}

fn watchdog_script(b: u32) -> String {
    format!(
        "#!/bin/sh\nmine() {{ [ \"$(cat {DIR}/pending 2>/dev/null)\" = \"{b}\" ]; }}\n\
         down=0\nfor i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do\n  sleep 10\n  mine || exit 0\n\
           if pidof zte-agent >/dev/null; then down=0; else down=$((down + 1)); fi\n\
           [ $down -ge 3 ] && break\ndone\nmine && sh {DIR}/rollback.sh\n"
    )
}

/// On startup: look for updates now and then (so the app can show a badge without asking
/// GitHub itself), and confirm a pending update once this build has run for a minute.
pub fn start() {
    if supported() {
        crate::system::spawn_named("update-check", || {
            std::thread::sleep(Duration::from_secs(300));
            loop {
                check();
                std::thread::sleep(Duration::from_secs(12 * 3600));
            }
        });
    }
    let Some(pending) = std::fs::read_to_string(format!("{DIR}/pending")).ok().and_then(|s| s.trim().parse::<u32>().ok()) else {
        return;
    };
    if pending != build() {
        return; // an older agent is running; the watchdog decides
    }
    crate::system::spawn_named("update-confirm", move || {
        std::thread::sleep(Duration::from_secs(60));
        let r = LastResult { build: pending, ok: true, at: now(), message: String::new() };
        if let Ok(text) = serde_json::to_vec(&r) {
            let _ = std::fs::write(format!("{DIR}/result.json"), text);
        }
        let _ = std::fs::remove_file(format!("{DIR}/pending"));
        eprintln!("[update] build {pending} confirmed");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(build: u32) -> Manifest {
        Manifest {
            build,
            version: format!("0.0.{build}"),
            channel: String::new(),
            upstream_version: String::new(),
            upstream_sha: String::new(),
            tag: String::new(),
            date: String::new(),
            notes: Value::Null,
            channels: Default::default(),
        }
    }

    fn test_fork_fixture() -> (ring::signature::Ed25519KeyPair, String, String, Vec<u8>, String, String) {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        // Deterministic ephemeral test keypair — never used in production builds.
        let keypair = Ed25519KeyPair::from_seed_unchecked(&[0x42u8; 32]).unwrap();
        let pub_hex = hex::encode(keypair.public_key().as_ref());
        let tag = "intl-v0.2.22-r1".to_string();
        let prefix = format!("https://github.com/Pietr/openu60/releases/download/{tag}/");
        let agent_sha = "a".repeat(64);
        let screen_sha = "b".repeat(64);
        let body = serde_json::to_vec(&json!({
            "build": 1,
            "version": "0.2.22-r1",
            "upstream_version": "0.2.22",
            "upstream_sha": "abcdef0",
            "channel": "intl",
            "date": "2026-12-11",
            "notes": {"en-US": "Initial international release"},
            "channels": {
                "intl": [
                    {
                        "name": "zte-agent",
                        "url": format!("{prefix}zte-agent-intl-b1"),
                        "sha256": agent_sha,
                        "size": 123456
                    },
                    {
                        "name": "openu60-screen",
                        "url": format!("{prefix}openu60-screen-b1"),
                        "sha256": screen_sha,
                        "size": 654321
                    }
                ]
            }
        }))
        .unwrap();
        let sig_b64 = base64::engine::general_purpose::STANDARD.encode(keypair.sign(&body).as_ref());
        let sums = format!(
            "{agent_sha}  zte-agent-intl-b1\n{screen_sha}  openu60-screen-b1\n"
        );
        (keypair, pub_hex, prefix, body, sig_b64, sums)
    }

    #[test]
    fn parses_and_compares_fork_versions_numerically() {
        assert_eq!(parse_intl_version("0.2.22-r1"), Some((0, 2, 22, 1)));
        assert_eq!(parse_intl_version("intl-v0.2.22-r10"), Some((0, 2, 22, 10)));
        assert_eq!(parse_intl_version("pl-v0.2.23-r1"), Some((0, 2, 23, 1)));
        assert!(is_newer_fork_version("0.2.22-r10", "0.2.22-r2", 0, 0));
        assert!(is_newer_fork_version("0.2.23-r1", "0.2.22-r99", 0, 0));
        assert!(!is_newer_fork_version("0.2.22-r1", "0.2.22-r1", 1, 1));
    }

    fn answer(base: &str, r: Result<u32, &str>) -> SourceResult {
        SourceResult { base: base.into(), result: r.map(manifest).map_err(String::from), ms: 0 }
    }

    #[test]
    fn mirrors_come_first_and_github_is_always_there() {
        assert_eq!(sources_from(None, None), vec![GITHUB_BASE]);
        assert_eq!(
            sources_from(None, Some(" https://a.example/files/ ,https://b.example/files,, https://a.example/files")),
            vec!["https://a.example/files", "https://b.example/files", GITHUB_BASE]
        );
        // Not https: ignored, never downgraded to.
        assert_eq!(sources_from(None, Some("http://a.example/files,ftp://x,https://")), vec![GITHUB_BASE]);
        // A test build talks to its one server only.
        assert_eq!(
            sources_from(Some("http://192.0.2.1:8765/manifest.json"), Some("https://a.example/files")),
            vec!["http://192.0.2.1:8765"]
        );
    }

    #[test]
    fn the_newest_manifest_wins_and_lagging_mirrors_are_left_out() {
        let results = vec![answer("stale", Ok(10)), answer("blocked", Err("timed out")), answer("fast", Ok(11)), answer("slow", Ok(11))];
        let (m, from) = newest(&results).unwrap();
        assert_eq!(m.build, 11);
        assert_eq!(from, vec!["fast", "slow"]);
        let err = newest(&[answer("a", Err("a: timed out")), answer("b", Err("b: bad signature"))]).unwrap_err();
        assert_eq!(err, "a: timed out; b: bad signature");
        assert!(newest(&[]).is_err());
    }

    #[test]
    fn files_are_tried_at_the_answering_sources_first() {
        let f = FileEntry { name: "zte-agent".into(), url: format!("{GITHUB_BASE}/zte-agent-relay-b11"), sha256: "0".repeat(64), size: 1 };
        let all = vec!["https://m1/files".to_string(), "https://m2/files".to_string(), GITHUB_BASE.to_string()];
        assert_eq!(
            candidates(&f, &["https://m2/files".to_string()], &all),
            vec![
                "https://m2/files/zte-agent-relay-b11".to_string(),
                "https://m1/files/zte-agent-relay-b11".to_string(),
                format!("{GITHUB_BASE}/zte-agent-relay-b11"),
            ]
        );
        // A file name that is not a plain name is only fetched from where the manifest says.
        let odd = FileEntry { url: "https://x.example/a?b=../c".into(), ..f.clone() };
        assert_eq!(candidates(&odd, &all, &all), vec!["https://x.example/a?b=../c".to_string()]);
    }

    #[test]
    fn rejects_unsigned_or_tampered_manifests() {
        assert!(verify(b"{}", b"not base64!").is_err());
        let zero_sig = base64::engine::general_purpose::STANDARD.encode([0u8; 64]);
        assert!(verify(b"{}", zero_sig.as_bytes()).is_err());
        assert!(verify_with_key(b"{}", b"", &"00".repeat(32)).is_err());
        assert!(verify_with_key(b"{}", zero_sig.as_bytes(), "abcd").is_err());
    }

    #[test]
    fn intl_manifest_valid_signature_and_checksums_pass() {
        let (_kp, pub_hex, prefix, body, sig_b64, sums) = test_fork_fixture();
        let m = validate_and_decode_fork_manifest(
            &body,
            Some(sig_b64.as_bytes()),
            Some(&sums),
            "intl-v0.2.22-r1",
            &prefix,
            "intl",
            Some(&pub_hex),
        )
        .expect("valid signed manifest must succeed");
        assert_eq!(m.build, 1);
        assert_eq!(m.version, "0.2.22-r1");
        assert_eq!(m.channel, "intl");
        assert_eq!(m.tag, "intl-v0.2.22-r1");
    }

    #[test]
    fn intl_build_without_public_key_is_rejected() {
        let (_kp, pub_hex, prefix, body, sig_b64, sums) = test_fork_fixture();
        assert!(!supported_for("intl", None));
        assert!(!supported_for("intl", Some("")));
        assert!(!supported_for("intl", Some("deadbeef")));
        assert!(!supported_for("intl", Some(&"g".repeat(64))));
        assert!(supported_for("intl", Some(&pub_hex)));

        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", None).is_err());
        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some("")).is_err());
        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some("deadbeef")).is_err());
    }

    #[test]
    fn intl_manifest_rejects_missing_signature() {
        let (_kp, pub_hex, prefix, body, _sig_b64, sums) = test_fork_fixture();
        assert!(validate_and_decode_fork_manifest(&body, None, Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
        assert!(validate_and_decode_fork_manifest(&body, Some(b""), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
        assert!(validate_and_decode_fork_manifest(&body, Some(b"   \n"), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
    }

    #[test]
    fn intl_manifest_rejects_invalid_signature() {
        let (_kp, pub_hex, prefix, body, _sig_b64, sums) = test_fork_fixture();
        assert!(validate_and_decode_fork_manifest(&body, Some(b"not-valid-base64!"), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
        let short_sig = base64::engine::general_purpose::STANDARD.encode([0u8; 32]);
        assert!(validate_and_decode_fork_manifest(&body, Some(short_sig.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
        let zero_sig = base64::engine::general_purpose::STANDARD.encode([0u8; 64]);
        assert!(validate_and_decode_fork_manifest(&body, Some(zero_sig.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
    }

    #[test]
    fn intl_manifest_rejects_mismatched_keypair() {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let (_kp, pub_hex, prefix, body, sig_b64, sums) = test_fork_fixture();
        let other = Ed25519KeyPair::from_seed_unchecked(&[0x99u8; 32]).unwrap();
        let wrong_sig = base64::engine::general_purpose::STANDARD.encode(other.sign(&body).as_ref());
        let other_pub = hex::encode(other.public_key().as_ref());

        // Signed with another keypair, verified against trusted key -> rejected.
        assert!(validate_and_decode_fork_manifest(&body, Some(wrong_sig.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
        // Signed with trusted keypair, verified against another public key -> rejected.
        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&other_pub)).is_err());
    }

    #[test]
    fn intl_manifest_rejects_tampered_manifest_after_signing() {
        let (_kp, pub_hex, prefix, body, sig_b64, sums) = test_fork_fixture();
        let orig = String::from_utf8(body).unwrap();
        let tampered_size = orig.replacen("123456", "123457", 1).into_bytes();
        assert!(validate_and_decode_fork_manifest(&tampered_size, Some(sig_b64.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());

        let tampered_sha = orig.replacen(&"a".repeat(64), &"f".repeat(64), 1).into_bytes();
        assert!(validate_and_decode_fork_manifest(&tampered_sha, Some(sig_b64.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
    }

    #[test]
    fn intl_manifest_rejects_checksum_or_metadata_mismatch() {
        use ring::signature::KeyPair;
        let (kp, pub_hex, prefix, body, sig_b64, sums) = test_fork_fixture();
        let orig = String::from_utf8(body.clone()).unwrap();

        // Missing, incomplete, or mismatched SHA256SUMS fails closed even with a valid signature.
        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), None, "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
        let partial_sums = format!("{}  zte-agent-intl-b1\n", "a".repeat(64));
        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), Some(&partial_sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());
        let mismatched_sums = sums.replace(&"b".repeat(64), &"c".repeat(64));
        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), Some(&mismatched_sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&pub_hex)).is_err());

        // Tag/version mismatch fails closed (prevents downgrade replay across release tags).
        assert!(validate_and_decode_fork_manifest(&body, Some(sig_b64.as_bytes()), Some(&sums), "intl-v0.2.23-r1", &prefix, "intl", Some(&pub_hex)).is_err());

        // Non-fork or upstream URL fails closed even if signed.
        let upstream_body = orig
            .replace("https://github.com/Pietr/openu60/releases/download/intl-v0.2.22-r1/", "https://github.com/Yakultt-t/openu60/releases/download/router-update/")
            .into_bytes();
        let re_sig = base64::engine::general_purpose::STANDARD.encode(kp.sign(&upstream_body).as_ref());
        assert!(validate_and_decode_fork_manifest(&upstream_body, Some(re_sig.as_bytes()), Some(&sums), "intl-v0.2.22-r1", &prefix, "intl", Some(&hex::encode(kp.public_key().as_ref()))).is_err());
    }

    #[test]
    fn generated_scripts_are_valid_shell() {
        for (name, text) in [("tail", format!("#!/bin/sh\n{}", restore_tail(7))), ("watchdog", watchdog_script(7))] {
            let path = std::env::temp_dir().join(format!("openu60-{name}-{}.sh", std::process::id()));
            std::fs::write(&path, text).unwrap();
            let ok = std::process::Command::new("sh").arg("-n").arg(&path).status().unwrap().success();
            let _ = std::fs::remove_file(&path);
            assert!(ok, "{name} script has a syntax error");
        }
    }

    #[test]
    fn only_known_files_are_accepted() {
        assert_eq!(target("zte-agent"), Some("/data/zte-agent"));
        assert!(target("../etc/passwd").is_none());
        assert!(target("rc.local").is_none());
    }
}
