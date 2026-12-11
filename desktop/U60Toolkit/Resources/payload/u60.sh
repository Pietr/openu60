#!/bin/bash
# U60 刷机助手 installer: backup, install/update and remove zte-agent on a ZTE U60 Pro over ADB.
# Driven by the U60 Toolkit Mac app; also usable by hand:
#   u60.sh status
#   u60.sh backup-config <dir>          # identity, partitions, all UCI config, /etc overlay, agent data
#   u60.sh backup-full <dir>            # + raw eMMC images (~7.6 GB, verified by md5)
#   AGENT_PASSWORD=... u60.sh install   # disable FOTA/cloud, install agent + supervisor + boot hooks
#   u60.sh uninstall                    # stop and remove the agent and its boot hooks
# Optional for install: APNS_P8=<AuthKey_XXXX.p8> APNS_ENV=production|sandbox TEAM_ID=... BUNDLE_ID=...
# Progress lines for the app: "@@STEP <n>/<total> <title>", "@@OK <text>", "@@FAIL <text>".
# Secrets (passwords, keys) are passed in the environment and never printed.
set -u
PAYLOAD="$(cd "$(dirname "$0")" && pwd)"
ADB="${ADB:-adb}"
OPENU60_LANG="${OPENU60_LANG:-en-US}"
case "$OPENU60_LANG" in
    pl|pl-PL|pl_PL) _L=pl ;;
    zh|zh-CN|zh_CN|zh-Hans) _L=zh ;;
    *) _L=en ;;
