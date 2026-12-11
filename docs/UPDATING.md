# Updating OpenU60 International on ZTE U60 Pro

This document explains how installed routers discover, verify, and apply **OpenU60 International** updates safely, without touching ZTE stock firmware or resetting user preferences.

## 1. Strict Channel Separation

OpenU60 separates three distinct update domains so packages can never mix:

1. **OpenU60 International Fork Channel (`"intl"`)**:
   - Queries **only** the fork repository (`Pietr/openu60` by default; configurable via `OPENU60_FORK_REPO`).
   - Resolves releases tagged `intl-v*` / `pl-v*` (or the fork's `router-update` release manifest) using GitHub Releases API or `manifest.json`.
   - Enforces numeric version comparison (`X.Y.Z-rN`, never lexicographical tag string sorting) and strict URL origin validation (`https://github.com/<fork_repo>/...` or `https://objects.githubusercontent.com/...` redirect targets when fetching release assets).
2. **Official Upstream Channel (`"public"` / `"relay"`)**:
   - Untouched upstream Ed25519-signed path pointing to `Yakultt-t/openu60`. Fork builds configured on `"intl"` will never accidentally pull upstream binaries and drop localization.
3. **Stock ZTE Firmware (FOTA)**:
   - Disabled during OpenU60 installation (`zte_dm`, `zte_topsw_fota_result`, etc. stopped) because stock ZTE OTA wipes `/etc/rc.local` and custom agents. OpenU60 **never** attempts to modify or flash ZTE system/modem/bootloader partitions.

## 2. Updating from Web Admin (Recommended)

1. Connect to the router (`http://192.168.0.1:9090`) and sign in.
2. Go to **Device -> OpenU60 International Updates** (`device`).
3. Click **Check for Updates**.
   - If a newer fork release exists, Web Admin displays the target version (`OpenU60 International X.Y.Z-rN`), upstream base version, download size, and changelog.
   - Updates never install automatically; explicit user confirmation is required.
4. Click **Download & Install** and confirm the dialog.
5. What happens on the router (`zte-agent/src/update.rs`):
   - **Pre-update backup**: copies `/data/openu60/language.json`, `/data/openu60/screen-settings.json`, and existing binaries to `/data/openu60/previous/` before replacing files.
   - **Download & Verify**: downloads assets strictly from the fork repository and verifies every file's **SHA-256 checksum** (either from release manifest / `SHA256SUMS` asset; aborts immediately on mismatch).
   - **Atomic Replacement & Password Preservation**: swaps `/data/zte-agent`, `/data/openu60/screen/openu60-screen`, and helper scripts without touching `/data/local/tmp/start_zte_agent.sh` (`ZTE_AGENT_PASSWORD`).
   - **Restart & Service Check**: restarts OpenU60 services and validates health (`update.rs` startup monitor rolls back from `/data/openu60/previous/` if the new binary fails to start cleanly).

## 3. Updating via UFI-TOOLS or Shell (`openu60-netinstall.sh`)

When installed via fork builds (`channel = "intl"`), you can also update directly from the router shell or UFI-TOOLS plugin (`OpenU60 International Fork` selected):

```sh
curl -fsSL -o /tmp/openu60-netinstall.sh \
  https://github.com/Pietr/openu60/releases/download/router-update/openu60-netinstall.sh
sh /tmp/openu60-netinstall.sh status
sh /tmp/openu60-netinstall.sh ota
```

## 4. Safer Alternative: Updating via Desktop USB Installer

If the router has no internet access, GitHub is unreachable, or you are upgrading from an older upstream version whose channel isn't `"intl"`, use the desktop installer over USB/ADB:

```powershell
# Windows / macOS / Linux (keeps your existing password and /data/openu60/language.json)
.\OpenU60-Installer-Windows.exe --lang pl-PL status
.\OpenU60-Installer-Windows.exe --lang pl-PL backup
.\OpenU60-Installer-Windows.exe --lang pl-PL install
```

Select **Keep existing password** when prompted (default in non-interactive `install`), then disable ADB debug mode (**Step 7** or prompt at end) so USB tethering returns to normal.

## 5. Preserved Configuration Guarantees

Across all update paths (Web Admin OTA, `openu60-netinstall.sh`, Desktop Installer, U60 Toolkit):
- `/data/openu60/language.json` (language selection & first-run state) is **preserved**.
- `ZTE_AGENT_PASSWORD` in `/data/local/tmp/start_zte_agent.sh` is **preserved**.
- Wi-Fi credentials, SIM settings, cell/band locks, SMS storage, and ad-blocking lists remain intact.
- Stock ZTE firmware partitions, ADB boot behavior, modem, VoLTE, and USB tethering remain untouched.
