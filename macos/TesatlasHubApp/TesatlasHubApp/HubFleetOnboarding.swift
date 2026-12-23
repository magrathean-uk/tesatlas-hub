// SPDX-License-Identifier: AGPL-3.0-only

import Darwin
import Foundation

// MARK: - Fleet onboarding (M09-T12)

/// The Fleet set-up state `preflight` names (M09-T19a interface, section 1). The app shows each
/// waiting state with its next step and continues from it after a quit.
enum HubFleetSetupState: Equatable {
    /// The Hub collects with the owner sign-in, or reports a set-up state that is not Fleet's.
    case notFleet
    /// A Fleet configuration that was never signed in (no set-up marker yet).
    case idle
    case awaitingSignIn
    case awaitingVehicles
    case awaitingActivation
    /// The full admission: a login, a car and a positive interval (no `state` key at all).
    case collecting
    /// A `state` this app does not know, or one that is not a string: shown as that, with the
    /// service's text, and no next step is chosen from it. Never read as "not Fleet" or as
    /// collecting.
    case unknown(state: String, serviceText: String)

    /// Reads one `preflight` answer. `configuredFleet` says whether the configuration names the
    /// Fleet provider (an `idle` answer carries no provider). Nil for an answer it cannot read.
    static func parse(_ output: String, configuredFleet: Bool) -> HubFleetSetupState? {
        guard let root = HubFleetJSON.object(in: output), root["status"] as? String == "ready" else { return nil }
        let fleet = (root["provider"] as? String).map { $0 == "fleet" } ?? configuredFleet
        guard let value = root["state"] else { return fleet ? .collecting : .notFleet }
        let serviceText = (root["message"] as? String) ?? Self.line(of: output)
        guard let state = value as? String else {
            return .unknown(state: String(describing: value is NSNull ? "null" : value), serviceText: serviceText)
        }
        switch state {
        case "idle": return fleet ? .idle : .notFleet
        case "awaiting_sign_in": return fleet ? .awaitingSignIn : .notFleet
        case "awaiting_vehicles": return fleet ? .awaitingVehicles : .notFleet
        case "awaiting_activation": return fleet ? .awaitingActivation : .notFleet
        default: return .unknown(state: state, serviceText: serviceText)
        }
    }

    /// The service's answer as one bounded line, for an unknown state that carries no message.
    private static func line(of output: String) -> String {
        let line = output.split(whereSeparator: \.isNewline).last.map(String.init) ?? ""
        return line.count > 400 ? String(line.prefix(400)) + "…" : line
    }
}

enum HubFleetJSON {
    /// The one JSON object a Hub command prints on success (the last line that is one).
    static func object(in output: String) -> [String: Any]? {
        for line in output.split(whereSeparator: \.isNewline).reversed() {
            if let object = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] {
                return object
            }
        }
        return nil
    }

    /// An integer field that is a JSON number, not a Boolean.
    static func integer(_ value: Any?) -> Int? {
        guard let number = value as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID() else { return nil }
        let double = number.doubleValue
        guard double.rounded() == double, abs(double) < 1e15 else { return nil }
        return number.intValue
    }
}

/// The region of the owner's Tesla developer application, as `setup-fleet` names it.
enum HubFleetRegion: String, CaseIterable, Equatable {
    case eu
    case na
    case cn
}

/// The owner's Tesla developer application. None of it is secret: it is kept beside the
/// configuration so a set-up can continue after a quit. The client secret is never part of it.
struct HubFleetApplication: Equatable {
    var clientID: String
    var region: HubFleetRegion
    var redirectURI: String
    var domain: String
    /// `setup-fleet register` succeeded for this client, region and domain.
    var registered = false

    /// Where the owner publishes the saved public key.
    var publicKeyAddress: String { "https://\(domain)/.well-known/appspecific/com.tesla.3p.public-key.pem" }

