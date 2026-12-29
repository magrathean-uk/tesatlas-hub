// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// The handover after a migration: its marker, the start and the readiness wait.
extension HubController {
    /// A pause site failed (the pause itself, or the work after it). Runs the single typed
    /// recovery for the held record and reports the original error first and the
    /// recovery second; an unconfirmed recovery refreshes status and shows the stopped
    /// text only when status shows the service stopped.
    func recoverThenFail(_ op: HubLifecycleOperation,
                                 _ original: Error,
                                 finish: @escaping @Sendable (Result<Void, Error>) -> Void) {
        op.recoverAfterPause { [self] recovery in
            switch recovery {
            case let .success(note):
                // The original can itself be an unconfirmed restart report (the ordinary
                // Start and its own recovery failed): that refreshes and may add the
                // stopped text.
                reportServiceFailure(original) { reported in
                    finish(.failure(note.isEmpty
                        ? reported
                        : HubActionError.commandFailed(reported.localizedDescription + " " + note)))
                }
            case .failure:
                // An original that is itself a restart report is not described twice.
                let base = (original as? HubServiceRestartReport)?.original ?? original
                reportUnconfirmedRestart(base) { finish(.failure($0)) }
            }
        }
    }

    /// The restart could not be confirmed: refresh, and say the Hub did not restart only
    /// when the refreshed status shows it stopped. A job still running is left running.
    func reportUnconfirmedRestart(_ original: Error, completion: @escaping @Sendable (Error) -> Void) {
        unconfirmedRestartText(after: original) { completion(HubActionError.commandFailed($0)) }
    }

    func unconfirmedRestartText(after original: Error?, completion: @escaping @Sendable (String) -> Void) {
        var text = (original.map { $0.localizedDescription + " " } ?? "")
            + HubL10n.text("hub.service.restart_unconfirmed", fallback: "The restart could not be confirmed.")
        refresh { snapshot in
            if snapshot.health == .stopped {
                text += " " + HubL10n.text("hub.service.did_not_restart",
                                           fallback: "The Hub did not restart. Choose Start Hub.")
            }
            completion(text)
        }
    }

    /// A service command failed. A restart report that could not confirm the restart
    /// refreshes status first.
    func reportServiceFailure(_ error: Error, completion: @escaping @Sendable (Error) -> Void) {
        guard let report = error as? HubServiceRestartReport, report.isUnconfirmed else {
            completion(error)
            return
        }
        reportUnconfirmedRestart(report.original, completion: completion)
    }

