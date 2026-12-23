// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// The Owner sign-in: its window, its start receipt and the car discovery after it.
extension HubController {
    @MainActor func configureTeslaAccount(grant: TeslaAuthCodeGrant,
                               vehicleID: Int64? = nil,
                               completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard let op = admit(.account, phase: "validate", completion: completion) else { return }
        supersedeOwnerDiscoveryRetry()
        performOwnerSignIn(op, grant: grant, vehicleID: vehicleID) {
            Self.finishOwnerSignIn(op, $0, completion: completion)
        }
    }

    /// Settles an owner sign-in. An unconfirmed sign-in is shown as soon as it is classified:
    /// when its timed-out `setup` child may still run, the owner stays held (Quit and new work
    /// are refused, `childHeld` is published) until the child is gone, but the owner is not left
    /// with nothing on screen while it stalls. Every other outcome is delivered after the release,
    /// as before. A stale operation delivers nothing, as `finish` does.
    @MainActor static func finishOwnerSignIn(_ op: HubLifecycleOperation,
                                              _ result: Result<Void, Error>,
                                              completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard case let .failure(error) = result,
              HubActionError.settingQuiescenceAside(error) is HubOwnerSignInUnconfirmed,
              op.isLive else {
            op.finish(result, completion: completion)
            return
        }
        op.settle {}
        completion(result)
    }

    /// The Tesla sign-in's account context (R-E1F6-8): held before the authentication
    /// window opens, so its completion continues under the same owner.
    @MainActor func beginLegacySignIn() -> Result<HubAccountSignIn, Error> {
        guard !previewMode else { return .success(HubAccountSignIn(operation: nil, controller: self)) }
        var failure: Error?
        guard let op = admit(.account, phase: "authentication",
                             refused: { failure = HubActionError.lifecycleRefused($0) }) else {
            return .failure(failure ?? HubActionError.preview)
        }
        // Admitting a new sign-in ends the grant held for a retry before the window check
        // or the Tesla page: cancelling this one never brings the earlier grant back.
        supersedeOwnerDiscoveryRetry()
        return .success(HubAccountSignIn(operation: op, controller: self))
    }

    /// Sign-in needs the running service with an Open collection window: Tesla traffic,
    /// including the code exchange, happens only there. Nothing else is checked or changed.
    func requireOpenCollectionWindow(_ op: HubLifecycleOperation,
                                                 completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        op.phase("window")
        op.run(Self.windowStatusArguments(configPath: configPath)) { result in
            DispatchQueue.main.async { completion(Self.signInWindowCheck(result)) }
        }
    }

    /// What one `window status` answer means for a sign-in.
    static func signInWindowCheck(_ result: Result<String, Error>) -> Result<Void, Error> {
        switch result {
        case let .success(output):
            switch collectionWindowOutcome(output) {
            case .open: return .success(())
            case .closed: return .failure(signInRefusal(code: "window_closed"))
            case let .refused(code): return .failure(signInRefusal(code: code))
            }
        case let .failure(error):
            return .failure(signInError(error))
        }
    }

    /// What a successful `window status` answer says about the collection window, by the
    /// service's own fields and never by any presentation text. `closed` is the one ordinary
    /// no-open-window answer (closed, pending or closing, trusted, not faulted); a faulted
    /// window, a pending credential recovery and an answer that cannot be read are each
    /// their own refusal code.
    enum CollectionWindowOutcome: Equatable {
        case open
        case closed
        case refused(code: String)
    }

    static func collectionWindowOutcome(_ output: String) -> CollectionWindowOutcome {
        if credentialRecoveryIsPending(output) { return .refused(code: "credential_recovery_pending") }
        let root = output.split(whereSeparator: { $0.isNewline }).lazy.compactMap { line -> [String: Any]? in
            guard let data = String(line).data(using: .utf8),
                  let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  object["phase"] is String else { return nil }
            return object
        }.first
        guard let root, let phase = root["phase"] as? String else {
            for code in ["service_not_running", "service_unauthenticated", "control_channel_busy"]
            where output.contains(code) {
                return .refused(code: code)
            }
            return .refused(code: "window_status_invalid")
        }
        if root["faulted"] as? Bool == true { return .refused(code: "window_faulted") }
        switch phase {
        case "open": return .open
        case "closed", "pending", "closing": return .closed
        default: return .refused(code: "window_status_invalid")
        }
    }

    /// The stable refusal code of a sign-in refusal, when the error is one.
    static func signInRefusalCode(_ error: Error) -> String? {
        (error as? HubSignInRefusal)?.code
    }

    /// A read-only look at the collection window for the set-up page: nothing is opened, closed,
    /// started or signed in, and no Tesla traffic happens. A service that does not answer is
    /// reported by its refusal code. The completion runs on the main queue.
    func observeCollectionWindow(completion: @escaping @MainActor @Sendable (CollectionWindowOutcome) -> Void) {
        guard !previewMode else { return }
        commandRunner.run(arguments: Self.windowStatusArguments(configPath: configPath)) { result in
            let outcome: CollectionWindowOutcome
            switch result {
            case let .success(output):
                outcome = Self.collectionWindowOutcome(output)
            case let .failure(error):
                let refusal = Self.signInError(error)
                outcome = .refused(code: Self.signInRefusalCode(refusal) ?? "service_not_running")
            }
            DispatchQueue.main.async { completion(outcome) }
        }
    }

