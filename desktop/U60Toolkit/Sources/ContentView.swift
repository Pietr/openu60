import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct ContentView: View {
    @AppStorage("openu60_lang") private var langCode = AppLang.enUs.rawValue
    @AppStorage("openu60_lang_configured") private var langConfigured = false
    @State private var kit = Toolkit()
    @State private var draftLang: AppLang = .enUs

    private var lang: AppLang { AppLang.resolve(langCode) }
    private func t(_ key: String) -> String { I18n.t(key, lang: lang) }
    private func tf(_ key: String, _ vars: [String: String]) -> String { I18n.tf(key, lang: lang, vars) }

    // Debug mode
    @State private var gateway = "192.168.0.1"
    @State private var adminPassword = ""
    @State private var enabling = false
    @State private var enableMessage: (ok: Bool, text: String)?

    // Backup
    @State private var fullBackup = false

    // Install
    @State private var keepPassword = true
    @State private var appPassword = Toolkit.newPassword()
    @State private var confirmInstall = false
    @State private var confirmFullBackup = false
    /// Folder of the backup made in this window, so the install step can point at it.
    @State private var lastBackup: URL?
    @State private var confirmUninstall = false
    @State private var showPasswordOnce: String?

    var body: some View {
        HSplitView {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    header
                    if kit.adbPath == nil { adbMissing }
                    debugBox
                    backupBox
                    installBox
                    pairBox
                    uninstallBox
                }
                .padding(20)
            }
            .frame(minWidth: 430)
            logPane
                .frame(minWidth: 300)
        }
        .task {
            kit.lang = lang
            kit.startWatching()
        }
        .onChange(of: langCode) { _, newVal in
            kit.lang = AppLang.resolve(newVal)
        }
        .sheet(isPresented: Binding(get: { !langConfigured }, set: { _ in })) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 8) {
                    Image(systemName: "globe")
                        .font(.title2)
                        .foregroundStyle(.blue)
                    Text(I18n.t("lang.firstRunTitle", lang: draftLang)).font(.title2.bold())
                }
                Text(I18n.t("lang.firstRunDesc", lang: draftLang))
                    .font(.callout)
                    .foregroundStyle(.secondary)
                Picker(I18n.t("lang.label", lang: draftLang), selection: $draftLang) {
                    ForEach(AppLang.allCases) { item in
                        Text(item.displayName).tag(item)
                    }
                }
                .pickerStyle(.radioGroup)
                HStack {
                    Spacer()
                    Button(I18n.t("lang.confirm", lang: draftLang)) {
                        langCode = draftLang.rawValue
                        kit.lang = draftLang
                        langConfigured = true
                    }
                    .buttonStyle(.borderedProminent)
                }
            }
            .padding(24)
            .frame(minWidth: 340)
            .interactiveDismissDisabled()
        }
        .confirmationDialog(kit.agentInstalled ? t("step3.confirmUpdate") : t("step3.confirmInstall"), isPresented: $confirmInstall) {
            Button(kit.agentInstalled ? t("step3.update") : t("step3.install")) { Task { await install() } }
        } message: {
            Text(lastBackup == nil ? t("step3.msgNoBackup") : t("step3.msgBacked"))
        }
        .confirmationDialog(t("step5.confirmTitle"), isPresented: $confirmUninstall) {
            Button(t("step5.confirmBtn"), role: .destructive) { Task { await kit.run(["uninstall"]) } }
        } message: {
            Text(t("step5.confirmMsg"))
        }
        .alert(t("step2.alertTitle"), isPresented: $confirmFullBackup) {
            Button(t("step2.alertStart")) { chooseBackupFolder() }
            Button(t("common.cancel"), role: .cancel) {}
        } message: {
            Text(t("step2.alertBody"))
        }
        .alert(t("pw.title"), isPresented: Binding(get: { showPasswordOnce != nil }, set: { if !$0 { showPasswordOnce = nil } })) {
            Button(t("pw.copy")) {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(showPasswordOnce ?? "", forType: .string)
                showPasswordOnce = nil
            }
            Button(t("pw.done"), role: .cancel) { showPasswordOnce = nil }
        } message: {
            Text(tf("pw.body", ["pw": showPasswordOnce ?? ""]))
        }
    }

    // MARK: - Header

    private var header: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center) {
                Text(t("app.title")).font(.largeTitle.bold())
                Spacer()
                HStack(spacing: 6) {
                    Image(systemName: "globe").foregroundStyle(.secondary)
                    Picker(t("lang.label"), selection: Binding(
                        get: { lang },
                        set: { newLang in
                            langCode = newLang.rawValue
                            langConfigured = true
                            kit.lang = newLang
                        }
                    )) {
                        ForEach(AppLang.allCases) { item in
                            Text(item.shortLabel).tag(item)
                        }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    .frame(width: 150)
                }
            }
            Text(t("app.subtitle"))
                .foregroundStyle(.secondary)
            HStack(spacing: 8) {
                chip(kit.deviceConnected ? t("chip.connected") : t("chip.disconnected"), on: kit.deviceConnected)
                if kit.deviceConnected {
                    chip(kit.agentInstalled ? (kit.status["agent_running"] == "yes" ? t("chip.running") : t("chip.stopped")) : t("chip.absent"), on: kit.agentInstalled)
                    chip(kit.status["fota"] == "off" ? t("chip.fotaOff") : t("chip.fotaOn"), on: kit.status["fota"] == "off")
                    if let fw = kit.status["firmware"], !fw.isEmpty {
                        Text(fw).font(.caption.monospaced()).foregroundStyle(.secondary)
                    }
                }
            }
        }
    }

    private func chip(_ text: String, on: Bool) -> some View {
        Label(text, systemImage: on ? "checkmark.circle.fill" : "circle")
            .font(.caption.weight(.medium))
            .padding(.horizontal, 8).padding(.vertical, 4)
            .background((on ? Color.green : Color.secondary).opacity(0.15), in: Capsule())
            .foregroundStyle(on ? Color.green : Color.secondary)
    }

    private var adbMissing: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 8) {
                Label(t("adb.missing"), systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange)
                Text(t("adb.installCmd"))
                Text("brew install android-platform-tools").font(.body.monospaced()).textSelection(.enabled)
                Button(t("adb.copyCmd")) {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString("brew install android-platform-tools", forType: .string)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    // MARK: - 1. Debug mode

    private var debugBox: some View {
        GroupBox(t("step1.title")) {
            VStack(alignment: .leading, spacing: 10) {
                if kit.deviceConnected {
                    Label(t("step1.done"), systemImage: "checkmark.seal.fill").foregroundStyle(.green)
                } else {
                    Text(t("step1.desc"))
                        .font(.callout).foregroundStyle(.secondary)
                }
                HStack {
                    TextField(t("step1.gw"), text: $gateway).frame(width: 140)
                    SecureField(t("step1.pw"), text: $adminPassword)
                    Button {
                        Task { await enableDebug() }
                    } label: {
                        if enabling { ProgressView().controlSize(.small) } else { Text(t("step1.btn")) }
                    }
                    .disabled(adminPassword.isEmpty || enabling || kit.isRunning)
                }
                if let m = enableMessage {
                    Text(m.text).font(.callout).foregroundStyle(m.ok ? .green : .red)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(6)
        }
    }

    private func enableDebug() async {
        enabling = true
        enableMessage = nil
        defer { enabling = false }
        do {
            try await RouterWeb.enableDebugMode(gateway: gateway.trimmingCharacters(in: .whitespaces), password: adminPassword, lang: lang)
            adminPassword = ""
            enableMessage = (true, t("step1.waiting"))
            for _ in 0..<15 {
                try? await Task.sleep(for: .seconds(2))
                await kit.refreshStatus()
                if kit.deviceConnected { enableMessage = (true, t("step1.connected")); return }
            }
            enableMessage = (false, t("step1.timeout"))
        } catch {
            enableMessage = (false, error.localizedDescription)
        }
    }

    // MARK: - 2. Backup

    private var backupBox: some View {
        GroupBox(t("step2.title")) {
            VStack(alignment: .leading, spacing: 10) {
                Picker(t("step2.picker"), selection: $fullBackup) {
                    Text(t("step2.cfg")).tag(false)
                    Text(t("step2.full")).tag(true)
                }
                .pickerStyle(.radioGroup)
                Text(fullBackup ? t("step2.fullDesc") : t("step2.cfgDesc"))
                    .font(.callout).foregroundStyle(.secondary)
                Button(t("step2.btn")) {
                    if fullBackup { confirmFullBackup = true } else { chooseBackupFolder() }
                }
                .disabled(!kit.deviceConnected || kit.isRunning)
                if let lastBackup {
                    Label(tf("step2.saved", ["name": lastBackup.lastPathComponent]), systemImage: "arrow.down.circle.fill")
                        .font(.callout).foregroundStyle(.green)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(6)
        }
    }

    private func chooseBackupFolder() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.prompt = t("step2.prompt")
        panel.directoryURL = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
        guard panel.runModal() == .OK, let base = panel.url else { return }
        let stamp = Date().formatted(.iso8601.year().month().day().time(includingFractionalSeconds: false)).replacingOccurrences(of: ":", with: "")
        let folder = base.appendingPathComponent("\(t("step2.folderPrefix")) \(stamp)")
        Task {
            let ok = await kit.run([fullBackup ? "backup-full" : "backup-config", folder.path])
            if ok {
                lastBackup = folder
                NSWorkspace.shared.activateFileViewerSelecting([folder])
            }
        }
    }

    // MARK: - 3. Install

    private var installBox: some View {
        GroupBox(t("step3.title")) {
            VStack(alignment: .leading, spacing: 10) {
                if kit.agentInstalled {
                    Toggle(t("step3.keepPw"), isOn: $keepPassword)
                }
                if !kit.agentInstalled || !keepPassword {
                    HStack {
                        Text(t("step3.pwLabel"))
                        TextField("", text: $appPassword).font(.body.monospaced())
                        Button(t("step3.pwRegen")) { appPassword = Toolkit.newPassword() }
                    }
                    if !passwordValid {
                        Text(t("step3.pwRule")).font(.caption).foregroundStyle(.red)
                    }
                    Text(t("step3.pwHint")).font(.caption).foregroundStyle(.secondary)
                }
                Label(t("step3.note"), systemImage: "globe")
                    .font(.callout).foregroundStyle(.secondary)
                Button(kit.agentInstalled ? t("step3.update") : t("step3.install")) { confirmInstall = true }
                    .buttonStyle(.borderedProminent)
                    .disabled(!kit.deviceConnected || kit.isRunning || !installReady)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(6)
        }
    }

    private var passwordValid: Bool {
        (8...64).contains(appPassword.count) && appPassword.allSatisfy { $0.isLetter && $0.isASCII || $0.isNumber && $0.isASCII || "-_.".contains($0) }
    }

    private var installReady: Bool {
        let passwordOK = (kit.agentInstalled && keepPassword) || passwordValid
        return passwordOK
    }

    private func install() async {
        var env: [String: String] = [:]
        let newPassword = !(kit.agentInstalled && keepPassword)
        if newPassword { env["AGENT_PASSWORD"] = appPassword }
        let ok = await kit.run(["install"], env: env)
        if ok && newPassword {
            showPasswordOnce = appPassword
            appPassword = Toolkit.newPassword()
        }
    }

    // MARK: - 4. Pair

    private var pairBox: some View {
        GroupBox(t("step4.title")) {
            VStack(alignment: .leading, spacing: 6) {
                Text(t("step4.l1"))
                Text(t("step4.l2"))
                Text(t("step4.l3"))
                if kit.status["agent_running"] == "yes" {
                    Label(t("step4.ready"), systemImage: "checkmark.circle.fill").foregroundStyle(.green)
                }
            }
            .font(.callout)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(6)
        }
    }

    // MARK: - 5. Uninstall

    private var uninstallBox: some View {
        GroupBox(t("step5.title")) {
            HStack {
                Text(t("step5.desc")).font(.callout).foregroundStyle(.secondary)
                Spacer()
                Button(t("step5.btn"), role: .destructive) { confirmUninstall = true }
                    .disabled(!kit.deviceConnected || !kit.agentInstalled || kit.isRunning)
            }
            .padding(6)
        }
    }

    // MARK: - Log

    @ViewBuilder
    private func runningStatus(now: Date) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            if let fraction = kit.progressFraction {
                ProgressView(value: fraction)
            } else {
                ProgressView(value: Double(max(kit.stepNumber - 1, 0)), total: Double(max(kit.stepTotal, 1)))
            }
            Text(kit.stepTotal > 0 ? tf("log.step", ["n": "\(kit.stepNumber)", "total": "\(kit.stepTotal)", "title": kit.stepTitle]) : t("log.preparing"))
                .font(.caption).foregroundStyle(.secondary)
            if kit.progressTotal > 0 {
                Text(progressLine)
                    .font(.caption.monospacedDigit()).foregroundStyle(.secondary)
            }
            let silent = now.timeIntervalSince(kit.lastOutputAt)
            if silent > 60 {
                Label(tf("log.silent", ["min": "\(Int(silent / 60))"]), systemImage: "hourglass")
                    .font(.caption).foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                Text(t("log.keepCable")).font(.caption2).foregroundStyle(.tertiary)
            }
        }
    }

    private var progressLine: String {
        let gb = { (b: Int64) in String(format: "%.1f", Double(b) / 1_073_741_824) }
        var text = tf("log.readProgress", ["done": gb(kit.progressDone), "total": gb(kit.progressTotal)])
        if kit.progressRate > 0 { text += String(format: " · %.1f MB/s", kit.progressRate / 1_048_576) }
        if let left = kit.secondsLeft {
            text += left < 90 ? t("log.soon") : tf("log.eta", ["min": "\(Int((left / 60).rounded()))"])
        }
        return text
    }

    private var logPane: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text(t("log.title")).font(.headline)
                Spacer()
                Button(t("log.copy")) { kit.copyLog() }.disabled(kit.log.isEmpty)
                Button(t("log.clear")) { kit.log.removeAll() }.disabled(kit.log.isEmpty || kit.isRunning)
            }
            if kit.isRunning {
                TimelineView(.periodic(from: .now, by: 1)) { context in
                    runningStatus(now: context.date)
                }
            } else if let r = kit.result {
                Label(r.text, systemImage: r.ok ? "checkmark.circle.fill" : "xmark.octagon.fill")
                    .foregroundStyle(r.ok ? .green : .red)
            }
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 2) {
                        ForEach(Array(kit.log.enumerated()), id: \.offset) { i, line in
                            Text(line).font(.caption.monospaced()).textSelection(.enabled).id(i)
                                .foregroundStyle(line.hasPrefix("✗") ? .red : (line.hasPrefix("✓") ? .green : .primary))
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(8)
                }
                .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 8))
                .onChange(of: kit.log.count) { _, n in
                    if n > 0 { proxy.scrollTo(n - 1, anchor: .bottom) }
                }
            }
        }
        .padding(16)
    }
}
