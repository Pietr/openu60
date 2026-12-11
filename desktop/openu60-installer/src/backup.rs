//! Backups, same layout as the Mac app: identity/partitions, every UCI setting, the /etc
//! overlay, OpenU60's own data, and optionally raw images of the whole eMMC.

use md5::{Digest, Md5};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::adb::Adb;
use crate::{i18n, ui};

pub(crate) fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Timestamp in UTC, e.g. 20261111-0812 (no date crate needed).
pub(crate) fn stamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}", rem / 3600, rem % 3600 / 60)
}

fn out_dir(given: Option<&str>, kind: &str) -> Result<PathBuf, String> {
    let dir = match given {
        Some(d) => PathBuf::from(d),
        None => home().join(i18n::t("backup.dirDefault")).join(format!("{}-{kind}", stamp())),
    };
    fs::create_dir_all(&dir).map_err(|e| {
        i18n::tr("backup.mkdirFail", &[("dir", &dir.display().to_string()), ("err", &e.to_string())])
    })?;
    // The backup holds the agent password and keys: owner-only on macOS/Linux
    // (on Windows the user profile is already private).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    Ok(dir)
}

fn save_stream(a: &Adb, cmd: &str, path: &Path) -> Result<u64, String> {
    let mut f = File::create(path).map_err(|e| {
        i18n::tr("backup.writeFail", &[("path", &path.display().to_string()), ("err", &e.to_string())])
    })?;
    let mut n = 0;
    a.exec_out(cmd, |r| {
        n = std::io::copy(r, &mut f).map_err(|e| i18n::tr("backup.readFail", &[("err", &e.to_string())]))?;
        Ok(())
    })?;
    Ok(n)
}

fn common(a: &Adb, dir: &Path, total: usize) -> Result<(), String> {
    crate::push_helper(a)?;
    ui::step(1, total, &i18n::t("backup.step1"));
    fs::write(dir.join("identity.txt"), a.helper("identity").stdout).map_err(|e| e.to_string())?;
    ui::step(2, total, &i18n::t("backup.step2"));
    let uci = a.shell("uci export");
    if uci.stdout.len() < 100 {
        return Err(i18n::t("backup.uciFail"));
    }
    fs::write(dir.join("uci-export-all.txt"), uci.stdout).map_err(|e| e.to_string())?;
    ui::step(3, total, &i18n::t("backup.step3"));
    let n = save_stream(a, "tar -C /zteoverlay -cf - . 2>/dev/null", &dir.join("zteoverlay.tar"))?;
    if n < 10_240 {
        return Err(i18n::t("backup.overlayFail"));
    }
    ui::step(4, total, &i18n::t("backup.step4"));
    save_stream(
        a,
        "cd /data && tar -cf - openu60 local/tmp/*.sh local/tmp/*.json zte-agent-push.json zte-agent-apns.json apns.p8 2>/dev/null",
        &dir.join("agent-data.tar"),
    )?;
    Ok(())
}

pub fn config(a: &Adb, given: Option<&str>) -> Result<(), String> {
    let dir = out_dir(given, &i18n::t("backup.kindConfig"))?;
    common(a, &dir, 4)?;
    ui::ok(&i18n::tr("backup.configOk", &[("dir", &dir.display().to_string())]));
    Ok(())
}

const CHUNK_MB: u64 = 256;
const DEVICES: [&str; 3] = ["mmcblk0boot0", "mmcblk0boot1", "mmcblk0"];

fn dev_size(a: &Adb, dev: &str) -> Result<u64, String> {
    let s = a.shell(&format!("cat /sys/block/{dev}/size")).stdout;
    s.trim().parse::<u64>().map(|n| n * 512).map_err(|_| i18n::tr("backup.devSizeFail", &[("dev", dev)]))
}

