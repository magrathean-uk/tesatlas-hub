// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// MARK: - Fleet onboarding (M09-T12)

extension HubController {
    var fleetApplicationURL: URL {
        configPath.deletingLastPathComponent().appendingPathComponent("fleet-application.json")
    }

    /// The owner's application details saved by an earlier Fleet step, if any.
    var savedFleetApplication: HubFleetApplication? {
        guard let data = HubAppLog.regularFileData(of: fleetApplicationURL, maximumBytes: 8_192),
              let record = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        return HubFleetApplication(record: record)
    }

    /// Keeps the application details (never the client secret) owner-only beside the configuration.
    func saveFleetApplication(_ application: HubFleetApplication) throws {
        let data = try JSONSerialization.data(withJSONObject: application.record, options: [.sortedKeys])
        try Self.writeDurablePrivateFile(data, to: fleetApplicationURL)
    }

    /// Whether this Hub's configuration names the Fleet provider.
    var hubConfiguredForFleet: Bool { configuredCollectorProvider() == "fleet" }

    var fleetConsentURL: URL {
        configPath.deletingLastPathComponent().appendingPathComponent("fleet-consent.json")
    }

    /// The owner's accepted consent page, if one was recorded.
    var fleetConsentRecord: HubFleetConsentRecord? {
        guard let data = HubAppLog.regularFileData(of: fleetConsentURL, maximumBytes: 8_192),
              let record = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        return HubFleetConsentRecord(record: record)
    }

    /// Records that the owner accepted the consent page with these figures. No secret is part of it.
    func recordFleetConsent(_ figures: HubFleetConsentFigures, at date: Date = Date()) throws {
        let record = HubFleetConsentRecord(acceptedAt: date, figures: figures)
        let data = try JSONSerialization.data(withJSONObject: record.record, options: [.sortedKeys])
        try Self.writeDurablePrivateFile(data, to: fleetConsentURL)
        HubAppLog.shared.record("fleet_setup.consent_recorded", category: "account")
    }

    /// Whether the owner's consent is on record for the figures the service last stated
    /// (`lastFleetFigures`): what the pages use to choose a step. A Fleet configuration, the
    /// provider's name or a positive interval is never that evidence; figures that differ from
    /// the accepted ones need consent again. `begin`, the redeem, `discover`, `activate` and the
    /// preparation ask the service again (`confirmFleetConsent`) before they act.
    @MainActor var fleetConsentInEffect: Bool {
        guard case let .figures(figures)? = lastFleetFigures else { return false }
        return Self.fleetConsent(fleetConsentRecord, covers: figures)
    }

    /// A record matches only an equal answer: every figure as accepted (R2).
    static func fleetConsent(_ record: HubFleetConsentRecord?, covers figures: HubFleetConsentFigures) -> Bool {
        guard let record else { return false }
        return figures.isCovered(by: record.figures)
    }

    /// The refusal of a billed step (or of `activate`) without the owner's consent on record.
    static var fleetConsentRequired: Error {
        HubFleetRefusalPassthrough(message: HubL10n.text("hub.fleetSetup.consentRequired",
            fallback: "Accept the cost of polling on the consent page first. Nothing was sent to Tesla."))
    }

    var fleetFiguresArguments: [String] { ["--config", configPath.path, "setup-fleet", "figures"] }

    /// Asks the service which Fleet figures are in effect (`setup-fleet figures`, interface
    /// section 12): read-only, nothing is sent. The completion runs on the main queue.
    @MainActor func readFleetFigures(completion: @escaping @MainActor @Sendable (HubFleetConsentReading) -> Void) {
        guard !previewMode else {
            DispatchQueue.main.async { completion(.failed(message: HubActionError.preview.localizedDescription)) }
            return
        }
        commandRunner.run(arguments: fleetFiguresArguments) { [self] result in
            let reading = HubFleetConsentFigures.reading(result: result)
            DispatchQueue.main.async { [self] in
                noteFleetFigures(reading)
                completion(reading)
            }
        }
    }

