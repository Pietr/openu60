#!/bin/sh
# Installs, updates or removes OpenU60 on a ZTE U60 Pro from the router itself, with no
# computer: used by the UFI-TOOLS plugin (desktop/ufi-plugin/) through its root shell, or by
# hand over ssh/adb. Downloads the signed release the app's online update uses, checks the
# Ed25519 signature and every file's SHA-256, then does what the desktop installer does.
#
#   sh openu60-netinstall.sh status
#   sh openu60-netinstall.sh install intl|relay|public [noscreen]
#   sh openu60-netinstall.sh ota         (online update through the agent)
#   sh openu60-netinstall.sh uninstall
#
# Progress lines: "@@STEP n/total text", "@@OK text", "@@FAIL text", and at the end of a first
# install "@@PASSWORD <password>" (shown once; it is only kept on the router).
set -u
export PATH=/usr/sbin:/usr/bin:/sbin:/bin:$PATH
FORK_REPO="${OPENU60_FORK_REPO:-Pietr/openu60}"
BASE="${OPENU60_BASE:-https://github.com/${FORK_REPO}/releases/download/router-update}"
WORK=/tmp/openu60-net
NEW=/data/local/tmp/openu60-new
PUBKEY='-----BEGIN PUBLIC KEY-----
MCowBQYDK2VwAyEAJeAflwHeTHAxEi+kmBVVpcj8GEtHe6/reoNvMcx2AE8=
-----END PUBLIC KEY-----'
umask 077

detect_lang() {
    if [ -n "${OPENU60_LANG:-}" ]; then
        echo "$OPENU60_LANG"
        return
    fi
    if [ -f /data/openu60/language.json ]; then
        l=$(jsonfilter -i /data/openu60/language.json -e '@.language' 2>/dev/null)
        [ -n "$l" ] && { echo "$l"; return; }
    fi
    echo "en-US"
}

case "$(detect_lang)" in
    pl|pl-PL|pl_PL) _L=pl ;;
    zh|zh-CN|zh_CN|zh-Hans) _L=zh ;;
    *) _L=en ;;
esac