/// Reads one block device in 256 MB chunks: the router gzips each chunk on the fly (much of
/// the eMMC is empty), we write it at its offset, and both sides compare MD5 per chunk, so a
/// bad chunk is re-read instead of the whole 7 GB.
fn dump(a: &Adb, dev: &str, img: &Path, base: u64, grand: u64, started: Instant, manifest: &mut File) -> Result<String, String> {
    let size = dev_size(a, dev)?;
    let chunk = CHUNK_MB * 1024 * 1024;
    let per = CHUNK_MB / 4; // 4 MB blocks per chunk
    let chunks = size.div_ceil(chunk);
    let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(img).map_err(|e| {
        i18n::tr("backup.writeFail", &[("path", &img.display().to_string()), ("err", &e.to_string())])
    })?;
    let mut whole = Md5::new();
    for i in 0..chunks {
        let dd = format!("dd if=/dev/{dev} bs=4M skip={} count={per} 2>/dev/null", i * per);
        let mut tries = 0;
        loop {
            tries += 1;
            let want = a.shell(&format!("{dd} | md5sum")).stdout.split_whitespace().next().unwrap_or("").to_string();
            if want.len() != 32 {
                if !a.connected() {
                    return Err(i18n::t("backup.usbDropped"));
                }
                return Err(i18n::tr("backup.devReadFail", &[("dev", dev)]));
            }
            f.seek(SeekFrom::Start(i * chunk)).map_err(|e| e.to_string())?;
            let mut part = Md5::new();
            let mut attempt = whole.clone();
            let mut written = 0u64;
            a.exec_out(&format!("{dd} | gzip -1"), |r| {
                let mut gz = flate2::read::GzDecoder::new(r);
                let mut buf = vec![0u8; 1 << 20];
                loop {
                    let n = gz.read(&mut buf).map_err(|e| i18n::tr("backup.streamErr", &[("err", &e.to_string())]))?;
                    if n == 0 {
                        break;
                    }
                    f.write_all(&buf[..n]).map_err(|e| i18n::tr("backup.diskFull", &[("err", &e.to_string())]))?;
                    part.update(&buf[..n]);
                    attempt.update(&buf[..n]);
                    written += n as u64;
                    ui::progress(base + i * chunk + written, grand, started);
                }
                Ok(())
            })
            .or_else(|e| if tries < 3 { Ok(()) } else { Err(e) })?;
            let got = hex::encode(part.finalize());
            if got == want {
                whole = attempt;
                writeln!(manifest, "{dev} {i} {want}").map_err(|e| e.to_string())?;
                break;
            }
            if tries >= 3 {
                // The router keeps running while it is read, so a block it is busy writing
                // (logs, the SMS database) can change between the two reads.
                println!("{}", i18n::tr("backup.chunkBusy", &[("dev", dev), ("chunk", &(i + 1).to_string())]));
                whole = attempt;
                writeln!(manifest, "{dev} {i} changed-during-read:{got}").map_err(|e| e.to_string())?;
                break;
            }
            println!("{}", i18n::tr("backup.chunkRetry", &[("dev", dev), ("chunk", &(i + 1).to_string()), ("tries", &tries.to_string())]));
        }
    }
    f.set_len(size).map_err(|e| e.to_string())?;
    let have = fs::metadata(img).map(|m| m.len()).unwrap_or(0);
    if have != size {
        return Err(i18n::tr("backup.sizeMismatch", &[("dev", dev), ("have", &have.to_string()), ("size", &size.to_string())]));
    }
    Ok(hex::encode(whole.finalize()))
}

pub fn full(a: &Adb, given: Option<&str>) -> Result<(), String> {
    let dir = out_dir(given, &i18n::t("backup.kindFull"))?;
    ui::info(&i18n::tr("backup.fullSaveTo", &[("dir", &dir.display().to_string())]));
    common(a, &dir, 6)?;
    ui::step(5, 6, &i18n::t("backup.step5"));
    let mut grand = 0;
    for dev in DEVICES {
        grand += dev_size(a, dev)?;
    }
    let mut manifest = File::create(dir.join("chunk-md5.txt")).map_err(|e| e.to_string())?;
    writeln!(manifest, "# device chunk({CHUNK_MB}MB) md5").map_err(|e| e.to_string())?;
    let started = Instant::now();
    let mut base = 0;
    let mut sums = String::new();
    for dev in DEVICES {
        println!("{}", i18n::tr("backup.readingDev", &[("dev", dev)]));
        let img = dir.join(format!("{dev}.img"));
        let md5 = dump(a, dev, &img, base, grand, started, &mut manifest)?;
        sums.push_str(&format!("{md5}  {dev}.img\n"));
        base += fs::metadata(&img).map(|m| m.len()).unwrap_or(0);
    }
    println!();
    ui::step(6, 6, &i18n::t("backup.step6"));
    fs::write(dir.join("image-md5.txt"), sums).map_err(|e| e.to_string())?;
    ui::ok(&i18n::tr("backup.fullOk", &[("dir", &dir.display().to_string())]));
    Ok(())
}