    /// The owner's typed details, checked before anything runs. Values are trimmed; the
    /// service checks them again.
    static func validated(clientID: String, region: HubFleetRegion, redirectURI: String,
                          domain: String) throws -> HubFleetApplication {
        let clientID = clientID.trimmingCharacters(in: .whitespacesAndNewlines)
        let redirectURI = redirectURI.trimmingCharacters(in: .whitespacesAndNewlines)
        let domain = domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard (1...256).contains(clientID.utf8.count),
              clientID.unicodeScalars.allSatisfy({ (0x21...0x7E).contains($0.value) && $0 != "\"" && $0 != "\\" }) else {
            throw HubActionError.commandFailed(HubL10n.text("hub.fleetSetup.invalidClientID",
                fallback: "Enter the client ID of your Tesla developer application."))
        }
        guard redirectURI.utf8.count <= 2_048,
              redirectURI.unicodeScalars.allSatisfy({ (0x21...0x7E).contains($0.value) && $0 != "\"" && $0 != "\\" }),
              let components = URLComponents(string: redirectURI),
              ["https", "http"].contains(components.scheme?.lowercased() ?? ""),
              !(components.host ?? "").isEmpty,
              components.user == nil, components.password == nil,
              components.query == nil, components.fragment == nil else {
            throw HubActionError.commandFailed(HubL10n.text("hub.fleetSetup.invalidRedirect",
                fallback: "Enter the redirect URI exactly as it is registered in your Tesla developer application, with no query or fragment."))
        }
        guard domain.range(of: #"^(?=.{1,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}$"#,
                           options: .regularExpression) != nil else {
            throw HubActionError.commandFailed(HubL10n.text("hub.fleetSetup.invalidDomain",
                fallback: "Enter the domain only, such as example.com, without https:// or a path."))
        }
        return HubFleetApplication(clientID: clientID, region: region, redirectURI: redirectURI, domain: domain)
    }

    /// A client secret or code Hub can pass on: JSON can carry a double quote, a backslash or a
    /// control character only escaped, and the service refuses such an input (interface section 11).
    static func passable(_ value: String) -> Bool {
        !value.isEmpty && value.utf8.count <= 2_048 && value.unicodeScalars.allSatisfy { scalar in
            scalar != "\"" && scalar != "\\" && !(0x00...0x1F).contains(scalar.value)
                && !(0x7F...0x9F).contains(scalar.value)
        }
    }

    var record: [String: Any] {
        ["clientId": clientID, "region": region.rawValue, "redirectUri": redirectURI,
         "domain": domain, "registered": registered]
    }

    init?(record: [String: Any]) {
        guard let clientID = record["clientId"] as? String,
              let region = (record["region"] as? String).flatMap(HubFleetRegion.init(rawValue:)),
              let redirectURI = record["redirectUri"] as? String,
              let domain = record["domain"] as? String,
              let checked = try? Self.validated(clientID: clientID, region: region,
                                                redirectURI: redirectURI, domain: domain) else { return nil }
        self = checked
        registered = record["registered"] as? Bool == true
    }

    init(clientID: String, region: HubFleetRegion, redirectURI: String, domain: String, registered: Bool = false) {
        self.clientID = clientID
        self.region = region
        self.redirectURI = redirectURI
        self.domain = domain
        self.registered = registered
    }

    /// The same application, as far as Tesla's registration is concerned.
    func sameRegistration(as other: HubFleetApplication) -> Bool {
        clientID == other.clientID && region == other.region && domain == other.domain
    }
}

/// The polling figures the consent page states and the owner accepts: the cadence, the price
/// and the monthly cap in effect for this Hub. Defaults mirror `src/runtime/config.rs` (the Fleet
/// poll intervals, the billed state check and list intervals, `FLEET_PRICING` and
/// `DEFAULT_FLEET_MONTHLY_CAP_CENTS`); the configuration's `[collector.fleet_polling]` overrides
/// them. The service will report these figures itself (needs-from-service.md).
/// The Fleet figures in effect as the service states them (`setup-fleet figures`, interface
/// section 12; M09-T12 R2). The app never reads them from the configuration file: the
/// consent page shows exactly this answer, and the consent record holds exactly it.
struct HubFleetConsentFigures: Equatable {
    /// `[collector] interval_seconds` in effect; 0 means collection is off.
    var collectionIntervalSeconds = 0
    var drivingSeconds = 30
    var chargingSeconds = 120
    var updatingSeconds = 300
    var onlineSeconds = 120
    var stateCheckSeconds = 600
    var inventorySeconds = 3_600
    /// Requests per US dollar for a vehicle data read.
    var dataRequestsPerDollar = 500
    /// Requests per US dollar for a vehicle list (state check, inventory); nil when Tesla does not bill it.
    var stateRequestsPerDollar: Int? = 500
    var monthlyCapCents = 1_000