msg() {
    case "${_L}:$1" in
        en:s_chk_upd) printf '%s' "Checking for updates" ;;
        pl:s_chk_upd) printf '%s' "Sprawdzanie aktualizacji" ;;
        zh:s_chk_upd) printf '%s' "检查新版本" ;;
        en:no_ota) printf '%s' "Installed OpenU60 version does not support OTA; run Reinstall" ;;
        pl:no_ota) printf '%s' "Zainstalowana wersja nie obsługuje OTA; uruchom Przeinstaluj" ;;
        zh:no_ota) printf '%s' "这台路由器上的版本不支持在线更新，请用「重新安装」" ;;
        en:up_to_date) printf '%s' "Already up to date" ;;
        pl:up_to_date) printf '%s' "Masz już najnowszą wersję" ;;
        zh:up_to_date) printf '%s' "已是最新版本" ;;
        en:can_upd) printf 'Update available: %s -> %s' "$2" "$3" ;;
        pl:can_upd) printf 'Dostępna aktualizacja: %s -> %s' "$2" "$3" ;;
        zh:can_upd) printf '可从 %s 更新到 %s' "$2" "$3" ;;
        en:s_dl_ins) printf '%s' "Downloading, verifying SHA-256, and installing" ;;
        pl:s_dl_ins) printf '%s' "Pobieranie, weryfikacja SHA-256 i instalacja" ;;
        zh:s_dl_ins) printf '%s' "下载、校验并安装（路由器自己完成）" ;;
        en:s_wait_r) printf '%s' "Waiting for OpenU60 to restart on new version" ;;
        pl:s_wait_r) printf '%s' "Oczekiwanie na restart OpenU60 w nowej wersji" ;;
        zh:s_wait_r) printf '%s' "等待 OpenU60 以新版本重新启动" ;;
        en:upd_fail) printf 'Update failed: %s' "$2" ;;
        pl:upd_fail) printf 'Aktualizacja nie powiodła się: %s' "$2" ;;
        zh:upd_fail) printf '更新失败：%s' "$2" ;;
        en:upd_ok) printf 'Updated to %s (%s)' "$2" "$3" ;;
        pl:upd_ok) printf 'Zaktualizowano do %s (%s)' "$2" "$3" ;;
        zh:upd_ok) printf '已更新到 %s（%s）' "$2" "$3" ;;
        en:dl_bytes) printf 'Downloading %s / %s bytes' "$2" "$3" ;;
        pl:dl_bytes) printf 'Pobieranie %s / %s B' "$2" "$3" ;;
        zh:dl_bytes) printf '下载中 %s / %s 字节' "$2" "$3" ;;
        en:wait_to) printf '%s' "Timed out after 6 min; router auto-rolls back if new build fails to start" ;;
        pl:wait_to) printf '%s' "Przekroczono czas 6 min; w razie awarii router przywraca poprzednią wersję" ;;
        zh:wait_to) printf '%s' "等了 6 分钟还没有启动；若新版本失败，路由器会自动恢复旧版本" ;;
        en:choose_ch) printf '%s' "Choose channel: intl, relay, or public" ;;
        pl:choose_ch) printf '%s' "Wybierz kanał: intl, relay lub public" ;;
        zh:choose_ch) printf '%s' "请选择通道：intl、relay 或 public" ;;
        en:s_router) printf '%s' "Checking router" ;;
        pl:s_router) printf '%s' "Sprawdzanie routera" ;;
        zh:s_router) printf '%s' "检查路由器" ;;
        en:bad_arch) printf 'Unsupported CPU (%s); only for ZTE U60 Pro (aarch64)' "$2" ;;
        pl:bad_arch) printf 'Nieobsługiwany procesor (%s); tylko dla ZTE U60 Pro (aarch64)' "$2" ;;
        zh:bad_arch) printf '不支持的处理器（%s），只适用于中兴 U60 Pro' "$2" ;;
        en:no_space) printf '%s' "Insufficient free space in /data (~40 MB required)" ;;
        pl:no_space) printf '%s' "Za mało miejsca w /data (wymagane ok. 40 MB)" ;;
        zh:no_space) printf '%s' "/data 空间不足（需要约 40 MB）" ;;
        en:hw_ver) printf 'Hardware version: %s' "$2" ;;
        pl:hw_ver) printf 'Wersja sprzętowa: %s' "$2" ;;
        zh:hw_ver) printf '硬件版本：%s' "$2" ;;
        en:s_manifest) printf '%s' "Downloading & verifying release manifest" ;;
        pl:s_manifest) printf '%s' "Pobieranie i weryfikacja manifestu wydania" ;;
        zh:s_manifest) printf '%s' "下载并校验更新清单" ;;
        en:dl_fail) printf '%s' "Download failed; check router internet/GitHub connectivity" ;;
        pl:dl_fail) printf '%s' "Pobieranie nie powiodło się; sprawdź dostęp routera do GitHub" ;;
        zh:dl_fail) printf '%s' "下载失败，请检查路由器能否访问 GitHub" ;;
        en:sig_dl_fail) printf '%s' "Failed to download manifest signature" ;;
        pl:sig_dl_fail) printf '%s' "Nie udało się pobrać podpisu manifestu" ;;
        zh:sig_dl_fail) printf '%s' "下载签名失败" ;;
        en:sig_bad) printf '%s' "Manifest signature invalid; aborted" ;;
        pl:sig_bad) printf '%s' "Nieprawidłowy podpis manifestu; przerwano" ;;
        zh:sig_bad) printf '%s' "更新清单签名无效，已停止" ;;
        en:man_ok) printf 'Version %s (%s), manifest verified' "$2" "$3" ;;
        pl:man_ok) printf 'Wersja %s (%s), manifest zweryfikowany' "$2" "$3" ;;
        zh:man_ok) printf '版本 %s（%s），校验通过' "$2" "$3" ;;
        en:s_pkgs) printf '%s' "Downloading binaries (~9 MB)" ;;
        pl:s_pkgs) printf '%s' "Pobieranie plików (~9 MB)" ;;
        zh:s_pkgs) printf '%s' "下载程序（约 9 MB）" ;;
        en:no_ch) printf 'Channel %s not found in manifest' "$2" ;;
        pl:no_ch) printf 'Brak kanału %s w manifeście' "$2" ;;
        zh:no_ch) printf '清单里没有 %s 版本' "$2" ;;
        en:bad_file) printf 'Unknown file %s in manifest' "$2" ;;
        pl:bad_file) printf 'Nieznany plik %s w manifeście' "$2" ;;
        zh:bad_file) printf '清单里有未知文件 %s' "$2" ;;
        en:skip_scr) printf '%s' "Skipping touchscreen UI" ;;
        pl:skip_scr) printf '%s' "Pomijanie interfejsu dotykowego" ;;
        zh:skip_scr) printf '%s' "跳过触摸屏程序" ;;
        en:bad_url) printf '%s' "Unsafe download URL (HTTPS required)" ;;
        pl:bad_url) printf '%s' "Niebezpieczny URL (wymagane HTTPS)" ;;
        zh:bad_url) printf '%s' "不安全的下载地址" ;;
        en:dl_item) printf 'Downloading %s' "$2" ;;
        pl:dl_item) printf 'Pobieranie %s' "$2" ;;
        zh:dl_item) printf '下载 %s' "$2" ;;
        en:dl_item_fail) printf 'Failed to download %s' "$2" ;;
        pl:dl_item_fail) printf 'Błąd pobierania %s' "$2" ;;
        zh:dl_item_fail) printf '下载 %s 失败' "$2" ;;
        en:sha_bad) printf '%s SHA-256 mismatch; aborted' "$2" ;;
        pl:sha_bad) printf 'Niezgodne SHA-256 dla %s; przerwano' "$2" ;;
        zh:sha_bad) printf '%s 校验不对，已停止' "$2" ;;
        en:sha_all_ok) printf '%s' "All files verified" ;;
        pl:sha_all_ok) printf '%s' "Wszystkie pliki zweryfikowane" ;;
        zh:sha_all_ok) printf '%s' "全部文件校验通过" ;;
        en:s_cloud) printf '%s' "Disabling stock FOTA & ZTE cloud telemetry (updates overwrite OpenU60)" ;;
        pl:s_cloud) printf '%s' "Wyłączanie automatycznych aktualizacji FOTA i chmury ZTE" ;;
        zh:s_cloud) printf '%s' "关闭固件自动升级和中兴云服务（固件升级会把 OpenU60 冲掉）" ;;
        en:s_inst) printf '%s' "Stopping previous version and installing" ;;
        pl:s_inst) printf '%s' "Zatrzymywanie poprzedniej wersji i instalacja" ;;
        zh:s_inst) printf '%s' "停止旧版本并安装" ;;
        en:inst_fail) printf 'Failed to install %s' "$2" ;;
        pl:inst_fail) printf 'Błąd instalacji %s' "$2" ;;
        zh:inst_fail) printf '安装 %s 失败' "$2" ;;
        en:pw_fail) printf '%s' "Failed to generate password" ;;
        pl:pw_fail) printf '%s' "Nie udało się wygenerować hasła" ;;
        zh:pw_fail) printf '%s' "生成密码失败" ;;
        en:pw_keep) printf '%s' "Keeping existing OpenU60 password" ;;
        pl:pw_keep) printf '%s' "Zachowano istniejące hasło OpenU60" ;;
        zh:pw_keep) printf '%s' "保留现有的登录密码" ;;
        en:s_boot) printf '%s' "Configuring autostart on boot" ;;
        pl:s_boot) printf '%s' "Konfiguracja autostartu" ;;
        zh:s_boot) printf '%s' "设置开机自动启动" ;;
        en:boot_fail) printf '%s' "Failed to update /etc/rc.local" ;;
        pl:boot_fail) printf '%s' "Nie udało się zapisać autostartu" ;;
        zh:boot_fail) printf '%s' "写入开机启动失败" ;;
        en:s_start) printf '%s' "Starting and verifying" ;;
        pl:s_start) printf '%s' "Uruchamianie i weryfikacja" ;;
        zh:s_start) printf '%s' "启动并检查" ;;
        en:no_resp) printf '%s' "OpenU60 did not respond; recent logs above" ;;
        pl:no_resp) printf '%s' "OpenU60 nie odpowiedział; logi powyżej" ;;
        zh:no_resp) printf '%s' "OpenU60 没有响应，上面是它的日志" ;;
        en:inst_ok) printf 'OpenU60 %s installed and running' "$2" ;;
        pl:inst_ok) printf 'OpenU60 %s zainstalowany i działa' "$2" ;;
        zh:inst_ok) printf 'OpenU60 %s 已安装并在运行' "$2" ;;
        en:u_ok) printf '%s' "Uninstalled. /data/openu60 data kept; FOTA auto-update remains disabled." ;;
        pl:u_ok) printf '%s' "Odinstalowano. Dane w /data/openu60 zachowane; FOTA pozostaje wyłączone." ;;
        zh:u_ok) printf '%s' "已卸载。/data/openu60 里的数据保留；固件自动升级仍是关闭的。" ;;
        *) printf '%s' "$1" ;;
    esac
}