    @MainActor func noteFleetFigures(_ reading: HubFleetConsentReading) {
        lastFleetFigures = reading
        switch reading {
        case .figures: HubAppLog.shared.record("fleet_setup.figures_read", category: "account")
        case .unreadable, .failed:
            HubAppLog.shared.record("fleet_setup.figures_unavailable", category: "account", level: "ERROR")
        }
    }

    /// Asks the service for the figures in effect and answers whether the consent record
    /// matches them. The completion runs on the main queue.
    @MainActor func confirmFleetConsent(completion: @escaping @MainActor @Sendable (Bool) -> Void) {
        readFleetFigures { [self] reading in
            guard case let .figures(figures) = reading else { completion(false); return }
            completion(Self.fleetConsent(fleetConsentRecord, covers: figures))
        }
    }

    /// Reads, without changing anything, which Fleet set-up state the Hub is in (`preflight`).
    /// The completion runs on the main queue.
    @MainActor func readFleetSetupState(completion: @escaping @MainActor @Sendable (Result<HubFleetSetupState, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        let configuredFleet = hubConfiguredForFleet
        commandRunner.run(arguments: ["--config", configPath.path, "preflight"]) { result in
            let state: Result<HubFleetSetupState, Error>
            switch result {
            case let .success(output):
                if let parsed = HubFleetSetupState.parse(output, configuredFleet: configuredFleet) {
                    state = .success(parsed)
                } else {
                    state = .failure(HubFleetRefusalPassthrough(message: HubL10n.text("hub.fleetSetup.stateUnreadable",
                        fallback: "Hub's answer about its set-up could not be read. Try again in a moment.")))
                }
            case let .failure(error):
                state = .failure(HubFleetRefusal.from(error))
            }
            DispatchQueue.main.async { completion(state) }
        }
    }

    /// Makes this Hub a Fleet Hub that cannot start collecting without the owner's consent
    /// (section 10, steps 1 and 2), on the details step and on every entry to the Fleet route or
    /// return in a waiting state. Unless the consent record matches the figures in effect, the
    /// configuration names the Fleet provider with `interval_seconds = 0`, also for an installed
    /// service and for a configuration that is already Fleet: an installed Hub is paused,
    /// reconfigured and started again, and a failure runs the typed recovery. Only a Fleet Hub
    /// with consent on record (a new sign-in after a sign-out) keeps its interval and is not
    /// paused; so is a Fleet Hub whose interval is already 0. When nothing changes, an installed
    /// service that is not loaded is reported as `serviceStopped`.
    @MainActor func prepareFleetHub(completion: @escaping @MainActor @Sendable (Result<HubFleetPreparation, Error>) -> Void) {
        let deliver: @Sendable (Result<HubFleetPreparation, Error>) -> Void = { result in
            onMainThread { completion(result) }
        }
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        guard let op = admit(.account, phase: "fleet-prepare", completion: deliver) else { return }
        let originalConfig: String?
        do { originalConfig = try readConfigIfPresent() } catch { op.finish(.failure(error), completion: deliver); return }
        let alreadyFleet = originalConfig.flatMap(HubConfigEditor.collectorProvider(in:)) == "fleet"
        guard alreadyFleet else {
            // Another provider or no configuration: the service states no Fleet figure, nothing is
            // consented, and the configuration becomes Fleet with interval 0.
            lastFleetFigures = nil
            prepareFleetHub(op, originalConfig: originalConfig, alreadyFleet: false, consented: false, deliver: deliver)
            return
        }
        // The consent record is compared with the service's own statement of the figures (R2).
        op.phase("figures")
        op.run(fleetFiguresArguments) { [self] figuresResult in
            let reading = HubFleetConsentFigures.reading(result: figuresResult)
            DispatchQueue.main.async { [self] in
                noteFleetFigures(reading)
                var consented = false
                if case let .figures(figures) = reading { consented = Self.fleetConsent(fleetConsentRecord, covers: figures) }
                prepareFleetHub(op, originalConfig: originalConfig, alreadyFleet: true, consented: consented, deliver: deliver)
            }
        }
    }

    @MainActor func prepareFleetHub(_ op: HubLifecycleOperation, originalConfig: String?, alreadyFleet: Bool,
                                 consented: Bool, deliver: @escaping @MainActor @Sendable (Result<HubFleetPreparation, Error>) -> Void) {
        let installed = isServiceInstalled
        let keepsInterval = alreadyFleet && consented
        let interval: Int? = keepsInterval ? nil : 0
        let unchanged = alreadyFleet
            && (keepsInterval || originalConfig.flatMap(HubConfigEditor.collectorIntervalSeconds(in:)) == 0)
        HubAppLog.shared.record("fleet_setup.prepare_requested", category: "account", fields: [
            "service_installed": installed ? "true" : "false",
            "already_fleet": alreadyFleet ? "true" : "false",
            "consent_in_effect": consented ? "true" : "false"
        ])
        let finish: @Sendable (Result<HubFleetPreparation, Error>) -> Void = { [self] result in
            DispatchQueue.main.async { [self] in
                switch result {
                case let .success(preparation):
                    HubAppLog.shared.record("fleet_setup.prepared", category: "account", fields: [
                        "service_stopped": preparation == .serviceStopped ? "true" : "false"
                    ])
                    refresh { _ in op.finish(.success(preparation), completion: deliver) }
                case let .failure(error):
                    HubAppLog.shared.record("fleet_setup.prepare_failed", category: "account", level: "ERROR",
                                            fields: ["error_code": HubAppLog.errorCode(error)])
                    op.finish(.failure(error), completion: deliver)
                }
            }
        }
        // The typed recovery reports through a Void result; it always ends in its failure.
        let failed: @Sendable (Result<Void, Error>) -> Void = { finish($0.map { .ready }) }
        guard installed else {
            do {
                op.phase("configuration")
                try ensureConfig(provider: "fleet", collectorIntervalSeconds: interval)
            } catch { finish(.failure(error)); return }
            op.phase("start")
            op.service(["service", "start"]) { finish($0.map { _ in .ready }) }
            return
        }
        guard !unchanged else {
            op.phase("service-state")
            op.loadedState { state in
                if case .unloaded = state { finish(.success(.serviceStopped)) } else { finish(.success(.ready)) }
            }
            return
        }
        // R1: a failed preparation runs the typed recovery (which starts the Hub again) only when
        // the configuration then on disk cannot poll without the owner's consent: a matching
        // consent record, or a Fleet configuration with `interval_seconds = 0` (another provider
        // is restarted as before). Otherwise the restart owed by the pause is dropped and the Hub
        // is left stopped, with the service's or the system's own text and a way to try again.
        let recoverOrStayStopped: @Sendable (Error) -> Void = { [self] error in
            if consented || fleetConfigurationOnDiskCannotPoll() {
                recoverThenFail(op, error, finish: failed)
                return
            }
            op.releaseRestartRecord()
            HubAppLog.shared.record("fleet_setup.prepare_left_stopped", category: "account", level: "ERROR",
                                    fields: ["error_code": HubAppLog.errorCode(error)])
            finish(.failure(HubFleetPreparationLeftStopped(underlying: error)))
        }
        op.phase("pause")
        op.service(["service", "pause"]) { [self] pauseResult in
            if case let .failure(error) = pauseResult {
                recoverOrStayStopped(error)
                return
            }
            do {
                op.phase("configuration")
                try ensureConfig(provider: "fleet", collectorIntervalSeconds: interval)
            } catch {
                do {
                    try restoreConfig(originalConfig)
                    recoverOrStayStopped(error)
                } catch let recoveryError {
                    recoverOrStayStopped(HubActionError.commandFailed(HubL10n.format(
                        "hub.HubController.1966.689",
                        fallback: "Fleet setup failed: %1$@ Hub configuration recovery also failed: %2$@",
                        arguments: [error.localizedDescription, recoveryError.localizedDescription])))
                }
                return
            }
            op.phase("start")
            op.service(["service", "start"]) { startResult in
                switch startResult {
                case .success: finish(.success(.ready))
                case let .failure(error): recoverOrStayStopped(error)
                }
            }
        }
    }

    /// Whether the configuration now on disk cannot poll the Fleet API: no configuration,
    /// another provider, or a Fleet configuration whose `interval_seconds` is exactly 0. A
    /// configuration that cannot be read, or a Fleet one without a readable 0, can.
    func fleetConfigurationOnDiskCannotPoll() -> Bool {
        let content: String?
        do { content = try readConfigIfPresent() } catch { return false }
        guard let content else { return true }
        guard HubConfigEditor.collectorProvider(in: content) == "fleet" else { return true }
        return HubConfigEditor.collectorIntervalSeconds(in: content) == 0
    }

    /// Saves the Hub's public key where the owner chose (`setup-fleet public-key --output`).
    /// Nothing is sent to Tesla. The completion runs on the main queue.
    @MainActor func saveFleetPublicKey(to destination: URL,
                            completion: @escaping @MainActor @Sendable (Result<HubFleetPublicKey, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        guard destination.isFileURL else {
            deliver(.failure(HubFleetRefusal.refusal(code: "fleet_public_key_unwritable", serviceMessage: "")))
            return
        }
        guard let op = admit(.account, phase: "fleet-public-key", completion: deliver) else { return }
        op.run(["--config", configPath.path, "setup-fleet", "public-key", "--output", destination.path]) { result in
            let saved: Result<HubFleetPublicKey, Error> = result.mapError(HubFleetRefusal.from).flatMap { output in
                guard let root = HubFleetJSON.object(in: output), root["status"] as? String == "public_key_saved",
                      let path = root["path"] as? String, let publishAt = root["publishAt"] as? String else {
                    return .failure(HubFleetRefusal.refusal(code: "fleet_report_invalid", serviceMessage: ""))
                }
                return .success(HubFleetPublicKey(path: path, publishAt: publishAt))
            }
            Self.recordFleetStep("public_key", saved)
            op.finish(saved, completion: deliver)
        }
    }

    /// Registers the owner's domain with Tesla (`setup-fleet register`). The client secret goes
    /// only to the command's standard input and is wiped after it. The completion runs on the main queue.
    @MainActor func registerFleetDomain(_ application: HubFleetApplication, clientSecret: HubFleetSecret,
                             completion: @escaping @MainActor @Sendable (Result<HubFleetApplication, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        // The registration owns the secret for its call: copied into the stdin buffer, then wiped.
        defer { clientSecret.wipe() }
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        let input: HubSensitiveInput
        do { input = try Self.fleetRegisterInput(application, clientSecret: clientSecret) }
        catch { deliver(.failure(error)); return }
        guard let op = admit(.account, phase: "fleet-register", completion: deliver) else { input.wipe(); return }
        op.run(["--config", configPath.path, "setup-fleet", "register"], sensitiveInput: input) { [self] result in
            input.wipe()
            let registered: Result<HubFleetApplication, Error> = result.mapError(HubFleetRefusal.from).flatMap { output in
                guard let root = HubFleetJSON.object(in: output), root["status"] as? String == "partner_registered",
                      root["registration"] as? String == "registered",
                      (root["domain"] as? String)?.lowercased() == application.domain else {
                    return .failure(HubFleetRefusal.refusal(code: "fleet_report_invalid", serviceMessage: ""))
                }
                var done = application
                done.registered = true
                return .success(done)
            }
            if case let .success(done) = registered { try? saveFleetApplication(done) }
            Self.recordFleetStep("register", registered)
            op.finish(registered, completion: deliver)
        }
    }

    /// Begins a Fleet sign-in (`setup-fleet begin`): the authorise address and the binding of
    /// this attempt. Nothing is sent to Tesla. The completion runs on the main queue.
    @MainActor func beginFleetSignIn(_ application: HubFleetApplication,
                          completion: @escaping @MainActor @Sendable (Result<HubFleetSignInAttempt, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        let input: String
        do { input = try Self.fleetBeginInput(application) } catch { deliver(.failure(error)); return }
        confirmFleetConsent { [self] consented in
            guard consented else { deliver(.failure(Self.fleetConsentRequired)); return }
            runFleetBegin(application, input: input, deliver: deliver)
        }
    }

    func runFleetBegin(_ application: HubFleetApplication, input: String,
                               deliver: @escaping @Sendable (Result<HubFleetSignInAttempt, Error>) -> Void) {
        guard let op = admit(.account, phase: "fleet-begin", completion: deliver) else { return }
        op.run(["--config", configPath.path, "setup-fleet", "begin"], stdin: input) { result in
            let attempt: Result<HubFleetSignInAttempt, Error> = result.mapError(HubFleetRefusal.from).flatMap { output in
                guard let root = HubFleetJSON.object(in: output), root["status"] as? String == "sign_in_begun",
                      root["slot"] as? String == "fleet_api",
                      let address = (root["authorizeUrl"] as? String).flatMap(URL.init(string:)),
                      let binding = root["binding"] as? String, UUID(uuidString: binding) != nil,
                      let expiresAt = HubFleetJSON.integer(root["expiresAt"]),
                      let flow = try? FleetOAuthFlow(authorizationURL: address,
                                                     redirectURI: application.redirectURI,
                                                     clientID: application.clientID) else {
                    return .failure(HubFleetRefusal.refusal(code: "fleet_report_invalid", serviceMessage: ""))
                }
                return .success(HubFleetSignInAttempt(application: application, flow: flow, binding: binding,
                                                      expiresAt: Date(timeIntervalSince1970: TimeInterval(expiresAt))))
            }
            Self.recordFleetStep("begin", attempt)
            op.finish(attempt, completion: deliver)
        }
    }

    /// Redeems the code of a begun Fleet sign-in (`setup-fleet --all-vehicles`, seven keys with the
    /// binding and the state). The redeem lists the cars, a request Tesla bills: it runs only with the owner's
    /// consent on record. The client secret goes only to standard input and is wiped after it. Collection
    /// is not switched on here. The completion runs on the main queue.
    @MainActor func redeemFleetSignIn(_ attempt: HubFleetSignInAttempt, code: String, clientSecret: HubFleetSecret,
                           now: Date = Date(),
                           completion: @escaping @MainActor @Sendable (Result<HubFleetSignInOutcome, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        // The sign-in attempt's secret ends here: copied into the stdin buffer, then wiped.
        defer { clientSecret.wipe() }
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        guard now < attempt.expiresAt else {
            deliver(.failure(HubFleetRefusal.refusal(code: "sign_in_expired", serviceMessage: "")))
            return
        }
        // The secret is copied into the wiped standard input now (and wiped by the `defer`);
        // the input is wiped too when the service's figures show no matching consent.
        let input: HubSensitiveInput
        do { input = try Self.fleetRedeemInput(attempt, code: code, clientSecret: clientSecret) }
        catch { deliver(.failure(error)); return }
        confirmFleetConsent { [self] consented in
            guard consented else { input.wipe(); deliver(.failure(Self.fleetConsentRequired)); return }
            runFleetRedeem(input, deliver: deliver)
        }
    }

    func runFleetRedeem(_ input: HubSensitiveInput,
                                deliver: @escaping @Sendable (Result<HubFleetSignInOutcome, Error>) -> Void) {
        guard let op = admit(.account, phase: "fleet-redeem", completion: deliver) else { input.wipe(); return }
        op.run(["--config", configPath.path, "setup-fleet", "--all-vehicles"], sensitiveInput: input) { [self] result in
            input.wipe()
            let outcome: Result<HubFleetSignInOutcome, Error> = result.mapError(HubFleetRefusal.from).flatMap { output in
                guard let root = HubFleetJSON.object(in: output), root["status"] as? String == "signed_in",
                      root["slot"] as? String == "fleet_api" else {
                    return .failure(HubFleetRefusal.refusal(code: "fleet_report_invalid", serviceMessage: ""))
                }
                switch root["vehicleDiscovery"] as? String {
                case "configured"? where (HubFleetJSON.integer(root["vehiclesConfigured"]) ?? -1) >= 0:
                    return .success(.vehiclesConfigured(HubFleetJSON.integer(root["vehiclesConfigured"]) ?? 0))
                case "failed"?:
                    let code = root["discoveryCode"] as? String ?? "discovery_failed"
                    let message = HubFleetRefusal.message(code: code) ?? (root["discoveryMessage"] as? String ?? code)
                    return .success(.discoveryFailed(code: code, message: message))
                default:
                    return .failure(HubFleetRefusal.refusal(code: "fleet_report_invalid", serviceMessage: ""))
                }
            }
            DispatchQueue.main.async { [self] in
                if case let .success(.vehiclesConfigured(count)) = outcome { lastVehiclesConfigured = count }
                Self.recordFleetStep("redeem", outcome)
                op.finish(outcome, completion: deliver)
            }
        }
    }

    /// Lists the cars again with the stored Fleet login (`setup-fleet discover --all-vehicles`):
    /// no new sign-in. The completion runs on the main queue.
    @MainActor func discoverFleetVehicles(completion: @escaping @MainActor @Sendable (Result<Int, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        confirmFleetConsent { [self] consented in
            guard consented else { deliver(.failure(Self.fleetConsentRequired)); return }
            runFleetDiscover(deliver: deliver)
        }
    }

    func runFleetDiscover(deliver: @escaping @Sendable (Result<Int, Error>) -> Void) {
        guard let op = admit(.account, phase: "fleet-discover", completion: deliver) else { return }
        op.run(["--config", configPath.path, "setup-fleet", "discover", "--all-vehicles"]) { [self] result in
            let found: Result<Int, Error> = result.mapError(HubFleetRefusal.from).flatMap { output in
                guard let root = HubFleetJSON.object(in: output), root["status"] as? String == "vehicles_configured",
                      let count = HubFleetJSON.integer(root["vehiclesConfigured"]), count >= 0 else {
                    return .failure(HubFleetRefusal.refusal(code: "fleet_report_invalid", serviceMessage: ""))
                }
                return .success(count)
            }
            DispatchQueue.main.async { [self] in
                if case let .success(count) = found { lastVehiclesConfigured = count }
                Self.recordFleetStep("discover", found)
                op.finish(found, completion: deliver)
            }
        }
    }

    /// Starts collection from the last page, after the owner has accepted the consent page
    /// (`setup-fleet activate`): the only step that sets a positive interval on a first set-up. The completion runs on the
    /// main queue with the interval the service reports.
    @MainActor func activateFleetCollection(completion: @escaping @MainActor @Sendable (Result<Int, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        confirmFleetConsent { [self] consented in
            guard consented else { deliver(.failure(Self.fleetConsentRequired)); return }
            runFleetActivate(deliver: deliver)
        }
    }

    func runFleetActivate(deliver: @escaping @Sendable (Result<Int, Error>) -> Void) {
        guard let op = admit(.account, phase: "fleet-activate", completion: deliver) else { return }
        op.run(["--config", configPath.path, "setup-fleet", "activate"]) { [self] result in
            let activated: Result<Int, Error> = result.mapError(HubFleetRefusal.from).flatMap { output in
                guard let root = HubFleetJSON.object(in: output), root["status"] as? String == "collection_activated",
                      let interval = HubFleetJSON.integer(root["collectionIntervalSeconds"]), interval > 0 else {
                    return .failure(HubFleetRefusal.refusal(code: "fleet_report_invalid", serviceMessage: ""))
                }
                return .success(interval)
            }
            Self.recordFleetStep("activate", activated)
            DispatchQueue.main.async { [self] in
                guard case .success = activated else { op.finish(activated, completion: deliver); return }
                refresh { _ in op.finish(activated, completion: deliver) }
            }
        }
    }

    // The stdin objects (interface section 11). `begin` carries no secret and is written by
    // JSONSerialization. Register and the redeem are written byte by byte as plain UTF-8 with no
    // escape at all, straight into the buffer that becomes the wiped standard input, so the
    // secret never passes through a Foundation string or JSON object. A value with a double
    // quote, a backslash or a control character is refused here, never sent.

    static func fleetBeginInput(_ application: HubFleetApplication) throws -> String {
        let data = try JSONSerialization.data(withJSONObject: [
            "clientId": application.clientID,
            "region": application.region.rawValue,
            "redirectUri": application.redirectURI
        ], options: [.sortedKeys])
        return String(decoding: data, as: UTF8.self)
    }

    static func fleetRegisterInput(_ application: HubFleetApplication,
                                   clientSecret: HubFleetSecret) throws -> HubSensitiveInput {
        guard clientSecret.isPassable else { throw unpassableSecret }
        return try fleetStdin([
            ("clientId", .text(application.clientID)),
            ("clientSecret", .secret(clientSecret)),
            ("domain", .text(application.domain)),
            ("region", .text(application.region.rawValue))
        ], refusal: "fleet_partner_settings_invalid")
    }

    static func fleetRedeemInput(_ attempt: HubFleetSignInAttempt, code: String,
                                 clientSecret: HubFleetSecret) throws -> HubSensitiveInput {
        guard clientSecret.isPassable else { throw unpassableSecret }
        guard HubFleetApplication.passable(code) else {
            throw HubFleetRefusal.refusal(code: "sign_in_material_invalid", serviceMessage: "")
        }
        return try fleetStdin([
            ("binding", .text(attempt.binding)),
            ("clientId", .text(attempt.application.clientID)),
            ("clientSecret", .secret(clientSecret)),
            ("code", .text(code)),
            ("redirectUri", .text(attempt.application.redirectURI)),
            ("region", .text(attempt.application.region.rawValue)),
            ("state", .text(attempt.flow.state))
        ], refusal: "sign_in_settings_invalid")
    }

    enum FleetStdinValue {
        case text(String)
        case secret(HubFleetSecret)
    }

    /// One flat JSON object of string values, written without any escape into one allocation of
    /// its exact size (no growth leaves a partial copy behind), then moved into the wiped input.
    static func fleetStdin(_ fields: [(String, FleetStdinValue)], refusal: String) throws -> HubSensitiveInput {
        var size = 2 + max(0, fields.count - 1)
        for (key, value) in fields {
            switch value {
            case let .text(text):
                guard HubFleetApplication.passable(text) else {
                    throw HubFleetRefusal.refusal(code: refusal, serviceMessage: "")
                }
                size += key.utf8.count + text.utf8.count + 5
            case let .secret(secret):
                size += key.utf8.count + secret.count + 5
            }
        }
        var data = Data(capacity: size)
        data.append(UInt8(ascii: "{"))
        for (index, (key, value)) in fields.enumerated() {
            if index > 0 { data.append(UInt8(ascii: ",")) }
            data.append(UInt8(ascii: "\""))
            data.append(contentsOf: Array(key.utf8))
            data.append(contentsOf: Array("\":\"".utf8))
            switch value {
            case let .text(text):
                data.append(contentsOf: Array(text.utf8))
            case let .secret(secret):
                secret.withBytes { bytes in
                    if let base = bytes.baseAddress, !bytes.isEmpty {
                        data.append(base.assumingMemoryBound(to: UInt8.self), count: bytes.count)
                    }
                }
            }
            data.append(UInt8(ascii: "\""))
        }
        data.append(UInt8(ascii: "}"))
        return HubSensitiveInput(&data)
    }

    static var unpassableSecret: Error {
        HubFleetRefusalPassthrough(message: HubL10n.text("hub.fleetSetup.secretUnpassable",
            fallback: "Enter the client secret of your Tesla developer application. A secret with a quote, a backslash or a control character cannot be used."))
    }

    static func mainQueue<Value: Sendable>(_ completion: @escaping @MainActor @Sendable (Result<Value, Error>) -> Void)
        -> @Sendable (Result<Value, Error>) -> Void {
        { result in
            onMainThread { completion(result) }
        }
    }

    /// Records a Fleet step by its outcome code only: never a secret, code, token, URL or VIN.
    static func recordFleetStep<Value>(_ step: String, _ result: Result<Value, Error>) {
        switch result {
        case .success:
            HubAppLog.shared.record("fleet_setup.\(step).completed", category: "account")
        case let .failure(error):
            let underlying = HubActionError.settingQuiescenceAside(error)
            let code = (underlying as? HubFleetRefusal)?.code ?? HubAppLog.errorCode(error)
            HubAppLog.shared.record("fleet_setup.\(step).failed", category: "account", level: "WARN",
                                    fields: ["error_code": code])
        }
    }
}
