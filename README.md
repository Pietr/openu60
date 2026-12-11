<div align="center">

# OpenU60 International

**Multilingual community edition of [OpenU60](https://github.com/Yakultt-t/openu60) for the ZTE U60 Pro (MU5250) pocket router: English (default), Polski, and 简体中文 across touchscreen, Web Admin, router agent, installers, and CLI.**

English · [Polski](README.pl.md) · [简体中文 (Upstream)](README.zh-CN.md)

</div>

> **Unofficial Community Distribution**: This fork (`Pietr/openu60`) is maintained independently as a multilingual distribution based on upstream [`Yakultt-t/openu60`](https://github.com/Yakultt-t/openu60). It is not an official release of the upstream author, nor is it affiliated with ZTE or any mobile carrier. Original MIT license and copyright notices remain intact ([`LICENSE`](LICENSE)).
>
> **Safety Notice**: Enabling ADB, modifying `/etc/rc.local` boot scripts, or disabling FOTA auto-updates carries inherent risk. Back up your configuration and eMMC partitions before making changes. This fork **never** modifies stock ZTE firmware partitions, bootloader, modem baseband, or `zte_topsw_daemon` system sync barriers.

## Key International Fork Additions

- **Three Languages with Persistent Selection**:
  - **English (`en-US`)** — default language across all interfaces.
  - **Polski (`pl-PL`)** — natural technical Polish with full diacritic support (`ą, ć, ę, ł, ń, ó, ś, ź, ż`).
  - **简体中文 (`zh-CN`)** — original Chinese translations preserved in full.
- **First-Run Language Picker**: Shown once on initial startup (touchscreen UI, Web Admin, macOS U60 Toolkit, and CLI installer), with **English** pre-selected. Never interrupts subsequent boots unless you change language manually.
- **Shared Persistent Setting**: Saved at `/data/openu60/language.json` (`GET`/`PUT /api/system/language`), synchronized live across `openu60-screen`, `zte-agent`, and `web-admin`, and preserved across reboots, service restarts, and updates.
- **Instant Live Switcher**: Globe button / language switcher (`EN / PL / 中文`) available without rebooting the router or logging out.
- **Touchscreen Multi-Script Font**: Includes a lightweight subsetted DejaVu Sans Latin-Extended fallback font ([`screen/assets/latin-ext-fallback.ttf`](screen/assets/latin-ext-fallback.ttf), 65 KB, permissive Bitstream Vera / DejaVu license) paired with ZTE stock CJK glyphs so Polish diacritics render crisply without bloating router flash/RAM.
- **Fork-Aware Sync & Release System**: Dedicated `intl-vX.Y.Z-rN` release tags, `SHA256SUMS`, automated upstream sync PR workflow, and isolated `"intl"` update channel in `zte-agent` and `web-admin`.

## Supported Hardware & Firmware

| Component | Status |
|---|---|
| Router | ZTE U60 Pro (`MU5250`), hardware `MU5250_HW1.0` (Qualcomm SDX75, ZWRT / OpenWrt 23.05) |
| Primary Target Firmware | International / European `STD_PL_MU5250V1.0.0B02` |
| Unverified Firmware | Carrier-locked or domestic variants (`B27`/`B31`) may differ; B31 reportedly restricts web-triggered ADB |

## Quick Start (Prebuilt Installer / Router Plugin)

### Option 1: Desktop CLI Installer (Windows / macOS / Linux)

Download `OpenU60-Installer-Windows.exe`, `OpenU60-Installer-macOS-arm64.zip`, or `OpenU60-Installer-Linux-x64` from the fork's [GitHub Releases](https://github.com/Pietr/openu60/releases):

```powershell
# Windows (interactive menu with language prompt on first run)
.\OpenU60-Installer-Windows.exe

# Or pass language explicitly via CLI flag
.\OpenU60-Installer-Windows.exe --lang en-US status
.\OpenU60-Installer-Windows.exe --lang pl-PL backup
.\OpenU60-Installer-Windows.exe --lang en-US install
```

Menu workflow:
1. **Enable USB debugging (ADB)** — uses your stock ZTE web password once over LAN/USB.
2. **Back up router configuration** — saves UCI config, `/zteoverlay`, and `/data/openu60`.
3. **Full eMMC backup (optional)** — reads `mmcblk0boot0`, `mmcblk0boot1`, `mmcblk0` with per-chunk MD5 verification.
4. **Install / Update OpenU60** — preserves existing OpenU60 admin password when upgrading.
5. **Disable debug mode (Step 7)** — restores normal USB tethering once installation finishes.

### Option 2: On-Device via UFI-TOOLS or Root Shell

Using [`desktop/ufi-plugin/SIM随行-OpenU60安装.js`](desktop/ufi-plugin/SIM随行-OpenU60安装.js) or directly on the router shell:

```sh
curl -fsSL -o /tmp/openu60-netinstall.sh \
  https://github.com/Pietr/openu60/releases/download/router-update/openu60-netinstall.sh
OPENU60_LANG=en-US sh /tmp/openu60-netinstall.sh status
OPENU60_LANG=en-US sh /tmp/openu60-netinstall.sh install intl
```

## Accessing the Interfaces

- **Web Admin Panel**: `http://192.168.0.1:9090` (after signing in with your OpenU60 admin password).
- **Touchscreen UI**: Triple-press the physical **Power** button on the ZTE U60 Pro to switch between stock ZTE screen and `openu60-screen`.
- **Language Switching**:
  - **Web Admin**: Click the globe icon (`EN / PL / 中文`) in the header/sidebar.
  - **Touchscreen**: Swipe to **More -> Language** (globe icon) and select **English**, **Polski**, or **简体中文**.
  - **API**:
    ```sh
    curl -s http://192.168.0.1:9090/api/system/language
    ```

## Building & Validating from Source

See [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) for detailed toolchain setup. Quick checks:

```sh
# Validate all localization JSON bundles across components
python3 scripts/ci/check_i18n.py

# Build Web Admin SPA into zte-agent/web-dist/index.html
cd web-admin && npm ci && npm run build

# Build host installer
cd desktop/openu60-installer && cargo test && cargo build --release
```

## Fork Documentation

| Document | Description |
|---|---|
| [`README.pl.md`](README.pl.md) | Pełna dokumentacja użytkownika w języku polskim |
| [`README.zh-CN.md`](README.zh-CN.md) | 原版简体中文文档（上游基线参考） |
| [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) | Build environment, component layout, CI checks |
| [`docs/LOCALIZATION.md`](docs/LOCALIZATION.md) | i18n architecture, JSON locales, fonts, adding languages |
| [`docs/UPSTREAM_SYNC.md`](docs/UPSTREAM_SYNC.md) | Git remotes, `sync/upstream-main`, conflict-safe sync workflow |
| [`docs/RELEASES.md`](docs/RELEASES.md) | Fork versioning (`intl-vX.Y.Z-rN`), release workflow, SHA-256 |
| [`docs/UPDATING.md`](docs/UPDATING.md) | Safe router self-update, backups, rollback, channel separation |

## Acknowledgements & License

- Built on upstream **OpenU60** by [`Yakultt-t`](https://github.com/Yakultt-t/openu60) and upstream Web Admin / OpenWrt contributors.
- Screen Latin-Extended fallback font derived from **DejaVu Sans** (Bitstream Vera / DejaVu license, [`screen/assets/LICENSE.DejaVu.txt`](screen/assets/LICENSE.DejaVu.txt)).
- Licensed under the **MIT License** ([`LICENSE`](LICENSE)).