step() { echo "@@STEP $1 $2"; }
ok() { echo "@@OK $*"; }
fail() { echo "@@FAIL $*"; rm -rf "$WORK"; exit 1; }

# Compare dotted/revision version strings numerically (major.minor.patch[-rN]): returns 0 if $1 > $2.
ver_gt() {
    awk -v a="$1" -v b="$2" '
        function norm(v, arr,   n, i) {
            gsub(/^[a-zA-Z-]+/, "", v)
            gsub(/-r/, ".", v)
            n = split(v, arr, ".")
            return n
        }
        BEGIN {
            na = norm(a, A); nb = norm(b, B)
            m = (na > nb ? na : nb)
            for (i = 1; i <= m; i++) {
                va = (i in A ? int(A[i]) : 0)
                vb = (i in B ? int(B[i]) : 0)
                if (va > vb) exit 0
                if (va < vb) exit 1
            }
            exit 1
        }
    '
}

agent_running() {
    for d in /proc/[0-9]*; do
        [ "$(tr '\0' '\n' < $d/cmdline 2>/dev/null | head -1)" = /data/zte-agent ] && return 0
    done
    return 1
}

cmd_status() {
    channel=""; build=0
    echo "model=$(uci -q get zwrt_common_info.common_config.hardware_version)"
    echo "firmware=$(uci -q get zwrt_common_info.common_config.integrate_version)"
    [ -x /data/zte-agent ] && echo "installed=yes" || echo "installed=no"
    agent_running && echo "running=yes" || echo "running=no"
    [ -x /data/openu60/screen/openu60-screen ] && echo "screen=yes" || echo "screen=no"
    ver_cur=""
    tok=$(cat /tmp/openu60-local.token 2>/dev/null)
    if [ -n "$tok" ]; then
        st=$(curl -s -m 5 -H "Authorization: Bearer $tok" http://127.0.0.1:9090/api/update/status 2>/dev/null)
        [ -n "$st" ] && {
            channel=$(echo "$st" | jsonfilter -e '@.data.channel' 2>/dev/null)
            build=$(echo "$st" | jsonfilter -e '@.data.build' 2>/dev/null)
            ver_cur=$(echo "$st" | jsonfilter -e '@.data.version' 2>/dev/null)
            echo "channel=$channel"
            echo "version=$ver_cur"
            echo "build=$build"
        }
    fi
    latest=$(curl -fsL -m 15 "$BASE/manifest.json" 2>/dev/null | jsonfilter -e '@.version' -e '@.build' 2>/dev/null | tr '\n' ' ')
    echo "latest=$latest"
    lv=$(echo "$latest" | awk '{print $1}')
    lb=$(echo "$latest" | awk '{print $2}')
    case "${channel:-}" in public|relay|intl)
        if [ -n "$lb" ] && [ "$lb" -gt "${build:-0}" ] 2>/dev/null; then
            echo "ota=yes"
        elif [ -n "$lv" ] && [ -n "$ver_cur" ] && ver_gt "$lv" "$ver_cur"; then
            echo "ota=yes"
        fi
        ;;
    esac
}

