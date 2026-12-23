// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// The service's config.toml: reading, writing and the address lookup setting.
extension HubController {
    func configuredCollectorIntervalSeconds() -> Int {
        guard let content = try? readConfigIfPresent(),
              let configured = HubConfigEditor.collectorIntervalSeconds(in: content),
              configured > 0 else { return 60 }
        return configured
    }

    func configuredCollectorProvider() -> String? {
        guard let content = try? readConfigIfPresent() else {
            return nil
        }
        return HubConfigEditor.collectorProvider(in: content)
    }

    func readConfigIfPresent() throws -> String? {
        try Self.readConfigIfPresent(at: configPath)
    }

    static func readConfigIfPresent(at configPath: URL) throws -> String? {
        let descriptor = Darwin.open(configPath.path,
                                     O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK)
        guard descriptor >= 0 else {
            if errno == ENOENT { return nil }
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.3430.1177", fallback: "Hub configuration is not a regular file."))
        }
        defer { Darwin.close(descriptor) }

        var information = stat()
        guard fstat(descriptor, &information) == 0,
              information.st_mode & S_IFMT == S_IFREG else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.3430.1177", fallback: "Hub configuration is not a regular file."))
        }
        let maximumBytes = 1024 * 1024
        guard information.st_size >= 0, information.st_size <= off_t(maximumBytes) else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.3441.1179", fallback: "Hub configuration is too large."))
        }
        var data = Data()
        var buffer = [UInt8](repeating: 0, count: 16 * 1024)
        while true {
            let count = buffer.withUnsafeMutableBytes { bytes in
                Darwin.read(descriptor, bytes.baseAddress, bytes.count)
            }
            if count == 0 { break }
            if count < 0 {
                if errno == EINTR { continue }
                throw HubActionError.commandFailed(HubL10n.text("hub.HubController.3452.1180", fallback: "Hub configuration could not be read."))
            }
            guard data.count + count <= maximumBytes else {
                throw HubActionError.commandFailed(HubL10n.text("hub.HubController.3441.1179", fallback: "Hub configuration is too large."))
            }
            data.append(contentsOf: buffer.prefix(count))
        }
        guard let content = String(data: data, encoding: .utf8) else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.3460.1182", fallback: "Hub configuration must use UTF-8 text."))
        }
        return content
    }

    func ensureConfig(provider: String? = nil,
                              collectorIntervalSeconds: Int? = nil,
                              historyOnly: Bool = false) throws {
        if historyOnly && !offersHistoryFirstRun {
            throw HubActionError.commandFailed(HubL10n.text("hub.historySetup.existingProfile",
                fallback: "This Mac already has a Hub profile. Keep its configuration and open its existing setup."))
        }
        let manager = FileManager.default
        let configFolder = configPath.deletingLastPathComponent()
        try manager.createDirectory(at: configFolder, withIntermediateDirectories: true)
        try manager.setAttributes([.posixPermissions: NSNumber(value: 0o700)], ofItemAtPath: configFolder.path)
        try manager.createDirectory(at: dataDirectory, withIntermediateDirectories: true)
        try manager.setAttributes([.posixPermissions: NSNumber(value: 0o700)], ofItemAtPath: dataDirectory.path)
        if let original = try readConfigIfPresent() {
            if historyOnly {
                guard HubConfigEditor.isHistoryOnly(original) else {
                    throw HubActionError.commandFailed(HubL10n.text("hub.historySetup.existingProfile",
                        fallback: "This Mac already has a Hub profile. Keep its configuration and open its existing setup."))
                }
                return
            }
            var updated = try HubConfigEditor.addingOfflineDefaults(to: original)
            if let provider {
                updated = try HubConfigEditor.settingCollectorProvider(provider, in: updated)
            }
            if let collectorIntervalSeconds {
                updated = try HubConfigEditor.settingCollectorInterval(collectorIntervalSeconds, in: updated)
            }
            if updated != original { try replaceConfig(with: updated) }
            return
        }
        var collectorBlock = ""
        if provider != nil || collectorIntervalSeconds != nil {
            collectorBlock = "\n[collector]\n"
            if let provider { collectorBlock += "provider = \"\(provider)\"\n" }
            if let collectorIntervalSeconds {
                collectorBlock += "interval_seconds = \(collectorIntervalSeconds)\n"
            }
        }
        if historyOnly { collectorBlock = Self.historyProfileCollectorBlock }
        let content = newConfigContent(collectorBlock: collectorBlock)
        let temporary = configFolder.appendingPathComponent(".config.\(UUID().uuidString).tmp")
        try Data(content.utf8).write(to: temporary)
        try manager.setAttributes([.posixPermissions: NSNumber(value: 0o600)], ofItemAtPath: temporary.path)
        do { try manager.moveItem(at: temporary, to: configPath) }
        catch { try? manager.removeItem(at: temporary); throw error }
    }

    static let historyProfileCollectorBlock = """

        [collector.legacy_auth]
        enabled = false

        [import_source]
        mode = "history-only"
        """

    func newConfigContent(collectorBlock: String) -> String {
        """
        data_dir = \(Self.tomlBasicString(dataDirectory.path))
        bind = "127.0.0.1:8080"
        \(collectorBlock)

        [geocoder]
        enabled = false

        [terrain]
        enabled = false
        """ + "\n"
    }

    /// Removes the history-only profile that a compatibility check saved, so that another way to
    /// set up Hub starts from the ordinary configuration. A profile the owner edited, or one that
    /// already has data, is left as it is.
    func discardUnusedHistoryProfile() throws {
        guard !previewMode, developmentConfiguration == nil, !hasPendingMigrationHandover,
              !FileManager.default.fileExists(atPath: dataDirectory.appendingPathComponent("hub.sqlite").path),
              try readConfigIfPresent() == newConfigContent(collectorBlock: Self.historyProfileCollectorBlock) else { return }
        try FileManager.default.removeItem(at: configPath)
    }

    /// The provider the onboarding and Settings name when they offer address lookup
    /// (DEC-246): the OpenStreetMap Foundation's public Nominatim service. Hub has no
    /// default provider; this endpoint is written only when the owner turns lookup on.
    static let addressLookupProviderName = "OpenStreetMap Nominatim"
    static let addressLookupEndpoint = "https://nominatim.openstreetmap.org/"

    /// Onboarding reads the saved choice when it reaches its finish step.
    var addressLookupEnabled: Bool {
        HubConfigEditor.addressLookupEnabled(in: try? readConfigIfPresent())
    }

    /// The saved choice, independent of the running collector.
    var cachedAddressLookupEnabled: Bool? {
        addressLookupCacheLock.withLock { addressLookupCache }
    }

    var addressLookupPreference: HubAddressLookupPreference? {
        let provider = addressLookupCacheLock.withLock { addressLookupProviderCache }
        if let enabled = snapshot.effectiveAddressLookupEnabled {
            return HubAddressLookupPreference(enabled: enabled, appliesAfterRestart: false, provider: provider)
        }
        return cachedAddressLookupEnabled.map {
            HubAddressLookupPreference(enabled: $0, appliesAfterRestart: true, provider: provider)
        }
    }

    @MainActor
    func reloadAddressLookupPreference(onLoaded: @escaping () -> Void) {
        guard !previewMode else { return }
        let path = configPath
        let generation = addressLookupCacheLock.withLock {
            addressLookupCacheGeneration &+= 1
            return addressLookupCacheGeneration
        }
        let publish: @MainActor @Sendable (Bool?, String?) -> Void = { [self] saved, provider in
            addressLookupCacheLock.withLock {
                // The app never changes an endpoint that is already set.
                if let provider { addressLookupProviderCache = provider }
                // A newer read or a saved choice supersedes this result.
                if addressLookupCacheGeneration == generation, let saved { addressLookupCache = saved }
            }
            onLoaded()
        }
        DispatchQueue.global(qos: .userInitiated).async {
            let saved = try? { () throws -> (enabled: Bool, provider: String) in
                let content = try Self.readConfigIfPresent(at: path)
                return (HubConfigEditor.addressLookupEnabled(in: content), Self.addressLookupProvider(in: content))
            }()
            DispatchQueue.main.async { publish(saved?.enabled, saved?.provider) }
        }
    }

    func cacheSavedAddressLookupPreference(_ enabled: Bool) {
        addressLookupCacheLock.withLock {
            addressLookupCacheGeneration &+= 1
            addressLookupCache = enabled
        }
    }

    /// The restart duty as versions before the address lookup record wrote it, inside the configuration.
    static let legacyAddressLookupRestartPending = "# tesatlas-app: address lookup restart pending"

    /// Apply an ordinary Settings or onboarding choice under one lifecycle owner.
    /// The Boolean result says whether the service was started again.
    func applyAddressLookup(_ enabled: Bool, completion: @escaping (Result<Bool, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard let op = admit(.restart, phase: "address_lookup", completion: completion) else { return }
        let finish: (Result<Bool, Error>) -> Void = { op.finish($0, completion: completion) }
        op.loadedState { [self] loaded in
            let apply = {
                do {
                    try self.applyAddressLookup(enabled, loaded: loaded, op: op, completion: finish)
                } catch {
                    finish(.failure(error))
                }
            }
            if Thread.isMainThread { apply() } else { DispatchQueue.main.async(execute: apply) }
        }
    }

    func applyAddressLookup(_ enabled: Bool, loaded: HubServiceLoadState,
                                    op: HubLifecycleOperation,
                                    completion: @escaping (Result<Bool, Error>) -> Void) throws {
        if try readConfigIfPresent() == nil { try ensureConfig() }
        guard let original = try readConfigIfPresent() else { throw POSIXError(.ENOENT) }
        let pending = owedRestart.resumeOwed
            || original.components(separatedBy: "\n").contains(Self.legacyAddressLookupRestartPending)
        let liveChoiceNeedsRestart: Bool
        if case .loaded = loaded {
            // A service that has not reported its live choice (nil) gives no evidence of a
            // mismatch; the saved-config comparison below still catches real changes.
            liveChoiceNeedsRestart = snapshot.effectiveAddressLookupEnabled.map { $0 != enabled } ?? false
        } else {
            liveChoiceNeedsRestart = false
        }
        // An edit this cannot make is refused here, before the service is touched.
        let changes = try HubConfigEditor.settingAddressLookup(enabled, in: original) != original
        guard pending || liveChoiceNeedsRestart || changes else {
            cacheSavedAddressLookupPreference(enabled)
            completion(.success(false))
            return
        }
        switch loaded {
        case let .unknown(error):
            completion(.failure(error))
        case .unloaded:
            try setAddressLookup(enabled)
            guard pending else { completion(.success(false)); return }
            checkBeforeAddressLookupStart(op, preflight: false) { [self] checked in
                do {
                    try checked.get()
                    try startAfterAddressLookup(op, completion: completion)
                } catch { completion(.failure(error)) }
            }
        case .loaded:
            // Everything that can refuse the start is asked while the Hub still runs.
            checkBeforeAddressLookupStart(op, preflight: true) { [self] checked in
                do {
                    try checked.get()
                    // A pause, not a Stop: the job stays enabled at login, and until it is
                    // started again both the lifecycle and the record on disk owe the start.
                    try owedRestart.oweResume()
                } catch {
                    completion(.failure(error))
                    return
                }
                // Until the pause confirms the unload, the old service may still use its
                // previous setting. Keep the previous answer on disk and in both presentations.
                op.phase("address_lookup_stop")
                runServiceCommand(op, ["service", "pause"]) { [self] result in
                    do {
                        try result.get()
                        try setAddressLookup(enabled)
                        try startAfterAddressLookup(op, completion: completion)
                    } catch {
                        recoverThenFail(op, error) { completion($0.map { false }) }
                    }
                }
            }
        }
    }

    /// The handover gate and the history-only policy, and for a running Hub the checks a
    /// start makes, whose failure would otherwise be found with the Hub already stopped.
    func checkBeforeAddressLookupStart(_ op: HubLifecycleOperation, preflight: Bool,
                                               completion: @escaping (Result<Void, Error>) -> Void) {
        guard !hasPendingMigrationHandover else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2479.850",
                            fallback: "Finish the source application handover before restarting Hub."))))
            return
        }
        op.phase("address_lookup_check")
        verifyHistoryOnlyStartPolicy(op) { [self] policy in
            guard case .success = policy, preflight else { completion(policy); return }
            op.run(["--config", configPath.path, "preflight"]) { result in
                let deliver = { completion(result.map { _ in () }) }
                if Thread.isMainThread { deliver() } else { DispatchQueue.main.async(execute: deliver) }
            }
        }
    }

    func startAfterAddressLookup(_ op: HubLifecycleOperation,
                                         completion: @escaping (Result<Bool, Error>) -> Void) throws {
        guard let content = try readConfigIfPresent() else { throw POSIXError(.ENOENT) }
        try removeLegacyAddressLookupRestartMarker(from: content, preservingRestart: true)
        op.phase("address_lookup_start")
        runServiceCommand(op, ["service", "start"]) { result in completion(result.map { true }) }
    }

    func removeLegacyAddressLookupRestartMarker(from content: String,
                                                        preservingRestart: Bool = false) throws {
        let lines = content.components(separatedBy: "\n")
        let updated = lines.filter { $0 != Self.legacyAddressLookupRestartPending }.joined(separator: "\n")
        guard updated != content else { return }
        if preservingRestart { try owedRestart.oweResume() }
        try restoreConfig(updated)
    }

    /// Saves the preference for the migration handover, which starts the service
    /// itself. Ordinary changes go through applyAddressLookup.
    @discardableResult
    func setAddressLookup(_ enabled: Bool) throws -> Bool {
        guard !previewMode else { throw HubActionError.preview }
        if try readConfigIfPresent() == nil { try ensureConfig() }
        guard let original = try readConfigIfPresent() else { return false }
        let updated = try HubConfigEditor.settingAddressLookup(enabled, in: original)
        let changed = updated != original
        if changed { try replaceConfig(with: updated) }
        cacheSavedAddressLookupPreference(enabled)
        guard changed else { return false }
        HubAppLog.shared.record("address_lookup.changed", category: "config",
                                fields: ["enabled": enabled ? "true" : "false"])
        return true
    }

    /// Who receives the positions: the provider Hub offers, or the host of an endpoint the
    /// owner set by hand.
    static func addressLookupProvider(in content: String?) -> String {
        var table: [String] = []
        for line in (content ?? "").components(separatedBy: .newlines) {
            if let header = try? tomlHeader(line) {
                table = header.path
            } else if let assignment = try? tomlAssignmentKey(line),
                      table + assignment.key == ["geocoder", "endpoint"],
                      let endpoint = HubDataRemover.decodeString(Substring(assignment.value.trimmingCharacters(in: .whitespaces))),
                      let host = URL(string: endpoint)?.host,
                      host != URL(string: addressLookupEndpoint)?.host {
                return host
            }
        }
        return addressLookupProviderName
    }

    /// Puts edited text in place of the configuration once the Hub itself has read it. The
    /// check runs on a private copy, so a refusal leaves the configuration as it was.
    func replaceConfig(with updated: String) throws {
        let candidate = configPath.deletingLastPathComponent()
            .appendingPathComponent(".config.\(UUID().uuidString).tmp")
        do {
            try Self.writeDurablePrivateFile(Data(updated.utf8), to: candidate)
            try configCheck?(candidate)
            guard Darwin.rename(candidate.path, configPath.path) == 0 else {
                throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
            }
        } catch {
            Darwin.unlink(candidate.path)
            throw error
        }
        try Self.syncFolder(configPath.deletingLastPathComponent())
    }

    func restoreConfig(_ content: String?) throws {
        guard let content else { return }
        try Data(content.utf8).write(to: configPath, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: NSNumber(value: 0o600)],
                                              ofItemAtPath: configPath.path)
    }
}