esac
tr_msg() {
    case "${_L}:$1" in
        en:no_adb) printf '%s' "Router ADB is not connected. Plug in USB and enable debug mode first." ;;
        pl:no_adb) printf '%s' "ADB routera nie jest połączone. Podłącz kabel USB i włącz tryb debugowania." ;;
        zh:no_adb) printf '%s' "没有连上路由器的 ADB。请插好 USB 线并先开启调试模式。" ;;
        en:mkdir_fail) printf 'Cannot create folder %s' "$2" ;;
        pl:mkdir_fail) printf 'Nie można utworzyć folderu %s' "$2" ;;
        zh:mkdir_fail) printf '无法创建文件夹 %s' "$2" ;;
        en:s_ident) printf '%s' "Reading device info and partition table" ;;
        pl:s_ident) printf '%s' "Odczyt informacji o urządzeniu i partycjach" ;;
        zh:s_ident) printf '%s' "读取设备信息和分区表" ;;
        en:s_uci) printf '%s' "Exporting full system configuration" ;;
        pl:s_uci) printf '%s' "Eksport pełnej konfiguracji systemu" ;;
        zh:s_uci) printf '%s' "导出全部系统配置" ;;
        en:s_overlay) printf '%s' "Archiving /etc persistent partition" ;;
        pl:s_overlay) printf '%s' "Archiwizacja trwałej partycji /etc" ;;
        zh:s_overlay) printf '%s' "打包 /etc 持久分区" ;;
        en:overlay_fail) printf '%s' "Failed to archive persistent partition" ;;
        pl:overlay_fail) printf '%s' "Nie udało się zarchiwizować partycji trwałej" ;;
        zh:overlay_fail) printf '%s' "打包持久分区失败" ;;
        en:s_data) printf '%s' "Archiving OpenU60 data" ;;
        pl:s_data) printf '%s' "Archiwizacja danych OpenU60" ;;
        zh:s_data) printf '%s' "打包 OpenU60 数据" ;;
        en:cfg_saved) printf '%s' "Configuration backup saved" ;;
        pl:cfg_saved) printf '%s' "Kopia konfiguracji zapisana" ;;
        zh:cfg_saved) printf '%s' "配置备份已保存" ;;
        en:dev_size) printf 'Cannot read size of %s' "$2" ;;
        pl:dev_size) printf 'Nie można odczytać rozmiaru %s' "$2" ;;
        zh:dev_size) printf '读不到 %s 的大小' "$2" ;;
        en:usb_drop) printf '%s' "USB connection dropped; reconnect cable and restart backup" ;;
        pl:usb_drop) printf '%s' "Rozłączono USB; podłącz kabel i ponów kopię" ;;
        zh:usb_drop) printf '%s' "USB 连接断开了，请插好线后重新备份" ;;
        en:dev_read) printf 'Failed to read %s; check USB cable and retry' "$2" ;;
        pl:dev_read) printf 'Błąd odczytu %s; sprawdź kabel USB i spróbuj ponownie' "$2" ;;
        zh:dev_read) printf '读取 %s 失败，请插好线后重新备份' "$2" ;;
        en:chunk_busy) printf 'Note: %s chunk %s was updated by router during read; saved latest read' "$2" "$3" ;;
        pl:chunk_busy) printf 'Uwaga: blok %s (%s) był modyfikowany w trakcie odczytu; zapisano ostatnią wersję' "$3" "$2" ;;
        zh:chunk_busy) printf '注意：%s 第 %s 块在读取时一直在被路由器写入，已保存最后一次读到的内容' "$2" "$3" ;;
        en:chunk_retry) printf '%s chunk %s checksum mismatch (router busy); retrying (%s)' "$2" "$3" "$4" ;;
        pl:chunk_retry) printf '%s blok %s niezgodna suma (router zajęty); ponawiam (%s)' "$2" "$3" "$4" ;;
        zh:chunk_retry) printf '%s 第 %s 块校验不一致（路由器正在写入），重新读取（第 %s 次）' "$2" "$3" "$4" ;;
        en:img_size) printf '%s image size mismatch (%s / %s bytes)' "$2" "$3" "$4" ;;
        pl:img_size) printf 'Niezgodny rozmiar obrazu %s (%s / %s B)' "$2" "$3" "$4" ;;
        zh:img_size) printf '%s 镜像大小不对（%s / %s 字节）' "$2" "$3" "$4" ;;
        en:s_emmc) printf '%s' "Reading full eMMC storage (~7.6 GB, per-chunk MD5)" ;;
        pl:s_emmc) printf '%s' "Odczyt pamięci eMMC (~7.6 GB, suma MD5 bloków)" ;;
        zh:s_emmc) printf '%s' "读取整块存储芯片（约 7.6 GB，分块校验）" ;;
        en:reading) printf 'Reading /dev/%s' "$2" ;;
        pl:reading) printf 'Odczyt /dev/%s' "$2" ;;
        zh:reading) printf '正在读取 /dev/%s' "$2" ;;
        en:s_sums) printf '%s' "Computing full image checksums" ;;
        pl:s_sums) printf '%s' "Obliczanie końcowych sum MD5" ;;
        zh:s_sums) printf '%s' "计算整体校验值" ;;
        en:full_done) printf '%s' "Full backup complete; all chunks verified" ;;
        pl:full_done) printf '%s' "Pełna kopia zakończona; wszystkie bloki zweryfikowane" ;;
        zh:full_done) printf '%s' "完整备份完成，每一块都已校验" ;;
        en:s_chk) printf '%s' "Checking router" ;;
        pl:s_chk) printf '%s' "Sprawdzanie routera" ;;
        zh:s_chk) printf '%s' "检查路由器" ;;
        en:bad_arch) printf 'Unsupported CPU (%s); this build is for U60 Pro (aarch64) only' "$2" ;;
        pl:bad_arch) printf 'Nieobsługiwany procesor (%s); tylko dla U60 Pro (aarch64)' "$2" ;;
        zh:bad_arch) printf '不支持的处理器（%s），这个版本只适用于 U60 Pro（aarch64）' "$2" ;;
        en:hw_ver) printf 'Hardware version: %s' "$2" ;;
        pl:hw_ver) printf 'Wersja sprzętowa: %s' "$2" ;;
        zh:hw_ver) printf '硬件版本：%s' "$2" ;;
        en:no_space) printf '%s' "Insufficient free space in /data" ;;
        pl:no_space) printf '%s' "Za mało miejsca w /data" ;;
        zh:no_space) printf '%s' "/data 空间不足" ;;
        en:no_pw) printf '%s' "No admin password set, and none found on router" ;;
        pl:no_pw) printf '%s' "Nie ustawiono hasła i brak istniejącego na routerze" ;;
        zh:no_pw) printf '%s' "没有设置登录密码，路由器上也还没有" ;;
        en:keep_pw) printf '%s' "Keeping existing OpenU60 password on router" ;;
        pl:keep_pw) printf '%s' "Zachowano istniejące hasło OpenU60 na routerze" ;;
        zh:keep_pw) printf '%s' "保留路由器上现有的登录密码" ;;
        en:s_cloud) printf '%s' "Disabling stock FOTA updates & ZTE cloud telemetry" ;;
        pl:s_cloud) printf '%s' "Wyłączanie automatycznych aktualizacji FOTA i chmury ZTE" ;;
        zh:s_cloud) printf '%s' "关闭固件自动升级和中兴云服务" ;;
        en:cloud_ok) printf '%s' "FOTA & cloud reporting disabled (updates overwrite OpenU60)" ;;
        pl:cloud_ok) printf '%s' "Wyłączono FOTA i chmurę ZTE (aktualizacje nadpisują OpenU60)" ;;
        zh:cloud_ok) printf '%s' "已关闭固件升级和云上报（固件升级会把 OpenU60 冲掉）" ;;
        en:s_stop) printf '%s' "Stopping running OpenU60 instance" ;;
        pl:s_stop) printf '%s' "Zatrzymywanie działającego OpenU60" ;;
        zh:s_stop) printf '%s' "停止正在运行的 OpenU60" ;;
        en:s_copy) printf '%s' "Copying OpenU60 binaries and scripts" ;;
        pl:s_copy) printf '%s' "Kopiowanie plików i skryptów OpenU60" ;;
        zh:s_copy) printf '%s' "复制 OpenU60 程序和辅助脚本" ;;
        en:push_fail) printf '%s' "Failed to push binary" ;;
        pl:push_fail) printf '%s' "Błąd kopiowania pliku binarnego" ;;
        zh:push_fail) printf '%s' "复制程序失败" ;;
        en:place_fail) printf '%s' "Failed to install binary" ;;
        pl:place_fail) printf '%s' "Nie udało się zainstalować pliku" ;;
        zh:place_fail) printf '%s' "无法安装程序文件" ;;
        en:push_f_fail) printf 'Failed to push %s' "$2" ;;
        pl:push_f_fail) printf 'Błąd kopiowania %s' "$2" ;;
        zh:push_f_fail) printf '复制 %s 失败' "$2" ;;
        en:push_scr_fail) printf '%s' "Failed to push touchscreen UI" ;;
        pl:push_scr_fail) printf '%s' "Błąd kopiowania interfejsu dotykowego" ;;
        zh:push_scr_fail) printf '%s' "复制屏幕程序失败" ;;
        en:scr_ok) printf '%s' "Touchscreen UI installed (triple-press Power key to switch)" ;;
        pl:scr_ok) printf '%s' "Zainstalowano ekran dotykowy (naciśnij 3× zasilanie, aby przełączyć)" ;;
        zh:scr_ok) printf '%s' "已安装新屏幕界面（连按三下电源键切换）" ;;
        en:s_boot) printf '%s' "Configuring autostart on boot" ;;
        pl:s_boot) printf '%s' "Konfiguracja autostartu" ;;
        zh:s_boot) printf '%s' "设置开机自动启动" ;;
        en:boot_ok) printf '%s' "Autostart written to /etc/rc.local" ;;
        pl:boot_ok) printf '%s' "Zapisano autostart w /etc/rc.local" ;;
        zh:boot_ok) printf '%s' "已写入开机启动（/etc/rc.local）" ;;
        en:s_push) printf '%s' "Installing APNs push key" ;;
        pl:s_push) printf '%s' "Instalacja klucza push APNs" ;;
        zh:s_push) printf '%s' "安装推送密钥" ;;
        en:bad_p8) printf '%s' "Not a valid Apple Push .p8 private key" ;;
        pl:bad_p8) printf '%s' "To nie jest prawidłowy plik klucza .p8 Apple Push" ;;
        zh:bad_p8) printf '%s' "这不是苹果推送的 .p8 密钥文件" ;;
        en:bad_kid) printf '%s' "Cannot detect key ID from filename (expected AuthKey_XXXXXXXXXX.p8)" ;;
        pl:bad_kid) printf '%s' "Nie można odczytać ID klucza z nazwy (oczekiwano AuthKey_XXXXXXXXXX.p8)" ;;
        zh:bad_kid) printf '%s' "无法从文件名识别密钥 ID（应为 AuthKey_XXXXXXXXXX.p8）" ;;
        en:key_fail) printf '%s' "Failed to push key file" ;;
        pl:key_fail) printf '%s' "Nie udało się skopiować klucza" ;;
        zh:key_fail) printf '%s' "复制密钥失败" ;;
        en:key_ok) printf '%s' "Push key installed" ;;
        pl:key_ok) printf '%s' "Klucz push zainstalowany" ;;
        zh:key_ok) printf '%s' "推送密钥已安装" ;;
        en:s_start) printf '%s' "Starting and verifying OpenU60" ;;
        pl:s_start) printf '%s' "Uruchamianie i weryfikacja OpenU60" ;;
        zh:s_start) printf '%s' "启动并检查 OpenU60" ;;
        en:no_resp) printf '%s' "OpenU60 did not respond" ;;
        pl:no_resp) printf '%s' "OpenU60 nie odpowiedział" ;;
        zh:no_resp) printf '%s' "OpenU60 没有响应" ;;
        en:dev_id) printf 'Device ID: %s' "$2" ;;
        pl:dev_id) printf 'ID urządzenia: %s' "$2" ;;
        zh:dev_id) printf '设备 ID：%s' "$2" ;;
        en:inst_ok) printf '%s' "OpenU60 installed and running" ;;
        pl:inst_ok) printf '%s' "OpenU60 zainstalowany i działa" ;;
        zh:inst_ok) printf '%s' "OpenU60 已安装并在运行" ;;
        en:u_stop) printf '%s' "Stopping OpenU60" ;;
        pl:u_stop) printf '%s' "Zatrzymywanie OpenU60" ;;
        zh:u_stop) printf '%s' "停止 OpenU60" ;;
        en:u_boot) printf '%s' "Removing boot hooks" ;;
        pl:u_boot) printf '%s' "Usuwanie wpisów autostartu" ;;
        zh:u_boot) printf '%s' "移除开机启动" ;;
        en:u_del) printf '%s' "Removing OpenU60 binaries" ;;
        pl:u_del) printf '%s' "Usuwanie plików OpenU60" ;;
        zh:u_del) printf '%s' "删除 OpenU60 程序" ;;
        en:u_ok) printf '%s' "Uninstalled. Data in /data/openu60 kept; stock FOTA remains disabled." ;;
        pl:u_ok) printf '%s' "Odinstalowano. Dane w /data/openu60 zachowane; FOTA pozostaje wyłączone." ;;
        zh:u_ok) printf '%s' "已卸载。/data/openu60 里的数据保留；固件自动升级仍是关闭的。" ;;
        *) printf '%s' "$1" ;;
    esac
}
step() { echo "@@STEP $1 $2"; }
ok() { echo "@@OK $*"; }
fail() { echo "@@FAIL $*"; exit 1; }
need_device() {
    "$ADB" start-server >/dev/null 2>&1
    "$ADB" devices | awk 'NR>1 && $2=="device"' | grep -q . || fail "$(tr_msg no_adb)"
}
sh_dev() { "$ADB" shell "$@"; }

