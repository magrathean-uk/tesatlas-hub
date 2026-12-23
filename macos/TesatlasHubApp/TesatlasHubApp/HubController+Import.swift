// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// History imports: the source check, the migration run and its crash recovery.
extension HubController {
    @MainActor func checkSourceCompatibility(source: String,
                                     carID: String,
                                     passwordFile: String,
                                     acceptSchemaEvidence: Bool,
                                     historyOnly: Bool = false,
                                     prepareHistoryProfile: Bool = false,
                                     completion: @escaping @MainActor @Sendable (Result<HubSourceCheckResult, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        // Pure validation first: it writes nothing and launches nothing.
        let arguments: [String]
        do {
            arguments = try compatibilityArguments(source: source, carID: carID,
                                                   passwordFile: passwordFile,
                                                   acceptSchemaEvidence: acceptSchemaEvidence,
                                                   historyOnly: historyOnly,
                                                   allowRemoteHistory: prepareHistoryProfile)
        } catch {
            completion(.failure(error))
            return
        }
        // Compatibility-only work owns the lifecycle but adds no Stop.
        guard let op = admit(.migration, phase: "compatibility", completion: completion) else { return }
        if prepareHistoryProfile {
            do { try ensureConfig(historyOnly: true) }
            catch {
                op.finish(.failure(error), completion: completion)
                return
            }
        }
        runCompatibilityCheck(op, arguments: arguments, historyOnly: historyOnly) { result in
            op.finish(result, completion: completion)
        }
    }

    func compatibilityArguments(source: String,
                                        carID: String,
                                        passwordFile: String,
                                        acceptSchemaEvidence: Bool,
                                        historyOnly: Bool,
                                        allowRemoteHistory: Bool = false) throws -> [String] {
        guard acceptSchemaEvidence else {
            throw HubActionError.commandFailed(
                historyOnly
                    ? HubL10n.text("hub.HubController.1522.568", fallback: "Acknowledge the reviewed source database schema before checking compatibility.")
                    : HubL10n.text("hub.HubController.1523.569", fallback: "Confirm the source application's release is 4.5.0 or later before checking compatibility.")
            )
        }
        try Self.validateMigrationSource(source)
        // Guided collector migration still uses its local SSH tunnel. A history
        // profile is admitted by the CLI with stricter role and transport checks.
        let host = URLComponents(string: source)?.host
        guard allowRemoteHistory || host == "127.0.0.1" || host == "::1" else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.1532.570", fallback: "Choose a local PostgreSQL source on 127.0.0.1 or ::1."))
        }
        guard let selectedCarID = Int64(carID), selectedCarID > 0 else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.1536.571", fallback: "Source car ID must be a positive number."))
        }
        guard !passwordFile.isEmpty else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.1539.572", fallback: "Choose the protected PostgreSQL password file."))
        }
        // The check never inspects a source credential, so it has no credential scope flag.
        return ["--config", configPath.path, "source-check",
                "--source", source, "--car-id", String(selectedCarID),
                "--postgres-password-file", passwordFile,
                "--accept-schema-evidence"]
    }

    func runCompatibilityCheck(_ op: HubLifecycleOperation,
                                       arguments: [String],
                                       historyOnly: Bool,
                                       completion: @escaping @Sendable (Result<HubSourceCheckResult, Error>) -> Void) {
        op.run(arguments) { result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    guard let report = HubSourceCheckResult.fromCommandResult(result, historyOnly: historyOnly) else {
                        completion(.failure(HubActionError.commandFailed(
                            HubL10n.text("hub.HubController.1552.580", fallback: "The source application compatibility check returned no valid report.")
                        )))
                        return
                    }
                    completion(.success(report))
                case .failure:
                    if let report = HubSourceCheckResult.fromCommandResult(result, historyOnly: historyOnly) {
                        completion(.success(report))
                    } else {
                        completion(.failure(HubActionError.commandFailed(
                            HubL10n.text("hub.HubController.1562.581", fallback: "Could not verify the source database. Check the server connection and try again.")
                        )))
                    }
                }
            }
        }
    }

    @MainActor func importSourceOnline(source: String,
                               carID: String,
                               passwordFile: String,
                               acceptSchemaEvidence: Bool,
                               awaitingTakeover: Bool = false,
                               progress: @escaping @MainActor @Sendable (HubMigrationProgress) -> Void = { _ in },
                               completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        HubAppLog.shared.record("import.requested", category: "history_import",
                                fields: ["capture_mode": "online_snapshot"])
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard acceptSchemaEvidence else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.1585.586", fallback: "Confirm the source application's release is 4.5.0 or later before importing.")
            )))
            return
        }
        let checkArguments: [String]
        do {
            checkArguments = try compatibilityArguments(source: source, carID: carID,
                                                        passwordFile: passwordFile,
                                                        acceptSchemaEvidence: acceptSchemaEvidence,
                                                        historyOnly: false)
        } catch {
            HubAppLog.shared.record("import.preflight.failed", category: "history_import",
                                    level: "ERROR",
                                    fields: ["error_code": HubAppLog.errorCode(error)])
            completion(.failure(error))
            return
        }
        // I is acquired once, before the compatibility check, and held through the import.
        guard let op = admit(.migration, phase: "compatibility", completion: completion) else { return }
        runCompatibilityCheck(op, arguments: checkArguments, historyOnly: false) { [self] checkResult in
            switch checkResult {
            case let .failure(error):
                HubAppLog.shared.record("import.preflight.failed", category: "history_import",
                                        level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(error)])
                op.finish(.failure(error), completion: completion)
            case let .success(report):
                guard report.mayImport else {
                    HubAppLog.shared.record("import.preflight.rejected", category: "history_import",
                                            level: "WARN", fields: ["reason": report.reasonCode])
                    op.finish(.failure(HubActionError.commandFailed(report.message)), completion: completion)
                    return
                }
                HubAppLog.shared.record("import.preflight.completed", category: "history_import")
                op.phase("import")
                prepareOnlineMigration(op,
                                       source: source,
                                       carID: carID,
                                       passwordFile: passwordFile,
                                       historyOnly: false,
                                       awaitingTakeover: awaitingTakeover,
                                       progress: progress,
                                       completion: { op.finish($0, completion: completion) })
            }
        }
    }

    @MainActor func importSourceHistoryOnlyOnline(source: String,
                                          carID: String,
                                          passwordFile: String,
                                          acceptSchemaEvidence: Bool,
                                          progress: @escaping @MainActor @Sendable (HubMigrationProgress) -> Void = { _ in },
                                          completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        let checkArguments: [String]
        do {
            checkArguments = try compatibilityArguments(source: source, carID: carID,
                                                        passwordFile: passwordFile,
                                                        acceptSchemaEvidence: acceptSchemaEvidence,
                                                        historyOnly: true,
                                                        allowRemoteHistory: (try? readConfigIfPresent())
                                                            .map(HubConfigEditor.isHistoryOnly) ?? false)
        } catch {
            completion(.failure(error))
            return
        }
        guard let op = admit(.migration, phase: "compatibility", completion: completion) else { return }
        runCompatibilityCheck(op, arguments: checkArguments, historyOnly: true) { [self] result in
            switch result {
            case let .success(report) where report.mayImport:
                op.phase("import")
                prepareOnlineMigration(op, source: source, carID: carID,
                                       passwordFile: passwordFile,
                                       historyOnly: true,
                                       progress: progress,
                                       completion: { op.finish($0, completion: completion) })
            case let .success(report):
                op.finish(.failure(HubActionError.commandFailed(report.message)), completion: completion)
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    /// DEC-149: Import History on a Hub that is signed in and has collected in windows.
    /// The import is the CLI's history-only path, which M03-T23 accepts on such a Hub.
    /// The Hub's own configuration is never edited: the import runs against a private
    /// history-only copy of it (every collector and the Legacy login path off). The
    /// service is paused under the lifecycle's restart custody, `migrate --online-snapshot
    /// --history-only` runs, and once the importer can no longer write the Hub starts
    /// again if it was loaded and is confirmed serving its unchanged configuration.
    /// A durable recovery record, written before anything is paused, makes a run lost
    /// to a crash or force quit recoverable at the next launch. The Hub's own sign-in
    /// and the data it collected in its windows are kept; no handover gate is written.
    @MainActor func importHistoryAfterWindows(source: String,
                                   carID: String,
                                   passwordFile: String,
                                   acceptSchemaEvidence: Bool,
                                   progress: @escaping @MainActor @Sendable (HubMigrationProgress) -> Void = { _ in },
                                   completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        HubAppLog.shared.record("import.requested", category: "history_import",
                                fields: ["capture_mode": "after_windows"])
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard !hasPendingMigrationHandover else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.importAfterWindows.handoverPending", fallback: "Finish the source application handover before importing history again.")
            )))
            return
        }
        guard !hasPendingImportRecovery else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.importAfterWindows.recoveryPending", fallback: "An earlier import did not finish and Hub has not been confirmed running since. Choose Start Hub, then import again.")
            )))
            return
        }
        let checkArguments: [String]
        let importConfig: String
        do {
            checkArguments = try compatibilityArguments(source: source, carID: carID,
                                                        passwordFile: passwordFile,
                                                        acceptSchemaEvidence: acceptSchemaEvidence,
                                                        historyOnly: true)
            guard let content = try readConfigIfPresent() else {
                throw HubActionError.commandFailed(
                    HubL10n.text("hub.importAfterWindows.notSetUp", fallback: "Set up Hub before importing history.")
                )
            }
            // Built and checked before anything is paused: a configuration this cannot
            // rewrite safely is refused with the Hub untouched.
            do { importConfig = try HubConfigEditor.historyOnlyImport(content) }
            catch is HubConfigEditor.Refusal { throw Self.unsupportedImportConfig }
        } catch {
            completion(.failure(error))
            return
        }
        guard let op = admit(.migration, phase: "compatibility", completion: completion) else { return }
        runCompatibilityCheck(op, arguments: checkArguments, historyOnly: true) { [self] result in
            switch result {
            case let .success(report) where report.mayImport:
                op.phase("import")
                runImportAfterWindows(op, source: source, carID: carID,
                                      passwordFile: passwordFile,
                                      importConfig: importConfig,
                                      progress: progress,
                                      completion: { op.finish($0, completion: completion) })
            case let .success(report):
                op.finish(.failure(HubActionError.commandFailed(report.message)), completion: completion)
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    func runImportAfterWindows(_ op: HubLifecycleOperation,
                                       source: String,
                                       carID: String,
                                       passwordFile: String,
                                       importConfig: String,
                                       progress: @escaping @MainActor @Sendable (HubMigrationProgress) -> Void,
                                       completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        let finish: @Sendable (Result<Void, Error>) -> Void = { result in
            DispatchQueue.main.async { completion(result) }
        }
        let installed = isServiceInstalled
        let begin: @Sendable (Bool) -> Void = { [self] wasLoaded in
            // The obligation is durable before the service is touched.
            do {
                try writeImportRecovery(newImportRecoveryRecord(serviceWasLoaded: wasLoaded))
                try Self.writeDurablePrivateFile(Data(importConfig.utf8), to: importConfigPath)
            } catch {
                try? Self.removeDurably(importConfigPath)
                try? Self.removeDurably(importRecoveryPath)
                finish(.failure(error))
                return
            }
            guard installed else {
                runHistoryOnlyMigrate(op, source: source, carID: carID, passwordFile: passwordFile,
                                      progress: progress) { [self] outcome in
                    settleImportAfterWindows(op, outcome: outcome, wasLoaded: false, finish: finish)
                }
                return
            }
            // A pause, not a Stop: the job stays enabled at login and the lifecycle holds
            // whether it was loaded, so every exit restarts exactly what was running.
            op.phase("pause")
            op.service(["service", "pause"]) { [self] pauseResult in
                if case let .failure(error) = pauseResult {
                    settleImportAfterWindows(op, outcome: .failure(error), wasLoaded: wasLoaded,
                                             importRan: false, finish: finish)
                    return
                }
                runHistoryOnlyMigrate(op, source: source, carID: carID, passwordFile: passwordFile,
                                      progress: progress) { [self] outcome in
                    settleImportAfterWindows(op, outcome: outcome, wasLoaded: wasLoaded, finish: finish)
                }
            }
        }
        guard installed else { begin(false); return }
        op.phase("state")
        op.loadedState { state in
            switch state {
            case .loaded: begin(true)
            case .unloaded: begin(false)
            case let .unknown(error): finish(.failure(error))
            }
        }
    }

    func runHistoryOnlyMigrate(_ op: HubLifecycleOperation,
                                       source: String,
                                       carID: String,
                                       passwordFile: String,
                                       progress: @escaping @MainActor @Sendable (HubMigrationProgress) -> Void,
                                       completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        let arguments = ["--config", importConfigPath.path, "migrate",
                         "--source", source, "--car-id", carID,
                         "--postgres-password-file", passwordFile,
                         "--online-snapshot",
                         "--accept-schema-evidence",
                         "--history-only"]
        op.phase("migrate")
        let progressDelivery = HubMigrationProgressDelivery()
        HubAppLog.shared.record("import.process.started", category: "history_import",
                                fields: ["capture_mode": "after_windows"])
        op.run(arguments, onOutputLine: { line in
            guard let update = Self.parseMigrationProgress(line) else { return }
            progressDelivery.deliver(update, to: progress)
        }) { result in
            progressDelivery.cancel()
            switch result {
            case let .success(output):
                guard Self.containsOnlineMigrationReport(output) else {
                    HubAppLog.shared.record("import.process.invalid_report", category: "history_import",
                                            level: "ERROR")
                    completion(.failure(HubActionError.commandFailed(
                        HubL10n.text("hub.importAfterWindows.noReport", fallback: "The import returned no valid completion report.")
                    )))
                    return
                }
                onMainThread { self.lastImportSummary = HubImportSummary.parse(output: output) }
                HubAppLog.shared.record("import.completed", category: "history_import",
                                        fields: ["capture_mode": "after_windows"])
                completion(.success(()))
            case let .failure(error):
                HubAppLog.shared.record("import.process.failed", category: "history_import",
                                        level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(error)])
                completion(.failure(error))
            }
        }
    }

    /// Every exit of the import: the paused Hub starts again only after the importer
    /// can no longer write (the owed start waits for the operation's other children),
    /// a loaded Hub is confirmed serving, and the recovery record is retired only then.
    /// Both failures are reported when the import and the restart both fail.
    func settleImportAfterWindows(_ op: HubLifecycleOperation,
                                          outcome: Result<Void, Error>,
                                          wasLoaded: Bool,
                                          importRan: Bool = true,
                                          finish: @escaping @Sendable (Result<Void, Error>) -> Void) {
        if var record = pendingImportRecovery {
            record.phase = "restart"
            try? writeImportRecovery(record)
        }
        let report: @Sendable (Error?) -> Void = { [self] restartError in
            if let restartError {
                HubAppLog.shared.record("import.restart.unconfirmed", category: "history_import",
                                        level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(restartError)])
            } else {
                _ = retireImportRecovery()
            }
            finish(Self.importAfterWindowsOutcome(outcome, restartError: restartError, importRan: importRan))
        }
        op.phase("start")
        op.recoverAfterPause { [self] recovery in
            if case let .failure(error) = recovery {
                report(error)
                return
            }
            guard wasLoaded else { report(nil); return }
            confirmServing(op) { report($0) }
        }
    }

    /// The result of an import's end: the import's own result, and whether Hub is
    /// running again. A restart that is not confirmed is never reported as success.
    static func importAfterWindowsOutcome(_ outcome: Result<Void, Error>,
                                          restartError: Error?,
                                          importRan: Bool = true) -> Result<Void, Error> {
        guard let restartError else { return outcome }
        let restart = HubActionError.settingQuiescenceAside(restartError).localizedDescription
        switch outcome {
        case .success:
            return .failure(HubActionError.commandFailed(
                HubL10n.format("hub.importAfterWindows.startFailed", fallback: "History was imported, but Hub is not confirmed running again: %1$@ Choose Start Hub.", arguments: [restart])
            ))
        case let .failure(importError):
            let first = HubActionError.settingQuiescenceAside(importError).localizedDescription
            return .failure(HubActionError.commandFailed(
                importRan
                    ? HubL10n.format("hub.importAfterWindows.bothFailed", fallback: "The import failed: %1$@ Hub is also not confirmed running again: %2$@ Choose Start Hub.", arguments: [first, restart])
                    : HubL10n.format("hub.importAfterWindows.pauseAndStartFailed", fallback: "Hub could not be paused for the import: %1$@ Hub is not confirmed running again: %2$@ Choose Start Hub.", arguments: [first, restart])
            ))
        }
    }

    /// The installed Hub's process serves the configuration on disk on its listener
    /// (`serving-check`); valid between collection windows. Nil when confirmed.
    func confirmServing(_ op: HubLifecycleOperation, completion: @escaping @Sendable (Error?) -> Void) {
        op.phase("confirm")
        op.run(Self.servingCheckArguments(configPath: configPath)) { result in
            switch result {
            case let .success(output) where Self.isServingReport(output):
                completion(nil)
            case .success:
                completion(HubActionError.commandFailed(
                    HubL10n.text("hub.service.not_serving", fallback: "Hub did not confirm that it is serving its configuration.")))
            case let .failure(error):
                completion(error)
            }
        }
    }

    /// After a start the service may first upgrade its catalogue, which took 105 s at one
    /// install: the wait is long enough for that, and the app shows it is still starting.
    static let servingCheckStartWaitSeconds = 300

    /// A Start whose serving check timed out: the service was started but is not confirmed
    /// serving, so the owner is told that, never that Start succeeded. Other errors pass through.
    static func startNotConfirmed(_ error: Error) -> Error {
        guard case HubActionError.commandTimedOut = HubActionError.settingQuiescenceAside(error) else { return error }
        return HubActionError.commandFailed(HubL10n.text(
            "hub.start.notConfirmed",
            fallback: "Hub was started but did not confirm that it is serving in time. It may still be upgrading its catalogue. Check its status before choosing Start Hub again."))
    }

    /// A start's serving check outlasts its own wait by a margin for the process.
    static func servingCheckTimeout(for arguments: [String]) -> TimeInterval {
        let margin: TimeInterval = 30
        guard let flag = arguments.firstIndex(of: "--wait-seconds"),
              arguments.indices.contains(flag + 1),
              let wait = TimeInterval(arguments[flag + 1]) else { return 75 }
        return wait + margin
    }

    static func servingCheckArguments(configPath: URL,
                                      waitSeconds: Int = servingCheckStartWaitSeconds) -> [String] {
        ["--config", configPath.path, "serving-check", "--wait-seconds", String(waitSeconds)]
    }

    static func isServingReport(_ output: String) -> Bool {
        output.split(whereSeparator: { $0.isNewline }).contains { line in
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return false }
            return root["status"] as? String == "serving"
                && ["ready", "between_windows"].contains(root["readiness"] as? String ?? "")
        }
    }

    // MARK: Import recovery record

    /// The durable obligation of an import after windows: written before the service
    /// is paused, retired only once the Hub is confirmed back as it was, and cancelled
    /// by an explicit, successful Stop Hub.
    struct HubImportRecoveryRecord: Codable, Equatable {
        static let currentSchema = 1
        var schema: Int
        /// `import` until the import has a result, then `restart`; recovery is the same for both.
        var phase: String
        /// The job was loaded at the pause, so it is owed a start.
        var serviceWasLoaded: Bool
        /// The configuration of the Hub that was paused.
        var config: String
        /// This import's identity.
        var transaction: String
    }

    /// What launch finds of an earlier import.
    enum ImportRecoveryState: Equatable {
        case none
        case owed(HubImportRecoveryRecord)
        /// A record that is unreadable, malformed, of another schema or configuration,
        /// or not an owner-only file of this user: it never starts or stops anything.
        case untrusted
    }

    var importRecoveryPath: URL {
        configPath.deletingLastPathComponent().appendingPathComponent(".import-after-windows-pending")
    }

    /// The private history-only copy of the configuration the importer runs against.
    var importConfigPath: URL {
        configPath.deletingLastPathComponent().appendingPathComponent(".import-history-only.toml")
    }

    var hasPendingImportRecovery: Bool {
        guard !previewMode else { return false }
        var information = stat()
        return lstat(importRecoveryPath.path, &information) == 0
    }

    func newImportRecoveryRecord(serviceWasLoaded: Bool) -> HubImportRecoveryRecord {
        HubImportRecoveryRecord(schema: HubImportRecoveryRecord.currentSchema, phase: "import",
                                serviceWasLoaded: serviceWasLoaded, config: configPath.path,
                                transaction: UUID().uuidString)
    }

    func writeImportRecovery(_ record: HubImportRecoveryRecord) throws {
        try Self.writeDurablePrivateFile(try JSONEncoder().encode(record), to: importRecoveryPath)
    }

    var importRecoveryState: ImportRecoveryState {
        guard hasPendingImportRecovery else { return .none }
        guard let data = Self.ownerPrivateFileData(of: importRecoveryPath, maximumBytes: 4_096),
              let record = try? JSONDecoder().decode(HubImportRecoveryRecord.self, from: data),
              record.schema == HubImportRecoveryRecord.currentSchema,
              ["import", "restart"].contains(record.phase),
              record.config == configPath.path,
              UUID(uuidString: record.transaction) != nil else {
            return .untrusted
        }
        return .owed(record)
    }

    /// The pending record when it can be trusted.
    var pendingImportRecovery: HubImportRecoveryRecord? {
        if case let .owed(record) = importRecoveryState { return record }
        return nil
    }

    /// Removes the private import copy and the record. False, and logged, when the
    /// record could not be removed: it is then not reported retired.
    func retireImportRecovery(event: String = "import.recovery.retired") -> Bool {
        try? Self.removeDurably(importConfigPath)
        do {
            try Self.removeDurably(importRecoveryPath)
        } catch {
            HubAppLog.shared.record("import.recovery.retire_failed", category: "history_import",
                                    level: "ERROR", fields: ["error_code": HubAppLog.errorCode(error)])
            return false
        }
        HubAppLog.shared.record(event, category: "history_import")
        return true
    }

    /// Launch recovery of an import lost to a crash, force quit or power loss: the
    /// private import copy is removed, a Hub that was loaded is started with the full
    /// Start and confirmed serving, and only then is the record retired. A failure
    /// keeps the record for the next launch or Start Hub and is shown as a service
    /// diagnostic. A record that cannot be trusted starts nothing: it is reported and
    /// the service is left as it is.
    func recoverInterruptedImport(completion: (@Sendable () -> Void)? = nil) {
        guard !previewMode, developmentConfiguration == nil else {
            completion?()
            return
        }
        let record: HubImportRecoveryRecord
        switch importRecoveryState {
        case .none:
            completion?()
            return
        case .untrusted:
            recordServiceDiagnostic(HubActionError.commandFailed(
                HubL10n.text("hub.importAfterWindows.recoveryUntrusted", fallback: "An earlier import left a recovery record that cannot be trusted, so Hub was left as it is. Choose Start Hub or Stop Hub.")
            ), event: "import.recovery.untrusted")
            completion?()
            return
        case let .owed(owed):
            record = owed
        }
        guard let op = admit(.migration, phase: "recovery", refused: { _ in }) else {
            completion?()
            return
        }
        HubAppLog.shared.record("import.recovery.started", category: "history_import",
                                fields: ["phase": record.phase])
        try? Self.removeDurably(importConfigPath)
        let done: @Sendable (Error?) -> Void = { [self] error in
            if let error {
                recordServiceDiagnostic(HubActionError.commandFailed(
                    HubL10n.format("hub.importAfterWindows.recoveryFailed", fallback: "An earlier import was interrupted and Hub could not be confirmed running again: %1$@ Choose Start Hub.", arguments: [HubActionError.settingQuiescenceAside(error).localizedDescription])
                ), event: "import.recovery.failed")
            } else if !retireImportRecovery(event: "import.recovery.completed") {
                recordServiceDiagnostic(HubActionError.commandFailed(
                    HubL10n.text("hub.importAfterWindows.recoveryNotRetired", fallback: "Hub is running again after an interrupted import, but the import's recovery record could not be removed.")
                ), event: "import.recovery.not_retired")
            }
            DispatchQueue.main.async { op.settle { completion?() } }
        }
        guard record.serviceWasLoaded, isServiceInstalled else { done(nil); return }
        op.phase("start")
        op.service(["service", "start"]) { [self] result in
            if case let .failure(error) = result { done(error); return }
            confirmServing(op, completion: done)
        }
    }

    /// Start Hub, or the launch recovery, confirmed the Hub serving: an interrupted
    /// import's obligation is met.
    func retireImportRecoveryAfterConfirmedStart() {
        guard hasPendingImportRecovery else { return }
        _ = retireImportRecovery()
    }

    /// An explicit, successful Stop Hub supersedes an import's owed restart, so a later
    /// launch leaves Hub stopped. The error when the record could not be removed.
    func cancelImportRestartAfterStop() -> Error? {
        guard hasPendingImportRecovery else { return nil }
        guard retireImportRecovery(event: "import.recovery.cancelled_by_stop") else {
            return HubActionError.commandFailed(
                HubL10n.text("hub.importAfterWindows.stopNotCancelled", fallback: "Hub stopped, but an earlier import's pending restart could not be cancelled, so Hub may start again when this app reopens.")
            )
        }
        return nil
    }

    /// The bytes of an owner-only (no group or other access) regular file of this user,
    /// in a folder of this user that only it can write; nil otherwise.
    static func ownerPrivateFileData(of url: URL, maximumBytes: Int) -> Data? {
        var folder = stat()
        guard lstat(url.deletingLastPathComponent().path, &folder) == 0,
              folder.st_mode & S_IFMT == S_IFDIR,
              folder.st_uid == getuid(),
              folder.st_mode & 0o022 == 0 else { return nil }
        let descriptor = Darwin.open(url.path, O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK)
        guard descriptor >= 0 else { return nil }
        defer { Darwin.close(descriptor) }
        var information = stat()
        guard fstat(descriptor, &information) == 0,
              information.st_mode & S_IFMT == S_IFREG,
              information.st_uid == getuid(),
              information.st_mode & 0o077 == 0,
              information.st_size >= 0,
              information.st_size <= off_t(maximumBytes) else { return nil }
        var data = Data(count: Int(information.st_size))
        var offset = 0
        let complete = data.withUnsafeMutableBytes { buffer -> Bool in
            while offset < buffer.count {
                let count = Darwin.read(descriptor, buffer.baseAddress!.advanced(by: offset), buffer.count - offset)
                if count < 0, errno == EINTR { continue }
                guard count > 0 else { return false }
                offset += count
            }
            return true
        }
        return complete ? data : nil
    }

    /// Writes `data` owner-only and durably: a new temporary file is created
    /// exclusively, written and synced, renamed over `url`, and the folder is synced.
    static func writeDurablePrivateFile(_ data: Data, to url: URL) throws {
        let folder = url.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let temporary = folder.appendingPathComponent(".\(url.lastPathComponent).\(UUID().uuidString).tmp")
        let descriptor = Darwin.open(temporary.path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC | O_NOFOLLOW, 0o600)
        guard descriptor >= 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        var failure: Error?
        data.withUnsafeBytes { buffer in
            var offset = 0
            while offset < buffer.count {
                let count = Darwin.write(descriptor, buffer.baseAddress!.advanced(by: offset), buffer.count - offset)
                if count < 0 {
                    if errno == EINTR { continue }
                    failure = POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
                    return
                }
                offset += count
            }
        }
        if failure == nil, fcntl(descriptor, F_FULLFSYNC) != 0, fsync(descriptor) != 0 {
            failure = POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
        }
        Darwin.close(descriptor)
        if failure == nil, Darwin.rename(temporary.path, url.path) != 0 {
            failure = POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
        }
        if let failure {
            Darwin.unlink(temporary.path)
            throw failure
        }
        try syncFolder(folder)
    }

    /// Removes `url` if present and syncs its folder.
    static func removeDurably(_ url: URL) throws {
        if Darwin.unlink(url.path) != 0 {
            guard errno == ENOENT else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
            return
        }
        try syncFolder(url.deletingLastPathComponent())
    }

    static func syncFolder(_ folder: URL) throws {
        let descriptor = Darwin.open(folder.path, O_RDONLY | O_CLOEXEC | O_DIRECTORY)
        guard descriptor >= 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        defer { Darwin.close(descriptor) }
        guard fsync(descriptor) == 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
    }

    // MARK: History-only import configuration

    static var unsupportedImportConfig: Error {
        HubActionError.commandFailed(
            HubL10n.text("hub.importAfterWindows.unsupportedConfig", fallback: "Hub's configuration writes collector settings in a form the import cannot rewrite safely. Nothing was changed.")
        )
    }

    // MARK: Pair a phone (DEC-152)

    func prepareOnlineMigration(_ op: HubLifecycleOperation,
                                        source: String,
                                        carID: String,
                                        passwordFile: String,
                                        historyOnly: Bool,
                                        awaitingTakeover: Bool = false,
                                        progress: @escaping @MainActor @Sendable (HubMigrationProgress) -> Void,
                                        completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        // A takeover past its import is durable: a new import must not overwrite its marker.
        if let phase = migrationHandoverState?.phase,
           phase == .awaitingVerification || phase == .awaitingHandover {
            completion(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.sourceTakeover.importAfterTakeover",
                fallback: "The import is already complete. Continue with verification or handover."))))
            return
        }
        // An import that failed after it started left its marker, which alone still holds the
        // owner's interval: the configuration says 0 by now.
        let earlierHandover = migrationHandoverState
        let previousInterval = historyOnly ? 0 : (earlierHandover?.previousIntervalSeconds
            ?? configuredCollectorIntervalSeconds())
        let previousProvider = earlierHandover?.previousProvider
            ?? configuredCollectorProvider()
        let originalConfig: String?
        do {
            originalConfig = try readConfigIfPresent()
        } catch {
            completion(.failure(error))
            return
        }
        do {
            try writeMigrationHandoverMarker(
                HubMigrationHandoverState(phase: .importing,
                                          previousIntervalSeconds: previousInterval,
                                          previousProvider: previousProvider,
                                          historyOnly: historyOnly)
            )
            if !historyOnly { try ensureConfig(collectorIntervalSeconds: 0) }
        } catch {
            completion(.failure(recoverFailedImport(error, originalConfig: originalConfig,
                                                    earlierHandover: earlierHandover)))
            return
        }
        // History only: no source key, token or credential flag exists or is passed. The
        // Hub's own sign-in is left as it is.
        let arguments = ["--config", configPath.path, "migrate",
                         "--source", source, "--car-id", carID,
                         "--postgres-password-file", passwordFile,
                         "--online-snapshot",
                         "--accept-schema-evidence"]
            + (historyOnly ? ["--history-only"] : [])
        let finish: @Sendable (Result<Void, Error>) -> Void = { result in
            DispatchQueue.main.async { completion(result) }
        }
        let abortBeforeImport: @Sendable (Error) -> Void = { [self] error in
            finish(.failure(recoverFailedImport(error, originalConfig: originalConfig,
                                                earlierHandover: earlierHandover)))
        }
        let failStartedImport: @Sendable (Error) -> Void = { error in
            finish(.failure(Self.migrationStoppedError(error)))
        }
        let runImport: @Sendable () -> Void = { [self] in
            op.phase("migrate")
            let diagnostics = HubMigrationProgressDiagnostics()
            let progressDelivery = HubMigrationProgressDelivery()
            HubAppLog.shared.record("import.process.started", category: "history_import",
                                    fields: ["capture_mode": "online_snapshot"])
            op.run(arguments, onOutputLine: { line in
                guard let update = Self.parseMigrationProgress(line) else { return }
                diagnostics.received(update)
                progressDelivery.deliver(update, to: progress)
            }) { [self] result in
                progressDelivery.cancel()
                let durationFields = diagnostics.finish()
                switch result {
                case let .success(output):
                    guard Self.containsOnlineMigrationReport(output) else {
                        HubAppLog.shared.record("import.process.invalid_report",
                                                category: "history_import", level: "ERROR",
                                                fields: durationFields)
                        failStartedImport(HubActionError.commandFailed(
                            HubL10n.text("hub.HubController.1718.615", fallback: "Source application import returned no valid completion report. Hub remains stopped.")
                        ))
                        return
                    }
                    do {
                        if historyOnly { try writeHistoryOnlyControl() }
                        try writeMigrationHandoverMarker(
                            HubMigrationHandoverState(phase: awaitingTakeover ? .awaitingTakeover : .awaitingVerification,
                                                      previousIntervalSeconds: previousInterval,
                                                      previousProvider: previousProvider,
                                                      historyOnly: historyOnly)
                        )
                        onMainThread { self.lastImportSummary = HubImportSummary.parse(output: output) }
                        HubAppLog.shared.record("import.completed", category: "history_import",
                                                fields: durationFields.merging(
                                                    ["handover": "awaiting_verification"]
                                                ) { _, new in new })
                        finish(.success(()))
                    } catch {
                        HubAppLog.shared.record("import.handover.failed", category: "history_import",
                                                level: "ERROR",
                                                fields: durationFields.merging(
                                                    ["error_code": HubAppLog.errorCode(error)]
                                                ) { _, new in new })
                        finish(.failure(HubActionError.commandFailed(
                            HubL10n.format("hub.HubController.1742.624", fallback: "Import completed, but Hub could not record the safe handover gate: %1$@. Hub remains stopped.", arguments: [String(describing: error.localizedDescription)])
                        )))
                    }
                case let .failure(error):
                    HubAppLog.shared.record("import.process.failed", category: "history_import",
                                            level: "ERROR",
                                            fields: durationFields.merging(
                                                [
                                                    "error_code": HubAppLog.errorCode(error),
                                                    "reason_code": Self.migrationFailureReasonCode(error)
                                                ]
                                            ) { _, new in new })
                    failStartedImport(error)
                }
            }
        }
        // This controls Tesatlas Hub only. The source application is never stopped or changed.
        if historyOnly {
            op.phase("stop")
            op.service(["service", "stop"]) { result in
                switch result {
                case .success: runImport()
                case let .failure(error): abortBeforeImport(error)
                }
            }
            return
        }
        guard isServiceInstalled else {
            runImport()
            return
        }
        op.phase("stop")
        op.service(["service", "stop"]) { stopResult in
            switch stopResult {
            case .success:
                HubAppLog.shared.record("local_hub.stopped", category: "history_import")
                runImport()
            case let .failure(error):
                HubAppLog.shared.record("local_hub.stop_failed", category: "history_import",
                                        level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(error)])
                abortBeforeImport(error)
            }
        }
    }

    static func parseSourceCheckReport(_ output: String,
                                       historyOnly: Bool = false,
                                       processSucceeded: Bool = true) -> HubSourceCheckResult? {
        HubSourceCheckResult.parse(output, historyOnly: historyOnly,
                                   processSucceeded: processSucceeded)
    }

    static func parseMigrationProgress(_ line: String) -> HubMigrationProgress? {
        guard let data = line.data(using: .utf8),
              let payload = try? JSONDecoder().decode(HubMigrationProgressPayload.self, from: data),
              payload.event == "migration_progress",
              payload.totalRows > 0 else { return nil }
        let safePhase = payload.phase.flatMap { phase in
            phase.range(of: #"^[a-z0-9_-]{1,64}$"#, options: .regularExpression) == nil
                ? nil
                : phase
        }
        return HubMigrationProgress(completedRows: min(payload.completedRows, payload.totalRows),
                                    totalRows: payload.totalRows,
                                    phase: safePhase)
    }

    static func containsOnlineMigrationReport(_ output: String) -> Bool {
        output.split(whereSeparator: { $0.isNewline }).contains { line in
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                return false
            }
            return root["status"] as? String == "imported"
                && root["captureMode"] as? String == "online-snapshot"
        }
    }

    @MainActor func importSource(source: String,
                         carID: String,
                         passwordFile: String,
                         acceptSchemaEvidence: Bool,
                         completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard acceptSchemaEvidence else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.1846.655", fallback: "Confirm the source application's release is 4.5.0 or later before importing from a direct PostgreSQL source.")
            )))
            return
        }
        importSourceOnline(source: source,
                              carID: carID,
                              passwordFile: passwordFile,
                              acceptSchemaEvidence: acceptSchemaEvidence,
                              completion: completion)
    }

    static func validateMigrationSource(_ source: String) throws {
        guard let components = URLComponents(string: source),
              let scheme = components.scheme?.lowercased(),
              scheme == "postgres" || scheme == "postgresql",
              let host = components.host, !host.isEmpty,
              components.path.count > 1,
              components.fragment == nil else {
            throw HubActionError.commandFailed(
                HubL10n.text("hub.HubController.1865.658", fallback: "PostgreSQL source must include a postgres or postgresql scheme, host, and database name.")
            )
        }
        guard components.password == nil else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.1869.659", fallback: "PostgreSQL source must not contain a password. Use the password file field."))
        }
        if components.query != nil {
            let options = components.queryItems ?? []
            guard options.count == 1,
                  options[0].name == "sslmode",
                  options[0].value == "verify-full" else {
                throw HubActionError.commandFailed(
                    HubL10n.text("hub.HubController.sourceURL.tlsOption", fallback: "The only supported PostgreSQL URL option is sslmode=verify-full."))
            }
        }
    }

    /// Puts back the configuration and the handover marker of before this attempt.
    func unwindFailedImport(originalConfig: String?, earlierHandover: HubMigrationHandoverState?) throws {
        if let originalConfig {
            try restoreConfig(originalConfig)
        } else if FileManager.default.fileExists(atPath: configPath.path) {
            let values = try configPath.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey])
            guard values.isRegularFile == true, values.isSymbolicLink != true else {
                throw HubActionError.commandFailed(
                    HubL10n.text("hub.HubController.3527.1187", fallback: "Hub configuration recovery refused to remove a replaced configuration path.")
                )
            }
            try FileManager.default.removeItem(at: configPath)
        }
        if let earlierHandover {
            try writeMigrationHandoverMarker(earlierHandover)
        } else if FileManager.default.fileExists(atPath: migrationHandoverMarker.path) {
            try FileManager.default.removeItem(at: migrationHandoverMarker)
        }
    }

    func recoverFailedImport(_ importError: Error, originalConfig: String?,
                                     earlierHandover: HubMigrationHandoverState?) -> Error {
        do {
            try unwindFailedImport(originalConfig: originalConfig, earlierHandover: earlierHandover)
            return importError
        } catch let recoveryError {
            let safetyState = hasPendingMigrationHandover
                ? HubL10n.text("hub.HubController.3543.1188", fallback: "The migration safety marker remains and Hub must stay stopped.")
                : HubL10n.text("hub.HubController.3544.1189", fallback: "Hub must stay stopped until its configuration is repaired.")
            return HubActionError.commandFailed(
                HubL10n.format("hub.HubController.3546.1190", fallback: "Source application import failed: %1$@ Configuration recovery also failed: %2$@ %3$@", arguments: [String(describing: importError.localizedDescription), String(describing: recoveryError.localizedDescription), String(describing: safetyState)])
            )
        }
    }
}
