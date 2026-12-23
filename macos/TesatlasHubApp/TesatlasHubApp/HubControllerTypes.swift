// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation
import Security

/// Health-only transport uses the app's existing TLS certificate reader and trust policy.
final class HubSignInHealthTrust: NSObject, URLSessionDelegate, URLSessionTaskDelegate {
    private let host: String
    private let certificate: SecCertificate?

    init(host: String, certificatePath: URL?) throws {
        self.host = host
        if let certificatePath {
            let data = try DevelopmentHubHTTPSReadiness.protectedData(certificatePath,
                allowOwnedGroupWritableAncestors: true)
            guard let pem = String(data: data, encoding: .utf8),
                  let start = pem.range(of: "-----BEGIN CERTIFICATE-----"),
                  let end = pem.range(of: "-----END CERTIFICATE-----", range: start.upperBound..<pem.endIndex),
                  let der = Data(base64Encoded: String(pem[start.upperBound..<end.lowerBound]), options: .ignoreUnknownCharacters),
                  let certificate = SecCertificateCreateWithData(nil, der as CFData) else { throw POSIXError(.EINVAL) }
            self.certificate = certificate
        } else { certificate = nil }
        super.init()
    }

    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge,
                    completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        guard challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let trust = challenge.protectionSpace.serverTrust, let certificate,
              DevelopmentHubHTTPSReadiness.accepts(trust: trust, certificate: certificate, host: host) else {
            completionHandler(.cancelAuthenticationChallenge, nil); return
        }
        completionHandler(.useCredential, URLCredential(trust: trust))
    }

    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
                    completionHandler: @escaping @Sendable (URLRequest?) -> Void) { completionHandler(nil) }
}

enum HubRelease {
    static let fallbackVersion = "2026.36.2"
    static let sourceRepository = "https://github.com/magrathean-uk/tesatlas-hub"
    static let licenceExpression = "AGPL-3.0-only"
    static var bundledVersion: String {
        guard let value = Bundle.main.object(forInfoDictionaryKey: "TesatlasHubVersion") as? String,
              !value.isEmpty,
              !value.contains("$(") else { return fallbackVersion }
        return value
    }
    static var bundledSourceCommit: String? {
        guard let value = Bundle.main.object(forInfoDictionaryKey: "TesatlasHubSourceCommit") as? String,
              isExactSourceCommit(value) else { return nil }
        return value
    }
    static var bundledBuildConfiguration: String? {
        Bundle.main.object(forInfoDictionaryKey: "TesatlasHubBuildConfiguration") as? String
    }

    static func isExactSourceCommit(_ value: String) -> Bool {
        value.range(
            of: #"^[0-9a-f]{40}$"#,
            options: .regularExpression
        ) != nil
    }

    static func correspondingSourceURL(for commit: String? = bundledSourceCommit) -> URL? {
        guard let commit, isExactSourceCommit(commit) else { return nil }
        return URL(string: "\(sourceRepository)/tree/\(commit)")
    }

    static func licenceURL(for version: String = bundledVersion) -> URL? {
        guard version.range(
            of: #"^[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?$"#,
            options: .regularExpression
        ) != nil else { return nil }
        return URL(string: "\(sourceRepository)/blob/v\(version)/LICENSE")
    }
}