    static func migrationStoppedError(_ error: Error) -> Error {
        let diagnostic = error.localizedDescription.lowercased()
        if diagnostic.contains("legacy refresh outcome is unresolved")
            || (diagnostic.contains("legacy")
                && diagnostic.contains("credential")
                && diagnostic.contains("consum")) {
            return HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2385.784", fallback: "Sign in to Tesla again in the source application, then retry the import.")
            )
        }
        return HubActionError.commandFailed(
            HubL10n.text("hub.HubController.2389.785", fallback: "Source application import failed; retry the import.")
        )
    }

    static func migrationFailureReasonCode(_ failure: Error) -> String {
        // F7-6: a command that could not be stopped is classified by the failure underneath.
        let error = HubActionError.settingQuiescenceAside(failure)
        if HubAppLog.errorCode(error) == "command_timed_out" { return "timeout" }

        let diagnostic = error.localizedDescription.lowercased()
        if diagnostic.contains("timed out")
            || diagnostic.contains("timeout")
            || diagnostic.contains("deadline exceeded") {
            return "timeout"
        }
        // The CLI writes top-level errors and their causes on separate lines.
        let spaceRefusal = diagnostic.components(separatedBy: .newlines).contains { line in
            line.hasPrefix("tesatlas-hub: insufficient_free_space: ")
                || line.hasPrefix("caused by: insufficient_free_space: ")
                || line.hasPrefix("insufficient_free_space: ")
        }
        if spaceRefusal
            || diagnostic.contains("no space left on device")
            || diagnostic.contains("database or disk is full")
            || diagnostic.contains("disk full")
            || diagnostic.contains("sqlite_full")
            || diagnostic.contains("storage full") {
            return "disk_space"
        }
        if diagnostic.contains("schema mismatch")
            || diagnostic.contains("schema version")
            || diagnostic.contains("incompatible schema")
            || diagnostic.contains("unsupported schema")
            || diagnostic.contains("migration version")
            || diagnostic.contains("recognised schema contract")
            || diagnostic.contains("source_version_too_old")
            || diagnostic.contains("schema_mismatch") {
            return "schema_version"
        }
        if diagnostic.contains("ssh ")
            || diagnostic.contains("ssh:")
            || diagnostic.contains("ssh_")
            || diagnostic.contains("tunnel")
            || diagnostic.contains("port forwarding")
            || diagnostic.contains("could not resolve hostname") {
            return "ssh_tunnel"
        }
        if diagnostic.contains("legacy refresh")
            || diagnostic.contains("token pair")
            || diagnostic.contains("refresh token")
            || diagnostic.contains("credential")
            || diagnostic.contains("re-login") {
            return "credentials"
        }
        if diagnostic.contains("sqlite")
            || diagnostic.contains("database")
            || diagnostic.contains("postgres")
            || diagnostic.contains("catalogue")
            || diagnostic.contains("sqlx") {
            return "sqlite_database"
        }
        return "generic"
    }

    @MainActor func acknowledgeMigrationHandoverAndStart(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else {
            HubAppLog.shared.record("handover_start.rejected", category: "history_import",
                                    level: "WARN", fields: ["reason": "preview_read_only"])
            completion(.failure(HubActionError.preview))
            return
        }
        // H is acquired before the configuration changes or the readiness baseline is read.
        guard let op = admit(.handover, phase: "validate", refused: { refusal in
            HubAppLog.shared.record("handover_start.rejected", category: "history_import",
                                    level: "WARN", fields: ["reason": "already_in_progress"])
            if case .busy(.handover) = refusal {
                completion(.failure(HubActionError.commandFailed(
                    HubL10n.text("hub.HubController.2503.863", fallback: "Hub startup is already in progress.")
                )))
            } else {
                completion(.failure(HubActionError.lifecycleRefused(refusal)))
            }
        }) else { return }
        // Released only when the Start, the readiness wait and any cleanup or rollback
        // have settled; the interface hears of the outcome afterwards, on the main queue.
        let finish: @Sendable (Result<Void, Error>) -> Void = { result in
            op.settle { DispatchQueue.main.async { completion(result) } }
        }
        guard let handover = migrationHandoverState,
              handover.phase == .awaitingHandover else {
            HubAppLog.shared.record("handover_start.rejected", category: "history_import",
                                    level: "WARN", fields: ["reason": "checks_incomplete"])
            finish(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2519.869", fallback: "Finish the migration checks before starting Hub.")
            )))
            return
        }
        let started = Date()
        HubAppLog.shared.record("handover_start.requested", category: "history_import")
        if handover.historyOnly == true {
            op.phase("policy")
            verifyHistoryOnlyStartPolicy(op) { [self] policyResult in
                switch policyResult {
                case let .failure(error): finish(.failure(error))
                case .success:
                    op.phase("start")
                    op.service(["service", "start"]) { [self] result in
                        switch result {
                        case .success:
                            completeMigrationHandoverStart(op, handover: handover,
                                                           started: started, completion: finish)
                        case let .failure(error):
                            op.service(["service", "stop"]) { stopped in
                                finish(.failure(Self.handoverStartFailure(error, stopped: stopped)))
                            }
                        }
                    }
                }
            }
            return
        }
        op.phase("baseline")
        captureMigrationCollectorLeaseBaseline(op) { [self] baseline in
            do {
                try ensureConfig(provider: handover.previousProvider,
                                 collectorIntervalSeconds: handover.previousIntervalSeconds)
            } catch {
                HubAppLog.shared.record("handover_start.failed", category: "history_import",
                                        level: "ERROR", fields: [
                                        "error_code": HubAppLog.errorCode(error),
                                        "reason": "config_restore_failed"
                                    ])
                finish(.failure(error))
                return
            }
            let startRequestedAtMs = migrationStartupReadinessNowMilliseconds()
            let readinessDeadlineAtMs = startRequestedAtMs + Int64(
                migrationStartupReadinessTimeout * 1_000
            )
            op.phase("start")
            op.service(["service", "start"]) { [self] result in
                switch result {
                case .success:
                    op.phase("readiness")
                    waitForMigrationStartupReadiness(
                        op,
                        baseline: baseline,
                        startRequestedAtMs: startRequestedAtMs,
                        deadlineAtMs: readinessDeadlineAtMs,
                        collectorRequired: handover.previousIntervalSeconds > 0,
                        attemptsRemaining: migrationStartupReadinessMaxAttempts
                    ) { [self] readinessResult in
                        switch readinessResult {
                        case .success:
                            completeMigrationHandoverStart(
                                op,
                                handover: handover,
                                started: started,
                                completion: finish
                            )
                        case let .failure(readinessError):
                            rollbackUnreadyMigrationHandoverStart(
                                op,
                                handover: handover,
                                readinessError: readinessError,
                                completion: finish
                            )
                        }
                    }
                case let .failure(startError):
                    HubAppLog.shared.record("handover_start.failed", category: "history_import",
                                            level: "ERROR", fields: [
                                                "error_code": HubAppLog.errorCode(startError),
                                                "reason": "service_start_failed"
                                            ])
                    // A start can fail at its last check with the job already loaded, and it
                    // would go on collecting with the interval it has read.
                    op.phase("rollback")
                    op.service(["service", "stop"]) { [self] stopped in
                        do {
                            try ensureConfig(provider: handover.previousProvider,
                                             collectorIntervalSeconds: 0)
                            try writeMigrationHandoverMarker(handover)
                            finish(.failure(Self.handoverStartFailure(startError, stopped: stopped)))
                        } catch {
                            HubAppLog.shared.record("handover_recovery.failed",
                                                    category: "history_import", level: "ERROR",
                                                    fields: [
                                                        "error_code": HubAppLog.errorCode(error),
                                                        "reason": "start_failure_rollback"
                                                    ])
                            finish(.failure(HubActionError.commandFailed(
                                HubL10n.format("hub.HubController.2610.896", fallback: "Hub did not start: %1$@. The collector pause could not be restored: %2$@", arguments: [String(describing: startError.localizedDescription), String(describing: error.localizedDescription)])
                            )))
                        }
                    }
                }
            }
        }
    }


    /// The start's own failure, or that the Hub could not be confirmed stopped after it.
    static func handoverStartFailure(_ startError: Error, stopped: Result<String, Error>) -> Error {
        guard case let .failure(stopError) = stopped else { return startError }
        HubAppLog.shared.record("handover_recovery.failed", category: "history_import", level: "ERROR",
                                fields: ["error_code": HubAppLog.errorCode(stopError), "reason": "start_failure_stop"])
        return HubActionError.keepingQuiescence(of: stopError, in: HubActionError.commandFailed(
            HubL10n.text("hub.HubController.2836.944", fallback: "Hub did not become ready and could not be confirmed stopped. Keep the source application disabled, stop Hub, and try again.")))
    }

    func captureMigrationCollectorLeaseBaseline(
        _ op: HubLifecycleOperation,
        completion: @escaping @Sendable (HubCollectorLeaseBaseline) -> Void
    ) {
        op.run(["--config", configPath.path, "status"]) { result in
            guard case let .success(output) = result,
                  let data = output.data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  root.keys.contains("collector"),
                  let document = try? JSONDecoder().decode(HubStartupStatusDocument.self,
                                                            from: data),
                  document.status == "ok" else {
                completion(.unavailable)
                return
            }
            guard !(root["collector"] is NSNull) else {
                completion(.observed(nil))
                return
            }
            guard let collector = document.collector, collector.isCoherent else {
                completion(.unavailable)
                return
            }
            completion(.observed(collector.instanceId))
        }
    }

    func waitForMigrationStartupReadiness(
        _ op: HubLifecycleOperation,
        baseline: HubCollectorLeaseBaseline,
        startRequestedAtMs: Int64,
        deadlineAtMs: Int64,
        collectorRequired: Bool,
        attemptsRemaining: Int,
        completion: @escaping @Sendable (Result<Void, Error>) -> Void
    ) {
        guard migrationStartupReadinessNowMilliseconds() < deadlineAtMs else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2678.902", fallback: "Hub did not become ready before the startup deadline.")
            )))
            return
        }
        op.run(["--config", configPath.path, "status"]) { [self] result in
            let document: HubStartupStatusDocument
            switch result {
            case .failure:
                completion(.failure(HubActionError.commandFailed(
                    HubL10n.text("hub.HubController.2689.905", fallback: "Hub readiness status could not be read.")
                )))
                return
            case let .success(output):
                guard let data = output.data(using: .utf8),
                      let parsed = try? JSONDecoder().decode(HubStartupStatusDocument.self,
                                                             from: data),
                      parsed.status == "ok" else {
                    completion(.failure(HubActionError.commandFailed(
                        HubL10n.text("hub.HubController.2698.907", fallback: "Hub readiness status was invalid.")
                    )))
                    return
                }
                document = parsed
            }
            if document.ready,
               isFreshMigrationStartupStatus(
                document,
                baseline: baseline,
                startRequestedAtMs: startRequestedAtMs,
                collectorRequired: collectorRequired
               ) {
                completion(.success(()))
                return
            }
            if document.ready, collectorRequired,
               (document.collector == nil || document.collector?.isCoherent != true) {
                completion(.failure(HubActionError.commandFailed(
                    HubL10n.text("hub.HubController.2717.908", fallback: "Hub readiness status did not include a valid collector lease.")
                )))
                return
            }
            guard attemptsRemaining > 1,
                  migrationStartupReadinessNowMilliseconds() < deadlineAtMs else {
                completion(.failure(HubActionError.commandFailed(
                    HubL10n.text("hub.HubController.2678.902", fallback: "Hub did not become ready before the startup deadline.")
                )))
                return
            }
            migrationStartupReadinessSchedule(migrationStartupReadinessPollInterval) { [self] in
                // A callback after the owner has settled launches nothing.
                guard op.isLive else { return }
                waitForMigrationStartupReadiness(
                    op,
                    baseline: baseline,
                    startRequestedAtMs: startRequestedAtMs,
                    deadlineAtMs: deadlineAtMs,
                    collectorRequired: collectorRequired,
                    attemptsRemaining: attemptsRemaining - 1,
                    completion: completion
                )
            }
        }
    }

    func migrationStartupReadinessNowMilliseconds() -> Int64 {
        Int64(migrationStartupReadinessNow().timeIntervalSince1970 * 1_000)
    }

    func isFreshMigrationStartupStatus(
        _ document: HubStartupStatusDocument,
        baseline: HubCollectorLeaseBaseline,
        startRequestedAtMs: Int64,
        collectorRequired: Bool
    ) -> Bool {
        guard collectorRequired else { return true }
        guard let collector = document.collector, collector.isCoherent else { return false }
        switch baseline {
        case let .observed(previousInstance):
            return previousInstance != collector.instanceId
        case .unavailable:
            return collector.startedAtMs >= startRequestedAtMs
        }
    }

    func completeMigrationHandoverStart(
        _ op: HubLifecycleOperation,
        handover: HubMigrationHandoverState,
        started: Date,
        completion: @escaping @Sendable (Result<Void, Error>) -> Void
    ) {
        op.phase("marker")
        do {
            try FileManager.default.removeItem(at: migrationHandoverMarker)
            HubAppLog.shared.record("handover_start.completed",
                                    category: "history_import", fields: [
                                        "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000))
                                    ])
            completion(.success(()))
        } catch {
            let cleanupError = error
            HubAppLog.shared.record("handover_start.failed",
                                    category: "history_import", level: "ERROR",
                                    fields: [
                                        "error_code": HubAppLog.errorCode(error),
                                        "reason": "handover_gate_cleanup_failed"
                                    ])
            op.phase("rollback")
            op.service(["service", "stop"]) { [self] _ in
                do {
                    if handover.historyOnly != true {
                        try ensureConfig(provider: handover.previousProvider,
                                         collectorIntervalSeconds: 0)
                    }
                    try writeMigrationHandoverMarker(handover)
                } catch {
                    HubAppLog.shared.record("handover_recovery.failed",
                                            category: "history_import", level: "ERROR",
                                            fields: [
                                                "error_code": HubAppLog.errorCode(error),
                                                "reason": "cleanup_failure_rollback"
                                            ])
                }
                completion(.failure(HubActionError.commandFailed(
                    HubL10n.format("hub.HubController.2798.927", fallback: "Hub was stopped because the migration handover gate could not be cleared: %1$@", arguments: [String(describing: cleanupError.localizedDescription)])
                )))
            }
        }
    }

    func rollbackUnreadyMigrationHandoverStart(
        _ op: HubLifecycleOperation,
        handover: HubMigrationHandoverState,
        readinessError: Error,
        completion: @escaping @Sendable (Result<Void, Error>) -> Void
    ) {
        HubAppLog.shared.record("handover_start.failed", category: "history_import",
                                level: "ERROR", fields: [
                                    "error_code": HubAppLog.errorCode(readinessError),
                                    "reason": "startup_readiness_failed"
                                ])
        op.phase("rollback")
        op.service(["service", "stop"]) { [self] stopResult in
            var pauseRestored = true
            do {
                try ensureConfig(provider: handover.previousProvider,
                                 collectorIntervalSeconds: 0)
                try writeMigrationHandoverMarker(handover)
            } catch {
                pauseRestored = false
                HubAppLog.shared.record("handover_recovery.failed",
                                        category: "history_import", level: "ERROR",
                                        fields: [
                                            "error_code": HubAppLog.errorCode(error),
                                            "reason": "readiness_failure_rollback"
                                        ])
            }
            let message: String
            switch (stopResult, pauseRestored) {
            case (.success, true):
                message = HubL10n.text("hub.HubController.2832.942", fallback: "Hub did not become ready and was stopped. The migration handover remains pending.")
            case (.success, false):
                message = HubL10n.text("hub.HubController.2834.943", fallback: "Hub was stopped after startup failed, but the collector pause could not be restored. Keep the source application disabled and try again.")
            case (.failure, _):
                message = HubL10n.text("hub.HubController.2836.944", fallback: "Hub did not become ready and could not be confirmed stopped. Keep the source application disabled, stop Hub, and try again.")
            }
            completion(.failure(HubActionError.commandFailed(message)))
        }
    }

    func closeMigrationSession(_ session: SourceServerImportSession) {
        sessionLock.lock()
        registeredSessions.removeValue(forKey: ObjectIdentifier(session))
        sessionLock.unlock()
        session.close()
    }

    var registeredMigrationSessionCount: Int {
        sessionLock.lock(); defer { sessionLock.unlock() }
        return registeredSessions.count
    }

    func registerMigrationSession(_ session: SourceServerImportSession) {
        sessionLock.lock()
        registeredSessions[ObjectIdentifier(session)] = session
        sessionLock.unlock()
    }

    func closeRegisteredMigrationSessions() {
        sessionLock.lock()
        let sessions = Array(registeredSessions.values)
        registeredSessions.removeAll()
        sessionLock.unlock()
        sessions.forEach { $0.close() }
    }

    var migrationHandoverMarker: URL {
        configPath.deletingLastPathComponent().appendingPathComponent(".teslamate-handover-pending")
    }

    #if DEBUG
    var migrationHandoverMarkerForTests: URL { migrationHandoverMarker }
    #endif

    func writeHistoryOnlyControl() throws {
        try HistoryOnlyControl.write(for: configPath)
    }

    var migrationHandoverState: HubMigrationHandoverState? {
        guard FileManager.default.fileExists(atPath: migrationHandoverMarker.path) else {
            return nil
        }
        guard let values = try? migrationHandoverMarker.resourceValues(
            forKeys: [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey]
        ), values.isRegularFile == true, values.isSymbolicLink != true,
              let size = values.fileSize, size <= 4_096,
              let data = HubAppLog.regularFileData(of: migrationHandoverMarker,
                                                   maximumBytes: 4_096),
              let state = try? JSONDecoder().decode(HubMigrationHandoverState.self, from: data) else {
            // An unreadable marker remains a safe gate and resumes at verification.
            return HubMigrationHandoverState(phase: .awaitingVerification,
                                              previousIntervalSeconds: 60,
                                              previousProvider: nil)
        }
        return state
    }

    func writeMigrationHandoverMarker(_ state: HubMigrationHandoverState) throws {
        let folder = configPath.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let data = try JSONEncoder().encode(state)
        try data.write(to: migrationHandoverMarker, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: NSNumber(value: 0o600)],
                                              ofItemAtPath: migrationHandoverMarker.path)
    }
}
