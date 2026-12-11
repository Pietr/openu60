//<script>
// OpenU60 International Install & Update — UFI-TOOLS plugin (ZTE U60 Pro)
// Downloads signed/checksummed release packages directly on the router (requires UFI-TOOLS root).
(() => {
    const FORK_BASE = "https://github.com/Pietr/openu60/releases/download/router-update"
    const UPSTREAM_BASE = "https://github.com/Yakultt-t/openu60/releases/download/router-update"
    const SCRIPT = "/tmp/openu60-netinstall.sh"
    const LOG = "/tmp/openu60-netinstall.log"
    const PATHS = "export PATH=/usr/sbin:/usr/bin:/sbin:/bin:$PATH;"
    const STORAGE_LANG = "openu60_ufi_lang"
    const STORAGE_SRC = "openu60_ufi_source"

    const I18N = {
        "en-US": {
            cardTitle: "OpenU60 International",
            langLabel: "Language:",
            srcLabel: "Release source:",
            srcFork: "OpenU60 International Fork (Pietr/openu60)",
            srcUpstream: "Official Upstream (Yakultt-t/openu60)",
            loading: "Loading…",
            latestFail: "Failed to check (router offline?)",
            notInstalled: "Not installed",
            installedLabel: "Installed",
            running: "Running",
            stopped: "Stopped",
            devBuild: "Custom build",
            deviceRow: "Device",
            latestRow: "Latest release",
            screenRow: "Touchscreen UI",
            screenYes: "Installed (triple-press Power key to switch)",
            screenNo: "Not installed",
            reinstall: "Reinstall",
            install: "Install",
            otaTo: "Online update to ",
            needRoot: "Root required: enable Advanced Features in UFI-TOOLS and wait 1–2 min.",
            readFail: "Read failed: ",
            pwTitle: "OpenU60 Admin Password (shown once)",
            pwHint: "Save this password. Use it in OpenU60 Web Admin (port 9090) or companion apps.",
            copy: "Copy",
            copied: "Copied",
            copyFail: "Copy failed; copy manually",
            savedClose: "I have saved it",
            startFail: "Failed to start: ",
            doneWord: "Done",
            failedToast: "Incomplete; check log",
            doneToast: "Complete",
            confirmInstall: "Install or update OpenU60?\n\nStock ZTE auto-update will be disabled (firmware updates overwrite OpenU60). Existing password stays preserved.",
            confirmOta: "Run online update?\n\nRouter downloads package (~9 MB), verifies checksums, restarts agent (~1 min outage), and auto-rolls back if startup fails.",
            confirmUninstall: "Uninstall OpenU60?\n\nRestores stock ZTE screen & hotspot mode; /data/openu60 data is kept.",
            jobInstall: "Installing OpenU60",
            jobOta: "Updating OpenU60",
            jobUninstall: "Uninstalling OpenU60",
            noscreen: "Skip touchscreen UI (check if using another screen plugin)",
            otaTip: "Newer version available, but installed build does not support online OTA: click Reinstall once (password preserved).",
            footer: "After install, open Web Admin on port 9090. Source & docs: ",
            btnOta: "Online Update",
            btnRefresh: "Refresh Status",
            btnUninstall: "Uninstall"
        },
        "pl-PL": {
            cardTitle: "OpenU60 International",
            langLabel: "Język:",
            srcLabel: "Źródło wydań:",
            srcFork: "Fork OpenU60 International (Pietr/openu60)",
            srcUpstream: "Oficjalny Upstream (Yakultt-t/openu60)",
            loading: "Wczytywanie…",
            latestFail: "Błąd sprawdzania (brak internetu?)",
            notInstalled: "Nie zainstalowano",
            installedLabel: "Zainstalowano",
            running: "Działa",
            stopped: "Zatrzymany",
            devBuild: "Własna kompilacja",
            deviceRow: "Urządzenie",
            latestRow: "Najnowsza wersja",
            screenRow: "Ekran dotykowy",
            screenYes: "Zainstalowany (3× przycisk zasilania przełącza)",
            screenNo: "Nie zainstalowano",
            reinstall: "Przeinstaluj",
            install: "Zainstaluj",
            otaTo: "Aktualizuj online do ",
            needRoot: "Wymagany root: włącz Funkcje zaawansowane w UFI-TOOLS i odczekaj 1–2 min.",
            readFail: "Błąd odczytu: ",
            pwTitle: "Hasło administratora OpenU60 (pokazane raz)",
            pwHint: "Zapisz to hasło. Użyjesz go w panelu WWW (port 9090) oraz aplikacji.",
            copy: "Kopiuj",
            copied: "Skopiowano",
            copyFail: "Błąd kopiowania; przepisz ręcznie",
            savedClose: "Zapisano, zamknij",
            startFail: "Błąd uruchamiania: ",
            doneWord: "Gotowe",
            failedToast: "Nie ukończono, sprawdź log",
            doneToast: "Ukończono",
            confirmInstall: "Zainstalować lub zaktualizować OpenU60?\n\nAutomatyczna aktualizacja FOTA ZTE zostanie wyłączona. Istniejące hasło zostanie zachowane.",
            confirmOta: "Wykonać aktualizację online?\n\nRouter pobierze paczkę (~9 MB), sprawdzi sumę SHA-256, zrestartuje agenta (~1 min) i automatycznie wycofa zmiany w razie awarii.",
            confirmUninstall: "Odinstalować OpenU60?\n\nPrzywraca fabryczny ekran ZTE i tryb hotspota; dane w /data/openu60 pozostają.",
            jobInstall: "Instalacja OpenU60",
            jobOta: "Aktualizacja OpenU60",
            jobUninstall: "Odinstalowanie OpenU60",
            noscreen: "Pomiń interfejs dotykowy (zaznacz, jeśli używasz innego pluginu ekranu)",
            otaTip: "Dostępna nowsza wersja, ale obecna kompilacja nie obsługuje OTA: kliknij Przeinstaluj raz (hasło zostaje).",
            footer: "Po instalacji otwórz panel WWW na porcie 9090. Kod i dokumentacja: ",
            btnOta: "Aktualizuj online",
            btnRefresh: "Odśwież status",
            btnUninstall: "Odinstaluj"
        },
        "zh-CN": {
            cardTitle: "SIM 随行 / OpenU60 International",
            langLabel: "语言：",
            srcLabel: "更新源：",
            srcFork: "国际版 Fork（Pietr/openu60）",
            srcUpstream: "原作者 Upstream（Yakultt-t/openu60）",
            loading: "读取中…",
            latestFail: "读取失败（路由器连不上 GitHub？）",
            notInstalled: "未安装",
            installedLabel: "已安装",
            running: "运行中",
            stopped: "没有运行",
            devBuild: "自己编译的开发版",
            deviceRow: "设备",
            latestRow: "最新版本",
            screenRow: "触摸屏程序",
            screenYes: "已安装（连按三下电源键切换）",
            screenNo: "未安装",
            reinstall: "重新安装",
            install: "安装",
            otaTo: "在线更新到 ",
            needRoot: "需要 root：请先在 UFI-TOOLS 里打开「高级功能」，等 1–2 分钟后再刷新。",
            readFail: "读取失败：",
            pwTitle: "OpenU60 密码（只显示这一次）",
            pwHint: "请抄下来保存，用于登录网页控制台（9090 端口）或配套客户端。",
            copy: "复制",
            copied: "已复制",
            copyFail: "复制失败，请手动抄写",
            savedClose: "我已保存",
            startFail: "启动失败：",
            doneWord: "完成",
            failedToast: "没有完成，请看日志",
            doneToast: "完成",
            confirmInstall: "安装或更新 OpenU60？\n\n会关闭中兴固件自动升级（升级会把 OpenU60 冲掉）。已有的管理密码会保留。",
            confirmOta: "在线更新 OpenU60？\n\n路由器会下载新版本（约 9 MB）、核对校验后重启服务（中断约 1 分钟）；若启动失败会自动恢复旧版本。",
            confirmUninstall: "卸载 OpenU60？\n\n路由器会恢复原厂屏幕和热点模式；/data/openu60 里的数据保留。",
            jobInstall: "安装 OpenU60",
            jobOta: "在线更新 OpenU60",
            jobUninstall: "卸载 OpenU60",
            noscreen: "不装触摸屏程序（已经用了别的屏幕插件时勾选）",
            otaTip: "有新版本，但这台路由器上的版本还不支持在线更新：点「重新安装」更新一次（保留密码），以后就能在线更新。",
            footer: "装好后用浏览器打开 9090 端口控制台。说明和源码：",
            btnOta: "在线更新",
            btnRefresh: "刷新状态",
            btnUninstall: "卸载"
        }
    }

    let lang = localStorage.getItem(STORAGE_LANG) || "en-US"
    if (!I18N[lang]) lang = "en-US"
    let source = localStorage.getItem(STORAGE_SRC) || "fork"

    const t = (k) => (I18N[lang] && I18N[lang][k]) || I18N["en-US"][k] || k
    const baseUrl = () => (source === "upstream" ? UPSTREAM_BASE : FORK_BASE)
    const repoSlug = () => (source === "upstream" ? "Yakultt-t/openu60" : "Pietr/openu60")
    const envPrefix = () => `OPENU60_LANG='${lang}' OPENU60_BASE='${baseUrl()}'`
    const fetchCmd = () => `curl -fsSL -m 60 -o ${SCRIPT} ${baseUrl()}/openu60-netinstall.sh`

    const sh = (cmd, timeout = 30000) => runShellWithRoot(`${PATHS} ${cmd}`, timeout)
    const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]))
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms))
    let busy = false

    const isRoot = async () => {
        const r = await sh("id -u")
        return r.success && String(r.content.content ?? r.content).trim().endsWith("0")
    }
    const text = (r) => String(r?.content?.content ?? r?.content ?? "")

    const parseStatus = (out) => {
        const s = {}
        out.split("\n").forEach((l) => { const i = l.indexOf("="); if (i > 0) s[l.slice(0, i).trim()] = l.slice(i + 1).trim() })
        return s
    }

    const render = (s) => {
        const box = document.querySelector("#openu60_status")
        if (!box) return
        if (!s) { box.innerHTML = esc(t("loading")); return }
        const latest = (s.latest || "").trim().split(/\s+/)
        const latestLabel = latest[0] ? `${esc(latest[0])} (${esc(latest[1] || "")})` : esc(t("latestFail"))
        let installed = esc(t("notInstalled"))
        if (s.installed === "yes") {
            const v = s.version ? `${esc(s.version)} (${esc(s.build || "0")})` : esc(t("installedLabel"))
            installed = `${v} · ${esc(s.running === "yes" ? t("running") : t("stopped"))}${s.channel === "dev" ? " · " + esc(t("devBuild")) : ""}`
        }
        box.innerHTML = `
            <div>${esc(t("deviceRow"))}: ${esc(s.model || "?")} · ${esc(s.firmware || "?")}</div>
            <div>OpenU60: ${installed}</div>
            <div>${esc(t("latestRow"))}: ${latestLabel}</div>
            <div>${esc(t("screenRow"))}: ${esc(s.screen === "yes" ? t("screenYes") : t("screenNo"))}</div>`
        const btn = document.querySelector("#openu60_install_btn")
        if (btn) btn.textContent = s.installed === "yes" ? t("reinstall") : t("install")
        const ota = document.querySelector("#openu60_ota_btn")
        if (ota) {
            ota.style.display = s.ota === "yes" ? "" : "none"
            ota.textContent = `${t("otaTo")}${latest[0] || ""}`
        }
        const tip = document.querySelector("#openu60_ota_tip")
        if (tip) tip.style.display = s.installed === "yes" && s.ota !== "yes" && latest[1] && Number(latest[1]) > Number(s.build || 0) ? "" : "none"
    }

    const applyStaticTexts = () => {
        const map = {
            "#openu60_card_title": t("cardTitle"),
            "#openu60_lang_lbl": t("langLabel"),
            "#openu60_src_lbl": t("srcLabel"),
            "#openu60_noscreen_lbl": t("noscreen"),
            "#openu60_ota_tip": t("otaTip"),
            "#openu60_refresh_btn": t("btnRefresh"),
            "#openu60_uninstall_btn": t("btnUninstall"),
        }
        Object.entries(map).forEach(([sel, val]) => {
            const el = document.querySelector(sel)
            if (el) el.textContent = val
        })
        const foot = document.querySelector("#openu60_footer")
        if (foot) {
            const slug = repoSlug()
            foot.innerHTML = `${esc(t("footer"))}<a href="https://github.com/${slug}" target="_blank">github.com/${slug}</a>`
        }
    }

    const refresh = async () => {
        applyStaticTexts()
        render(null)
        if (!(await isRoot())) {
            document.querySelector("#openu60_status").innerHTML = esc(t("needRoot"))
            return
        }
        const r = await sh(`${fetchCmd()} && ${envPrefix()} sh ${SCRIPT} status`, 40000)
        if (!r.success) {
            document.querySelector("#openu60_status").innerHTML = `${esc(t("readFail"))}${esc(text(r))}`
            return
        }
        render(parseStatus(text(r)))
    }

    const showPassword = (pw) => {
        const { el, close } = createFixedToast("openu60_pw_toast", `
            <div style="pointer-events:all;min-width:280px;text-align:center;line-height:1.7">
                <div style="font-weight:bold;margin-bottom:6px">${esc(t("pwTitle"))}</div>
                <div style="font-family:monospace;font-size:20px;letter-spacing:1px;user-select:all">${esc(pw)}</div>
                <div style="font-size:12px;opacity:.8;margin:6px 0">${esc(t("pwHint"))}</div>
                <button class="btn" id="openu60_pw_copy">${esc(t("copy"))}</button>
                <button class="btn" id="openu60_pw_close">${esc(t("savedClose"))}</button>
            </div>`)
        el.querySelector("#openu60_pw_copy").onclick = async () => {
            try { await navigator.clipboard.writeText(pw); createToast(t("copied")) } catch { createToast(t("copyFail"), "red") }
        }
        el.querySelector("#openu60_pw_close").onclick = () => close()
    }

    const runJob = async (args, title) => {
        if (busy) return
        if (!(await isRoot())) return createToast(t("needRoot"), "red")
        busy = true
        const start = await sh(`${fetchCmd()} && rm -f ${LOG} && (nohup env ${envPrefix()} sh ${SCRIPT} ${args} > ${LOG} 2>&1 &) && echo started`, 70000)
        if (!start.success || !text(start).includes("started")) {
            busy = false
            return createToast(`${t("startFail")}${text(start)}`, "red")
        }
        const { el, close } = createFixedToast("openu60_job_toast", `<pre style="white-space:pre-wrap;min-width:300px;text-align:left">${esc(title)}…</pre>`)
        const t0 = Date.now()
        let password = ""
        let done = false
        while (Date.now() - t0 < 10 * 60 * 1000) {
            await sleep(1500)
            const r = await sh(`cat ${LOG} 2>/dev/null`)
            const log = text(r)
            const pw = log.match(/@@PASSWORD (\S+)/)
            if (pw) password = pw[1]
            const lines = log.split("\n")
                .filter((l) => !l.startsWith("@@PASSWORD"))
                .map((l) => l.replace(/^@@STEP (\S+) /, "[$1] ").replace(/^@@OK /, "✓ ").replace(/^@@FAIL /, "✗ ").replace(/^@@DONE.*/, t("doneWord")))
            el.style.maxHeight = "420px"
            el.style.overflow = "auto"
            el.innerHTML = `<pre style="pointer-events:all;white-space:pre-wrap;min-width:300px;text-align:left">${esc(title)}\n\n${esc(lines.slice(-14).join("\n"))}</pre>`
            el.scrollTo({ top: 99999 })
            if (log.includes("@@DONE") || log.includes("@@FAIL")) {
                done = true
                createToast(log.includes("@@FAIL") ? t("failedToast") : t("doneToast"), log.includes("@@FAIL") ? "red" : "")
                break
            }
        }
        await sh(`rm -f ${LOG} ${SCRIPT}`)
        setTimeout(close, done ? 6000 : 0)
        busy = false
        if (password) showPassword(password)
        refresh()
    }

    const install = async () => {
        const channel = source === "upstream" ? "relay" : "intl"
        const noscreen = document.querySelector("#openu60_noscreen")?.checked ? " noscreen" : ""
        if (!confirm(t("confirmInstall"))) return
        runJob(`install ${channel}${noscreen}`, t("jobInstall"))
    }

    const ota = async () => {
        if (!confirm(t("confirmOta"))) return
        runJob("ota", t("jobOta"))
    }

    const uninstall = async () => {
        if (!confirm(t("confirmUninstall"))) return
        runJob("uninstall", t("jobUninstall"))
    }

    const mount = async () => {
        while (!document.querySelector(".functions-container") || typeof UFI_DATA === "undefined" || UFI_DATA.loginfo != "ok") await sleep(300)
        document.querySelector(".functions-container").insertAdjacentHTML("afterend", `
<div id="OPENU60_KANO" style="width:100%;margin-top:10px;">
    <div class="title" style="margin:6px 0;display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;">
        <div>
            <strong id="openu60_card_title">OpenU60 International</strong>
            <div style="display:inline-block;" id="collapse_openu60_btn"></div>
        </div>
        <div style="font-size:12px;">
            <span id="openu60_lang_lbl">Language:</span>
            <select id="openu60_lang_sel" style="margin-left:4px;padding:2px 6px;">
                <option value="en-US">EN (English)</option>
                <option value="pl-PL">PL (Polski)</option>
                <option value="zh-CN">中文 (简体中文)</option>
            </select>
        </div>
    </div>
    <div class="collapse" id="collapse_openu60" data-name="close" style="height:0px;overflow:hidden;">
        <div class="collapse_box">
            <ul class="deviceList"><li style="padding:10px;line-height:1.8">
                <div style="margin-bottom:6px;font-size:12px;">
                    <span id="openu60_src_lbl">Release source:</span>
                    <select id="openu60_src_sel" style="margin-left:4px;padding:2px 6px;">
                        <option value="fork">OpenU60 International Fork (Pietr/openu60)</option>
                        <option value="upstream">Official Upstream (Yakultt-t/openu60)</option>
                    </select>
                </div>
                <div id="openu60_status">Loading…</div>
                <div style="margin-top:8px">
                    <label><input type="checkbox" id="openu60_noscreen"> <span id="openu60_noscreen_lbl"></span></label>
                </div>
                <div style="margin:8px 0;display:flex;gap:10px;flex-wrap:wrap" id="openu60_actions"></div>
                <div id="openu60_ota_tip" style="display:none;font-size:12px;color:#e8a33c"></div>
                <div id="openu60_footer" style="font-size:12px;opacity:.75"></div>
            </li></ul>
        </div>
    </div>
</div>`)
        const langSel = document.querySelector("#openu60_lang_sel")
        langSel.value = lang
        langSel.onchange = (e) => {
            lang = e.target.value
            localStorage.setItem(STORAGE_LANG, lang)
            refresh()
        }
        const srcSel = document.querySelector("#openu60_src_sel")
        srcSel.value = source
        srcSel.onchange = (e) => {
            source = e.target.value
            localStorage.setItem(STORAGE_SRC, source)
            refresh()
        }
        const box = document.querySelector("#openu60_actions")
        const mk = (label, fn, id) => {
            const b = document.createElement("button")
            b.classList.add("btn")
            b.textContent = label
            if (id) b.id = id
            b.onclick = fn
            box.appendChild(b)
        }
        mk(t("btnOta"), ota, "openu60_ota_btn")
        document.querySelector("#openu60_ota_btn").style.display = "none"
        mk(t("install"), install, "openu60_install_btn")
        mk(t("btnRefresh"), refresh, "openu60_refresh_btn")
        mk(t("btnUninstall"), uninstall, "openu60_uninstall_btn")
        collapseGen("#collapse_openu60_btn", "#collapse_openu60", "#collapse_openu60", () => { })
        refresh()
    }
    mount()
})()
//</script>