    /// The example answer of section 12 (the service's defaults with collection off). The app
    /// takes no figure from it; the consent page uses it only to recognise the default set.
    static let serviceDefaults = HubFleetConsentFigures()

    private static let pollingKeys: [(String, any WritableKeyPath<HubFleetConsentFigures, Int> & Sendable)] = [
        ("driving", \.drivingSeconds), ("charging", \.chargingSeconds), ("updating", \.updatingSeconds),
        ("online", \.onlineSeconds), ("stateCheck", \.stateCheckSeconds), ("inventory", \.inventorySeconds)
    ]
    private static let topKeys: Set<String> = [
        "provider", "collectionIntervalSeconds", "pollingSeconds", "requestsPerDollar", "monthlyCapCents"
    ]

    /// The answer in the verb's own shape, as the consent record holds it.
    var answer: [String: Any] {
        var polling: [String: Any] = [:]
        for (key, path) in Self.pollingKeys { polling[key] = self[keyPath: path] }
        let state: Any = stateRequestsPerDollar.map { $0 as Any } ?? NSNull()
        return [
            "provider": "fleet",
            "collectionIntervalSeconds": collectionIntervalSeconds,
            "pollingSeconds": polling,
            "requestsPerDollar": ["data": dataRequestsPerDollar, "state": state] as [String: Any],
            "monthlyCapCents": monthlyCapCents
        ]
    }

    /// Whether a consent given to `accepted` covers these figures: every figure is equal. The
    /// collection interval is not compared: it is the switch the consent governs (0 before
    /// `setup-fleet activate`, positive after it), not a figure of the cost.
    func isCovered(by accepted: HubFleetConsentFigures) -> Bool {
        var mine = self
        mine.collectionIntervalSeconds = accepted.collectionIntervalSeconds
        return mine == accepted
    }

    /// Reads the verb's answer by name. A field the page has no line for, or a field that is
    /// missing or not a usable value, names that field: the page then states no figure and
    /// offers no acceptance.
    static func reading(answer root: [String: Any]) -> HubFleetConsentReading {
        func number(_ value: Any?, minimum: Int) -> Int? {
            guard let number = HubFleetJSON.integer(value), number >= minimum else { return nil }
            return number
        }
        if let extra = Set(root.keys).subtracting(topKeys).sorted().first { return .unreadable(field: extra) }
        guard root["provider"] as? String == "fleet" else { return .unreadable(field: "provider") }
        var figures = HubFleetConsentFigures()
        guard let interval = number(root["collectionIntervalSeconds"], minimum: 0) else {
            return .unreadable(field: "collectionIntervalSeconds")
        }
        figures.collectionIntervalSeconds = interval
        guard let polling = root["pollingSeconds"] as? [String: Any] else { return .unreadable(field: "pollingSeconds") }
        if let extra = Set(polling.keys).subtracting(pollingKeys.map(\.0)).sorted().first {
            return .unreadable(field: "pollingSeconds.\(extra)")
        }
        for (key, path) in pollingKeys {
            guard let seconds = number(polling[key], minimum: 1) else { return .unreadable(field: "pollingSeconds.\(key)") }
            figures[keyPath: path] = seconds
        }
        guard let prices = root["requestsPerDollar"] as? [String: Any] else { return .unreadable(field: "requestsPerDollar") }
        if let extra = Set(prices.keys).subtracting(["data", "state"]).sorted().first {
            return .unreadable(field: "requestsPerDollar.\(extra)")
        }
        guard let data = number(prices["data"], minimum: 1) else { return .unreadable(field: "requestsPerDollar.data") }
        figures.dataRequestsPerDollar = data
        switch prices["state"] {
        case is NSNull:
            figures.stateRequestsPerDollar = nil
        case let value?:
            guard let state = number(value, minimum: 1) else { return .unreadable(field: "requestsPerDollar.state") }
            figures.stateRequestsPerDollar = state
        case nil:
            return .unreadable(field: "requestsPerDollar.state")
        }
        guard let cap = number(root["monthlyCapCents"], minimum: 0) else { return .unreadable(field: "monthlyCapCents") }
        figures.monthlyCapCents = cap
        return .figures(figures)
    }