cmd_status() {
    "$ADB" start-server >/dev/null 2>&1
    if ! "$ADB" devices | awk 'NR>1 && $2=="device"' | grep -q .; then
        echo "adb=none"; return 0
    fi
    echo "adb=connected"
    sh_dev '
    echo "model=$(uci -q get zwrt_common_info.common_config.hardware_version)"
    echo "firmware=$(uci -q get zwrt_common_info.common_config.integrate_version)"
    [ -x /data/zte-agent ] && echo "agent=installed" || echo "agent=absent"
    running=no; for d in /proc/[0-9]*; do [ "$(tr "\0" "\n" < $d/cmdline 2>/dev/null | head -1)" = /data/zte-agent ] && running=yes; done; echo "agent_running=$running"
    grep -q start_zte_agent.sh /etc/rc.local && echo "boot_hook=yes" || echo "boot_hook=no"
    [ -f /data/zte-agent-apns.json ] && echo "apns=yes" || echo "apns=no"
    ls /etc/rc.d 2>/dev/null | grep -q zte_dm && echo "fota=on" || echo "fota=off"
    ' 2>/dev/null | tr -d '\r'
}

# backup_common <dir> <first step number> <total steps>
backup_common() {
    local out="$1" n="$2" total="$3"
    mkdir -p "$out" || fail "$(tr_msg mkdir_fail "$out")"
    step $n/$total "$(tr_msg s_ident)"
    sh_dev 'uci get zwrt_common_info.common_config.integrate_version; uci get zwrt_common_info.common_config.hardware_version; cat /etc/adb_devid 2>/dev/null' > "$out/identity.txt" 2>&1
    sh_dev 'cat /proc/partitions; echo; ls -l /dev/block/bootdevice/by-name/ 2>/dev/null; echo; mount; echo; df -h' > "$out/partitions.txt" 2>&1
    step $((n+1))/$total "$(tr_msg s_uci)"
    sh_dev 'uci export' > "$out/uci-export-all.txt" 2>&1
    step $((n+2))/$total "$(tr_msg s_overlay)"
    "$ADB" exec-out 'tar -C /zteoverlay -cf - . 2>/dev/null' > "$out/zteoverlay.tar" || fail "$(tr_msg overlay_fail)"
    step $((n+3))/$total "$(tr_msg s_data)"
    "$ADB" exec-out 'cd /data && tar -cf - openu60 local/tmp/*.sh local/tmp/*.json zte-agent-push.json zte-agent-apns.json apns.p8 2>/dev/null' > "$out/agent-data.tar"
    chmod -R go-rwx "$out"
}