# Online update through the running agent (same signed path and automatic rollback as the
# app's update page). Supports intl fork, public, and relay channels.
api() { # method path
    tok=$(cat /tmp/openu60-local.token 2>/dev/null)
    curl -s -m 60 -X "$1" -H "Authorization: Bearer $tok" "http://127.0.0.1:9090$2" 2>/dev/null
}

cmd_ota() {
    step 1/3 "$(msg s_chk_upd)"
    st=$(api POST /api/update/check)
    [ "$(echo "$st" | jsonfilter -e '@.data.supported' 2>/dev/null)" = true ] || fail "$(msg no_ota)"
    from=$(echo "$st" | jsonfilter -e '@.data.version')
    [ -n "$from" ] || from=$(echo "$st" | jsonfilter -e '@.data.build')
    to=$(echo "$st" | jsonfilter -e '@.data.latest.version' 2>/dev/null)
    to_build=$(echo "$st" | jsonfilter -e '@.data.latest.build' 2>/dev/null)
    [ "$(echo "$st" | jsonfilter -e '@.data.latest.available' 2>/dev/null)" = true ] || { ok "$(msg up_to_date)"; echo "@@DONE"; return; }
    ok "$(msg can_upd "$from" "${to:-$to_build}")"
    step 2/3 "$(msg s_dl_ins)"
    api POST /api/update/apply >/dev/null
    step 3/3 "$(msg s_wait_r)"
    for i in $(seq 1 120); do
        sleep 3
        st=$(api GET /api/update/status)
        state=$(echo "$st" | jsonfilter -e '@.data.state' 2>/dev/null)
        b=$(echo "$st" | jsonfilter -e '@.data.build' 2>/dev/null)
        v=$(echo "$st" | jsonfilter -e '@.data.version' 2>/dev/null)
        [ "$state" = failed ] && fail "$(msg upd_fail "$(echo "$st" | jsonfilter -e '@.data.error' 2>/dev/null)")"
        if { [ -n "$b" ] && [ -n "$to_build" ] && [ "$b" -ge "$to_build" ] 2>/dev/null; } || \
           { [ -n "$v" ] && [ -n "$to" ] && ! ver_gt "$to" "$v"; }; then
            ok "$(msg upd_ok "${v:-$b}" "${b:-0}")"
            echo "@@DONE"; return
        fi
        case "$state" in downloading) msg dl_bytes "$(echo "$st" | jsonfilter -e '@.data.done' 2>/dev/null)" "$(echo "$st" | jsonfilter -e '@.data.total' 2>/dev/null)"; echo ;; esac
    done
    fail "$(msg wait_to)"
}