    /// The verb's result as the consent page shows it: the figures, a field it cannot show, or
    /// the failure with the service's or the system's own text.
    static func reading(result: Result<String, Error>) -> HubFleetConsentReading {
        switch result {
        case let .success(output):
            guard let root = HubFleetJSON.object(in: output) else {
                return .failed(message: HubL10n.text("hub.fleetSetup.figuresUnreadable",
                    fallback: "Hub's answer about its figures could not be read."))
            }
            return reading(answer: root)
        case let .failure(error):
            let underlying = HubActionError.settingQuiescenceAside(error)
            if let parsed = HubFleetRefusal.parse(underlying.localizedDescription) {
                return .failed(message: parsed.message)
            }
            return .failed(message: underlying.localizedDescription)
        }
    }
}

/// A failed Fleet preparation that left the Hub stopped (R1): the configuration on disk could
/// poll without the owner's consent, so nothing started it again. The text is the service's or
/// the system's own, followed by what the app did; the route offers to try the preparation again.
struct HubFleetPreparationLeftStopped: LocalizedError {
    let underlying: Error

    var errorDescription: String? {
        HubL10n.format("hub.fleetSetup.prepareLeftStopped",
            fallback: "%1$@ Hub is left stopped, so it does not poll Tesla before you accept the cost. Try the preparation again.",
            arguments: [underlying.localizedDescription])
    }
}

/// What the Fleet preparation found. `serviceStopped`: the installed service is not loaded; the
/// Fleet route starts it through the app's start action before it continues.
enum HubFleetPreparation: Equatable {
    case ready
    case serviceStopped
}

/// The owner's acceptance of the consent page: when, and exactly the answer of
/// `setup-fleet figures` the page showed. It holds no secret and is kept owner-only beside
/// the application record (`fleet-consent.json`).
struct HubFleetConsentRecord: Equatable {
    let acceptedAt: Date
    let figures: HubFleetConsentFigures

    var record: [String: Any] {
        ["acceptedAt": Int(acceptedAt.timeIntervalSince1970.rounded(.down)), "figures": figures.answer]
    }

    init(acceptedAt: Date, figures: HubFleetConsentFigures) {
        self.acceptedAt = Date(timeIntervalSince1970: acceptedAt.timeIntervalSince1970.rounded(.down))
        self.figures = figures
    }

    init?(record: [String: Any]) {
        guard Set(record.keys) == ["acceptedAt", "figures"],
              let seconds = HubFleetJSON.integer(record["acceptedAt"]), seconds > 0,
              let answer = record["figures"] as? [String: Any],
              case let .figures(figures) = HubFleetConsentFigures.reading(answer: answer) else {
            return nil
        }
        self.init(acceptedAt: Date(timeIntervalSince1970: TimeInterval(seconds)), figures: figures)
    }
}

enum HubFleetConsentReading: Equatable {
    case figures(HubFleetConsentFigures)
    /// The answer names a field the page has no line for, or lacks a usable one: no figure is
    /// stated and nothing can be accepted.
    case unreadable(field: String)
    /// `setup-fleet figures` failed: its text is shown and nothing can be accepted.
    case failed(message: String)
}

/// The client secret of one attempted Fleet operation, held only in memory this object owns and
/// wipes (M09-T12 B1): never in a control, a file, a log, a preference or the pasteboard. A
/// registration owns one for its call; a sign-in attempt owns one from `begin` to the end of its
/// redeem, and every path that ends the attempt wipes it. `deinit` wipes it too.
final class HubFleetSecret {
    private let storage: UnsafeMutableRawPointer
    let count: Int
    private let lock = NSLock()
    private var wiped = false