cmd_backup_config() {
    need_device
    backup_common "${1:?usage: backup-config <dir>}" 1 4
    ok "$(tr_msg cfg_saved)"
}

# Reads one block device in 256 MB chunks: the router compresses each chunk on the fly (much of
# the eMMC is empty), the Mac writes it at its offset, and both sides compare MD5 per chunk, so a
# bad chunk is re-read instead of the whole 7 GB. Prints "@@PROGRESS <done> <total>" in bytes.
CHUNK_MB=256
dump_device() {
    local dev="$1" img="$2" base_done="$3" grand_total="$4" manifest="$5"
    local sectors size chunks i want got tries
    sectors=$(sh_dev "cat /sys/block/$dev/size" | tr -d '\r')
    [ -n "$sectors" ] && [ "$sectors" -gt 0 ] 2>/dev/null || fail "$(tr_msg dev_size "$dev")"
    size=$((sectors * 512))
    chunks=$(( (size + CHUNK_MB*1024*1024 - 1) / (CHUNK_MB*1024*1024) ))
    local per=$((CHUNK_MB / 4))   # 4 MB blocks per chunk
    : > "$img"
    for ((i = 0; i < chunks; i++)); do
        tries=0
        while :; do
            tries=$((tries + 1))
            want=$(sh_dev "dd if=/dev/$dev bs=4M skip=$((i*per)) count=$per 2>/dev/null | md5sum" | tr -d '\r' | awk '{print $1}')
            "$ADB" exec-out "dd if=/dev/$dev bs=4M skip=$((i*per)) count=$per 2>/dev/null | gzip -1" \
                | gunzip 2>/dev/null | dd of="$img" bs=4m seek=$((i*per)) conv=notrunc 2>/dev/null
            got=$(dd if="$img" bs=4m skip=$((i*per)) count=$per 2>/dev/null | md5 -q)
            [ -n "$want" ] && [ "$want" = "$got" ] && break
            "$ADB" get-state >/dev/null 2>&1 || fail "$(tr_msg usb_drop)"
            [ -n "$want" ] || fail "$(tr_msg dev_read "$dev")"
            if [ "$tries" -ge 3 ]; then
                # The router keeps running while it is read, so a block it is busy writing
                # (logs, the SMS database) can change between the two reads.
                tr_msg chunk_busy "$dev" "$((i+1))"
                echo
                want="changed-during-read:$got"
                break
            fi
            tr_msg chunk_retry "$dev" "$((i+1))" "$tries"
            echo
        done
        echo "$dev $i $want" >> "$manifest"
        local done_bytes=$(( (i+1) * CHUNK_MB*1024*1024 ))
        [ "$done_bytes" -gt "$size" ] && done_bytes=$size
        echo "@@PROGRESS $((base_done + done_bytes)) $grand_total"
    done
    local have; have=$(stat -f %z "$img")
    [ "$have" = "$size" ] || fail "$(tr_msg img_size "$dev" "$have" "$size")"
}