enum HubShareRedactor {
    private static let replacements: [(pattern: String, template: String)] = [
        ("\u{001B}\\[[0-?]*[ -/]*[@-~]", ""),
        ("[\u{0000}-\u{0008}\u{000B}\u{000C}\u{000E}-\u{001F}\u{007F}]", ""),
        (#"(?i)(authorization\s*[:=]\s*(?:bearer|basic)\s+)[^\s,;]+"#, "$1[redacted]"),
        (#"(?i)(\b(?:access_?token|refresh_?token|ingest_?token|pairing_?token|device_?token|token|client_?secret|api_?key|private_?key|encryption_?key|password|authorization_?code|oauth_?code)\b\s*[\"']?\s*[:=]\s*[\"']?)[^\"'\s,&;}]+"#, "$1[redacted]"),
        (#"(?i)([?&](?:access_token|refresh_token|client_secret|code|state|nonce)=)[^&#\s]+"#, "$1[redacted]"),
        (#"(?i)((?:postgres(?:ql)?|https?)://[^/\s:@]+:)[^@/\s]+(@)"#, "$1[redacted]$2"),
        (#"(?i)(\b(?:display_?name|vehicle_?name)\b\s*=\s*)(?:\"[^\"]*\"|[^\s,;]+)"#, "$1[redacted-name]"),
        (#"(?im)(\b(?:location_?name|geofence_?name|geofence)\b\s*=\s*)(?:\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])*'|.*?)(?=\s+(?:[a-z_][a-z0-9_]*\s*=)|\s*[,;]\s*(?:[a-z_][a-z0-9_]*\s*=)|[\r\n]|$)"#, "$1[redacted-location]"),
        (#"(?i)(\b(?:vehicle_?id|source_?car_?id|selected_?car_?id|car_?id|tesla_?eid)\b\s*[\"']?\s*[:=]\s*[\"']?)-?\d+(?![a-z0-9-])"#, "$1[redacted-id]"),
        (#"(?i)(\b(?:latitude|longitude|lat|lon)\b\s*[\"']?\s*[:=]\s*[\"']?)-?\d+(?:\.\d+)?"#, "$1[redacted-location]"),
        (#"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\b"#, "[redacted-jwt]"),
        (#"(?i)\b[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\b"#, "[redacted-id]"),
        (#"(?i)\b[0-9A-HJ-NPR-Z]{17}\b"#, "[redacted-vin]"),
        (#"(?i)\b[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,63}\b"#, "[redacted-email]"),
        (#"\b(?:10(?:\.\d{1,3}){3}|192\.168(?:\.\d{1,3}){2}|172\.(?:1[6-9]|2\d|3[01])(?:\.\d{1,3}){2})\b"#, "[redacted-private-ip]"),
        (#"(?<!\d)(?!127\.)(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)(?!\d)"#, "[redacted-ip]"),
        (#"(?i)\[(?:(?:f[cd][0-9a-f]{2}|fe[89ab][0-9a-f]):[0-9a-f:.]+|::1)(?:%[a-z0-9_.-]+)?\](?::\d{1,5})?"#, "[redacted-private-ip]"),
        (#"(?i)\[[0-9a-f]*:[0-9a-f:.]+(?:%[a-z0-9_.-]+)?\](?::\d{1,5})?"#, "[redacted-ip]"),
        (#"(?i)(?<![0-9a-f:])(?:(?:f[cd][0-9a-f]{2}|fe[89ab][0-9a-f]):[0-9a-f:.]+|::1)(?:%[a-z0-9_.-]+)?(?![0-9a-f:])"#, "[redacted-private-ip]")
    ]
    private static let compiledReplacements: [(expression: NSRegularExpression, template: String)] =
        replacements.compactMap { replacement in
            guard let expression = try? NSRegularExpression(pattern: replacement.pattern) else {
                return nil
            }
            return (expression: expression, template: replacement.template)
        }

    private static let jsonKey = try! NSRegularExpression(
        pattern: #"(?<!\\)("(?:[^"\\\r\n]|\\.)*")\s*:\s*"#)
    private static let jsonLabel = try! NSRegularExpression(
        pattern: #"(?:null|"(?:[^"\\\x00-\x1F]|\\(?:["\\/bfnrt]|u[0-9a-fA-F]{4}))*")(?=\s*(?:[,}\]]|$))"#)
    private static let jsonLabelReplacements: [String: String] = [
        "displayname": "[redacted-name]", "display_name": "[redacted-name]",
        "vehiclename": "[redacted-name]", "vehicle_name": "[redacted-name]",
        "locationname": "[redacted-location]", "location_name": "[redacted-location]",
        "geofence": "[redacted-location]", "geofencename": "[redacted-location]",
        "geofence_name": "[redacted-location]"
    ]

    /// Reports and logs interleave text and JSON. Consume a complete JSON string
    /// token at each label field before any text substitutions can change its escapes.
    private static func redactJSONLabels(_ text: String) -> String? {
        let source = text as NSString
        let range = NSRange(location: 0, length: source.length)
        var edits: [(NSRange, String)] = []
        for field in jsonKey.matches(in: text, range: range) {
            let quotedKey = source.substring(with: field.range(at: 1))
            let key = quotedKey.contains("\\")
                ? (try? JSONDecoder().decode(String.self, from: Data(quotedKey.utf8)))
                : String(quotedKey.dropFirst().dropLast())
            guard let key, let replacement = jsonLabelReplacements[key.lowercased()] else { continue }
            let start = NSMaxRange(field.range)
            let remaining = NSRange(location: start, length: source.length - start)
            guard let label = jsonLabel.firstMatch(in: text, options: .anchored, range: remaining) else {
                // An unterminated or malformed value has no trustworthy end.
                return nil
            }
            if source.character(at: start) == 34 { // opening quotation mark
                edits.append((label.range, "\"\(replacement)\""))
            }
        }
        guard !edits.isEmpty else { return text }
        let redacted = NSMutableString(string: text)
        for (range, replacement) in edits.reversed() {
            redacted.replaceCharacters(in: range, with: replacement)
        }
        return redacted as String
    }

    static func redact(_ text: String, homeDirectory: String = NSHomeDirectory()) -> String {
        guard let text = redactJSONLabels(text) else { return "[redacted: invalid JSON label]" }
        var redacted = homeDirectory.isEmpty
            ? text
            : text.replacingOccurrences(of: homeDirectory, with: "~")
        for replacement in compiledReplacements {
            let range = NSRange(redacted.startIndex..<redacted.endIndex, in: redacted)
            redacted = replacement.expression.stringByReplacingMatches(
                in: redacted,
                range: range,
                withTemplate: replacement.template
            )
        }
        return redacted
    }
}

enum HubHealth: Equatable {
    case running
    case stopped
    case needsInstall
    case degraded

    var title: String {
        switch self {
        case .running: return HubL10n.text("hub.HubController.100.306", fallback: "Hub is running")
        case .stopped: return HubL10n.text("hub.HubController.101.307", fallback: "Hub is stopped")
        case .needsInstall: return HubL10n.text("hub.HubController.102.308", fallback: "Setup required")
        case .degraded: return HubL10n.text("hub.HubController.103.309", fallback: "Attention needed")
        }
    }

    var color: NSColor {
        switch self {
        case .running: return .systemGreen
        case .stopped: return .systemOrange
        case .needsInstall: return .systemBlue
        case .degraded: return .systemRed
        }
    }
}

/// The Hub between collection windows: no window open, no fault, a usable login.
/// Under the token guard this is the normal state, so it is neutral, not red.
struct HubBetweenWindows: Equatable {
    /// When the pending window starts, if one is pending.
    var startsAt: Date?

    static var title: String { HubL10n.text("hub.HubController.idleTitle", fallback: "Waiting for the next window") }
    static var color: NSColor { .systemGray }
    static var service: String { HubL10n.text("hub.HubController.idleService", fallback: "Installed · waiting for the next window") }

    func subtitle(date: (Date) -> String = HubCollectionStatus.defaultDateText) -> String {
        guard let startsAt else {
            return HubL10n.text("hub.HubController.idleSubtitle", fallback: "Hub is waiting for its next collection window.")
        }
        return HubL10n.format("hub.HubController.idleSubtitleStarts", fallback: "Hub is waiting for its next collection window, which starts %1$@.", arguments: [date(startsAt)])
    }

    /// Close reasons that are the ordinary end of a window rather than a fault.
    static let ordinaryCloseReasons: Set<String> = ["expired", "operator_close", "reboot"]

    /// The idle state for a loaded, current-version service whose only gap is the
    /// collector between windows; nil when anything real needs attention.
    static func from(_ snapshot: HubSnapshot) -> HubBetweenWindows? {
        guard snapshot.health == .degraded,
              snapshot.version == HubRelease.bundledVersion,
              snapshot.readinessReason == "collector_absent",
              snapshot.collectionAttention == nil,
              let collection = snapshot.collection,
              collection.login == .own,
              case .valid = collection.credential else { return nil }
        switch collection.window {
        case let .pending(startsAt, _): return HubBetweenWindows(startsAt: startsAt)
        case let .closed(reason):
            guard reason.map(ordinaryCloseReasons.contains) ?? true else { return nil }
            return HubBetweenWindows(startsAt: nil)
        default: return nil
        }
    }
}

struct HubActivity {
    let message: String
    let age: String
    let color: NSColor
}

struct HubSetupInvocation: Equatable {
    let arguments: [String]
    let standardInput: String
}


/// The import's final report as the command line prints it (M08-T41, DEC-246): the
/// source time range checked and, per phone route, the counts packed, kept and
/// withheld. Counts and dates only; never a place, name or address.
struct HubImportSummary: Equatable {
    struct Route: Equatable {
        let packed: UInt64
        let kept: UInt64
        let withheld: UInt64
    }

    let checkedFrom: Date?
    let checkedTo: Date?
    let legacy: Route
    let physical: Route

    /// The summary in the last `"imported"` report line of the command's output.
    static func parse(output: String) -> HubImportSummary? {
        for line in output.split(whereSeparator: { $0.isNewline }).reversed() {
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  root["status"] as? String == "imported",
                  let summary = root["importSummary"] as? [String: Any],
                  let routes = summary["routes"] as? [String: Any],
                  let legacy = route(routes["legacy"]),
                  let physical = route(routes["physical"]) else { continue }
            return HubImportSummary(checkedFrom: date(summary["checkedFromMs"]),
                                    checkedTo: date(summary["checkedToMs"]),
                                    legacy: legacy, physical: physical)
        }
        return nil
    }

    private static func date(_ value: Any?) -> Date? {
        (value as? NSNumber).map { Date(timeIntervalSince1970: $0.doubleValue / 1000) }
    }

    private static func route(_ value: Any?) -> Route? {
        guard let counts = value as? [String: Any],
              let packed = (counts["packed"] as? NSNumber)?.uint64Value,
              let kept = (counts["kept"] as? NSNumber)?.uint64Value,
              let withheld = (counts["withheld"] as? NSNumber)?.uint64Value else { return nil }
        return Route(packed: packed, kept: kept, withheld: withheld)
    }

    /// The report as plain lines for the last import step.
    func text(locale: Locale = .current, timeZone: TimeZone = .current) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = timeZone
        formatter.dateStyle = .medium
        formatter.timeStyle = .none
        let range: String
        if let checkedFrom, let checkedTo {
            range = HubL10n.format("hub.importSummary.range", fallback: "Source checked from %1$@ to %2$@.",
                                   arguments: [formatter.string(from: checkedFrom), formatter.string(from: checkedTo)])
        } else {
            range = HubL10n.text("hub.importSummary.noRange", fallback: "The source held no drives or charges.")
        }
        func line(_ key: String, _ name: String, _ route: Route) -> String {
            HubL10n.format(key, fallback: "%1$@: %2$@ packed, %3$@ kept, %4$@ withheld.",
                           arguments: [name, String(route.packed), String(route.kept), String(route.withheld)])
        }
        return [range,
                line("hub.importSummary.legacy", HubL10n.text("hub.importSummary.legacyName", fallback: "Legacy phone route"), legacy),
                line("hub.importSummary.physical", HubL10n.text("hub.importSummary.physicalName", fallback: "Phone route 1.4"), physical)]
            .joined(separator: "\n")
    }
}

struct HubMigrationProgress: Equatable {
    let completedRows: UInt64
    let totalRows: UInt64
    let phase: String?
}

struct HubMigrationProgressPayload: Decodable {
    let event: String
    let completedRows: UInt64
    let totalRows: UInt64
    let phase: String?
}

/// `lock` guards every stored variable.
final class HubMigrationProgressDiagnostics: @unchecked Sendable {
    private let processStartedAt = Date()
    private let lock = NSLock()
    private var activePhase: String?
    private var phaseStartedAt: Date?
    private var finished = false

    func received(_ progress: HubMigrationProgress) {
        guard let nextPhase = progress.phase else { return }
        let now = Date()
        var completedPhase: (name: String, duration: TimeInterval)?
        var startedPhase: String?
        lock.lock()
        if !finished, nextPhase != activePhase {
            if let activePhase, let phaseStartedAt {
                completedPhase = (activePhase, now.timeIntervalSince(phaseStartedAt))
            }
            activePhase = nextPhase
            phaseStartedAt = now
            startedPhase = nextPhase
        }
        lock.unlock()
        if let completedPhase {
            Self.logPhaseCompleted(completedPhase.name, duration: completedPhase.duration)
        }
        if let startedPhase {
            HubAppLog.shared.record("import.phase.started", category: "history_import",
                                    fields: ["phase": startedPhase])
        }
    }

    func finish() -> [String: String] {
        let now = Date()
        var completedPhase: (name: String, duration: TimeInterval)?
        lock.lock()
        if !finished {
            finished = true
            if let activePhase, let phaseStartedAt {
                completedPhase = (activePhase, now.timeIntervalSince(phaseStartedAt))
            }
            activePhase = nil
            phaseStartedAt = nil
        }
        lock.unlock()
        if let completedPhase {
            Self.logPhaseCompleted(completedPhase.name, duration: completedPhase.duration)
        }
        return ["duration_ms": String(Int(now.timeIntervalSince(processStartedAt) * 1_000))]
    }

    private static func logPhaseCompleted(_ phase: String, duration: TimeInterval) {
        HubAppLog.shared.record("import.phase.completed", category: "history_import", fields: [
            "phase": phase,
            "duration_ms": String(Int(duration * 1_000))
        ])
    }
}

/// `lock` guards the one stored variable.
final class HubMigrationProgressDelivery: @unchecked Sendable {
    private let lock = NSLock()
    private var active = true

    func cancel() {
        lock.lock()
        active = false
        lock.unlock()
    }

    func deliver(_ progress: HubMigrationProgress,
                 to callback: @escaping @MainActor @Sendable (HubMigrationProgress) -> Void) {
        lock.lock()
        guard active else {
            lock.unlock()
            return
        }
        DispatchQueue.main.async {
            callback(progress)
        }
        lock.unlock()
    }
}

struct HubOnboardingCheck: Equatable {
    let title: String
    let detail: String
    let passed: Bool
}

enum HubAccountProvider: String, Equatable {
    case legacy
    case fleet

    var displayName: String {
        switch self {
        case .legacy: return HubL10n.text("hub.HubController.250.318", fallback: "Owner sign-in")
        case .fleet: return HubL10n.text("hub.HubController.251.319", fallback: "Fleet API")
        }
    }
}

enum HubMigrationHandoverPhase: String, Codable, Equatable {
    case importing
    case awaitingTakeover = "awaiting_takeover"
    case awaitingSignIn = "awaiting_sign_in"
    case awaitingVerification = "awaiting_verification"
    case awaitingHandover = "awaiting_handover"
}

struct HubMigrationHandoverState: Codable {
    var phase: HubMigrationHandoverPhase
    let previousIntervalSeconds: Int
    let previousProvider: String?
    let historyOnly: Bool?

    init(phase: HubMigrationHandoverPhase,
         previousIntervalSeconds: Int,
         previousProvider: String? = nil,
         historyOnly: Bool = false) {
        self.phase = phase
        self.previousIntervalSeconds = previousIntervalSeconds
        self.previousProvider = previousProvider
        self.historyOnly = historyOnly
    }
}

struct HubCollectorLeaseWitness: Decodable {
    let instanceId: UUID
    let startedAtMs: Int64
    let heartbeatAtMs: Int64
    let leaseUntilMs: Int64

    var isCoherent: Bool {
        startedAtMs >= 0
            && heartbeatAtMs >= startedAtMs
            && leaseUntilMs > heartbeatAtMs
    }
}

struct HubStartupStatusDocument: Decodable {
    let status: String
    let ready: Bool
    let collector: HubCollectorLeaseWitness?
}

enum HubCollectorLeaseBaseline {
    case observed(UUID?)
    case unavailable
}

enum HubVehicleControl: String, CaseIterable, Equatable {
    case wake
    case climateStart = "climate-start"
    case climateStop = "climate-stop"
    case lock
    case unlock
    case flashLights = "flash-lights"
    case honkHorn = "honk-horn"

    var title: String {
        switch self {
        case .wake: return HubL10n.text("hub.HubController.314.326", fallback: "Wake Vehicle")
        case .climateStart: return HubL10n.text("hub.HubController.315.327", fallback: "Start Climate")
        case .climateStop: return HubL10n.text("hub.HubController.316.328", fallback: "Stop Climate")
        case .lock: return HubL10n.text("hub.HubController.317.329", fallback: "Lock Doors")
        case .unlock: return HubL10n.text("hub.HubController.318.330", fallback: "Unlock Doors")
        case .flashLights: return HubL10n.text("hub.HubController.319.331", fallback: "Flash Lights")
        case .honkHorn: return HubL10n.text("hub.HubController.320.332", fallback: "Honk Horn")
        }
    }

    var acceptedMessage: String {
        switch self {
        case .wake: return HubL10n.text("hub.HubController.326.333", fallback: "Check the vehicle to confirm it woke.")
        case .climateStart, .climateStop: return HubL10n.text("hub.HubController.327.334", fallback: "Check the vehicle to confirm the climate changed.")
        case .lock, .unlock: return HubL10n.text("hub.HubController.328.335", fallback: "Check the vehicle to confirm the doors changed.")
        case .flashLights: return HubL10n.text("hub.HubController.329.336", fallback: "The flash-lights command was accepted.")
        case .honkHorn: return HubL10n.text("hub.HubController.330.337", fallback: "The honk-horn command was accepted.")
        }
    }
}

enum HubVehicleTelemetryStatus: String, Equatable {
    case current
    case cached
    case unknown

    var displayName: String {
        switch self {
        case .current: return HubL10n.text("hub.HubController.342.338", fallback: "Current")
        case .cached: return HubL10n.text("hub.HubController.343.339", fallback: "Cached")
        case .unknown: return HubL10n.text("hub.HubController.344.340", fallback: "Unknown")
        }
    }
}

struct HubControlVehicle: Equatable {
    let id: UUID
    let displayName: String
    let status: String
    let activityState: String?
    let batteryLevel: Int?
    let locationName: String?
    let telemetryStatus: HubVehicleTelemetryStatus

    init(id: UUID, displayName: String, status: String,
         activityState: String? = nil, batteryLevel: Int? = nil,
         locationName: String? = nil,
         telemetryStatus: HubVehicleTelemetryStatus = .unknown) {
        self.id = id
        self.displayName = displayName
        self.status = status
        self.activityState = activityState
        self.batteryLevel = batteryLevel
        self.locationName = locationName
        self.telemetryStatus = telemetryStatus
    }
}

/// Why this Mac cannot offer a pairing link; the owner can put it right and is shown the text.
struct HubPairingRefusal: LocalizedError, Equatable {
    let message: String
    var errorDescription: String? { message }
}

/// One single-use pairing link from `control pair --json` and when it stops working.
/// Never logged or written; the description hides the link.
struct HubPairingInvitation: Equatable, CustomStringConvertible, CustomDebugStringConvertible {
    static let linkPrefix = "teslatlas-hub://pair?"

    let link: String
    let expiresAt: Date

    var description: String { "HubPairingInvitation(expiresAt: \(expiresAt))" }
    var debugDescription: String { description }

    /// The last JSON line that carries a pairing link and its expiry.
    static func parse(_ output: String) -> HubPairingInvitation? {
        for line in output.split(whereSeparator: { $0.isNewline }).reversed() {
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let link = root["pairingUri"] as? String,
                  link.hasPrefix(linkPrefix), link.count <= 4096,
                  let expiresAtMs = (root["expiresAtMs"] as? NSNumber)?.int64Value,
                  expiresAtMs > 0 else { continue }
            return HubPairingInvitation(link: link,
                                        expiresAt: Date(timeIntervalSince1970: TimeInterval(expiresAtMs) / 1000))
        }
        return nil
    }
}

struct HubSnapshot {
    enum AccountState {
        case connected, notConfigured, historyOnly, unknown
    }

    enum DatabaseState {
        case healthy, awaitingSetup, unknown
    }

    var health: HubHealth
    var service: String
    var account: String
    var accountState: AccountState
    var provider: HubAccountProvider?
    var vehicleName: String
    var vehicle: String
    var hasConfiguredVehicle: Bool
    var controlVehicleID: UUID?
    var controlVehicles: [HubControlVehicle]
    var database: String
    var databaseState: DatabaseState
    var activity: [HubActivity]
    var version: String
    var dataDirectory: URL?
    var diagnosticLines: [String]
    var checkingStatus = false
    /// Only present when the running service reported the collector's setting.
    var effectiveAddressLookupEnabled: Bool?
    /// The Hub's own login, credential state and collection window, when the
    /// controller observes them (M04-T03); nil when not read.
    var collection: HubCollectionStatus?
    /// `status` `readinessReason` and `collectionAttention` as the service reported them
    /// (M02-T26); nil when the field was absent.
    var readinessReason: String?
    var collectionAttention: String?
    var historyFreshness: HubHistoryFreshness?
    /// `status` `recorderFreshness`: when the recorder last wrote and whether that is stale; nil when absent.
    var recorderFreshness: HubRecorderFreshness?
    /// Set when the Hub is healthy and waiting between collection windows (M02-T26).
    /// `health` stays `.running`; only the words and colours change.
    var betweenWindows: HubBetweenWindows?
    /// The version the running service answered with; nil when it was not read. `version` is
    /// this one when known, else that of the Hub program in this app.
    var serviceVersion: String?

    /// The service is ready but reports a collection attention condition that needs the
    /// owner. Only the headline and colour change: `health` stays as `ready` set it (B2).
    var needsCollectionAttention: Bool {
        health == .running && betweenWindows == nil && collectionAttention != nil
    }

    var statusTitle: String {
        if let _ = betweenWindows { return HubBetweenWindows.title }
        return needsCollectionAttention ? HubHealth.degraded.title : health.title
    }

    var statusColor: NSColor {
        if let _ = betweenWindows { return HubBetweenWindows.color }
        return needsCollectionAttention ? HubHealth.degraded.color : health.color
    }

    var accountDisplay: String {
        guard accountState == .connected, let provider else { return account }
        return HubL10n.format("hub.HubController.389.342", fallback: "%1$@ · %2$@", arguments: [String(describing: account), String(describing: provider.displayName)])
    }

    var statusUnavailable: Bool {
        checkingStatus || (accountState == .unknown && databaseState == .unknown && health != .needsInstall)
    }

    var shouldOfferSourceImport: Bool {
        health != .running && accountState == .notConfigured
            && databaseState == .awaitingSetup
    }

    /// DEC-149: a signed-in Hub with a working database (one that has collected in
    /// windows) imports history through the history-only path, not first-run setup.
    var shouldOfferImportAfterWindows: Bool {
        accountState == .connected && databaseState == .healthy
    }

    #if DEBUG
    /// Made-up status for the design preview; a release build does not contain it.
    static let previewRunning = HubSnapshot(
        health: .running,
        service: "Active",
        account: "Connected",
        accountState: .connected,
        provider: .fleet,
        vehicleName: "Aurora",
        vehicle: "Model 3 Long Range · Parked · 78% · Home",
        hasConfiguredVehicle: true,
        controlVehicleID: UUID(uuidString: "B4C070D1-4C7C-4E01-BD5D-AC56F42A77B5"),
        controlVehicles: [
            HubControlVehicle(
                id: UUID(uuidString: "B4C070D1-4C7C-4E01-BD5D-AC56F42A77B5")!,
                displayName: "Aurora",
                status: "Model 3 Long Range · Parked · 78% · Home",
                activityState: "parked",
                batteryLevel: 78,
                locationName: "Home",
                telemetryStatus: .cached
            ),
            HubControlVehicle(
                id: UUID(uuidString: "FB25AA4A-A719-4575-8BB1-02D4524F2571")!,
                displayName: "Comet",
                status: "Model Y Performance · Asleep · 54%",
                activityState: "asleep",
                batteryLevel: 54,
                telemetryStatus: .cached
            )
        ],
        database: "tesatlas.sqlite · 3.51 GB (imported)",
        databaseState: .healthy,
        activity: [
            HubActivity(message: "Imported history", age: "just now", color: .systemGreen)
        ],
        version: HubRelease.fallbackVersion,
        dataDirectory: URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support/Tesatlas Hub"),
        diagnosticLines: [
            "Preview mode: no process or launchctl mutation",
            "Service: Installed and running",
            "Account: Connected",
            "Vehicle: Model 3 · offline",
            "Database: Healthy · 18,426 records"
        ]
    )
    #endif

    static let firstRun = HubSnapshot(
        health: .needsInstall,
        service: HubL10n.text("hub.HubController.441.368", fallback: "Not installed"),
        account: HubL10n.text("hub.HubController.393.343", fallback: "Not configured"),
        accountState: .notConfigured,
        provider: nil,
        vehicleName: HubL10n.text("hub.HubController.1163.481", fallback: "Vehicle"),
        vehicle: HubL10n.text("hub.HubController.445.371", fallback: "No configured vehicle"),
        hasConfiguredVehicle: false,
        controlVehicleID: nil,
        controlVehicles: [],
        database: HubL10n.text("hub.HubController.394.344", fallback: "Waiting for setup or import"),
        databaseState: .awaitingSetup,
        activity: [],
        version: HubRelease.fallbackVersion,
        dataDirectory: URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support/Tesatlas Hub/data"),
        diagnosticLines: [HubL10n.text("hub.HubController.452.374", fallback: "Hub has not been configured or installed.")]
    )
}

/// A sign-in refusal with the service's stable code. The page branches on the code, never on
/// the line the owner reads.
struct HubSignInRefusal: LocalizedError, Equatable {
    let code: String
    let message: String
    var errorDescription: String? { message }
}

enum HubActionError: LocalizedError {
    case preview
    case missingResource(String)
    case commandFailed(String)
    case commandExited(Int32, String)
    case commandTimedOut
    case lifecycleRefused(HubLifecycleRefusal)
    /// The command failed (the first value) and its child could not be shown to be gone: it may
    /// still run or write. The owner of the work stays held until the quiescence says otherwise.
    case commandNotQuiescent(Error, HubChildQuiescence)

    /// The failure the process executor itself reports for a command: a timeout, an exit status, the output
    /// that did not close, or a system error from starting the process or feeding it.
    static func isExecutorFailure(_ error: Error) -> Bool {
        switch error {
        case HubActionError.commandTimedOut, HubActionError.commandExited: return true
        case let HubActionError.commandFailed(message): return message == outputDidNotClose.errorDescription
        case is HubActionError: return false
        default: return true
        }
    }

    static var outputDidNotClose: HubActionError {
        .commandFailed(HubL10n.text("hub.HubController.775.379", fallback: "Hub command output did not close."))
    }

    var errorDescription: String? {
        switch self {
        case let .commandNotQuiescent(inner, _):
            let sentence = HubL10n.text("hub.HubController.command_not_quiescent",
                                        fallback: "A Hub command could not be stopped and may still be running. Wait a moment before trying again.")
            // F8-1: a failure that a layer above the executor has already put into words (the Delete refusal,
            // the Start preflight message) keeps its words; the sentence follows. The executor's own failure
            // says nothing more than the sentence. M02-T17: an unconfirmed sign-in is such a classification,
            // so the owner reads its line first, while the child it came from may still run.
            if inner is HubOwnerSignInUnconfirmed { return inner.localizedDescription + " " + sentence }
            return Self.isExecutorFailure(inner) ? sentence : inner.localizedDescription + " " + sentence
        case let .lifecycleRefused(refusal):
            return refusal.userMessage
        case .preview:
            return HubL10n.text("hub.HubController.467.375", fallback: "Preview mode is read-only. No process, installer, or launchctl action was run.")
        case let .missingResource(name):
            return HubL10n.format("hub.HubController.469.376", fallback: "Embedded resource is missing: %1$@", arguments: [String(describing: name)])
        case let .commandFailed(message):
            return message
        case let .commandExited(_, message):
            return message
        case .commandTimedOut:
            return HubL10n.text("hub.HubController.477.378", fallback: "Hub command timed out.")
        }
    }
}

/// The SSH connection of migration preparation, injectable so tests never open a tunnel.
typealias HubMigrationConnector = @Sendable (
    _ host: String,
    _ user: String,
    _ port: Int,
    _ authentication: SourceSSHAuthentication,
    _ usePasswordlessSudo: Bool,
    _ completion: @escaping @Sendable (Result<SourceServerImportSession, Error>) -> Void
) -> Void

/// What the stop check needs: the prepared session (its private directory holds the
/// tunnel's control socket) and the SSH destination it was opened for.
struct HubSourceStopCheckRequest {
    let sessionDirectory: URL
    let destination: String
    let port: Int
    let usePasswordlessSudo: Bool
}

/// The stop check of the migration path (M09-T05), injectable so tests never open SSH.
typealias HubSourceStopChecker = @Sendable (
    _ request: HubSourceStopCheckRequest,
    _ completion: @escaping @Sendable (Result<SourceRunState, Error>) -> Void
) -> Void

/// A refused `take-over-source-token`, by the service's refusal code (never its line).
struct HubSourceTakeoverRefusal: LocalizedError, Equatable {
    let code: String
    let message: String
    var errorDescription: String? { message }

    /// Codes the M09-T04 contract reports; anything else reads as `takeover_failed`.
    static let knownCodes = [
        "source_still_running", "source_sessions_hidden", "source_token_key_mismatch",
        "source_token_invalid", "source_token_row_missing", "source_token_rows_ambiguous",
        "slot_occupied", "fresh_sign_in_required", "refresh_token_spent"
    ]

    static func from(_ error: Error) -> HubSourceTakeoverRefusal {
        let text = HubActionError.settingQuiescenceAside(error).localizedDescription
        let code = knownCodes.first { text.contains($0) } ?? "takeover_failed"
        return HubSourceTakeoverRefusal(code: code, message: message(code: code))
    }

    static func message(code: String) -> String {
        switch code {
        case "source_still_running":
            return HubL10n.text("hub.sourceTakeover.refusal.stillRunning", fallback: "The source application is still connected to its database. Stop it and its dashboards, then try again.")
        case "source_sessions_hidden":
            return HubL10n.text("hub.sourceTakeover.refusal.sessionsHidden", fallback: "This database user cannot see who else is connected, so Hub cannot tell whether the source application is stopped. Use the source application's own database user, then try again.")
        case "source_token_key_mismatch":
            return HubL10n.text("hub.sourceTakeover.refusal.keyMismatch", fallback: "That encryption key does not open the source application's stored login. Enter the key again, or sign in with Tesla instead.")
        case "source_token_invalid":
            return HubL10n.text("hub.sourceTakeover.refusal.invalid", fallback: "The source application's stored login is not one Hub can take over. Sign in with Tesla instead.")
        case "source_token_row_missing", "source_token_rows_ambiguous":
            return HubL10n.text("hub.sourceTakeover.refusal.rows", fallback: "The source database does not hold exactly one stored login. Sign in with Tesla instead.")
        case "slot_occupied":
            return HubL10n.text("hub.sourceTakeover.refusal.slotOccupied", fallback: "Hub already has its own login; sign out first if you want to take over the source application's.")
        case "fresh_sign_in_required":
            return HubL10n.text("hub.sourceTakeover.refusal.freshSignIn", fallback: "Hub needs a fresh Tesla sign-in for this data. Sign in with Tesla instead.")
        case "refresh_token_spent":
            return HubL10n.text("hub.sourceTakeover.refusal.spent", fallback: "Hub has already used that stored login once. Sign in with Tesla instead.")
        default:
            return HubL10n.text("hub.sourceTakeover.refusal.failed", fallback: "Hub could not take over the source application's login. Your history stays imported. Try again, or sign in with Tesla instead.")
        }
    }
}

/// The one report `take-over-source-token` prints on success (M09-T04): it names no token,
/// fingerprint or key. Only the complete, expected report reads as success.
enum HubSourceTakeoverReport {
    static func isComplete(_ output: String) -> Bool {
        output.split(whereSeparator: \.isNewline).contains { line in
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                return false
            }
            return ["taken_over", "already_taken_over"].contains(root["status"] as? String ?? "")
                && root["origin"] as? String == "source_token"
                && (root["firstRefresh"] as? String == "next_window"
                    || (root["status"] as? String == "already_taken_over"
                        && root["firstRefresh"] is NSNull
                        && ["attempt_recorded", "completed", "sign_in_required"].contains(root["refreshProgress"] as? String ?? "")))
                && (root["sourceSessionsSeen"] as? NSNumber)?.intValue == 0
                && root["sourceNeverMutated"] as? Bool == true
        }
    }
}

/// Facts from the service's durable credential store, never from a caption or clock.
enum HubSourceTakeoverStatus: Equatable {
    case unknown, absent, otherLogin
    case takenOver(progress: String)

    static func read(legacy: [String: Any]?) -> Self {
        guard let legacy, let present = legacy["present"] as? Bool else { return .unknown }
        if !present { return .absent }
        guard legacy["origin"] as? String == "source_token" else { return .otherLogin }
        return .takenOver(progress: legacy["refreshProgress"] as? String ?? "unknown")
    }

    var isTakenOver: Bool {
        if case .takenOver = self { return true }
        return false
    }

    var hasLogin: Bool { isTakenOver || self == .otherLogin }

    static let awaitingFirstRefreshText = HubL10n.text(
        "hub.sourceTakeover.statusAwaitingRefresh",
        fallback: "Taken over from the source application; first refresh at the next window")

    var accountText: String? {
        guard case let .takenOver(progress) = self else { return nil }
        switch progress {
        case "none_sent": return Self.awaitingFirstRefreshText
        case "completed": return HubL10n.text("hub.sourceTakeover.refreshCompleted",
            fallback: "Hub now holds the login; the source application's copy no longer works")
        case "attempt_recorded": return HubL10n.text("hub.sourceTakeover.refreshInProgress",
            fallback: "Hub is refreshing the login now. Keep the source application stopped until the outcome is known.")
        case "sign_in_required": return HubL10n.text("hub.sourceTakeover.refreshUncertain",
            fallback: "A refresh may have been sent. Sign in again in Hub; returning to the source application also needs a new sign-in.")
        default: return HubL10n.text("hub.sourceTakeover.refreshUnknown",
            fallback: "Hub holds the taken-over login. Refresh progress is unavailable; keep the source application stopped.")
        }
    }
}

/// A window's handle on an active SSH preparation. Cancelling it never abandons the
/// preparation: the controller closes whatever the connection produces.
final class HubMigrationPreparation: @unchecked Sendable { // `lock` guards the one stored variable.
    private let lock = NSLock()
    private var cancelled = false
    var isCancelled: Bool { lock.lock(); defer { lock.unlock() }; return cancelled }
    func cancel() { lock.lock(); cancelled = true; lock.unlock() }
}

/// The controller-owned account context of a Tesla sign-in (R-E1F6-8): held from before
/// the authentication window opens until setup finishes or the sign-in is cancelled.
/// `lock` guards the one stored variable; the rest is constant.
final class HubAccountSignIn: @unchecked Sendable {
    let operation: HubLifecycleOperation?
    private unowned let controller: HubController
    private let lock = NSLock()
    private var consumed = false

    init(operation: HubLifecycleOperation?, controller: HubController) {
        self.operation = operation
        self.controller = controller
    }

    var isActive: Bool { operation?.isLive ?? false }

    private func consume() -> Bool {
        lock.lock(); defer { lock.unlock() }
        guard !consumed else { return false }
        consumed = true
        return true
    }

    /// Completes the sign-in under its own context. A late callback after cancellation, or
    /// after the lifecycle ended, configures nothing.
    @MainActor func configure(grant: TeslaAuthCodeGrant, vehicleID: Int64? = nil,
                   completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard let operation else { completion(.failure(HubActionError.preview)); return }
        guard operation.isLive, consume() else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))))
            return
        }
        controller.performOwnerSignIn(operation, grant: grant, vehicleID: vehicleID) { result in
            HubController.finishOwnerSignIn(operation, result, completion: completion)
        }
    }

    /// Checks, before the Tesla login window opens, that the running service has an Open
    /// collection window. On a Mac with no Hub service yet, the service is first set up and
    /// started (DEC-112). A refusal leaves the context held: the caller cancels it.
    @MainActor func requireOpenWindow(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard let operation else { completion(.failure(HubActionError.preview)); return }
        guard operation.isLive else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))))
            return
        }
        controller.requireOpenCollectionWindowForOwnerSignIn(operation) { result in onMainThread { completion(result) } }
    }

    /// Authentication was cancelled or failed: the context is settled, nothing changed.
    @MainActor func cancel(completion: @escaping @MainActor @Sendable () -> Void = {}) {
        guard let operation, consume() else { completion(); return }
        operation.settle { onMainThread { completion() } }
    }
}

/// The sign-in grant kept in memory after a failed car discovery, for the retry.
struct HubOwnerDiscoveryRetry {
    let grant: TeslaAuthCodeGrant
    let vehicleID: Int64?
    let deadline: Date
    /// The sign-in generation that stored it: a later sign-in, a discard or the expiry
    /// moves the controller on, and a late callback of this one can no longer store it.
    let generation: UInt64
}

/// What `setup` reports after the owner sign-in (DEC-085, DEC-088): the keys `status`,
/// `signIn`, `vehicleDiscovery`, `vehiclesConfigured`, `discoveryCode` and
/// `discoveryMessage`. It names no token, code, VIN or car name.
struct HubOwnerSignInReport: Equatable {
    enum Discovery: Equatable {
        case configured(Int)
        case failed(String)
    }

    let status: String
    let signIn: String
    let discovery: Discovery
    /// The service's English owner text; the app shows its own line per code instead.
    let discoveryMessage: String?

    /// Reads the report from `setup` output: one JSON object, whole or on one of its lines
    /// (the last one wins). Only a complete report reads: `status` "signed_in", `signIn`
    /// "exchanged" or "resumed", and `vehicleDiscovery` "configured" with a whole
    /// `vehiclesConfigured`, or "failed" with a `discoveryCode`. Empty, truncated, non-object,
    /// incomplete, null-field or unknown-state output reads as nil and is never success.
    static func parse(_ output: String) -> HubOwnerSignInReport? {
        func object(_ text: Substring) -> [String: Any]? {
            guard let data = text.data(using: .utf8) else { return nil }
            return (try? JSONSerialization.jsonObject(with: data)) as? [String: Any]
        }
        let trimmed = output.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let root = object(Substring(trimmed))
                ?? output.split(whereSeparator: { $0.isNewline }).reversed().lazy.compactMap(object).first,
              root["status"] as? String == "signed_in",
              let signIn = root["signIn"] as? String, ["exchanged", "resumed"].contains(signIn)
        else { return nil }
        let message: String?
        switch root["discoveryMessage"] {
        case nil: message = nil
        case let text as String: message = text
        default: return nil
        }
        let discovery: Discovery
        switch root["vehicleDiscovery"] as? String {
        case "configured":
            guard let count = wholeCount(root["vehiclesConfigured"]) else { return nil }
            discovery = .configured(count)
        case "failed":
            guard let code = root["discoveryCode"] as? String, !code.isEmpty else { return nil }
            discovery = .failed(code)
        default:
            return nil
        }
        return HubOwnerSignInReport(status: "signed_in", signIn: signIn, discovery: discovery,
                                    discoveryMessage: message)
    }

    /// A JSON whole number from 0 up: not a boolean, a fraction, a string or null.
    private static func wholeCount(_ value: Any?) -> Int? {
        guard let number = value as? NSNumber,
              CFGetTypeID(number) != CFBooleanGetTypeID() else { return nil }
        let double = number.doubleValue
        guard double >= 0, double <= 1_000_000, double.rounded() == double else { return nil }
        return number.intValue
    }
}

/// `setup` answered without a complete owner sign-in report: nothing is shown as set up.
struct HubOwnerSignInReportInvalid: LocalizedError, Equatable {
    var errorDescription: String? {
        HubL10n.text("hub.signIn.reportInvalid",
                     fallback: "Hub could not confirm the sign-in. Sign in with Tesla again.")
    }
}

/// `setup` did not answer in time (the CLI's `control_channel_failed`, or the app's own command
/// timeout): the service may still store the Hub's own pair, so this is neither a failure nor
/// a success. Nothing advances, no grant is held, and the owner is told to check Hub's status.
struct HubOwnerSignInUnconfirmed: LocalizedError, Equatable {
    var errorDescription: String? {
        HubL10n.text("hub.signIn.unconfirmed",
                     fallback: "Hub did not confirm the sign-in in time. It may have been stored. Check Hub's status before signing in again.")
    }
}

/// Signed in, but no car was configured: the app's own line for the service's fixed
/// `discoveryCode` (DEC-090), and a general line for a code it does not know.
struct HubOwnerDiscoveryFailure: LocalizedError, Equatable {
    let code: String

    var errorDescription: String? { Self.message(for: code) }

    static func message(for code: String) -> String {
        switch code {
        case "discovery_vehicle_not_listed":
            return HubL10n.text("hub.signIn.discovery.notListed", fallback: "You are signed in, but Tesla listed no car on this account. Check that the car belongs to this Tesla account, then retry finding cars.")
        case "discovery_selection_required":
            return HubL10n.text("hub.signIn.discovery.selectionRequired", fallback: "You are signed in, but Tesla lists more than one car and Hub needs to know which to collect. Retry finding cars.")
        case "discovery_selection_invalid":
            return HubL10n.text("hub.signIn.discovery.selectionInvalid", fallback: "You are signed in, but the chosen car is not on this Tesla account. Retry finding cars.")
        case "discovery_answer_invalid":
            return HubL10n.text("hub.signIn.discovery.answerInvalid", fallback: "You are signed in, but Hub could not read Tesla's list of cars. Retry finding cars.")
        case "discovery_refused":
            return HubL10n.text("hub.signIn.discovery.refused", fallback: "You are signed in, but Tesla refused the list of cars. Retry finding cars, or sign in with Tesla again.")
        case "window_closed":
            return HubL10n.text("hub.signIn.discovery.windowClosed", fallback: "You are signed in, but the collection window closed before Hub could find your cars. Open a window, then retry finding cars.")
        case "provider_parked":
            return HubL10n.text("hub.fleetSetup.ownerProviderParked", fallback: "You are signed in, but this Hub is set up for the Fleet API, so it did not look for cars with the owner sign-in. Continue the Fleet set-up, or choose Use owner sign-in to switch this Hub back.")
        case "discovery_settings_invalid":
            return HubL10n.text("hub.signIn.discovery.settingsInvalid", fallback: "You are signed in, but this Hub's Owner API address is not Tesla's, so Hub did not ask for your cars. Correct the address, then sign in with Tesla again.")
        default:
            return HubL10n.text("hub.signIn.discovery.general", fallback: "You are signed in, but Hub could not find your cars. Retry finding cars, or sign in with Tesla again.")
        }
    }
}