    // MARK: Owner sign-in on a fresh Mac (DEC-112, DEC-115)

    /// How far a first start this app made itself has gone. The receipt is written after
    /// absence was confirmed and before the Start: it is the only proof that this app created
    /// the installation, so only with it is the service ever removed again (M02-T21 review
    /// findings 2 and 3). It is deleted once the service answers or its removal completes.
    enum OwnerSignInStartStage: String {
        case starting
        case withdrawing
    }

    var ownerSignInStartReceiptURL: URL {
        configPath.deletingLastPathComponent().appendingPathComponent("owner-sign-in-start.json")
    }

    /// The stage of an unfinished first start, if this app left one. A receipt that cannot be
    /// read is still this app's own: its removal is finished first.
    var ownerSignInStartStage: OwnerSignInStartStage? {
        let url = ownerSignInStartReceiptURL
        guard FileManager.default.fileExists(atPath: url.path) else { return nil }
        guard let data = try? Data(contentsOf: url),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let raw = object["stage"] as? String,
              let stage = OwnerSignInStartStage(rawValue: raw) else { return .withdrawing }
        return stage
    }

    func writeOwnerSignInStartReceipt(_ stage: OwnerSignInStartStage) throws {
        let data = try JSONSerialization.data(withJSONObject: ["stage": stage.rawValue], options: [.sortedKeys])
        try data.write(to: ownerSignInStartReceiptURL, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: NSNumber(value: 0o600)],
                                              ofItemAtPath: ownerSignInStartReceiptURL.path)
    }

    func removeOwnerSignInStartReceipt() throws {
        guard FileManager.default.fileExists(atPath: ownerSignInStartReceiptURL.path) else { return }
        try FileManager.default.removeItem(at: ownerSignInStartReceiptURL)
    }

    /// Whether the owner sign-in may set up and start the Hub here: only the installed app (not
    /// a development or preview run, and never a test host's real LaunchAgent writer), and only
    /// for its own unfinished start or a LaunchAgent confirmed absent. The loaded job is checked
    /// as well before anything is written.
    var ownerSignInStartsHub: Bool {
        guard ownerSignInStartIsPossible, let launchAgent else { return false }
        if ownerSignInStartStage != nil { return true }
        if case .absent = launchAgent.installation { return true }
        return false
    }

    var ownerSignInStartIsPossible: Bool {
        guard !previewMode, developmentConfiguration == nil, serviceInstalledOverride != true,
              let launchAgent else { return false }
        if isTestHost, launchAgent is HubLaunchAgentWriter { return false }
        return true
    }

    /// The owner sign-in's window check. An installed Hub goes straight to the check, as before.
    /// With the LaunchAgent confirmed absent and no job loaded, the default configuration and the
    /// receipt are written and the ordinary Start installs and starts the service, which starts
    /// idle (DEC-115); once it answers, the window is checked. Nothing is sent to Tesla, nothing
    /// is imported and no account or credential is created here. An inspection that fails is
    /// shown and nothing is started or removed. A start that fails, or a service that never
    /// answers, is removed again only under the receipt; a removal that fails is reported and
    /// finished by the next press.
    func requireOpenCollectionWindowForOwnerSignIn(
        _ op: HubLifecycleOperation,
        completion: @escaping @Sendable (Result<Void, Error>) -> Void
    ) {
        if pendingMigrationHandoverPhase == .awaitingSignIn {
            prepareImportedHistoryOwnerSignIn(op, completion: completion)
            return
        }
        guard ownerSignInStartIsPossible, let launchAgent else {
            requireOpenCollectionWindow(op, completion: completion)
            return
        }
        if let stage = ownerSignInStartStage {
            resumeOwnerSignInStart(op, stage: stage, completion: completion)
            return
        }
        switch launchAgent.installation {
        case .present:
            requireOpenCollectionWindow(op, completion: completion)
        case let .unknown(error):
            refuseOwnerSignInStart(error, reason: "launch_agent_unknown", completion: completion)
        case .absent:
            op.phase("inspect")
            op.loadedState { [self] state in
                DispatchQueue.main.async { [self] in
                    switch state {
                    case .loaded:
                        // A job is loaded without its file: not this app's to start or remove.
                        requireOpenCollectionWindow(op, completion: completion)
                    case let .unknown(error):
                        refuseOwnerSignInStart(error, reason: "service_state_unknown", completion: completion)
                    case .unloaded:
                        beginOwnerSignInStart(op, completion: completion)
                    }
                }
            }
        }
    }

    /// M09-T16 interface section 3: collecting configuration, awaiting-sign-in
    /// preflight, ordinary start, healthz, then the existing window-gated sign-in.
    func prepareImportedHistoryOwnerSignIn(_ op: HubLifecycleOperation,
                                                    completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        do {
            try ensureConfig(provider: "legacy", collectorIntervalSeconds:
                max(1, migrationHandoverState?.previousIntervalSeconds ?? 300))
            guard let original = try readConfigIfPresent() else { throw Self.unsupportedImportConfig }
            try replaceConfig(with: try HubConfigEditor.enablingLegacyAuth(in: original))
        } catch { completion(.failure(error)); return }
        op.run(["--config", configPath.path, "preflight"]) { [self] preflight in
            guard case let .success(output) = preflight,
                  let root = try? JSONSerialization.jsonObject(with: Data(output.utf8)) as? [String: Any],
                  root["status"] as? String == "ready",
                  root["state"] as? String == "awaiting_sign_in",
                  root["collectorEnabled"] as? Bool == false else {
                completion(.failure(HubActionError.commandFailed(HubL10n.text("hub.sourceTakeover.signInPreflightFailed",
                    fallback: "Hub could not prepare the imported history for Tesla sign-in. Your imported history is unchanged. Try again."))))
                return
            }
            op.service(["service", "start"]) { [self] result in
                if case let .failure(error) = result { completion(.failure(error)); return }
                op.track({ (done: @escaping @Sendable (Result<Void, Error>) -> Void) in
                    importedHistoryHealthCheck(configPath, done)
                }, stale: .failure(HubActionError.preview)) { [self] health in
                    if case let .failure(error) = health { completion(.failure(error)); return }
                    requireOpenCollectionWindow(op, completion: completion)
                }
            }
        }
    }

    /// Use the existing HTTPS endpoint parser and certificate trust policy, but healthz
    /// rather than collector readiness: the imported Hub has no login yet.
    static func waitForSignInHealth(configPath: URL,
                                    completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        waitForSignInHealth(configPath: configPath, sessionConfiguration: .ephemeral,
                            timeout: 45, completion: completion)
    }

    // Transport seam: tests exercise the production parser and request, without a listener.
    static func waitForSignInHealth(configPath: URL, sessionConfiguration: URLSessionConfiguration,
                                    timeout: TimeInterval,
                                    completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        let failure = HubActionError.commandFailed(HubL10n.text("hub.sourceTakeover.signInHealthFailed",
            fallback: "Hub did not answer its health check. Your history stays imported. Try connecting again."))
        let target: (url: URL, certificate: URL?)
        let delegate: HubSignInHealthTrust
        do {
            guard let data = HubAppLog.regularFileData(of: configPath, maximumBytes: 1_048_576) else { throw failure }
            target = try signInHealthEndpoint(data)
            delegate = try HubSignInHealthTrust(host: target.url.host!, certificatePath: target.certificate)
        } catch { completion(.failure(failure)); return }
        let settings = sessionConfiguration.copy() as! URLSessionConfiguration
        settings.connectionProxyDictionary = [:]
        settings.httpShouldSetCookies = false
        settings.urlCredentialStorage = nil
        settings.urlCache = nil
        let session = URLSession(configuration: settings, delegate: delegate, delegateQueue: nil)
        let deadline = Date().addingTimeInterval(timeout)
        @Sendable func probe() {
            var request = URLRequest(url: target.url)
            request.timeoutInterval = max(0.1, min(2, deadline.timeIntervalSinceNow))
            session.dataTask(with: request) { _, response, error in
                if error == nil, (response as? HTTPURLResponse)?.statusCode == 200 {
                    session.invalidateAndCancel()
                    DispatchQueue.main.async { completion(.success(())) }
                } else if Date() < deadline {
                    DispatchQueue.global().asyncAfter(deadline: .now() + 0.2) { probe() }
                } else {
                    session.invalidateAndCancel()
                    DispatchQueue.main.async { completion(.failure(failure)) }
                }
            }.resume()
        }
        probe()
    }

    /// The version in the running service's health answer, read once over the same endpoint and
    /// trust policy. Sends no credentials. Nil when it does not answer with one in time.
    static func readServiceVersion(configPath: URL, completion: @escaping @Sendable (String?) -> Void) {
        readServiceVersion(configPath: configPath, sessionConfiguration: .ephemeral, completion: completion)
    }

    static func readServiceVersion(configPath: URL, sessionConfiguration: URLSessionConfiguration,
                                   completion: @escaping @Sendable (String?) -> Void) {
        guard let data = HubAppLog.regularFileData(of: configPath, maximumBytes: 1_048_576),
              let target = try? signInHealthEndpoint(data), let host = target.url.host,
              let delegate = try? HubSignInHealthTrust(host: host, certificatePath: target.certificate) else {
            completion(nil)
            return
        }
        let settings = sessionConfiguration.copy() as! URLSessionConfiguration
        settings.connectionProxyDictionary = [:]
        settings.httpShouldSetCookies = false
        settings.urlCredentialStorage = nil
        settings.urlCache = nil
        settings.timeoutIntervalForRequest = 2
        settings.timeoutIntervalForResource = 2
        let session = URLSession(configuration: settings, delegate: delegate, delegateQueue: nil)
        session.dataTask(with: target.url) { body, response, _ in
            session.finishTasksAndInvalidate()
            guard (response as? HTTPURLResponse)?.statusCode == 200, let body, body.count <= 16_384,
                  let health = (try? JSONSerialization.jsonObject(with: body)) as? [String: Any],
                  health["status"] as? String == "ok",
                  let version = health["version"] as? String,
                  version.range(of: #"^[0-9A-Za-z.+-]{1,64}$"#, options: .regularExpression) != nil else {
                completion(nil)
                return
            }
            completion(version)
        }.resume()
    }

    static func signInHealthEndpoint(_ data: Data) throws -> (url: URL, certificate: URL?) {
        guard let content = String(data: data, encoding: .utf8) else { throw unsupportedImportConfig }
        var table: [String] = []
        var hasTLS = false
        var bind = "127.0.0.1:8080"
        for line in content.split(whereSeparator: \.isNewline).map(String.init) {
            if let header = try tomlHeader(line) {
                table = header.path
                if table == ["tls"] { hasTLS = true }
            } else if table.isEmpty, let key = try tomlAssignmentKey(line), key.key == ["bind"] {
                // The ordinary generated scalar string; unsupported forms fail closed.
                let raw = key.value.split(separator: "#", maxSplits: 1).first.map(String.init)?
                    .trimmingCharacters(in: .whitespaces) ?? ""
                if raw.hasPrefix("'"), raw.hasSuffix("'"), raw.count >= 2 {
                    bind = String(raw.dropFirst().dropLast())
                } else {
                    guard let value = try JSONSerialization.jsonObject(with: Data(raw.utf8), options: .fragmentsAllowed) as? String else {
                        throw unsupportedImportConfig
                    }
                    bind = value
                }
            }
        }
        if hasTLS {
            let endpoint = try DevelopmentHubHTTPSReadiness.endpoint(data)
            var url = URLComponents(url: endpoint.url, resolvingAgainstBaseURL: false)!
            url.path = "/healthz"
            guard let healthURL = url.url else { throw unsupportedImportConfig }
            return (healthURL, endpoint.certificate)
        }
        guard let url = URL(string: "http://\(bind)/healthz"),
              ["127.0.0.1", "[::1]", "::1", "localhost"].contains(url.host ?? ""),
              url.user == nil, url.password == nil else { throw unsupportedImportConfig }
        return (url, nil)
    }

    /// Own sign-in is already running. Finish its migration handover without another
    /// import or service restart, then use the ordinary running-service verification.
    func completeImportedHistorySignIn() throws {
        guard pendingMigrationHandoverPhase == .awaitingSignIn else { return }
        try Self.removeDurably(migrationHandoverMarker)
    }

    func refuseOwnerSignInStart(_ error: Error, reason: String,
                                        completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        HubAppLog.shared.record("sign_in_start.refused", category: "service", level: "WARN",
                                fields: ["reason": reason, "error_code": HubAppLog.errorCode(error)])
        completion(.failure(error))
    }

    func handoverRefusal() -> Error? {
        guard hasPendingMigrationHandover else { return nil }
        HubAppLog.shared.record("service.rejected", category: "service", level: "WARN",
                                fields: ["action": "start", "reason": "handover_pending"])
        return HubActionError.commandFailed(
            HubL10n.text("hub.HubController.2457.838", fallback: "Finish the source application handover before starting Hub."))
    }

    /// Confirmed absence: the configuration, then the receipt, then the Start.
    func beginOwnerSignInStart(_ op: HubLifecycleOperation,
                                       completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        if let refusal = handoverRefusal() { completion(.failure(refusal)); return }
        HubAppLog.shared.record("sign_in_start.requested", category: "service",
                                fields: ["provider": "legacy"])
        op.phase("configuration")
        do {
            try ensureConfig()
            try writeOwnerSignInStartReceipt(.starting)
        } catch {
            HubAppLog.shared.record("sign_in_start.failed", category: "service", level: "ERROR",
                                    fields: ["reason": "configuration", "error_code": HubAppLog.errorCode(error)])
            try? removeOwnerSignInStartReceipt()
            completion(.failure(error))
            return
        }
        startOwnerSignInHub(op, completion: completion)
    }

    /// The next press after an unfinished first start of this app: a removal still owed is
    /// finished, then the start begins again from confirmed absence; a start the app did not
    /// see through is repeated (the Start is idempotent) and waited for.
    func resumeOwnerSignInStart(_ op: HubLifecycleOperation, stage: OwnerSignInStartStage,
                                        completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        HubAppLog.shared.record("sign_in_start.resumed", category: "service", fields: ["stage": stage.rawValue])
        switch stage {
        case .starting:
            if let refusal = handoverRefusal() { completion(.failure(refusal)); return }
            op.phase("configuration")
            do { try ensureConfig() } catch {
                completion(.failure(error))
                return
            }
            startOwnerSignInHub(op, completion: completion)
        case .withdrawing:
            op.phase("withdraw")
            op.service(["service", "remove"]) { [self] removed in
                DispatchQueue.main.async { [self] in
                    switch removed {
                    case let .failure(removeError):
                        completion(.failure(withdrawalFailure(removeError)))
                    case .success:
                        do { try removeOwnerSignInStartReceipt() } catch {
                            completion(.failure(error))
                            return
                        }
                        HubAppLog.shared.record("sign_in_start.withdrawn", category: "service")
                        requireOpenCollectionWindowForOwnerSignIn(op, completion: completion)
                    }
                }
            }
        }
    }

    /// The history-only policy, the ordinary Start and the wait for the first answer.
    func startOwnerSignInHub(_ op: HubLifecycleOperation,
                                     completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        op.phase("policy")
        verifyHistoryOnlyStartPolicy(op) { [self] policy in
            if case let .failure(error) = policy {
                withdrawOwnerSignInStart(op, error, reason: "policy", completion: completion)
                return
            }
            op.phase("start")
            runServiceCommand(op, ["service", "start"]) { [self] started in
                if case let .failure(error) = started {
                    withdrawOwnerSignInStart(op, error, reason: "start", completion: completion)
                    return
                }
                op.phase("readiness")
                let deadline = migrationStartupReadinessNow()
                    .addingTimeInterval(migrationStartupReadinessTimeout)
                awaitOwnerSignInWindowAnswer(op, deadline: deadline,
                                             attemptsRemaining: migrationStartupReadinessMaxAttempts) { [self] answer in
                    switch answer {
                    case let .answered(.success(output)):
                        // The service answered: the installation is the owner's from here on.
                        do { try removeOwnerSignInStartReceipt() } catch {
                            HubAppLog.shared.record("sign_in_start.receipt_kept", category: "service", level: "WARN",
                                                    fields: ["error_code": HubAppLog.errorCode(error)])
                        }
                        let result = Self.signInWindowCheck(.success(output))
                        HubAppLog.shared.record("sign_in_start.completed", category: "service",
                                                fields: ["window_open": (try? result.get()) != nil ? "true" : "false"])
                        completion(result)
                    case let .answered(.failure(error)):
                        // Busy or no answer in its own time: the receipt stays, the next press resumes.
                        HubAppLog.shared.record("sign_in_start.unconfirmed", category: "service", level: "WARN",
                                                fields: ["error_code": HubAppLog.errorCode(error)])
                        completion(Self.signInWindowCheck(.failure(error)))
                    case let .unanswered(error):
                        withdrawOwnerSignInStart(op, error, reason: "readiness", completion: completion)
                    }
                }
            }
        }
    }

    enum OwnerSignInWindowAnswer {
        case answered(Result<String, Error>)
        case unanswered(Error)
    }

    /// Asks `window status` until the started service answers, within the startup deadline.
    /// Each request is sent only before the deadline and is bounded by what is left of it; an
    /// answer that arrives after the deadline counts as none. Only "not running" and "no control
    /// channel" mean the service has not answered yet.
    func awaitOwnerSignInWindowAnswer(_ op: HubLifecycleOperation,
                                              deadline: Date,
                                              attemptsRemaining: Int,
                                              completion: @escaping @Sendable (OwnerSignInWindowAnswer) -> Void) {
        let notReady = HubActionError.commandFailed(
            HubL10n.text("hub.HubController.2678.902", fallback: "Hub did not become ready before the startup deadline."))
        guard op.isLive else {
            completion(.answered(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed.")))))
            return
        }
        let remaining = deadline.timeIntervalSince(migrationStartupReadinessNow())
        guard remaining > 0 else { completion(.unanswered(notReady)); return }
        op.run(Self.windowStatusArguments(configPath: configPath), timeout: remaining) { [self] result in
            DispatchQueue.main.async { [self] in
                guard migrationStartupReadinessNow() < deadline else {
                    completion(.unanswered(notReady))
                    return
                }
                if case let .failure(error) = result {
                    let text = HubActionError.settingQuiescenceAside(error).localizedDescription
                    if text.contains("service_not_running") || text.contains("control_channel_failed") {
                        guard attemptsRemaining > 1 else {
                            completion(.unanswered(notReady))
                            return
                        }
                        let left = deadline.timeIntervalSince(migrationStartupReadinessNow())
                        migrationStartupReadinessSchedule(min(migrationStartupReadinessPollInterval, max(0, left))) { [self] in
                            DispatchQueue.main.async { [self] in
                                awaitOwnerSignInWindowAnswer(op, deadline: deadline,
                                                             attemptsRemaining: attemptsRemaining - 1,
                                                             completion: completion)
                            }
                        }
                        return
                    }
                }
                completion(.answered(result))
            }
        }
    }

    /// A first start of this app that failed is removed again (the LaunchAgent file and any
    /// loaded job), under the receipt; the configuration holds no credential and stays. The
    /// start's own failure is what the owner reads. A removal that fails keeps the receipt at
    /// `withdrawing`, is reported, and is finished by the next press.
    func withdrawOwnerSignInStart(_ op: HubLifecycleOperation, _ error: Error, reason: String,
                                          completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        HubAppLog.shared.record("sign_in_start.failed", category: "service", level: "ERROR",
                                fields: ["reason": reason, "error_code": HubAppLog.errorCode(error)])
        do { try writeOwnerSignInStartReceipt(.withdrawing) } catch {
            HubAppLog.shared.record("sign_in_start.receipt_unchanged", category: "service", level: "WARN",
                                    fields: ["error_code": HubAppLog.errorCode(error)])
        }
        op.phase("withdraw")
        op.service(["service", "remove"]) { [self] removed in
            DispatchQueue.main.async { [self] in
                switch removed {
                case let .failure(removeError):
                    completion(.failure(withdrawalFailure(removeError)))
                case .success:
                    do { try removeOwnerSignInStartReceipt() } catch {
                        HubAppLog.shared.record("sign_in_start.receipt_kept", category: "service", level: "WARN",
                                                fields: ["error_code": HubAppLog.errorCode(error)])
                    }
                    completion(.failure(error))
                }
            }
        }
    }

    /// The removal of an unfinished first start failed: reported, remembered by the receipt.
    func withdrawalFailure(_ removeError: Error) -> Error {
        HubAppLog.shared.record("sign_in_start.withdraw_failed", category: "service", level: "ERROR",
                                fields: ["error_code": HubAppLog.errorCode(removeError)])
        return HubActionError.keepingQuiescence(of: removeError, in: HubActionError.commandFailed(
            HubL10n.format("hub.signIn.startWithdrawFailed",
                           fallback: "Hub did not start, and removing its unfinished start failed: %1$@ Press Connect Tesla to finish removing it.",
                           arguments: [HubActionError.settingQuiescenceAside(removeError).localizedDescription])))
    }

    /// The Hub's own sign-in. The app never exchanges the code and never holds a token:
    /// `setup` forwards the code, its verifier and the redirect URI to the running service,
    /// which performs the exchange and vehicle discovery inside the Open window. The service
    /// is neither paused nor reconfigured.
    @MainActor func performOwnerSignIn(_ op: HubLifecycleOperation,
                                        grant: TeslaAuthCodeGrant,
                                        vehicleID: Int64?,
                                        resuming: HubOwnerDiscoveryRetry? = nil,
                                        completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        let setupStarted = Date()
        // The sign-in generation this run belongs to: admission of a new sign-in, a discard
        // or the expiry moves it on, and then this run's failure stores no grant.
        let generation = ownerSignInGeneration
        HubAppLog.shared.record("setup.requested", category: "account", fields: [
            "provider": "legacy",
            "resume": resuming == nil ? "false" : "true"
        ])
        let invocation: HubSetupInvocation
        do {
            invocation = try Self.setupInvocation(configPath: configPath, grant: grant, vehicleID: vehicleID)
        } catch {
            HubAppLog.shared.record("setup.rejected", category: "account", level: "WARN",
                                    fields: [
                                        "provider": "legacy",
                                        "error_code": HubAppLog.errorCode(error)
                                    ])
            completion(.failure(error))
            return
        }
        // The service keeps a stored sign-in resumable for 10 minutes from its own store
        // time; measuring from before setup ran keeps the app's offer inside that.
        let retryDeadline = resuming?.deadline
            ?? ownerDiscoveryRetryClock().addingTimeInterval(Self.ownerDiscoveryRetryLifetime)
        let finish: @Sendable (Result<Int, Error>) -> Void = { [self] result in
            DispatchQueue.main.async {
                let durationMs = String(Int(Date().timeIntervalSince(setupStarted) * 1000))
                switch result {
                case let .success(count):
                    self.supersedeOwnerDiscoveryRetry()
                    self.lastVehiclesConfigured = count
                    HubAppLog.shared.record("setup.completed", category: "account", fields: [
                        "provider": "legacy",
                        "duration_ms": durationMs,
                        "vehicles_configured": String(count)
                    ])
                    self.refresh { _ in completion(.success(())) }
                case let .failure(error as HubOwnerDiscoveryFailure):
                    // Signed in, no car configured: the grant stays in memory for a retry, unless
                    // this generation was superseded, discarded or expired meanwhile.
                    self.lastVehiclesConfigured = nil
                    let held = generation == self.ownerSignInGeneration
                        && self.ownerDiscoveryRetryClock() < retryDeadline
                    if held {
                        self.ownerDiscoveryRetry = HubOwnerDiscoveryRetry(grant: grant, vehicleID: vehicleID,
                                                                          deadline: retryDeadline,
                                                                          generation: generation)
                        self.scheduleOwnerDiscoveryRetryExpiry(generation: generation, deadline: retryDeadline)
                    }
                    HubAppLog.shared.record("setup.discovery_failed", category: "account", level: "WARN",
                                            fields: [
                                                "provider": "legacy",
                                                "duration_ms": durationMs,
                                                "discovery_code": error.code,
                                                "retry_held": held ? "true" : "false"
                                            ])
                    self.refresh { _ in completion(.failure(error)) }
                case let .failure(error) where HubActionError.settingQuiescenceAside(error) is HubOwnerSignInUnconfirmed:
                    // The error may be wrapped as not quiescent (a timed-out setup child that may
                    // still run): it is classified by what is underneath and passed on as it is,
                    // so the executor's child tracking reaches the operation that owns the work.
                    // No answer in time: the pair may be stored, so the status is read again and
                    // no grant is held. A discovery retry held from an earlier run is superseded, so
                    // no grant, deadline or retry button remains. Only the stable code is logged,
                    // never the code or verifier.
                    self.supersedeOwnerDiscoveryRetry()
                    self.lastVehiclesConfigured = nil
                    HubAppLog.shared.record("setup.unconfirmed", category: "account", level: "WARN",
                                            fields: [
                                                "provider": "legacy",
                                                "duration_ms": durationMs,
                                                "error_code": "unconfirmed"
                                            ])
                    self.refresh { _ in completion(.failure(error)) }
                case let .failure(error):
                    HubAppLog.shared.record("setup.failed", category: "account", level: "ERROR",
                                            fields: [
                                                "provider": "legacy",
                                                "duration_ms": durationMs,
                                                "error_code": HubAppLog.errorCode(error)
                                            ])
                    completion(.failure(error))
                }
            }
        }
        requireOpenCollectionWindow(op) { windowResult in
            if case let .failure(error) = windowResult { finish(.failure(error)); return }
            op.phase("setup")
            op.run(invocation.arguments, stdin: invocation.standardInput) { setupResult in
                let refusal: String?
                if case let .failure(error) = setupResult,
                   error.localizedDescription.contains("sign_in_unavailable") {
                    refusal = "sign_in_unavailable"
                } else {
                    refusal = nil
                }
                DispatchQueue.main.async { self.lastSignInRefusalCode = refusal }
                switch setupResult {
                case let .success(output):
                    // Only a complete report is success; anything else never advances onboarding.
                    switch HubOwnerSignInReport.parse(output)?.discovery {
                    case let .configured(count)?: finish(.success(count))
                    case let .failed(code)?: finish(.failure(HubOwnerDiscoveryFailure(code: code)))
                    case nil: finish(.failure(HubOwnerSignInReportInvalid()))
                    }
                case let .failure(error): finish(.failure(Self.signInError(error, afterSetup: true)))
                }
            }
        }
    }

    static let ownerDiscoveryRetryLifetime: TimeInterval = 10 * 60

    /// Posted on the main queue when the controller drops a held retry at its deadline.
    static let ownerDiscoveryRetryExpiredNotification = Notification.Name("HubController.ownerDiscoveryRetryExpired")

    /// Whether a failed car discovery can be retried now with the sign-in held in memory.
    /// An expired grant is dropped here too.
    @MainActor var canRetryOwnerDiscovery: Bool {
        guard let retry = ownerDiscoveryRetry else { return false }
        guard ownerDiscoveryRetryClock() < retry.deadline else {
            supersedeOwnerDiscoveryRetry()
            return false
        }
        return true
    }

    /// Ends whatever grant is held for a retry and moves the sign-in generation on, so a
    /// late callback of an earlier run can no longer store one.
    @MainActor func supersedeOwnerDiscoveryRetry() {
        ownerSignInGeneration &+= 1
        ownerDiscoveryRetry = nil
    }

    /// The controller's own expiry: the grant is dropped at its deadline whatever any window
    /// is doing, then windows are told so they can update.
    @MainActor func scheduleOwnerDiscoveryRetryExpiry(generation: UInt64, deadline: Date) {
        let delay = max(0, deadline.timeIntervalSince(ownerDiscoveryRetryClock()))
        ownerDiscoveryRetryScheduler(delay) { [weak self] in
            guard let self, let retry = self.ownerDiscoveryRetry,
                  retry.generation == generation, retry.deadline == deadline else { return }
            guard self.ownerDiscoveryRetryClock() >= deadline else {
                self.scheduleOwnerDiscoveryRetryExpiry(generation: generation, deadline: deadline)
                return
            }
            self.supersedeOwnerDiscoveryRetry()
            HubAppLog.shared.record("setup.resume_expired", category: "account", fields: ["provider": "legacy"])
            NotificationCenter.default.post(name: Self.ownerDiscoveryRetryExpiredNotification, object: self)
        }
    }

    /// When the held retry stops being offered, if one is held.
    @MainActor var ownerDiscoveryRetryDeadline: Date? { ownerDiscoveryRetry?.deadline }

    /// Re-sends the held grant so the service resumes the stored sign-in and lists the cars
    /// again (`"signIn": "resumed"`): no new Tesla page opens. Past its 10 minutes, or with
    /// nothing held (after an app restart), it asks for a new sign-in.
    @MainActor func retryOwnerDiscovery(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard canRetryOwnerDiscovery, let retry = ownerDiscoveryRetry else {
            HubAppLog.shared.record("setup.resume_expired", category: "account", level: "WARN",
                                    fields: ["provider": "legacy"])
            completion(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.signIn.discovery.expired",
                fallback: "This sign-in can no longer be resumed. Sign in with Tesla again."))))
            return
        }
        guard let op = admit(.account, phase: "validate", completion: completion) else { return }
        performOwnerSignIn(op, grant: retry.grant, vehicleID: retry.vehicleID, resuming: retry) {
            Self.finishOwnerSignIn(op, $0, completion: completion)
        }
    }

    /// Drops the grant held for a retry (the owner cancelled or left onboarding); a retry
    /// still running can no longer store it again.
    @MainActor func discardOwnerDiscoveryRetry() {
        supersedeOwnerDiscoveryRetry()
    }

    static func windowStatusArguments(configPath: URL) -> [String] {
        ["--config", configPath.path, "window", "status"]
    }

    /// Whether `window status` reports an Open collection window.
    static func collectionWindowIsOpen(_ output: String) -> Bool {
        output.split(whereSeparator: { $0.isNewline }).contains { line in
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                return false
            }
            return root["phase"] as? String == "open"
        }
    }

    /// Whether `window status` reports the service waiting for its credential recovery
    /// (`credentialRecoveryPending`): it then answers only status, close and
    /// restore-recovery-credentials, so sign-in cannot start.
    static func credentialRecoveryIsPending(_ output: String) -> Bool {
        output.split(whereSeparator: { $0.isNewline }).contains { line in
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                return false
            }
            return (root["credentialRecoveryPending"] ?? root["credential_recovery_pending"]) as? Bool == true
        }
    }

    /// The sign-in input `setup` accepts: exactly the code, its PKCE verifier and the
    /// redirect URI. No token, source key or other credential is ever part of it.
    static func setupInvocation(configPath: URL,
                                grant: TeslaAuthCodeGrant,
                                vehicleID: Int64?) throws -> HubSetupInvocation {
        guard !grant.code.isEmpty, !grant.codeVerifier.isEmpty, !grant.redirectURI.isEmpty else {
            throw HubActionError.commandFailed(TeslaAuthError.invalidCallback.localizedDescription)
        }
        let payload = try JSONSerialization.data(withJSONObject: [
            "code": grant.code,
            "codeVerifier": grant.codeVerifier,
            "redirectUri": grant.redirectURI
        ], options: [.sortedKeys])
        guard let input = String(data: payload, encoding: .utf8) else {
            throw HubActionError.commandFailed(HubL10n.text("hub.HubController.2341.768", fallback: "Could not encode Tesla login credentials."))
        }
        var arguments = ["--config", configPath.path, "setup"]
        if let vehicleID {
            guard vehicleID > 0 else {
                throw HubActionError.commandFailed(HubL10n.text("hub.HubController.2346.772", fallback: "Tesla vehicle ID must be positive."))
            }
            arguments += ["--vehicle-id", String(vehicleID)]
        } else {
            arguments.append("--all-vehicles")
        }
        return HubSetupInvocation(arguments: arguments, standardInput: input)
    }

    /// The service's stable refusal codes for sign-in, in plain words. Anything else is
    /// reported as the command reported it. After `setup` has run, a missing answer (the CLI's
    /// `control_channel_failed` or the command's own timeout) is not a refusal: the service may
    /// still store the pair, so it is reported as unconfirmed.
    static func signInError(_ error: Error, afterSetup: Bool = false) -> Error {
        if afterSetup {
            // The executor can wrap a timeout as `commandNotQuiescent(commandTimedOut, ...)`: the
            // underlying error decides, and a child that may still run stays tracked.
            let underlying = HubActionError.settingQuiescenceAside(error)
            var noAnswer = false
            if case HubActionError.commandTimedOut = underlying { noAnswer = true }
            if underlying.localizedDescription.contains("control_channel_failed") { noAnswer = true }
            if noAnswer { return HubActionError.keepingQuiescence(of: error, in: HubOwnerSignInUnconfirmed()) }
        }
        let text = error.localizedDescription
        for code in ["sign_in_unavailable", "window_closed", "credential_recovery_pending",
                     "service_unauthenticated", "control_channel_busy", "service_not_running"]
            where text.contains(code) {
            return signInRefusal(code: code)
        }
        return error
    }

    static func signInRefusal(code: String) -> Error {
        HubSignInRefusal(code: code, message: signInRefusalText(code: code))
    }

    static func signInRefusalText(code: String) -> String {
        switch code {
        case "sign_in_unavailable":
            return HubL10n.text(
                "hub.OnboardingWindowController.790.1972",
                fallback: "Sign-in is not available yet: this Hub has no Owner API sign-in values. Nothing was changed.")
        case "window_closed":
            return HubL10n.text(
                "hub.HubController.1591.587",
                fallback: "Sign-in needs an open collection window. Open a window, then sign in again.")
        case "window_faulted":
            return HubL10n.text(
                "hub.signIn.windowFaulted",
                fallback: "Hub's collection window needs a new trust document before it can open, so Tesla sign-in is not available. Nothing was changed.")
        case "window_status_invalid":
            return HubL10n.text(
                "hub.signIn.windowStatusInvalid",
                fallback: "Hub's answer about its collection window could not be read, so Tesla sign-in is not available. Nothing was changed; try again in a moment.")
        case "credential_recovery_pending":
            return HubL10n.text("hub.signIn.recoveryPending", fallback: "Hub is waiting for its credential recovery: this Hub's data was restored without its keys. "
                + "Run restore-recovery-credentials, then sign in. Nothing was changed.")
        case "service_unauthenticated":
            return HubL10n.text("hub.signIn.serviceUnauthenticated", fallback: "The process answering on the Hub's control channel is not this Hub, so nothing was sent. "
                + "Restart Hub, then sign in again.")
        case "control_channel_busy":
            return HubL10n.text("hub.signIn.busy", fallback: "Hub is busy with other requests. Nothing was changed; sign in again in a moment.")
        default:
            return HubL10n.text(
                "hub.ImportSheetController.73.1699",
                fallback: "Hub is not running. Start Hub, open a collection window, then sign in.")
        }
    }
}