cmd_backup_full() {
    need_device
    local out="${1:?usage: backup-full <dir>}"
    backup_common "$out" 1 6
    step 5/6 "$(tr_msg s_emmc)"
    local total=0 dev s
    for dev in mmcblk0boot0 mmcblk0boot1 mmcblk0; do
        s=$(sh_dev "cat /sys/block/$dev/size" | tr -d '\r')
        total=$((total + s * 512))
    done
    local manifest="$out/chunk-md5.txt" done=0
    echo "# device chunk(${CHUNK_MB}MB) md5" > "$manifest"
    echo "@@PROGRESS 0 $total"
    for dev in mmcblk0boot0 mmcblk0boot1 mmcblk0; do
        tr_msg reading "$dev"
        echo
        dump_device "$dev" "$out/$dev.img" "$done" "$total" "$manifest"
        done=$((done + $(stat -f %z "$out/$dev.img")))
    done
    step 6/6 "$(tr_msg s_sums)"
    for dev in mmcblk0boot0 mmcblk0boot1 mmcblk0; do
        echo "$(md5 -q "$out/$dev.img")  $dev.img"
    done > "$out/image-md5.txt"
    chmod -R go-rwx "$out"
    ok "$(tr_msg full_done)"
}

stop_agent() {
    sh_dev '
    touch /tmp/zte-agent.stop
    for d in /proc/[0-9]*; do
      [ "$(tr "\0" "\n" < $d/cmdline 2>/dev/null | sed -n 2p)" = /data/local/tmp/zte-agent-run.sh ] && kill ${d#/proc/} 2>/dev/null
    done
    killall zte-agent 2>/dev/null
    for p in $(pgrep -f "ubus listen" 2>/dev/null); do kill $p 2>/dev/null; done
    for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
      netstat -ltn 2>/dev/null | grep -q ":9090 " || break
      sleep 1
    done' >/dev/null 2>&1
}

cmd_install() {
    need_device
    local total=6
    [ -n "${APNS_P8:-}" ] && total=7
    step 1/$total "$(tr_msg s_chk)"
    model=$(sh_dev 'uci -q get zwrt_common_info.common_config.hardware_version' | tr -d '\r')
    arch=$(sh_dev 'uname -m' | tr -d '\r')
    [ "$arch" = aarch64 ] || fail "$(tr_msg bad_arch "$arch")"
    tr_msg hw_ver "${model:-?}"
    echo
    # Long device names wrap the df line; "available" is always third from the end.
    free_kb=$(sh_dev 'df -k /data' | tr -d '\r' | awk 'END{print $(NF-2)}')
    [ "${free_kb:-0}" -gt 40000 ] || fail "$(tr_msg no_space)"

    # Keep an existing password on updates so paired phones stay signed in.
    if [ -z "${AGENT_PASSWORD:-}" ]; then
        AGENT_PASSWORD=$(sh_dev "sed -n \"s/^export ZTE_AGENT_PASSWORD='\\(.*\\)'\$/\\1/p\" /data/local/tmp/start_zte_agent.sh 2>/dev/null" | tr -d '\r')
        [ -n "$AGENT_PASSWORD" ] || fail "$(tr_msg no_pw)"
        tr_msg keep_pw
        echo
    fi

    step 2/$total "$(tr_msg s_cloud)"
    sh_dev '
    for s in zte_dm zte_topsw_fota_result zte_smart_manage zte_topsw_get_brand scp_agent zte_cutoff_protect; do
      [ -x /etc/init.d/$s ] && { /etc/init.d/$s stop >/dev/null 2>&1; /etc/init.d/$s disable >/dev/null 2>&1; }
    done
    killall -q zte_dm zte_topsw_fota_result zte_smart_manage zte_topsw_get_brand scp_agent zte_cutoff_protect 2>/dev/null
    uci -q set zwrt_smart_mng.smart_mng.acc_effect_enable=0 && uci commit zwrt_smart_mng
    uci -q set zwrt_tr069.ManagementServer.PeriodicInformEnable=0; uci -q set zwrt_tr069.Switch.monitor_enable=0; uci commit zwrt_tr069
    cp -n /etc/config/zte_topsw_daemon.conf /data/zte_topsw_daemon.conf.orig 2>/dev/null
    sed -i -E "s/^(sync[[:space:]]+ALL[[:space:]]+(zte_dm|zte_topsw_fota_result))$/#\1/" /etc/config/zte_topsw_daemon.conf
    ' >/dev/null 2>&1
    ok "$(tr_msg cloud_ok)"

    step 3/$total "$(tr_msg s_stop)"
    stop_agent

    step 4/$total "$(tr_msg s_copy)"
    sh_dev 'mkdir -p /data/local/tmp /data/openu60' >/dev/null
    "$ADB" push "$PAYLOAD/zte-agent" /data/zte-agent.new >/dev/null || fail "$(tr_msg push_fail)"
    sh_dev 'chmod 755 /data/zte-agent.new && mv /data/zte-agent.new /data/zte-agent' >/dev/null || fail "$(tr_msg place_fail)"
    for f in zte-agent-run.sh wifi_uplink.sh wifi_uplink_dhcp.sh; do
        "$ADB" push "$PAYLOAD/$f" "/data/local/tmp/$f" >/dev/null || fail "$(tr_msg push_f_fail "$f")"
    done
    # Touchscreen UI (started by the agent; press the power key three times to switch to it).
    if [ -f "$PAYLOAD/openu60-screen" ]; then
        sh_dev 'mkdir -p /data/openu60/screen' >/dev/null
        "$ADB" push "$PAYLOAD/openu60-screen" /data/openu60/screen/openu60-screen.new >/dev/null || fail "$(tr_msg push_scr_fail)"
        sh_dev 'chmod 755 /data/openu60/screen/openu60-screen.new && mv /data/openu60/screen/openu60-screen.new /data/openu60/screen/openu60-screen' >/dev/null
        tr_msg scr_ok
        echo
    fi
    local tmp; tmp=$(mktemp)
    local safe; safe=$(printf '%s' "$AGENT_PASSWORD" | sed "s/'/'\\\\''/g")
    cat > "$tmp" <<STARTEOF
#!/bin/sh
# Starts the zte-agent supervisor detached from whatever shell launched it (adb, rc.local).
export ZTE_AGENT_PASSWORD='$safe'
[ -f /data/zte-agent-apns.json ] && export ZTE_AGENT_LIVE_ACTIVITY_CONFIG=/data/zte-agent-apns.json
cd /data
start-stop-daemon -S -b -x /data/local/tmp/zte-agent-run.sh
STARTEOF
    "$ADB" push "$tmp" /data/local/tmp/start_zte_agent.sh >/dev/null; rm -f "$tmp"
    sh_dev 'chmod 700 /data/local/tmp/start_zte_agent.sh /data/local/tmp/zte-agent-run.sh /data/local/tmp/wifi_uplink.sh /data/local/tmp/wifi_uplink_dhcp.sh' >/dev/null

    step 5/$total "$(tr_msg s_boot)"
    sh_dev '
    sed -i "/zwrt_bsp.usb set/d" /etc/rc.local
    grep -q "start_zte_agent.sh" /etc/rc.local || sed -i "/^exit 0/i sh /data/local/tmp/start_zte_agent.sh" /etc/rc.local
    grep -q "wifi_uplink.sh restore" /etc/rc.local || sed -i "/^exit 0/i (sleep 45; sh /data/local/tmp/wifi_uplink.sh restore) >/dev/null 2>&1 &" /etc/rc.local
    # The firmware weekly reboot runs on UTC (the router time zone), so it lands in the
    # afternoon in Australia and takes the uplink and relay down; the agent supervisor
    # and guards make it unnecessary.
    uci -q get zwrt_zte_mc.reboot_schedule >/dev/null && { uci set zwrt_zte_mc.reboot_schedule.reboot_schedule_enable=0; uci commit zwrt_zte_mc; }
    grep -c "start_zte_agent.sh" /etc/rc.local' >/dev/null
    ok "$(tr_msg boot_ok)"

    local n=6
    if [ -n "${APNS_P8:-}" ]; then
        step 6/$total "$(tr_msg s_push)"
        [ -s "$APNS_P8" ] && grep -q "BEGIN PRIVATE KEY" "$APNS_P8" || fail "$(tr_msg bad_p8)"
        local key_id="${KEY_ID:-$(basename "$APNS_P8" | sed -n 's/^AuthKey_\([A-Z0-9]\{10\}\)\.p8$/\1/p')}"
        [ -n "$key_id" ] || fail "$(tr_msg bad_kid)"
        "$ADB" push "$APNS_P8" /data/apns.p8 >/dev/null || fail "$(tr_msg key_fail)"
        tmp=$(mktemp)
        printf '{"enabled":true,"team_id":"%s","key_id":"%s","bundle_id":"%s","key_file":"/data/apns.p8","environment":"%s","interval_seconds":30,"stale_after_seconds":120,"push_priority":5}\n' \
            "${TEAM_ID:?TEAM_ID required}" "$key_id" "${BUNDLE_ID:?BUNDLE_ID required}" "${APNS_ENV:-production}" > "$tmp"
        "$ADB" push "$tmp" /data/zte-agent-apns.json >/dev/null; rm -f "$tmp"
        sh_dev 'chmod 600 /data/apns.p8 /data/zte-agent-apns.json' >/dev/null
        ok "$(tr_msg key_ok)"
        n=7
    fi

    step $n/$total "$(tr_msg s_start)"
    sh_dev 'rm -f /tmp/zte-agent.stop; sh /data/local/tmp/start_zte_agent.sh' >/dev/null 2>&1
    "$ADB" forward tcp:19091 tcp:9090 >/dev/null
    local token=""
    for i in $(seq 1 40); do
        token=$(curl -sf -m 3 http://127.0.0.1:19091/api/auth/login -H 'Content-Type: application/json' \
            --data-binary "$(printf '%s' "$AGENT_PASSWORD" | /usr/bin/python3 -c 'import json,sys; print(json.dumps({"password": sys.stdin.read()}))' 2>/dev/null || printf '{"password":"%s"}' "$AGENT_PASSWORD")" \
            | sed -n 's/.*"token":"\([^"]*\)".*/\1/p')
        [ -n "$token" ] && break
        sleep 1
    done
    if [ -z "$token" ]; then
        "$ADB" forward --remove tcp:19091 >/dev/null 2>&1
        sh_dev 'tail -20 /tmp/zte-agent.log' 2>/dev/null
        fail "$(tr_msg no_resp)"
    fi
    info=$(curl -sf -m 5 http://127.0.0.1:19091/api/tunnel/info -H "Authorization: Bearer $token")
    "$ADB" forward --remove tcp:19091 >/dev/null 2>&1
    tr_msg dev_id "$(printf '%s' "$info" | sed -n 's/.*"device_id":"\([^"]*\)".*/\1/p')"
    echo
    ok "$(tr_msg inst_ok)"
}

cmd_uninstall() {
    need_device
    step 1/3 "$(tr_msg u_stop)"
    stop_agent
    step 2/3 "$(tr_msg u_boot)"
    sh_dev '
    sed -i "/start_zte_agent.sh/d; /wifi_uplink.sh restore/d; /zwrt_bsp.usb set/d" /etc/rc.local
    sh /data/local/tmp/wifi_uplink.sh mode hotspot >/dev/null 2>&1' >/dev/null 2>&1
    step 3/3 "$(tr_msg u_del)"
    sh_dev 'for d in /proc/[0-9]*; do c=$(tr "\0" " " < $d/cmdline 2>/dev/null); case "$c" in "/data/openu60/screen/openu60-screen "*) kill ${d#/proc/};; esac; done; sleep 2; pidof zte_topsw_devui >/dev/null || /etc/init.d/zte_topsw_devui start' >/dev/null 2>&1
    sh_dev 'rm -f /data/zte-agent /data/local/tmp/start_zte_agent.sh /data/local/tmp/zte-agent-run.sh /tmp/zte-agent.stop /data/openu60/screen/openu60-screen' >/dev/null
    ok "$(tr_msg u_ok)"
}

case "${1:-}" in
    status) cmd_status ;;
    backup-config) shift; cmd_backup_config "$@" ;;
    backup-full) shift; cmd_backup_full "$@" ;;
    install) cmd_install ;;
    uninstall) cmd_uninstall ;;
    *) echo "usage: $0 status|backup-config <dir>|backup-full <dir>|install|uninstall"; exit 2 ;;
esac
