import Foundation

enum AppLang: String, CaseIterable, Identifiable {
    case enUs = "en-US"
    case plPl = "pl-PL"
    case zhCn = "zh-CN"

    var id: String { rawValue }

    var shortLabel: String {
        switch self {
        case .enUs: return "EN"
        case .plPl: return "PL"
        case .zhCn: return "中文"
        }
    }

    var displayName: String {
        switch self {
        case .enUs: return "English"
        case .plPl: return "Polski"
        case .zhCn: return "简体中文"
        }
    }

    static func resolve(_ raw: String?) -> AppLang {
        switch (raw ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "pl", "pl-pl", "pl_pl": return .plPl
        case "zh", "zh-cn", "zh_cn", "zh-hans": return .zhCn
        default: return .enUs
        }
    }
}

enum I18n {
    static func t(_ key: String, lang: AppLang) -> String {
        let map: [String: String]
        switch lang {
        case .enUs: map = en
        case .plPl: map = pl
        case .zhCn: map = zh
        }
        return map[key] ?? en[key] ?? key
    }

    static func tf(_ key: String, lang: AppLang, _ vars: [String: String]) -> String {
        var s = t(key, lang: lang)
        for (k, v) in vars {
            s = s.replacingOccurrences(of: "{\(k)}", with: v)
        }
        return s
    }