# Same steps as desktop/openu60-installer/device/openu60-device.sh (keep them in sync).
disable_cloud() {
    for s in zte_dm zte_topsw_fota_result zte_smart_manage zte_topsw_get_brand scp_agent zte_cutoff_protect; do
        [ -x /etc/init.d/$s ] && { /etc/init.d/$s stop >/dev/null 2>&1; /etc/init.d/$s disable >/dev/null 2>&1; }
    done
    killall -q zte_dm zte_topsw_fota_result zte_smart_manage zte_topsw_get_brand scp_agent zte_cutoff_protect 2>/dev/null
    uci -q set zwrt_smart_mng.smart_mng.acc_effect_enable=0 && uci commit zwrt_smart_mng
    uci -q set zwrt_tr069.ManagementServer.PeriodicInformEnable=0; uci -q set zwrt_tr069.Switch.monitor_enable=0; uci commit zwrt_tr069
    cp -n /etc/config/zte_topsw_daemon.conf /data/zte_topsw_daemon.conf.orig 2>/dev/null
    sed -i -E "s/^(sync[[:space:]]+ALL[[:space:]]+(zte_dm|zte_topsw_fota_result))$/#\1/" /etc/config/zte_topsw_daemon.conf
}

stop_agent() {
    touch /tmp/zte-agent.stop
    for d in /proc/[0-9]*; do
        [ "$(tr '\0' '\n' < $d/cmdline 2>/dev/null | sed -n 2p)" = /data/local/tmp/zte-agent-run.sh ] && kill ${d#/proc/} 2>/dev/null
    done
    killall zte-agent 2>/dev/null
    for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
        netstat -ltn 2>/dev/null | grep -q ":9090 " || break
        sleep 1
    done
}

boot_hooks() {
    # Older versions switched USB to debug (factory) mode at every boot, which breaks USB
    # tethering to an iPhone. Installing from the router itself never needs ADB.
    sed -i "/zwrt_bsp.usb set/d" /etc/rc.local
    grep -q "start_zte_agent.sh" /etc/rc.local || sed -i "/^exit 0/i sh /data/local/tmp/start_zte_agent.sh" /etc/rc.local
    grep -q "wifi_uplink.sh restore" /etc/rc.local || sed -i "/^exit 0/i (sleep 45; sh /data/local/tmp/wifi_uplink.sh restore) >/dev/null 2>&1 &" /etc/rc.local
    uci -q get zwrt_zte_mc.reboot_schedule >/dev/null && { uci set zwrt_zte_mc.reboot_schedule.reboot_schedule_enable=0; uci commit zwrt_zte_mc; }
    grep -q "start_zte_agent.sh" /etc/rc.local
}

dest() {
    case "$1" in
        zte-agent) echo /data/zte-agent ;;
        openu60-screen) echo /data/openu60/screen/openu60-screen ;;
        zte-agent-run.sh|wifi_uplink.sh|wifi_uplink_dhcp.sh) echo "/data/local/tmp/$1" ;;
        *) echo "" ;;
    esac
}