    init(_ text: String) {
        var text = text
        count = text.utf8.count
        storage = .allocate(byteCount: max(1, count), alignment: 1)
        text.withUTF8 { bytes in
            if let base = bytes.baseAddress, count > 0 { storage.copyMemory(from: base, byteCount: count) }
        }
    }

    var isWiped: Bool { lock.lock(); defer { lock.unlock() }; return wiped }

    /// The secret can travel unescaped (interface section 11): no double quote, backslash or
    /// control character (U+0000 to U+001F, U+007F to U+009F), at most 2,048 bytes.
    var isPassable: Bool {
        withBytes { bytes in
            guard !bytes.isEmpty, bytes.count <= 2_048 else { return false }
            var previous: UInt8 = 0
            for byte in bytes {
                if byte == 0x22 || byte == 0x5C || byte < 0x20 || byte == 0x7F { return false }
                if previous == 0xC2, (0x80...0x9F).contains(byte) { return false }
                previous = byte
            }
            return true
        }
    }

    func withBytes<T>(_ body: (UnsafeRawBufferPointer) throws -> T) rethrows -> T {
        lock.lock(); defer { lock.unlock() }
        return try body(UnsafeRawBufferPointer(start: wiped ? nil : storage, count: wiped ? 0 : count))
    }

    func wipe() {
        lock.lock(); defer { lock.unlock() }
        guard !wiped else { return }
        _ = memset_s(storage, max(1, count), 0, max(1, count))
        wiped = true
    }

    deinit { wipe(); storage.deallocate() }
}

/// `setup-fleet public-key --output` saved the Hub's public key.
struct HubFleetPublicKey: Equatable {
    let path: String
    let publishAt: String
}

/// One begun Fleet sign-in: the authorise address and the binding the redeem must name.
struct HubFleetSignInAttempt: Equatable {
    let application: HubFleetApplication
    let flow: FleetOAuthFlow
    let binding: String
    let expiresAt: Date
}

/// What the redeem reports once the Fleet login is stored.
enum HubFleetSignInOutcome: Equatable {
    case vehiclesConfigured(Int)
    /// Signed in, no car configured: `setup-fleet discover` follows, not a new sign-in.
    case discoveryFailed(code: String, message: String)
}

/// A refused `setup-fleet` verb, by the service's stable code. A code the app knows has its own
/// line; any other code is shown with the service's own message.
struct HubFleetRefusal: LocalizedError, Equatable {
    let code: String
    let message: String
    var errorDescription: String? { message }

    /// The answer was lost or not confirmed: the app reads `preflight` before the next step.
    var outcomeUnknown: Bool { Self.unknownOutcomeCodes.contains(code) }

    static let unknownOutcomeCodes: Set<String> = [
        "control_channel_failed", "sign_in_stored_unconfirmed", "fleet_report_invalid", "command_timed_out"
    ]