    private static let en: [String: String] = [
        "app.title": "OpenU60 Toolkit",
        "app.subtitle": "Connect your ZTE U60 Pro to this Mac via USB, then follow these 4 steps: Enable ADB -> Backup -> Install OpenU60 -> Pair.",
        "lang.label": "Language",
        "lang.firstRunTitle": "Choose Language",
        "lang.firstRunDesc": "Select the display language for OpenU60 Toolkit (saved across launches).",
        "lang.confirm": "Confirm",

        "chip.connected": "Router Connected",
        "chip.disconnected": "Router Disconnected",
        "chip.running": "OpenU60 Running",
        "chip.stopped": "OpenU60 Installed (Stopped)",
        "chip.absent": "OpenU60 Not Installed",
        "chip.fotaOff": "FOTA Disabled",
        "chip.fotaOn": "FOTA Enabled",

        "adb.missing": "adb (Android Debug Bridge) was not found; needed to communicate with the router over USB.",
        "adb.installCmd": "Run this command in Terminal, then reopen this app:",
        "adb.copyCmd": "Copy Command",

        "step1.title": "1. Enable USB Debugging (ADB)",
        "step1.done": "Connected to router via USB; you can skip this step.",
        "step1.desc": "Connect Mac to router Wi-Fi (or USB), then enter the stock ZTE web admin password (printed on the router label). Used once, never saved.",
        "step1.gw": "Router Address",
        "step1.pw": "ZTE Admin Password",
        "step1.btn": "Enable",
        "step1.waiting": "Enabled; waiting for USB ADB (~10 s)...",
        "step1.connected": "Connected to router over USB.",
        "step1.timeout": "Debug mode enabled, but macOS has not detected ADB yet. Use a data-capable USB cable or try another port.",

        "step2.title": "2. Backup",
        "step2.picker": "Mode",
        "step2.cfg": "Configuration backup (a few MB, takes seconds)",
        "step2.full": "Full eMMC backup (~7.6 GB, ~15 min)",
        "step2.fullDesc": "Reads raw eMMC block devices and verifies every chunk by MD5 (~8 GB free space needed).",
        "step2.cfgDesc": "Saves device info, partition table, full UCI config, /zteoverlay, and OpenU60 data (contains Wi-Fi passwords; store safely).",
        "step2.btn": "Choose Folder & Back Up...",
        "step2.saved": "Saved backup to \"{name}\". Next: Step 3 below.",
        "step2.prompt": "Back Up Here",
        "step2.folderPrefix": "U60-Backup",
        "step2.alertTitle": "Full backup takes ~15 minutes",
        "step2.alertStart": "Start",
        "step2.alertBody": "Reads full router storage (~7.6 GB) over USB with MD5 checks:\n- Do not unplug USB or power off router\n- Keep Mac lid open (sleep is inhibited)\n- Ensure ~8 GB free disk space",

        "step3.title": "3. Install OpenU60 Software",
        "step3.keepPw": "Keep existing OpenU60 admin password (keeps paired clients logged in)",
        "step3.pwLabel": "OpenU60 Admin Password",
        "step3.pwRegen": "Generate New",
        "step3.pwRule": "8-64 ASCII letters, digits, or - _ .",
        "step3.pwHint": "Required when opening Web Admin (port 9090) or pairing companion apps; displayed once after install.",
        "step3.note": "Includes Web Admin (EN/PL/中文), touchscreen UI (EN/PL/中文), and fork update channel.",
        "step3.update": "Update",
        "step3.install": "Install",
        "step3.confirmUpdate": "Update OpenU60 on this router?",
        "step3.confirmInstall": "Install OpenU60 on this router?",
        "step3.msgNoBackup": "Disables ZTE FOTA updates & cloud telemetry (stock FOTA overwrites OpenU60), installs OpenU60, and configures autostart. Existing SMS/calls/network settings stay intact.\n\nNo backup created in this session yet — backing up first is recommended.",
        "step3.msgBacked": "Disables ZTE FOTA updates & cloud telemetry (stock FOTA overwrites OpenU60), installs OpenU60, and configures autostart. Existing SMS/calls/network settings stay intact.",

        "step4.title": "4. Connect & Configure",
        "step4.l1": "1. Connect your phone or computer to router Wi-Fi (or scan the QR code on the screen).",
        "step4.l2": "2. Open Web Admin at http://192.168.0.1:9090 (or triple-press Power key for OpenU60 touchscreen UI).",
        "step4.l3": "3. Sign in with the OpenU60 admin password above.",
        "step4.ready": "Router agent is running and ready.",

        "step5.title": "Uninstall (Optional)",
        "step5.desc": "Stops and removes OpenU60, restoring stock ZTE screen & hotspot mode.",
        "step5.btn": "Uninstall...",
        "step5.confirmTitle": "Uninstall OpenU60 from this U60 Pro?",
        "step5.confirmBtn": "Uninstall",
        "step5.confirmMsg": "Router returns to normal mode; data in /data/openu60 is kept.",

        "pw.title": "Save OpenU60 Admin Password",
        "pw.copy": "Copy Password",
        "pw.done": "Done",
        "pw.body": "Use this password in Web Admin (port 9090) or companion apps:\n\n{pw}\n\nStored only on the router; it will not be shown again.",

        "log.title": "Progress",
        "log.copy": "Copy Log",
        "log.clear": "Clear",
        "log.preparing": "Preparing...",
        "log.step": "Step {n}/{total}: {title}",
        "log.silent": "No new output for {min} min. Router may still be busy; if stalled >5 min, check the USB cable.",
        "log.keepCable": "Do not unplug the USB cable or close the Mac.",
        "log.readProgress": "Read {done} / {total} GB",
        "log.soon": " · almost done",
        "log.eta": " · ~{min} min left",
        "log.startPrefix": "Start: ",
        "log.done": "Done",
        "log.failed": "Failed (exit code {code})",
        "log.execFail": "Failed to start script: {err}",
        "cmd.backup-config": "Configuration Backup",
        "cmd.backup-full": "Full Storage Backup",
        "cmd.install": "Install OpenU60",
        "cmd.uninstall": "Uninstall OpenU60",
        "cmd.status": "Read Status",
        "common.cancel": "Cancel",

        "web.noParams": "Router returned no login parameters; confirm address {gw} and connection.",
        "web.badPw": "Incorrect admin password, or temporarily locked.",
        "web.badUrl": "Invalid address: {gw}",
        "web.connErr": "Cannot reach http://{gw}: {err}",
        "web.badResp": "Unrecognized router response.",
        "web.rejected": "Router rejected request (error {code})."
    ]

