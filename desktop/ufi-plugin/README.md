# UFI-TOOLS Plugin: OpenU60 International Installer & Updater

*Languages: English · [Polski](#polski) · [简体中文](#简体中文)*

For ZTE U60 Pro routers running [UFI-TOOLS](https://github.com/kanoqwq/UFI-TOOLS): install, update, or uninstall OpenU60 directly from the router web UI without a computer.

## Usage

1. Enable **Advanced Features** in UFI-TOOLS (root access required) and wait 1–2 minutes.
2. Import and enable [`SIM随行-OpenU60安装.js`](SIM随行-OpenU60安装.js) under **Plugins -> Add Plugin**.
3. Expand **OpenU60 International** at the bottom of the page, pick your language (**EN / PL / 中文**) and release source (**OpenU60 International Fork** or **Official Upstream**):
   - **Install / Reinstall**: sets up `zte-agent`, `openu60-screen`, and autostart, then displays the generated admin password once.
   - **Online Update**: updates the agent via `/api/update/*` with SHA-256 verification and automatic rollback.
   - **Uninstall**: restores the stock ZTE screen and hotspot mode while keeping `/data/openu60` settings.

## CLI Usage on Router Shell

```sh
curl -fsSL -o /tmp/openu60-netinstall.sh https://github.com/Pietr/openu60/releases/download/router-update/openu60-netinstall.sh
OPENU60_LANG=en-US sh /tmp/openu60-netinstall.sh install intl    # add noscreen to skip touchscreen UI
OPENU60_LANG=en-US sh /tmp/openu60-netinstall.sh ota             # online update
OPENU60_LANG=en-US sh /tmp/openu60-netinstall.sh status
```

---

## Polski

Dla routerów ZTE U60 Pro z zainstalowanym [UFI-TOOLS](https://github.com/kanoqwq/UFI-TOOLS): instalacja, aktualizacja i odinstalowanie OpenU60 bezpośrednio z przeglądarki bez użycia komputera.

1. Włącz **Funkcje zaawansowane (Advanced Features)** w UFI-TOOLS (wymaga uprawnień root) i odczekaj 1–2 minuty.
2. Zaimportuj plik [`SIM随行-OpenU60安装.js`](SIM随行-OpenU60安装.js) w zakładce **Wtyczki -> Dodaj wtyczkę**.
3. Rozwiń sekcję **OpenU60 International**, wybierz język (**EN / PL / 中文**) oraz źródło wydań (domyślnie fork `Pietr/openu60` lub upstream `Yakultt-t/openu60`).
4. Kliknij **Zainstaluj** (zachowuje hasło przy aktualizacji i nie modyfikuje oryginalnego firmware ZTE).

---

## 简体中文

给已安装 [UFI-TOOLS](https://github.com/kanoqwq/UFI-TOOLS) 的中兴 U60 Pro 用户提供免电脑安装、在线更新和卸载 OpenU60 的网页插件（支持 EN / PL / 中文 切换及 Fork / Upstream 源切换）：

1. 在 UFI-TOOLS 里打开「高级功能」（需要 root 权限），等待 1–2 分钟生效。
2. 在「插件 → 添加插件」中导入 [`SIM随行-OpenU60安装.js`](SIM随行-OpenU60安装.js) 并启用。
3. 展开卡片，选择语言（EN / PL / 中文）和更新源后即可安装、在线更新或卸载；`/data/openu60` 配置会完整保留。
