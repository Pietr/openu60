# Localization Architecture — OpenU60 International

All user-visible strings across OpenU60 International support three languages:
- **`en-US` (English)** — default and fallback language
- **`pl-PL` (Polski)** — natural technical Polish (`ą, ć, ę, ł, ń, ó, ś, ź, ż`)
- **`zh-CN` (简体中文)** — upstream original Chinese strings preserved

## 1. Translation Catalog Layout

```
locales/
├── agent/
│   ├── en-US.json
│   ├── pl-PL.json
│   └── zh-CN.json
├── screen/
│   ├── en-US.json
│   ├── pl-PL.json
│   └── zh-CN.json
├── web-admin/
│   ├── en-US.json
│   ├── pl-PL.json
│   └── zh-CN.json
└── installer/
    ├── en-US.json
    ├── pl-PL.json
    └── zh-CN.json
```

Each component embeds its JSON files at compile time (`include_str!` in Rust, Vite JSON module import in `web-admin`) so single-binary deployments on the router require zero external runtime file lookups that could fail during partial updates.

## 2. Shared Language Persistence on the Router

- **Storage path**: `/data/openu60/language.json`
  ```json
  {
    "language": "en-US",
    "configured": true,
    "updated_at": 1735689600
  }
  ```
- **API endpoints (`zte-agent/src/server.rs`)**:
  - `GET /api/system/language` — returns `{ "language": "en-US" | "pl-PL" | "zh-CN", "configured": bool, "updated_at": number }`
  - `PUT /api/system/language` — validates, persists atomically (`language.json.tmp` + `rename`) to `/data/openu60/language.json`, and returns updated state.
- **First-run behavior**:
  - When `language.json` does not exist yet (`configured: false`), both the touchscreen (`View::LanguageSetup` in `screen/src/main.rs`) and Web Admin (`FirstRunLanguageModal` in `web-admin/src/i18n/index.tsx`) prompt the user once with **English** pre-selected.
  - Once confirmed, `configured` becomes `true`. Reboots, agent restarts, and OTA updates **never** overwrite `/data/openu60/language.json` (`zte-agent/src/update.rs` backs up and restores `language.json` across upgrades).
- **Live synchronization**:
  - Switching language in Web Admin persists via `PUT /api/system/language`, updates `localStorage` (`openu60_lang`, `openu60_lang_configured`), and swaps React context strings instantly without reboot or logout.
  - `openu60-screen` reloads `/data/openu60/language.json` cleanly when changed in Settings or when Web Admin updates it on the router.

## 3. Touchscreen Font Rendering (`screen/src/gfx.rs`)

Stock ZTE firmware ships a CJK font lacking Latin-Extended diacritics (`ą, ć, ę, ł, ń, ó, ś, ź, ż`). To render Polish cleanly while keeping the binary small for router flash:

- [`screen/assets/latin-ext-fallback.ttf`](../screen/assets/latin-ext-fallback.ttf) (~65 KB): subsetted DejaVu Sans (Apache/Bitstream Vera compatible license, see [`screen/assets/LICENSE.DejaVu.txt`](../screen/assets/LICENSE.DejaVu.txt)) covering Basic Latin, Latin-1 Supplement, Latin Extended-A/B, General Punctuation, Currency, Arrows, and Geometric/Misc Symbols (`U+0020–U+024F`, etc.).
- Embedded cleanly via `include_bytes!("../assets/latin-ext-fallback.ttf")` and queried per glyph in `screen/src/gfx.rs` when stock system fonts lack a glyph or for Latin-Extended characters.

## 4. Desktop & CLI Persistence

- **`desktop/openu60-installer/`**: saves choice in `<user_data_dir>/OpenU60/language.txt` (`%LOCALAPPDATA%\OpenU60` on Windows, `~/Library/Application Support/OpenU60` on macOS, `~/.local/share/openu60` on Linux). Override temporarily with `--lang pl-PL` or `OPENU60_LANG=pl-PL`, or change in menu option `L`.
- **`desktop/U60Toolkit/`**: persists in macOS `UserDefaults` (`openu60_lang`, `openu60_lang_configured`), passes `OPENU60_LANG` to `Resources/payload/u60.sh`.
- **`desktop/ufi-plugin/` & `openu60-netinstall.sh`**: persists in browser `localStorage` (`openu60_ufi_lang`) and passes `OPENU60_LANG` to the shell script (which also reads `/data/openu60/language.json` if already configured on router).

## 5. Adding or Editing Translations

1. Add the key to **`en-US.json`** first (this is the authoritative schema & fallback table).
2. Add natural, idiomatic translations to **`pl-PL.json`** and **`zh-CN.json`**.
3. Keep all `{placeholder}` names identical across all three files.
4. **Do NOT translate** protocol names, API paths, AT commands, hardware bands/metrics (`LTE`, `5G`, `NR`, `VoLTE`, `APN`, `RSRP`, `RSRQ`, `SINR`, `IMEI`, `DNS`, `DHCP`, `Wi-Fi`, `Tailscale`, `Mihomo`, `ADB`).
5. Preserve consistent Polish technical terms:
   - `Network` -> `Sieć`
   - `Signal strength` -> `Siła sygnału`
   - `Connected devices` -> `Podłączone urządzenia`
   - `Charging limit` -> `Limit ładowania`
   - `Battery bypass` -> `Zasilanie bezpośrednie`
   - `Cell Lock` -> `Blokada komórki`
   - `Band Lock` -> `Blokada pasm`
   - `Reboot` -> `Uruchom ponownie`
   - `Factory reset` -> `Przywróć ustawienia fabryczne`
6. Run validation:
   ```sh
   python3 scripts/ci/check_i18n.py
   ```