    private static let pl: [String: String] = [
        "app.title": "OpenU60 Toolkit",
        "app.subtitle": "Podłącz ZTE U60 Pro do Maca przez USB i wykonaj 4 kroki: Włącz ADB -> Kopia -> Instalacja OpenU60 -> Połączenie.",
        "lang.label": "Język",
        "lang.firstRunTitle": "Wybierz język",
        "lang.firstRunDesc": "Wybierz język interfejsu OpenU60 Toolkit (zapisany na stałe).",
        "lang.confirm": "Zatwierdź",

        "chip.connected": "Router połączony",
        "chip.disconnected": "Router rozłączony",
        "chip.running": "OpenU60 działa",
        "chip.stopped": "OpenU60 zainstalowany (zatrzymany)",
        "chip.absent": "OpenU60 nie zainstalowano",
        "chip.fotaOff": "FOTA wyłączone",
        "chip.fotaOn": "FOTA włączone",

        "adb.missing": "Nie znaleziono adb (Android Debug Bridge), wymaganego do komunikacji z routerem przez USB.",
        "adb.installCmd": "Uruchom to polecenie w Terminalu, a następnie otwórz aplikację ponownie:",
        "adb.copyCmd": "Kopiuj polecenie",

        "step1.title": "1. Włącz debugowanie USB (ADB)",
        "step1.done": "Połączono z routerem przez USB; możesz pominąć ten krok.",
        "step1.desc": "Połącz Maca z Wi-Fi routera (lub USB), podaj hasło administratora panelu ZTE (z naklejki na routerze). Użyte raz, niezapisywane.",
        "step1.gw": "Adres routera",
        "step1.pw": "Hasło administratora ZTE",
        "step1.btn": "Włącz",
        "step1.waiting": "Włączono; oczekiwanie na wykrycie USB ADB (~10 s)...",
        "step1.connected": "Połączono z routerem przez USB.",
        "step1.timeout": "Tryb debugowania włączony, ale macOS nie widzi jeszcze ADB. Sprawdź kabel danych USB lub inny port.",

        "step2.title": "2. Kopia zapasowa",
        "step2.picker": "Tryb",
        "step2.cfg": "Kopia konfiguracji (kilka MB, trwa sekundy)",
        "step2.full": "Pełna kopia eMMC (~7.6 GB, ~15 min)",
        "step2.fullDesc": "Odczytuje całą pamięć eMMC i weryfikuje każdy blok sumą MD5 (wymagane ok. 8 GB wolnego miejsca).",
        "step2.cfgDesc": "Zapisuje dane urządzenia, układ partycji, konfigurację UCI, /zteoverlay i dane OpenU60 (zawiera hasła Wi-Fi).",
        "step2.btn": "Wybierz folder i wykonaj kopię...",
        "step2.saved": "Zapisano kopię w „{name}”. Dalej: krok 3 poniżej.",
        "step2.prompt": "Zapisz tutaj",
        "step2.folderPrefix": "U60-Backup",
        "step2.alertTitle": "Pełna kopia zajmie ok. 15 minut",
        "step2.alertStart": "Rozpocznij",
        "step2.alertBody": "Odczytuje pełną pamięć routera (~7.6 GB) przez USB z weryfikacją MD5:\n- Nie odłączaj kabla USB ani nie wyłączaj routera\n- Nie zamykaj pokrywy Maca (uśpienie jest zablokowane)\n- Przygotuj ok. 8 GB wolnego miejsca",

        "step3.title": "3. Zainstaluj oprogramowanie OpenU60",
        "step3.keepPw": "Zachowaj obecne hasło OpenU60 (klienci nie utracą dostępu)",
        "step3.pwLabel": "Hasło administratora OpenU60",
        "step3.pwRegen": "Losuj nowe",
        "step3.pwRule": "8-64 znaków ASCII (litery, cyfry lub - _ .)",
        "step3.pwHint": "Wymagane w panelu WWW (port 9090) i aplikacjach; zostanie pokazane raz po instalacji.",
        "step3.note": "Zawiera panel WWW (EN/PL/中文), ekran dotykowy (EN/PL/中文) i kanał aktualizacji forka.",
        "step3.update": "Aktualizuj",
        "step3.install": "Zainstaluj",
        "step3.confirmUpdate": "Zaktualizować OpenU60 na tym routerze?",
        "step3.confirmInstall": "Zainstalować OpenU60 na tym routerze?",
        "step3.msgNoBackup": "Wyłącza aktualizacje FOTA i telemetrię ZTE (FOTA nadpisuje OpenU60), instaluje OpenU60 i ustawia autostart. SMS, połączenia i sieć pozostają bez zmian.\n\nNie wykonano jeszcze kopii zapasowej w tej sesji — zalecamy wykonać ją najpierw.",
        "step3.msgBacked": "Wyłącza aktualizacje FOTA i telemetrię ZTE (FOTA nadpisuje OpenU60), instaluje OpenU60 i ustawia autostart. SMS, połączenia i sieć pozostają bez zmian.",

        "step4.title": "4. Połączenie i konfiguracja",
        "step4.l1": "1. Połącz telefon lub komputer z Wi-Fi routera (lub zeskanuj kod QR na ekranie).",
        "step4.l2": "2. Otwórz panel WWW pod adresem http://192.168.0.1:9090 (lub naciśnij 3× zasilanie dla ekranu OpenU60).",
        "step4.l3": "3. Zaloguj się ustawionym wyżej hasłem OpenU60.",
        "step4.ready": "Agent na routerze działa i jest gotowy.",

        "step5.title": "Odinstalowanie (opcjonalne)",
        "step5.desc": "Zatrzymuje i usuwa OpenU60, przywracając fabryczny ekran ZTE i tryb hotspota.",
        "step5.btn": "Odinstaluj...",
        "step5.confirmTitle": "Odinstalować OpenU60 z tego U60 Pro?",
        "step5.confirmBtn": "Odinstaluj",
        "step5.confirmMsg": "Router wróci do normalnego trybu; dane w /data/openu60 pozostaną zachowane.",

        "pw.title": "Zapisz hasło administratora OpenU60",
        "pw.copy": "Kopiuj hasło",
        "pw.done": "Gotowe",
        "pw.body": "Użyj tego hasła w panelu WWW (port 9090) lub aplikacjach:\n\n{pw}\n\nHasło jest zapisane tylko na routerze i nie pojawi się ponownie.",

        "log.title": "Postęp",
        "log.copy": "Kopiuj log",
        "log.clear": "Wyczyść",
        "log.preparing": "Przygotowanie...",
        "log.step": "Krok {n}/{total}: {title}",
        "log.silent": "Brak postępu od {min} min. Router nadal pracuje; jeśli brak zmian przez >5 min, sprawdź kabel USB.",
        "log.keepCable": "Nie odłączaj kabla USB ani nie zamykaj Maca.",
        "log.readProgress": "Odczytano {done} / {total} GB",
        "log.soon": " · prawie gotowe",
        "log.eta": " · ok. {min} min pozostało",
        "log.startPrefix": "Start: ",
        "log.done": "Gotowe",
        "log.failed": "Błąd (kod wyjścia {code})",
        "log.execFail": "Nie udało się uruchomić skryptu: {err}",
        "cmd.backup-config": "Kopia konfiguracji",
        "cmd.backup-full": "Pełna kopia pamięci",
        "cmd.install": "Instalacja OpenU60",
        "cmd.uninstall": "Odinstalowanie OpenU60",
        "cmd.status": "Odczyt statusu",
        "common.cancel": "Anuluj",

        "web.noParams": "Router nie zwrócił parametrów logowania; sprawdź adres {gw} i połączenie.",
        "web.badPw": "Nieprawidłowe hasło administratora lub tymczasowa blokada.",
        "web.badUrl": "Nieprawidłowy adres: {gw}",
        "web.connErr": "Nie można połączyć z http://{gw}: {err}",
        "web.badResp": "Nieczytelna odpowiedź routera.",
        "web.rejected": "Router odrzucił żądanie (błąd {code})."
    ]