    /// The `<code>: <message>` line of a refusal, if the text holds one.
    static func parse(_ text: String) -> (code: String, message: String)? {
        for line in text.split(whereSeparator: \.isNewline) {
            let line = String(line).trimmingCharacters(in: .whitespaces)
            guard let colon = line.range(of: ": ") else { continue }
            let code = String(line[..<colon.lowerBound])
            guard code.range(of: #"^[a-z][a-z0-9_]*$"#, options: .regularExpression) != nil else { continue }
            let message = String(line[colon.upperBound...]).trimmingCharacters(in: .whitespaces)
            return (code, message.isEmpty ? code : message)
        }
        return nil
    }

    /// A command failure as the Fleet page shows it. A child that may still run stays tracked.
    static func from(_ error: Error) -> Error {
        let underlying = HubActionError.settingQuiescenceAside(error)
        if underlying is HubFleetRefusal || underlying is HubFleetRefusalPassthrough { return error }
        if case HubActionError.lifecycleRefused = underlying { return error }
        if case HubActionError.preview = underlying { return error }
        if case HubActionError.commandTimedOut = underlying {
            return HubActionError.keepingQuiescence(of: error, in: refusal(code: "command_timed_out", serviceMessage: ""))
        }
        guard let parsed = parse(underlying.localizedDescription) else { return error }
        return HubActionError.keepingQuiescence(of: error, in: refusal(code: parsed.code, serviceMessage: parsed.message))
    }

    static func refusal(code: String, serviceMessage: String) -> HubFleetRefusal {
        HubFleetRefusal(code: code, message: message(code: code) ?? serviceMessage)
    }

    /// The five `fleet_partner_response_*` codes the contract names (interface section 11).
    /// Any other code with that prefix is unknown and keeps the service's message.
    static let partnerResponseCodes: Set<String> = [
        "fleet_partner_response_1xx", "fleet_partner_response_2xx", "fleet_partner_response_3xx",
        "fleet_partner_response_4xx", "fleet_partner_response_5xx"
    ]

    /// The app's line for a code it knows; nil for any other code.
    static func message(code: String) -> String? {
        if partnerResponseCodes.contains(code) {
            return HubL10n.text("hub.fleetSetup.refusal.partnerResponse",
                fallback: "Tesla's answer to the registration was not understood. Try again later.")
        }
        switch code {
        case "service_not_running":
            return HubL10n.text("hub.fleetSetup.refusal.serviceNotRunning", fallback: "Hub is not running. Start Hub, then try again.")
        case "control_channel_failed", "command_timed_out", "fleet_report_invalid":
            return HubL10n.text("hub.fleetSetup.refusal.unconfirmed", fallback: "Hub did not confirm the answer. Hub has checked where the set-up stands; continue from the step shown.")
        case "window_closed":
            return HubL10n.text("hub.fleetSetup.refusal.windowClosed", fallback: "This step talks to Tesla, so it needs an open collection window. Try again while a window is open.")
        case "sign_in_busy":
            return HubL10n.text("hub.fleetSetup.refusal.busy", fallback: "Another sign-in is in progress. Wait for it to finish, then try again.")
        case "collector_still_running":
            return HubL10n.text("hub.fleetSetup.refusal.collectorRunning", fallback: "Hub's collector did not stop in time. Try again.")
        case "setup_input_invalid", "sign_in_settings_invalid":
            return HubL10n.text("hub.fleetSetup.refusal.settings", fallback: "Hub refused these details. Check the client ID, region and redirect URI, then try again.")
        case "sign_in_binding_invalid", "sign_in_state_mismatch":
            return HubL10n.text("hub.fleetSetup.refusal.binding", fallback: "This Tesla sign-in is no longer the current one. Sign in with Tesla again.")
        case "sign_in_expired":
            return HubL10n.text("hub.fleetSetup.refusal.expired", fallback: "The Tesla sign-in took longer than 10 minutes. Sign in with Tesla again.")
        case "sign_in_material_invalid", "sign_in_answer_invalid", "fleet_token_claims_invalid":
            return HubL10n.text("hub.fleetSetup.refusal.answer", fallback: "Tesla's sign-in could not be used. Sign in with Tesla again.")
        case "sign_in_code_reused":
            return HubL10n.text("hub.fleetSetup.refusal.reused", fallback: "That Tesla sign-in was already used. Sign in with Tesla again.")
        case "sign_in_unavailable":
            return HubL10n.text("hub.fleetSetup.refusal.unavailable", fallback: "Hub could not reach Tesla's sign-in. Check the network, then try again.")
        case "sign_in_refused":
            return HubL10n.text("hub.fleetSetup.refusal.refused", fallback: "Tesla refused the sign-in. Check the client ID, client secret and redirect URI, then sign in again.")
        case "fleet_scope_missing_vehicle_device_data", "fleet_scope_missing_vehicle_location", "fleet_scopes_missing", "fleet_access_denied":
            return HubL10n.text("hub.fleetSetup.refusal.scopes", fallback: "Tesla did not grant vehicle information and vehicle location. Sign in with Tesla again and allow both on Tesla's consent page.")
        case "sign_in_stored_unconfirmed":
            return HubL10n.text("hub.fleetSetup.refusal.storedUnconfirmed", fallback: "Hub stored the sign-in but could not confirm it on disk. Hub has checked where the set-up stands; continue from the step shown.")
        case "setup_marker_unavailable":
            return HubL10n.text("hub.fleetSetup.refusal.marker", fallback: "Hub could not record the set-up in its data folder. Check the Mac's disk, then try again.")
        case "source_credential_disabled":
            return HubL10n.text("hub.fleetSetup.refusal.tokenRefused", fallback: "Hub accepts no token here; it signs in with Tesla itself.")
        case "discovery_pair_unavailable":
            return HubL10n.text("hub.fleetSetup.refusal.discoveryNoLogin", fallback: "Hub has no Fleet sign-in. Sign in with Tesla first.")
        case "discovery_refused":
            return HubL10n.text("hub.fleetSetup.refusal.discoveryRefused", fallback: "Tesla refused the stored sign-in. Sign in with Tesla again, then find your car.")
        case "discovery_no_vehicles", "discovery_vehicle_not_listed":
            return HubL10n.text("hub.fleetSetup.refusal.discoveryNone", fallback: "Tesla listed no car for this account. Check that the car belongs to the Tesla account you signed in with, then find your car again.")
        case "discovery_rate_limited":
            return HubL10n.text("hub.fleetSetup.refusal.discoveryRateLimited", fallback: "Tesla asked Hub to wait. Find your car again in a few minutes.")
        case "discovery_unavailable":
            return HubL10n.text("hub.fleetSetup.refusal.discoveryUnavailable", fallback: "Hub could not reach Tesla to find your car. Try again.")
        case "fleet_activation_unavailable":
            return HubL10n.text("hub.fleetSetup.refusal.activationUnavailable", fallback: "This Hub is not set up for the Fleet API, or its configuration cannot be read. Nothing was started.")
        case "fleet_sign_in_required":
            return HubL10n.text("hub.fleetSetup.refusal.signInRequired", fallback: "Sign in with Tesla before Hub starts collecting.")
        case "fleet_vehicles_required":
            return HubL10n.text("hub.fleetSetup.refusal.vehiclesRequired", fallback: "Find your car before Hub starts collecting.")
        case "collection_interval_unavailable":
            return HubL10n.text("hub.fleetSetup.refusal.interval", fallback: "Hub could not write its collection interval. Nothing was started.")
        case "provider_parked":
            return HubL10n.text("hub.fleetSetup.refusal.providerParked", fallback: "This Hub is not set up for the Fleet API yet. Go back to the application details and continue from there.")
        case "fleet_partner_settings_invalid":
            return HubL10n.text("hub.fleetSetup.refusal.partnerSettings", fallback: "Hub refused these details. Check the client ID, client secret, region and domain, then try again.")
        case "fleet_partner_auth_failed":
            return HubL10n.text("hub.fleetSetup.refusal.partnerAuth", fallback: "Tesla refused the client ID or client secret. Check both in your Tesla developer application.")
        case "fleet_partner_public_key_mismatch":
            return HubL10n.text("hub.fleetSetup.refusal.keyMismatch", fallback: "Tesla does not find this Hub's public key on your domain. Publish the saved file at the address shown, then register again.")
        case "fleet_partner_timeout", "fleet_partner_transport", "fleet_partner_unavailable":
            return HubL10n.text("hub.fleetSetup.refusal.partnerUnreachable", fallback: "Hub could not reach Tesla to register your domain. Try again.")
        case "fleet_partner_over_limit":
            return HubL10n.text("hub.fleetSetup.refusal.partnerLimit", fallback: "Tesla's limit for your developer application is reached. Try again later.")
        case "fleet_public_key_path_protected":
            return HubL10n.text("hub.fleetSetup.refusal.keyPathProtected", fallback: "Hub does not write into its own folders. Choose another folder, such as Documents.")
        case "fleet_public_key_unwritable":
            return HubL10n.text("hub.fleetSetup.refusal.keyPathUnwritable", fallback: "Hub could not write to that folder. Choose another one.")
        default:
            return nil
        }
    }
}

/// An error the Fleet page shows as it is (a local check that already has its words).
struct HubFleetRefusalPassthrough: LocalizedError, Equatable {
    let message: String
    var errorDescription: String? { message }
}
