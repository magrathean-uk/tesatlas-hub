// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// Onboarding checks, logs and the diagnostics report.
extension HubController {
    @MainActor func runOnboardingChecks(expectRunning: Bool,
                             completion: @escaping @MainActor @Sendable (Result<[HubOnboardingCheck], Error>) -> Void) {
        HubAppLog.shared.record("verification.started", category: "onboarding",
                                fields: ["expect_running": expectRunning ? "true" : "false"])
        #if DEBUG
        if previewMode {
            DispatchQueue.main.async { completion(.success(Self.previewOnboardingChecks)) }
            return
        }
        #endif
        // V is acquired for each active verification transaction (its Stop, checks and
        // marker advancement), automatic or a retry.
        guard let op = admit(.verification, phase: "verify", completion: completion) else { return }
        let finish: @Sendable (Result<[HubOnboardingCheck], Error>) -> Void = { result in
            op.finish(result) { outcome in DispatchQueue.main.async { completion(outcome) } }
        }
        if !expectRunning, migrationHandoverState?.historyOnly == true {
            op.phase("stop")
            op.service(["service", "stop"]) { [self] result in
                switch result {
                case .success:
                    performOnboardingChecks(op, expectRunning: false, completion: finish)
                case let .failure(error):
                    finish(.failure(error))
                }
            }
            return
        }
        if !expectRunning, migrationHandoverState != nil {
            op.phase("stop")
            op.service(["service", "stop"]) { [self] stopResult in
                switch stopResult {
                case .success:
                    performOnboardingChecks(op, expectRunning: false, completion: finish)
                case let .failure(error):
                    finish(.failure(error))
                }
            }
            return
        }
        performOnboardingChecks(op, expectRunning: expectRunning, completion: finish)
    }