    private static let zh: [String: String] = [
        "app.title": "U60 Pro 刷机助手",
        "app.subtitle": "用 USB 线把中兴 U60 Pro 连到这台 Mac，按顺序做下面四步：开启调试 → 备份 → 安装 U60 Pro 软件 → 连接配对。",
        "lang.label": "语言",
        "lang.firstRunTitle": "选择语言",
        "lang.firstRunDesc": "选择 U60 刷机助手的显示语言（将永久保存）。",
        "lang.confirm": "确认",

        "chip.connected": "路由器已连接",
        "chip.disconnected": "路由器未连接",
        "chip.running": "OpenU60 运行中",
        "chip.stopped": "OpenU60 已安装（未运行）",
        "chip.absent": "未安装 OpenU60",
        "chip.fotaOff": "固件升级已关",
        "chip.fotaOn": "固件升级开着",

        "adb.missing": "没有找到 adb（安卓调试工具，用来通过 USB 和路由器通信）。",
        "adb.installCmd": "在「终端」里运行下面这行安装，然后重新打开本应用：",
        "adb.copyCmd": "复制命令",

        "step1.title": "① 开启 USB 调试",
        "step1.done": "已经通过 USB 连上路由器，可以跳过这一步。",
        "step1.desc": "Mac 先连上路由器的 Wi-Fi（或用 USB 线），输入中兴网页后台的管理员密码（默认印在路由器标签上）。密码只用这一次，不会保存。",
        "step1.gw": "路由器地址",
        "step1.pw": "中兴后台管理员密码",
        "step1.btn": "开启",
        "step1.waiting": "已开启，正在等路由器出现在 USB 上（约 10 秒）…",
        "step1.connected": "已通过 USB 连上路由器。",
        "step1.timeout": "调试模式已打开，但这台 Mac 还没通过 USB 看到路由器。请确认 USB 线能传数据，换个 USB 口再试。",

        "step2.title": "② 备份",
        "step2.picker": "内容",
        "step2.cfg": "配置备份（几 MB，几秒钟）",
        "step2.full": "完整备份（整块存储约 7.6 GB，15 分钟左右）",
        "step2.fullDesc": "逐块读出路由器的整块存储并逐块校验，出问题时可以整机恢复。需要约 8 GB 空闲空间。",
        "step2.cfgDesc": "设备信息、分区表、全部系统配置、/etc 持久分区和 OpenU60 数据。里面有 Wi-Fi 密码等信息，请妥善保存。",
        "step2.btn": "选择保存位置并备份…",
        "step2.saved": "备份已保存到“{name}”。下一步：在下面 ③ 安装 OpenU60 软件。",
        "step2.prompt": "备份到这里",
        "step2.folderPrefix": "U60-Backup",
        "step2.alertTitle": "完整备份大约需要 15 分钟",
        "step2.alertStart": "开始",
        "step2.alertBody": "要把路由器的整块存储（约 7.6 GB）通过 USB 读出来，每一块都会校验。进行中请：\n• 不要拔 USB 线，不要关路由器\n• 不要合上 Mac 的盖子（助手会阻止 Mac 自动休眠）\n• 准备好约 8 GB 空闲空间",

        "step3.title": "③ 安装 OpenU60 软件",
        "step3.keepPw": "保留现在的 OpenU60 密码（已配对客户端不用重新登录）",
        "step3.pwLabel": "OpenU60 密码",
        "step3.pwRegen": "换一个",
        "step3.pwRule": "8 到 64 位，只能用字母、数字和 - _ .",
        "step3.pwHint": "登录网页控制台（9090 端口）或配套客户端时要输入这个密码，安装完成后会再提示一次。",
        "step3.note": "包含多语言网页控制台、触摸屏界面（EN/PL/中文）和分支在线更新通道。",
        "step3.update": "更新",
        "step3.install": "安装",
        "step3.confirmUpdate": "更新这台路由器上的 OpenU60 软件？",
        "step3.confirmInstall": "给这台路由器安装 OpenU60 软件？",
        "step3.msgNoBackup": "会关闭中兴的固件自动升级和云服务（固件升级会把 OpenU60 冲掉），然后装上 OpenU60 并设置开机自启。原来的短信、通话和网络设置不受影响。\n\n你在这次还没有做备份，建议先做一次。",
        "step3.msgBacked": "会关闭中兴的固件自动升级和云服务（固件升级会把 OpenU60 冲掉），然后装上 OpenU60 并设置开机自启。原来的短信、通话和网络设置不受影响。",

        "step4.title": "④ 连接与使用",
        "step4.l1": "1. 手机或电脑连上路由器的 Wi-Fi（可以扫路由器屏幕上的 Wi-Fi 二维码）。",
        "step4.l2": "2. 打开网页控制台 http://192.168.0.1:9090（或连按三下电源键切换到触摸屏界面）。",
        "step4.l3": "3. 输入上面设置的 OpenU60 密码完成登录。",
        "step4.ready": "路由器这边已经准备好了。",

        "step5.title": "卸载（可选）",
        "step5.desc": "停止并移除 OpenU60，路由器回到普通热点模式。",
        "step5.btn": "卸载…",
        "step5.confirmTitle": "从这台 U60 Pro 卸载 OpenU60？",
        "step5.confirmBtn": "卸载",
        "step5.confirmMsg": "路由器会切回普通热点模式，/data/openu60 里的数据会保留。",

        "pw.title": "请记下 OpenU60 密码",
        "pw.copy": "复制密码",
        "pw.done": "好了",
        "pw.body": "用这个密码登录网页控制台（9090 端口）或配套客户端：\n\n{pw}\n\n这个密码只保存在路由器上，这里不会再显示。",

        "log.title": "进度",
        "log.copy": "复制日志",
        "log.clear": "清空",
        "log.preparing": "准备中…",
        "log.step": "第 {n}/{total} 步：{title}",
        "log.silent": "已经 {min} 分钟没有新进度了。路由器可能还在处理，请再等一等；如果超过 5 分钟仍没变化，检查 USB 线。",
        "log.keepCable": "请不要拔 USB 线，也不要合上 Mac。",
        "log.readProgress": "已读取 {done} / {total} GB",
        "log.soon": " · 马上就好",
        "log.eta": " · 预计还要 {min} 分钟",
        "log.startPrefix": "▶︎ 开始：",
        "log.done": "完成",
        "log.failed": "失败（退出码 {code}）",
        "log.execFail": "无法启动安装脚本：{err}",
        "cmd.backup-config": "配置备份",
        "cmd.backup-full": "完整备份",
        "cmd.install": "安装 OpenU60 软件",
        "cmd.uninstall": "卸载 OpenU60",
        "cmd.status": "读取状态",
        "common.cancel": "取消",

        "web.noParams": "路由器没有返回登录参数，确认地址是 {gw} 并且这台 Mac 连着它。",
        "web.badPw": "后台密码不对，或者登录次数太多被暂时锁定了。",
        "web.badUrl": "地址无效：{gw}",
        "web.connErr": "连不上 http://{gw}：{err}",
        "web.badResp": "路由器的回应看不懂。",
        "web.rejected": "路由器拒绝了请求（错误 {code}）。"
    ]
}