cmd_install() {
    channel="${1:-}"; noscreen="${2:-}"
    case "$channel" in intl|public|relay) ;; *) fail "$(msg choose_ch)" ;; esac
    total=7
    step 1/$total "$(msg s_router)"
    [ "$(uname -m)" = aarch64 ] || fail "$(msg bad_arch "$(uname -m)")"
    free_kb=$(df -k /data | awk 'END{print $(NF-2)}')
    [ "${free_kb:-0}" -gt 40000 ] || fail "$(msg no_space)"
    msg hw_ver "$(uci -q get zwrt_common_info.common_config.hardware_version)"
    echo

    step 2/$total "$(msg s_manifest)"
    rm -rf "$WORK"; mkdir -p "$WORK"
    curl -fsL -m 60 -o "$WORK/manifest.json" "$BASE/manifest.json" || fail "$(msg dl_fail)"
    if [ "$channel" != "intl" ] || curl -fsL -m 30 -o "$WORK/manifest.sig" "$BASE/manifest.json.sig" 2>/dev/null; then
        [ -f "$WORK/manifest.sig" ] || curl -fsL -m 60 -o "$WORK/manifest.sig" "$BASE/manifest.json.sig" || fail "$(msg sig_dl_fail)"
        printf '%s\n' "$PUBKEY" > "$WORK/key.pem"
        base64 -d "$WORK/manifest.sig" > "$WORK/manifest.bin" 2>/dev/null
        openssl pkeyutl -verify -pubin -inkey "$WORK/key.pem" -rawin -in "$WORK/manifest.json" -sigfile "$WORK/manifest.bin" >/dev/null 2>&1 \
            || fail "$(msg sig_bad)"
    fi
    version=$(jsonfilter -i "$WORK/manifest.json" -e '@.version')
    build=$(jsonfilter -i "$WORK/manifest.json" -e '@.build')
    ok "$(msg man_ok "$version" "$build")"

    step 3/$total "$(msg s_pkgs)"
    rm -rf "$NEW"; mkdir -p "$NEW"
    names=$(jsonfilter -i "$WORK/manifest.json" -e "@.channels.$channel[*].name")
    [ -n "$names" ] || fail "$(msg no_ch "$channel")"
    i=0
    for name in $names; do
        url=$(jsonfilter -i "$WORK/manifest.json" -e "@.channels.$channel[$i].url")
        sum=$(jsonfilter -i "$WORK/manifest.json" -e "@.channels.$channel[$i].sha256")
        i=$((i + 1))
        [ -n "$(dest "$name")" ] || fail "$(msg bad_file "$name")"
        [ "$name" = openu60-screen ] && [ "$noscreen" = noscreen ] && { msg skip_scr; echo; continue; }
        case "$url" in https://*) ;; *) fail "$(msg bad_url)" ;; esac
        msg dl_item "$name"; echo
        curl -fsL -m 300 -o "$NEW/$name" "$url" || fail "$(msg dl_item_fail "$name")"
        [ "$(sha256sum "$NEW/$name" | cut -d' ' -f1)" = "$sum" ] || fail "$(msg sha_bad "$name")"
    done
    ok "$(msg sha_all_ok)"
    if [ "${OPENU60_DRYRUN:-0}" = 1 ]; then rm -rf "$NEW" "$WORK"; echo "@@DONE (dry run, nothing installed)"; return; fi

    step 4/$total "$(msg s_cloud)"
    disable_cloud
    step 5/$total "$(msg s_inst)"
    stop_agent
    mkdir -p /data/local/tmp /data/openu60
    for name in $(ls "$NEW"); do
        d=$(dest "$name")
        mkdir -p "$(dirname "$d")"
        case "$name" in *.sh) mode=700 ;; *) mode=755 ;; esac
        cp "$NEW/$name" "$d.new" && chmod $mode "$d.new" && mv "$d.new" "$d" || fail "$(msg inst_fail "$name")"
    done
    rm -rf "$NEW"
    password=""
    if ! grep -q "^export ZTE_AGENT_PASSWORD=" /data/local/tmp/start_zte_agent.sh 2>/dev/null; then
        password=$(head -c 64 /dev/urandom | base64 | tr -dc 'A-HJ-NP-Za-km-z2-9' | head -c 20)
        [ ${#password} -eq 20 ] || fail "$(msg pw_fail)"
        cat > /data/local/tmp/start_zte_agent.sh <<EOF
#!/bin/sh
# Starts the zte-agent supervisor detached from whatever shell launched it (adb, rc.local).
export ZTE_AGENT_PASSWORD='$password'
[ -f /data/zte-agent-apns.json ] && export ZTE_AGENT_LIVE_ACTIVITY_CONFIG=/data/zte-agent-apns.json
cd /data
start-stop-daemon -S -b -x /data/local/tmp/zte-agent-run.sh
EOF
        chmod 700 /data/local/tmp/start_zte_agent.sh
    else
        msg pw_keep; echo
    fi

    step 6/$total "$(msg s_boot)"
    boot_hooks || fail "$(msg boot_fail)"
    step 7/$total "$(msg s_start)"
    rm -f /tmp/zte-agent.stop
    sh /data/local/tmp/start_zte_agent.sh >/dev/null 2>&1
    up=no
    for i in $(seq 1 40); do
        [ "$(curl -s -o /dev/null -w '%{http_code}' -m 3 http://127.0.0.1:9090/ 2>/dev/null)" = 200 ] && { up=yes; break; }
        sleep 1
    done
    rm -rf "$WORK"
    [ "$up" = yes ] || { tail -20 /tmp/zte-agent.log 2>/dev/null; fail "$(msg no_resp)"; }
    ok "$(msg inst_ok "$version")"
    [ -n "$password" ] && echo "@@PASSWORD $password"
    echo "@@DONE"
}

cmd_uninstall() {
    stop_agent
    sed -i "/start_zte_agent.sh/d; /wifi_uplink.sh restore/d; /zwrt_bsp.usb set/d" /etc/rc.local
    sh /data/local/tmp/wifi_uplink.sh mode hotspot >/dev/null 2>&1
    for d in /proc/[0-9]*; do
        c=$(tr '\0' ' ' < $d/cmdline 2>/dev/null)
        case "$c" in "/data/openu60/screen/openu60-screen "*) kill ${d#/proc/};; esac
    done
    sleep 2
    pidof zte_topsw_devui >/dev/null || /etc/init.d/zte_topsw_devui start >/dev/null 2>&1
    rm -f /data/zte-agent /data/local/tmp/start_zte_agent.sh /data/local/tmp/zte-agent-run.sh /tmp/zte-agent.stop /data/openu60/screen/openu60-screen
    ok "$(msg u_ok)"
    echo "@@DONE"
}

case "${1:-}" in
    status) cmd_status ;;
    install) shift; cmd_install "$@" ;;
    ota) cmd_ota ;;
    uninstall) cmd_uninstall ;;
    *) echo "usage: $0 status | install intl|relay|public [noscreen] | ota | uninstall"; exit 2 ;;
esac
