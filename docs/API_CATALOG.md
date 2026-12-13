# API Catalog for the Material Design Screen UI

Source of truth: `zte-agent/src/server.rs` (route table) and `zte-agent/src/screen_api.rs`.
This document classifies which endpoints the new MD3 screen UI (`screen/src/ui/`) may use.

Classification:

- **used** — already consumed by `screen/src/data.rs` or `screen/src/actions.rs` today.
- **candidate** — exists in the agent, useful for a screen, planned for the MD3 UI.
- **agent-extension** — screen-relevant feature that needs a new or extended agent route before the screen can show it. No fictional data: the screen shows nothing until the route exists.
- **out-of-scope** — exists but not suitable for the small 320x480 screen (desktop web-admin features, streaming, diagnostics terminals).

Auth: all routes except `POST /api/auth/login` and `GET /api/system/language` require the bearer token from `/tmp/openu60-local.token`. Base URL `http://127.0.0.1:9090`.

## Used today (keep working)

| Method | Path | Poll | Screen use |
|---|---|---|---|
| GET | `/api/call/status` | 1 s | ongoing call banner |
| GET | `/api/usb/status` | 2 s | USB mode tile |
| GET | `/api/network/signal` | 5 s | signal bars, band, operator |
| GET | `/api/call/missed` | 5 s | missed-call badge |
| GET | `/api/battery` | 15 s | battery ring/percent |
| GET | `/api/memory` | 15 s | memory card |
| GET | `/api/cpu` | 15 s | CPU card |
| GET | `/api/device/thermal` | 15 s | temperature chip |
| GET | `/api/data-plan` | 15 s | data usage card |
| GET/PUT | `/api/device/charge-control` | 15 s | bypass charge toggle |
| GET | `/api/device/charger` | 15 s | charger info |
| GET | `/api/wifi/status` | 15 s | Wi-Fi APs, clients |
| GET | `/api/wifi/wan/status` | 15 s | WAN uplink mode |
| GET | `/api/adblock/status` | 15 s | adblock tile |
| GET | `/api/push/status` | 15 s | push tile |
| GET | `/api/sms/capacity` | 15 s | storage bar |
| POST | `/api/sms/list` | on open | thread list / messages |
| GET | `/api/tunnel/status` | 15 s | watch-link chip |
| GET | `/api/system/time` | 60 s | clock |
| GET/PUT | `/api/screen/settings` | on change | brightness, timeout, theme, pin |
| PUT | `/api/screen/wallpaper` | on change | custom wallpaper upload |
| DELETE | `/api/screen/wallpaper` | on change | remove wallpaper |
| POST | `/api/screen/open` | event | wake screen |

## Candidate (MD3 UI may add, agent already serves)

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/device` | device info footer (model, fw) |
| GET | `/api/network/speed` / `/api/network/traffic` | live throughput sparkline |
| GET | `/api/network/clients` | device list screen |
| GET | `/api/network/lan-status` | LAN state chip |
| GET | `/api/sim/info` | SIM state, carrier, ICCID |
| PUT | `/api/modem/data` | mobile data on/off toggle |
| POST | `/api/modem/airplane` | airplane mode toggle |
| PUT | `/api/modem/network-mode` | 4G/5G SA/NSA selector |
| PUT | `/api/wifi/settings` | Wi-Fi SSID/password edit |
| GET/PUT | `/api/wifi/guest` | guest network toggle |
| POST/GET | `/api/wifi/wan/scan`, `/api/wifi/wan/connect` | uplink Wi-Fi selection |
| POST | `/api/sms/send`, `/api/sms/delete`, `/api/sms/read` | compose, delete, mark read |
| GET/PUT | `/api/doh/status`, `/api/doh/config` | DoH tile |
| GET/PUT | `/api/tailscale/status` | tailscale chip |
| GET/PUT | `/api/mihomo/status`, `/api/mihomo/settings` | proxy tile |
| GET/POST | `/api/update/status`, `/api/update/check` | update screen |
| GET/PUT | `/api/system/time`, `/api/system/timezones` | time settings |
| GET/PUT | `/api/device/auto-sleep`, `/api/device/fast-boot`, `/api/device/power-save` | power settings |
| GET/PUT | `/api/usb/mode`, `/api/usb/powerbank` | USB settings |
| GET/PUT | `/api/screen/settings` | MD3 settings screen |

## Agent-extension (screen shows nothing until the agent route exists)

- Screen-local "quick settings" persistence beyond `screen/settings` (e.g. per-tile ordering): no route today. The MD3 UI stores UI-only prefs locally instead.
- Cellular usage per app / per client: no route. Only plan-level `/api/data-plan` exists.
- Read-only RSSI history for a sparkline: no dedicated route; the UI builds it by polling `/api/network/signal`.

## Out-of-scope for the screen

Streaming endpoints (`/api/call/audio/*` beyond status), AT terminal (`/api/at/send`), STK menus, USSD sessions, scheduler jobs editor, port-forward and APN profile editors, diag log streaming, mihomo install/upload, live-activity registration, LAN file upload/download, speedtest runner. These stay web-admin only. The screen may surface a *status* chip where a GET exists (e.g. speedtest progress is not shown).

## Firmware requirements

Routes covered by the stock firmware are listed in `docs/openu60`. Routes added by this fork's agent (mihomo, tailscale, oos-policy, cell tools) must be feature-detected: the UI treats HTTP 404 as "feature absent" and hides the tile, never as an error toast.