    func performOnboardingChecks(_ op: HubLifecycleOperation,
                                         expectRunning: Bool,
                                         completion: @escaping @Sendable (Result<[HubOnboardingCheck], Error>) -> Void) {
        op.phase("checks")
        if !expectRunning, migrationHandoverState?.historyOnly == true {
            op.run(["--config", configPath.path, "preflight", "--history-only"]) { [self] result in
                let ready: Bool
                switch result {
                case let .success(output):
                    ready = Self.historyOnlyPreflightReady(output)
                case .failure:
                    ready = false
                }
                let checks = [
                    HubOnboardingCheck(title: HubL10n.text("hub.HubController.2905.957", fallback: "Hub"), detail: HubL10n.text("hub.HubController.2905.958", fallback: "Stopped for history verification"), passed: true),
                    HubOnboardingCheck(title: HubL10n.text("hub.HubController.2906.959", fallback: "Signed history"), detail: ready ? HubL10n.text("hub.HubController.2906.960", fallback: "Published and ready") : HubL10n.text("hub.HubController.2906.961", fallback: "Not ready"), passed: ready),
                    HubOnboardingCheck(title: HubL10n.text("hub.HubController.2907.962", fallback: "Collection"), detail: ready ? HubL10n.text("hub.HubController.2907.963", fallback: "Disabled") : HubL10n.text("hub.HubController.2907.964", fallback: "Check the local Hub configuration"), passed: ready),
                    HubOnboardingCheck(title: HubL10n.text("hub.HubController.1162.479", fallback: "Tesla account"), detail: HubL10n.text("hub.HubController.2908.966", fallback: "Not connected; history is available offline"), passed: true)
                ]
                if ready, var handover = migrationHandoverState {
                    handover.phase = .awaitingHandover
                    do { try writeMigrationHandoverMarker(handover) }
                    catch {
                        completion(.failure(error))
                        return
                    }
                }
                completion(.success(checks))
            }
            return
        }
        let finish: @Sendable (Result<String, Error>) -> Void = { [self] doctorResult in
            logs { [self] logText in
              // A fresh takeover never installed the agent, so offline verification accepts a confirmed
              // unloaded job as well as an installed, stopped one. Loaded and unknown states still fail.
              serviceRunner.loadedState { [self] loaded in
                // Read readiness last, so the wizard and dashboard use the same current state.
                refresh { [self] snapshot in
                    let confirmedUnloaded: Bool
                    if case .unloaded = loaded { confirmedUnloaded = true } else { confirmedUnloaded = false }
                    let servicePassed = expectRunning
                        ? snapshot.health == .running
                        : snapshot.health == .stopped || (snapshot.health == .needsInstall && confirmedUnloaded)
                    let serviceDetail = expectRunning
                        ? snapshot.service
                        : (servicePassed ? HubL10n.text("hub.HubController.2932.967", fallback: "Installed and safely stopped") : snapshot.service)
                    let vehiclePassed = snapshot.hasConfiguredVehicle
                    let doctorPassed: Bool
                    let doctorDetail: String
                    switch doctorResult {
                    case .success:
                        doctorPassed = !expectRunning || servicePassed
                        doctorDetail = expectRunning
                            ? (servicePassed ? HubL10n.text("hub.HubController.2943.972", fallback: "Live readiness passed; full integrity check available in Diagnostics")
                               : HubL10n.text("hub.HubController.2944.973", fallback: "Hub is not ready yet. Wait a moment, then run again."))
                            : HubL10n.text("hub.OnboardingWindowController.1165.2025", fallback: "Passed")
                    case let .failure(error):
                        doctorPassed = false
                        doctorDetail = Self.conciseDiagnostic(error.localizedDescription)
                    }
                    let noLogsYet = logText.hasPrefix("No Hub logs are available yet.")
                    let logsPassed = expectRunning ? !noLogsYet && !logText.isEmpty : true
                    let logsDetail = noLogsYet
                        ? (expectRunning ? HubL10n.text("hub.HubController.2953.976", fallback: "No logs yet") : HubL10n.text("hub.HubController.2953.977", fallback: "No service logs while stopped"))
                        : (logText.isEmpty ? HubL10n.text("hub.HubController.2954.978", fallback: "Unavailable") : HubL10n.text("hub.HubController.2954.979", fallback: "Readable"))
                    let checks = [
                        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1161.477", fallback: "Service"), detail: serviceDetail, passed: servicePassed),
                        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1162.479", fallback: "Tesla account"), detail: snapshot.account,
                                           passed: snapshot.accountState == .connected),
                        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1163.481", fallback: "Vehicle"), detail: snapshot.vehicleName,
                                           passed: vehiclePassed),
                        HubOnboardingCheck(title: HubL10n.text("hub.DiagnosticsWindowController.374.248", fallback: "Database"), detail: snapshot.database,
                                           passed: snapshot.databaseState == .healthy),
                        HubOnboardingCheck(title: HubL10n.text("hub.AppDelegate.123.39", fallback: "Diagnostics"), detail: doctorDetail,
                                           passed: doctorPassed),
                        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1166.487", fallback: "Logs"),
                                           detail: logsDetail,
                                           passed: logsPassed)
                    ]
                    guard !expectRunning,
                          checks.allSatisfy(\.passed),
                          var handover = migrationHandoverState else {
                        HubAppLog.shared.record(
                            "verification.completed",
                            category: "onboarding",
                            fields: [
                                "passed": checks.allSatisfy(\.passed) ? "true" : "false",
                                "failed_checks": checks.filter { !$0.passed }.map(\.title).joined(separator: ",")
                            ]
                        )
                        completion(.success(checks))
                        return
                    }
                    handover.phase = .awaitingHandover
                    do {
                        try writeMigrationHandoverMarker(handover)
                        HubAppLog.shared.record("verification.completed", category: "onboarding",
                                                fields: ["handover": "awaiting_user", "passed": "true"])
                        completion(.success(checks))
                    } catch {
                        HubAppLog.shared.record("verification.failed", category: "onboarding",
                                                level: "ERROR",
                                                fields: ["error_code": HubAppLog.errorCode(error)])
                        completion(.failure(error))
                    }
                }
              }
            }
        }
        if expectRunning {
            // Immutable doctor requires a stopped writer. Status opens the live database
            // read-only and checks readiness without pausing collection or calling Tesla.
            finish(.success(""))
        } else {
            op.run(["--config", configPath.path, "doctor"], completion: finish)
        }
    }

    static func conciseDiagnostic(_ message: String) -> String {
        let line = message.split(whereSeparator: { $0.isNewline }).first.map(String.init)
            ?? HubL10n.text("hub.HubController.3010.1006", fallback: "Failed")
        return String(line.prefix(160))
    }

    func logs(maximumBytes: Int = 128 * 1024, completion: @escaping @MainActor @Sendable (String) -> Void) {
        if previewMode {
            onMainThread { completion("Preview mode\n\n[INFO] Tesatlas Hub is running in the background.\n[INFO] Vehicle went offline\n[INFO] Position stored\n") }
            return
        }
        DispatchQueue.global(qos: .utility).async {
            let folder = self.configuredLogDirectory
                ?? self.homeDirectory.appendingPathComponent("Library/Logs/Tesatlas Hub", isDirectory: true)
            let files = [
                ("hub.out.log", folder.appendingPathComponent("hub.out.log")),
                ("hub.err.log", folder.appendingPathComponent("hub.err.log"))
            ]
            let contents = files.compactMap { name, url in
                Self.logTail(of: url, maximumBytes: maximumBytes).map { tail in
                    let attributes = try? FileManager.default.attributesOfItem(atPath: url.path)
                    let modified = attributes?[.modificationDate] as? Date
                    let timestamp = modified.map { ISO8601DateFormatter().string(from: $0) } ?? "unknown"
                    return "File last written: \(timestamp). This file may contain historical errors, not current service status.\n== \(name) ==\n\(tail)"
                }
            }
            let text = contents.isEmpty ? "No Hub logs are available yet.\n" : contents.joined(separator: "\n")
            DispatchQueue.main.async { completion(text) }
        }
    }

    @MainActor func diagnostics() -> [String] {
        snapshot.diagnosticLines + (serviceDiagnostic.map { [Self.serviceDiagnosticLine($0)] } ?? [])
    }

    static func serviceDiagnosticLine(_ message: String, bundle: Bundle = .main) -> String {
        HubL10n.format("hub.service.diagnostic_line", fallback: "Service: %1$@",
                       arguments: [message], bundle: bundle)
    }

    @MainActor func runFullDiagnostics(completion: @escaping @MainActor @Sendable (String) -> Void) {
        if previewMode {
            completion("Preview mode\n\n" + supportMetadata() + "\n\n"
                + snapshot.diagnosticLines.joined(separator: "\n"))
            return
        }
        // G is acquired before the initial loaded-state query and held through the
        // doctor, preflight, status and log work, the policy check, the ordinary resume or
        // recovery, the duty release and the final report, whichever surface asked.
        guard let op = admit(.diagnostics, phase: "state", refused: { refusal in
            switch refusal {
            case .deleting, .deleted, .busy(.delete):
                completion(HubL10n.text("hub.diagnostics.delete_in_progress",
                                        fallback: "Diagnostics were not run because Delete Hub and Data is in progress."))
            default:
                completion(HubL10n.text("hub.diagnostics.not_run_busy",
                                        fallback: "Diagnostics were not run because another Hub operation is in progress. Nothing was changed."))
            }
        }) else { return }
        // F8-6: a recovery finishes on the service controller's queue, and so can the release of a held child;
        // the report goes to window code, which is main-queue only.
        let finish: @Sendable (String) -> Void = { report in
            op.settle {
                onMainThread { completion(report) }
            }
        }
        // The pre-pause query only decides whether to pause; the controller holds the
        // record that decides the restart (RD1).
        op.loadedState { [self] state in
            switch state {
            case .loaded:
                // On disk before the pause: if the app dies during the checks, its next launch
                // starts the Hub again.
                do { try owedRestart.oweResume() } catch {
                    op.phase("checks")
                    runFullDiagnosticsWhileStopped(op) { report in
                        finish(Self.servicePauseFailureSection(error) + "\n\n" + report)
                    }
                    return
                }
                op.phase("pause")
                op.service(["service", "pause"]) { [self] pauseResult in
                    switch pauseResult {
                    case .success:
                        op.phase("checks")
                        runFullDiagnosticsWhileStopped(op) { [self] report in
                            op.phase("policy")
                            verifyHistoryOnlyStartPolicy(op) { [self] policyResult in
                                switch policyResult {
                                case .success:
                                    op.phase("resume")
                                    op.serviceAfterOtherChildren(["service", "start"]) { [self] startResult in
                                        switch startResult {
                                        case .success:
                                            finish(report + "\n\n" + Self.serviceResumeSection(startResult))
                                        case let .failure(startError):
                                            // The recovery's own result is reported too, and a restart
                                            // that could not be confirmed is judged by refreshed status.
                                            recoverThenFail(op, startError) { outcome in
                                                finish(report + "\n\n"
                                                       + Self.serviceResumeSection(outcome.map { _ in "" }))
                                            }
                                        }
                                    }
                                case let .failure(error):
                                    // History-only start policy refused: the Hub is deliberately
                                    // left stopped, so no start is owed any more.
                                    op.releaseRestartRecord()
                                    finish(report + "\n\n" + Self.serviceResumeSection(.failure(error)))
                                }
                            }
                        }
                    case let .failure(error):
                        op.phase("checks")
                        runFullDiagnosticsWhileStopped(op) { [self] report in
                            op.phase("recovery")
                            op.recoverAfterPause { [self] recovery in
                                serviceRecoverySection(recovery) { section in
                                    finish(Self.servicePauseFailureSection(error) + "\n\n" + report + section)
                                }
                            }
                        }
                    }
                }
            case .unloaded:
                op.phase("checks")
                runFullDiagnosticsWhileStopped(op, completion: finish)
            case let .unknown(error):
                op.phase("checks")
                runFullDiagnosticsWhileStopped(op) { report in
                    finish(Self.serviceStateFailureSection(error) + "\n\n" + report)
                }
            }
        }
    }

    /// The recovery section of a failed pause. A recovery that could not be confirmed
    /// refreshes status and says the Hub did not restart only when status shows it stopped.
    func serviceRecoverySection(_ result: Result<String, Error>,
                                        completion: @escaping @Sendable (String) -> Void) {
        switch result {
        case let .success(note):
            completion(note.isEmpty ? "" : "\n\n== service recovery ==\n\(note)")
        case let .failure(error):
            guard (error as? HubServiceRestartReport)?.isUnconfirmed == true else {
                completion("\n\n== service recovery (failed) ==\n\(error.localizedDescription)")
                return
            }
            unconfirmedRestartText(after: nil) { text in
                completion("\n\n== service recovery (failed) ==\n\(text)")
            }
        }
    }

    static func servicePauseFailureSection(_ error: Error) -> String {
        "== service pause (failed) ==\n\(error.localizedDescription)"
    }

    static func serviceStateFailureSection(_ error: Error) -> String {
        "== service state check (failed) ==\n\(error.localizedDescription)"
    }

    static func serviceResumeSection(_ result: Result<String, Error>) -> String {
        switch result {
        case .success:
            return "== service resume ==\nHub collection resumed."
        case let .failure(error):
            return "== service resume (failed) ==\n\(error.localizedDescription)"
        }
    }

    func runFullDiagnosticsWhileStopped(_ op: HubLifecycleOperation,
                                                completion: @escaping @Sendable (String) -> Void) {
        let diagnosticsStarted = Date()
        HubAppLog.shared.record("checks.started", category: "diagnostics")
        let config = ["--config", configPath.path]
        @Sendable func section(_ title: String,
                     _ result: Result<String, Error>,
                     durationMilliseconds: Int) -> String {
            switch result {
            case let .success(output):
                return "== \(title) ==\nDuration: \(durationMilliseconds) ms\n"
                    + "\(output.trimmingCharacters(in: .whitespacesAndNewlines))\n"
            case let .failure(error):
                return "== \(title) (failed) ==\nDuration: \(durationMilliseconds) ms\n"
                    + "\(error.localizedDescription)\n"
            }
        }
        let doctorStarted = Date()
        op.run(config + ["doctor"]) { [self] doctor in
            let doctorMilliseconds = Int(Date().timeIntervalSince(doctorStarted) * 1000)
            let preflightStarted = Date()
            op.run(config + ["preflight"]) { [self] preflight in
                let preflightMilliseconds = Int(Date().timeIntervalSince(preflightStarted) * 1000)
                let statusStarted = Date()
                op.run(config + ["status"]) { [self] status in
                    let statusMilliseconds = Int(Date().timeIntervalSince(statusStarted) * 1000)
                    let logsStarted = Date()
                    logs(maximumBytes: 512 * 1024) { [self] logText in
                        let logsMilliseconds = Int(Date().timeIntervalSince(logsStarted) * 1000)
                        let failedSections = [doctor, preflight, status].reduce(into: 0) { count, result in
                            if case .failure = result { count += 1 }
                        }
                        let report = [
                            "Tesatlas Hub diagnostics",
                            "The source database is not changed. Stored Owner and Fleet tokens are not deleted.",
                            "",
                            supportMetadata(),
                            "",
                            section("doctor — Hub database, tokens, TLS, collector", doctor,
                                    durationMilliseconds: doctorMilliseconds),
                            section("preflight — selected provider credentials", preflight,
                                    durationMilliseconds: preflightMilliseconds),
                            section("status — vehicles and credential presence", status,
                                    durationMilliseconds: statusMilliseconds),
                            "== recent logs ==",
                            "Read duration: \(logsMilliseconds) ms",
                            logText.trimmingCharacters(in: .whitespacesAndNewlines)
                        ].joined(separator: "\n")
                        HubAppLog.shared.record(
                            "checks.completed",
                            category: "diagnostics",
                            level: failedSections == 0 ? "INFO" : "WARN",
                            fields: [
                                "duration_ms": String(Int(Date().timeIntervalSince(diagnosticsStarted) * 1000)),
                                "failed_sections": String(failedSections),
                                "doctor_ms": String(doctorMilliseconds),
                                "logs_ms": String(logsMilliseconds),
                                "preflight_ms": String(preflightMilliseconds),
                                "status_ms": String(statusMilliseconds)
                            ]
                        )
                        completion(report)
                    }
                }
            }
        }
    }

    @MainActor func supportMetadata() -> String {
        let bundle = Bundle.main
        let appVersion = bundle.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
            ?? "development"
        let appBuild = bundle.object(forInfoDictionaryKey: "CFBundleVersion") as? String
            ?? "development"
        let provider = snapshot.provider?.displayName ?? "Not configured"
        let serviceState: String
        switch snapshot.health {
        case .running: serviceState = snapshot.betweenWindows == nil ? "running" : "idle between windows"
        case .stopped: serviceState = "stopped"
        case .needsInstall: serviceState = "not installed"
        case .degraded: serviceState = "needs attention"
        }
#if arch(arm64)
        let architecture = "arm64"
#elseif arch(x86_64)
        let architecture = "x86_64"
#else
        let architecture = "unknown"
#endif
        let availableStorage: String
        if let bytes = try? homeDirectory.resourceValues(
            forKeys: [.volumeAvailableCapacityForImportantUsageKey]
        ).volumeAvailableCapacityForImportantUsage {
            availableStorage = ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
        } else {
            availableStorage = "Unavailable"
        }
        var metadata = [
            "== support metadata ==",
            "Generated: \(ISO8601DateFormatter().string(from: Date()))",
            "App: \(appVersion) (\(appBuild))",
            "App build configuration: \(HubRelease.bundledBuildConfiguration ?? "unbound")",
            "App source: \(HubRelease.bundledSourceCommit ?? "unbound")",
            "Expected Hub: \(HubRelease.bundledVersion)",
            "Observed Hub: \(snapshot.serviceVersion ?? "unknown")",
            "Service: \(serviceState)",
            "Provider: \(provider)",
            "macOS: \(ProcessInfo.processInfo.operatingSystemVersionString)",
            "Architecture: \(architecture)",
            "Available storage: \(availableStorage)"
        ]
        if let developmentConfiguration {
            metadata.insert("Runtime: explicit local development LaunchAgent", at: 5)
            metadata.insert("Mode: \(developmentConfiguration.mode.rawValue)", at: 6)
            metadata.insert("Binary: \(developmentConfiguration.binary.path)", at: 7)
            metadata.insert("Configuration: \(developmentConfiguration.config.path)", at: 8)
            metadata.insert("State: \(developmentConfiguration.stateDirectory.path)", at: 9)
            metadata.insert("Logs: \(developmentConfiguration.logDirectory.path)", at: 10)
        }
        return metadata.joined(separator: "\n")
    }
}
