// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation
import SystemConfiguration
import Security

/// Health-only transport uses the app's existing TLS certificate reader and trust policy.
private final class HubSignInHealthTrust: NSObject, URLSessionDelegate, URLSessionTaskDelegate {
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
                    completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        guard challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let trust = challenge.protectionSpace.serverTrust, let certificate,
              DevelopmentHubHTTPSReadiness.accepts(trust: trust, certificate: certificate, host: host) else {
            completionHandler(.cancelAuthenticationChallenge, nil); return
        }
        completionHandler(.useCredential, URLCredential(trust: trust))
    }

    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) { completionHandler(nil) }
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

private struct HubMigrationProgressPayload: Decodable {
    let event: String
    let completedRows: UInt64
    let totalRows: UInt64
    let phase: String?
}

private final class HubMigrationProgressDiagnostics {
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

private final class HubMigrationProgressDelivery {
    private let lock = NSLock()
    private var active = true

    func cancel() {
        lock.lock()
        active = false
        lock.unlock()
    }

    func deliver(_ progress: HubMigrationProgress,
                 to callback: @escaping (HubMigrationProgress) -> Void) {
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

private struct HubMigrationHandoverState: Codable {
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

private struct HubCollectorLeaseWitness: Decodable {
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

private struct HubStartupStatusDocument: Decodable {
    let status: String
    let ready: Bool
    let collector: HubCollectorLeaseWitness?
}

private enum HubCollectorLeaseBaseline {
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
typealias HubMigrationConnector = (
    _ host: String,
    _ user: String,
    _ port: Int,
    _ authentication: SourceSSHAuthentication,
    _ usePasswordlessSudo: Bool,
    _ completion: @escaping (Result<SourceServerImportSession, Error>) -> Void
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
typealias HubSourceStopChecker = (
    _ request: HubSourceStopCheckRequest,
    _ completion: @escaping (Result<SourceRunState, Error>) -> Void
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
final class HubMigrationPreparation {
    private let lock = NSLock()
    private var cancelled = false
    var isCancelled: Bool { lock.lock(); defer { lock.unlock() }; return cancelled }
    func cancel() { lock.lock(); cancelled = true; lock.unlock() }
}

/// The controller-owned account context of a Tesla sign-in (R-E1F6-8): held from before
/// the authentication window opens until setup finishes or the sign-in is cancelled.
final class HubAccountSignIn {
    fileprivate let operation: HubLifecycleOperation?
    private unowned let controller: HubController
    private let lock = NSLock()
    private var consumed = false

    fileprivate init(operation: HubLifecycleOperation?, controller: HubController) {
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
    func configure(grant: TeslaAuthCodeGrant, vehicleID: Int64? = nil,
                   completion: @escaping (Result<Void, Error>) -> Void) {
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
    func requireOpenWindow(completion: @escaping (Result<Void, Error>) -> Void) {
        guard let operation else { completion(.failure(HubActionError.preview)); return }
        guard operation.isLive else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))))
            return
        }
        controller.requireOpenCollectionWindowForOwnerSignIn(operation, completion: completion)
    }

    /// Authentication was cancelled or failed: the context is settled, nothing changed.
    func cancel(completion: @escaping () -> Void = {}) {
        guard let operation, consume() else { completion(); return }
        operation.settle { completion() }
    }
}

/// The sign-in grant kept in memory after a failed car discovery, for the retry.
struct HubOwnerDiscoveryRetry {
    fileprivate let grant: TeslaAuthCodeGrant
    fileprivate let vehicleID: Int64?
    let deadline: Date
    /// The sign-in generation that stored it: a later sign-in, a discard or the expiry
    /// moves the controller on, and a late callback of this one can no longer store it.
    fileprivate let generation: UInt64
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

final class HubController {
    /// The final report of the last completed import, for the surface that ends it.
    private(set) var lastImportSummary: HubImportSummary?

    /// The one lifecycle owner of the application (R-E1F6-1): every surface asks it, and
    /// it alone decides which operation may run. The application's one controller is
    /// authoritative; surfaces that share an operation share this controller.
    let lifecycle = HubLifecycleAuthority()

    var lifecycleCapabilities: HubLifecycleCapabilities { lifecycle.capabilities }

    /// Called on the main queue at acquisition, at phase changes and at settlement.
    func observeLifecycle(_ block: @escaping (HubLifecycleCapabilities) -> Void)
        -> HubLifecycleAuthority.Observation {
        lifecycle.observe(block)
    }

    /// Custody survives an entry-point window closing, until the service resume
    /// callback settles. Every application termination path asks the same controller.
    var diagnosticsPreventQuit: Bool { lifecycle.capabilities.diagnosticsHeld }

    #if DEBUG
    static let previewOnboardingChecks = [
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1161.477", fallback: "Service"), detail: HubL10n.text("hub.HubController.1161.478", fallback: "Launch agent installed and responsive"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1162.479", fallback: "Tesla account"), detail: HubL10n.text("hub.HubController.1162.480", fallback: "Credentials stored and valid"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1163.481", fallback: "Vehicle"), detail: HubL10n.text("hub.HubController.1163.482", fallback: "1 vehicle reachable"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.DiagnosticsWindowController.374.248", fallback: "Database"), detail: HubL10n.text("hub.HubController.1164.484", fallback: "SQLite schema at revision 42"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.AppDelegate.123.39", fallback: "Diagnostics"), detail: HubL10n.text("hub.HubController.1165.486", fallback: "Preflight checks passed"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1166.487", fallback: "Logs"), detail: HubL10n.text("hub.DiagnosticsWindowController.377.255", fallback: "No errors in the last hour"), passed: true)
    ]
    #endif

    let previewMode: Bool
    let previewScene: HubPreviewScene?
    let onboardingPreviewRoute: String?
    let developmentConfiguration: DevelopmentHubConfiguration?
    /// Remove Background Service and Delete Hub and Data act on the production service
    /// only, never in preview or against a source-run development Hub.
    var allowsServiceRemoval: Bool { developmentConfiguration == nil && !previewMode }
    private let commandRunner: HubCommandRunning
    private let serviceRunner: HubServiceControlling
    let launchAgent: HubLaunchAgentManaging?
    let dataRemover: HubDataRemoving?
    private let isTestHost: Bool
    private let statusLifecycle: HubStatusProcessLifecycle
    private let statusPauseBound: TimeInterval
    private let restorationBarrier: HubRestorationBarrier
    private let staleImportCleaner: () -> SourceServerImporter.StaleTemporaryCleanup
    private let migrationConnector: HubMigrationConnector
    private let sourceStopChecker: HubSourceStopChecker
    private let importedHistoryHealthCheck: (URL, @escaping (Result<Void, Error>) -> Void) -> Void
    /// Background reconciliation requested while another owner held the lifecycle.
    private let deferredLock = NSLock()
    private var deferredReconciles: [(completion: (() -> Void)?, intent: UInt64)] = []
    /// Prepared (idle) migration sessions: their tunnel and directory lease belong here.
    private let sessionLock = NSLock()
    private var registeredSessions: [ObjectIdentifier: SourceServerImportSession] = [:]
    private var serviceDiagnostic: String?
    /// The restart this app still owes the Hub, kept across launches.
    private let owedRestart: HubOwedRestart
    /// Has the Hub read an edited configuration before it replaces the present one (the
    /// application controller sets it; test doubles have no Hub program to ask).
    private let configCheck: ((URL) throws -> Void)?
    /// Asks the running service for its version (the application controller sets it).
    private let serviceVersionReader: HubServiceVersionReader?
    private let homeDirectory: URL
    private let configuredConfigPath: URL?
    private let configuredDataDirectory: URL?
    private let configuredLogDirectory: URL?
    private let serviceInstalledOverride: Bool?
    private let migrationStartupReadinessPollInterval: TimeInterval
    private let migrationStartupReadinessTimeout: TimeInterval
    private let migrationStartupReadinessMaxAttempts: Int
    private let migrationStartupReadinessNow: () -> Date
    private let migrationStartupReadinessSchedule: (
        _ delay: TimeInterval,
        _ action: @escaping () -> Void
    ) -> Void
    private(set) var snapshot: HubSnapshot
    private var lastStatusFailureCode: String?
    /// Whether `refresh` also reads `window status` for Status (the application
    /// controller does; test doubles opt in, so their command sequences stay as written).
    private let observesCollectionWindow: Bool
    /// The last sign-in refusal Status keeps showing (`sign_in_unavailable`); main thread.
    private var lastSignInRefusalCode: String?
    /// The grant of a sign-in whose car discovery failed (DEC-090), held only in memory so
    /// a retry can resume it without a new Tesla page; main thread. Never written to disk,
    /// defaults, logs or the UI, and cleared on success, expiry, discard and a new sign-in.
    private var ownerDiscoveryRetry: HubOwnerDiscoveryRetry?
    /// The clock the discovery retry is measured on; tests replace it.
    var ownerDiscoveryRetryClock: () -> Date = Date.init
    /// Runs the retry's expiry after the delay, on the main queue; tests replace it.
    var ownerDiscoveryRetryScheduler: (_ delay: TimeInterval, _ fire: @escaping () -> Void) -> Void = { delay, fire in
        DispatchQueue.main.asyncAfter(wallDeadline: .now() + delay, execute: fire)
    }
    /// Moves on with each admitted sign-in, discard and expiry; main thread.
    private var ownerSignInGeneration: UInt64 = 0
    /// How many cars the last owner sign-in configured, when its report said; main thread.
    private(set) var lastVehiclesConfigured: Int?
    /// The service's last answer to `setup-fleet figures` (M09-T12 R2); main queue.
    private(set) var lastFleetFigures: HubFleetConsentReading?
    private let refreshRequestLock = NSLock()
    private var newestRefreshRequest: UInt64 = 0
    private let addressLookupCacheLock = NSLock()
    private var addressLookupCache: Bool?
    private var addressLookupProviderCache = HubController.addressLookupProviderName
    private var addressLookupCacheGeneration: UInt64 = 0

    /// Stands for "build the production writer for `homeDirectory`" in the initializer
    /// defaults, which cannot read another argument; an explicit nil means none.
    static let automaticLaunchAgent: HubLaunchAgentManaging = HubAutomaticLaunchAgent()
    static let automaticDataRemover: HubDataRemoving = HubAutomaticDataRemover()

    init(environment: [String: String] = ProcessInfo.processInfo.environment,
         commandRunner: HubCommandRunning = EmbeddedHubCommandRunner(),
         serviceRunner: HubServiceControlling? = nil,
         launchAgent: HubLaunchAgentManaging? = HubController.automaticLaunchAgent,
         dataRemover: HubDataRemoving? = HubController.automaticDataRemover,
         homeDirectory: URL = URL(fileURLWithPath: NSHomeDirectory(), isDirectory: true),
         serviceInstalledOverride: Bool? = nil,
         initialSnapshot: HubSnapshot? = nil,
         migrationStartupReadinessPollInterval: TimeInterval = 0.5,
         migrationStartupReadinessTimeout: TimeInterval = 60,
         migrationStartupReadinessMaxAttempts: Int = 121,
         migrationStartupReadinessNow: @escaping () -> Date = Date.init,
         migrationStartupReadinessSchedule: @escaping (
             _ delay: TimeInterval,
             _ action: @escaping () -> Void
         ) -> Void = { delay, action in
             DispatchQueue.global(qos: .userInitiated).asyncAfter(
                 deadline: .now() + delay,
                 execute: action
             )
         },
         developmentConfiguration: DevelopmentHubConfiguration? = nil,
         observesCollectionWindow: Bool = false,
         statusLifecycle: HubStatusProcessLifecycle = .shared,
         statusPauseBound: TimeInterval = 10,
         restorationBarrier: HubRestorationBarrier = HubWindowRestorationBarrier(),
         staleImportCleaner: @escaping () -> SourceServerImporter.StaleTemporaryCleanup = {
             SourceServerImporter.cleanupStaleTemporaryDirectoriesReporting()
         },
         migrationConnector: @escaping HubMigrationConnector = { host, user, port, authentication, sudo, completion in
             SourceServerImporter.connect(host: host, user: user, port: port,
                                             authentication: authentication,
                                             usePasswordlessSudo: sudo, completion: completion)
         },
         sourceStopChecker: @escaping HubSourceStopChecker = HubController.sshSourceStopChecker,
         importedHistoryHealthCheck: @escaping (URL, @escaping (Result<Void, Error>) -> Void) -> Void = HubController.waitForSignInHealth,
         configCheck: ((URL) throws -> Void)? = nil,
         serviceVersionReader: HubServiceVersionReader? = nil) {
        self.statusLifecycle = statusLifecycle
        self.statusPauseBound = statusPauseBound
        self.observesCollectionWindow = observesCollectionWindow
        self.restorationBarrier = restorationBarrier
        self.staleImportCleaner = staleImportCleaner
        self.migrationConnector = migrationConnector
        self.sourceStopChecker = sourceStopChecker
        self.importedHistoryHealthCheck = importedHistoryHealthCheck
        self.configCheck = configCheck
        self.serviceVersionReader = serviceVersionReader
        let owedRestart = HubOwedRestart(config: developmentConfiguration?.config
            ?? homeDirectory.appendingPathComponent("Library/Application Support/Tesatlas Hub/config.toml"))
        self.owedRestart = owedRestart
        // The design preview shows made-up status, so a release build cannot enter it.
        #if DEBUG
        let scene = HubPreviewScene(environmentValue: environment["TESATLAS_HUB_PREVIEW_SCENE"])
        let isPreview = environment["TESATLAS_HUB_UI_PREVIEW"] == "1" || scene != nil
        let previewRoute = isPreview
            ? (scene?.onboardingRoute ?? environment["TESATLAS_HUB_ONBOARDING_PREVIEW"])
            : nil
        #else
        let scene: HubPreviewScene? = nil
        let isPreview = false
        let previewRoute: String? = nil
        #endif
        previewMode = isPreview
        // Preview fixtures have no stored login and never inspect the owner's vault.
        if isPreview { takeoverStatus = .absent }
        previewScene = scene
        onboardingPreviewRoute = previewRoute
        self.developmentConfiguration = developmentConfiguration
        self.commandRunner = commandRunner
        isTestHost = HubTestHost.isXCTest(environment: environment)
        let production = developmentConfiguration == nil && !isPreview
        let resolvedAgent: HubLaunchAgentManaging?
        if launchAgent === Self.automaticLaunchAgent {
            resolvedAgent = production
                ? HubLaunchAgentWriter(configuration: {
                    try HubLaunchAgentConfiguration.production(bundle: .main, home: homeDirectory)
                }, owedRestart: owedRestart)
                : nil
        } else {
            resolvedAgent = launchAgent
        }
        let resolvedRemover: HubDataRemoving?
        if dataRemover === Self.automaticDataRemover {
            resolvedRemover = production ? HubDataRemover.production(home: homeDirectory) : nil
        } else {
            resolvedRemover = dataRemover
        }
        self.launchAgent = resolvedAgent
        self.dataRemover = resolvedRemover
        if let serviceRunner {
            self.serviceRunner = serviceRunner
        } else {
            self.serviceRunner = LaunchctlServiceController(
                agent: resolvedAgent ?? HubInertLaunchAgent(),
                preflight: { [commandRunner, homeDirectory] completion in
                    commandRunner.run(
                        arguments: ["--config",
                                    homeDirectory.appendingPathComponent("Library/Application Support/Tesatlas Hub/config.toml").path,
                                    "preflight"],
                        completion: completion)
                },
                dataRemover: resolvedRemover,
                plist: homeDirectory.appendingPathComponent("Library/LaunchAgents/\(HubLaunchAgentContract.plistName)")
            )
        }
        self.homeDirectory = homeDirectory
        configuredConfigPath = developmentConfiguration?.config
        configuredDataDirectory = developmentConfiguration?.stateDirectory
        configuredLogDirectory = developmentConfiguration?.logDirectory
        self.serviceInstalledOverride = serviceInstalledOverride
        self.migrationStartupReadinessPollInterval = max(0, migrationStartupReadinessPollInterval)
        self.migrationStartupReadinessTimeout = max(0, migrationStartupReadinessTimeout)
        self.migrationStartupReadinessMaxAttempts = max(1, migrationStartupReadinessMaxAttempts)
        self.migrationStartupReadinessNow = migrationStartupReadinessNow
        self.migrationStartupReadinessSchedule = migrationStartupReadinessSchedule
        #if DEBUG
        let firstRunPreviewRoutes = [
            "welcome", "choose", "choose-migration", "provider", "fleet", "legacy",
            "migration", "migration-connected", "importing", "verify", "finish", "finish-migration"
        ]
        let previewSnapshot: HubSnapshot = firstRunPreviewRoutes.contains(previewRoute ?? "")
            ? .firstRun : .previewRunning
        snapshot = initialSnapshot ?? (isPreview ? previewSnapshot : .firstRun)
        #else
        snapshot = initialSnapshot ?? .firstRun
        #endif
        // Deferred reconciliation is drained after the interface has had its completion.
        lifecycle.onIdle = { [weak self] in
            DispatchQueue.main.async { self?.drainDeferredReconciles() }
        }
    }

    static func applicationController(
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) throws -> HubController {
        guard let development = try DevelopmentHubConfiguration.from(environment: environment) else {
            return HubController(environment: environment, observesCollectionWindow: true,
                                 configCheck: HubConfigEditor.hubCheck(program: {
                                     guard let program = Bundle.main.url(forResource: "tesatlas-hub", withExtension: nil) else {
                                         throw HubActionError.missingResource("tesatlas-hub")
                                     }
                                     return program
                                 }),
                                 serviceVersionReader: HubController.readServiceVersion)
        }
        let runner = DevelopmentHubCommandRunner(configuration: development)
        return HubController(
            environment: environment,
            commandRunner: runner,
            serviceRunner: DevelopmentLaunchctlServiceController(configuration: development),
            launchAgent: nil,
            dataRemover: nil,
            serviceInstalledOverride: true,
            developmentConfiguration: development,
            observesCollectionWindow: true,
            configCheck: HubConfigEditor.hubCheck(program: { development.binary }),
            serviceVersionReader: HubController.readServiceVersion
        )
    }

    var hasPendingMigrationHandover: Bool {
        !previewMode && FileManager.default.fileExists(atPath: migrationHandoverMarker.path)
    }

    var pendingMigrationHandoverPhase: HubMigrationHandoverPhase? {
        previewMode ? nil : migrationHandoverState?.phase
    }

    var pendingMigrationHandoverIsHistoryOnly: Bool {
        !previewMode && migrationHandoverState?.historyOnly == true
    }

    var historyOnlyControlActive: Bool {
        guard !previewMode else { return false }
        if migrationHandoverState?.historyOnly == true { return true }
        return (try? HistoryOnlyControl.isSelected(for: configPath)) ?? true
    }

    /// Existing collector configurations keep their onboarding and recovery paths.
    var offersHistoryFirstRun: Bool {
        guard !previewMode, developmentConfiguration == nil else { return false }
        do {
            if let content = try readConfigIfPresent() {
                return HubConfigEditor.isHistoryOnly(content)
            }
            return !FileManager.default.fileExists(atPath: dataDirectory.appendingPathComponent("hub.sqlite").path)
        } catch {
            return false
        }
    }

    /// Reasons that are safe to decide synchronously before the first status refresh.
    /// Keeping the main window hidden for these paths prevents ready-app chrome from
    /// flashing before onboarding takes over.
    var shouldShowOnboardingBeforeInitialRefresh: Bool {
        if developmentConfiguration != nil {
            return onboardingPreviewRoute != nil || hasPendingMigrationHandover
        }
        return onboardingPreviewRoute != nil
            || hasPendingMigrationHandover
            || !FileManager.default.fileExists(atPath: configPath.path)
    }

    func shouldShowOnboarding(for snapshot: HubSnapshot) -> Bool {
        if developmentConfiguration != nil {
            return onboardingPreviewRoute != nil || hasPendingMigrationHandover
        }
        return onboardingPreviewRoute != nil
            || hasPendingMigrationHandover
            || !FileManager.default.fileExists(atPath: configPath.path)
            || snapshot.health == .needsInstall
            || snapshot.accountState == .notConfigured
    }

    func refresh(completion: @escaping (HubSnapshot) -> Void) {
        guard !previewMode else {
            completion(snapshot)
            return
        }
        // Observation overlaps ordinary lifecycle work (R-E1F6-14). It stops once a
        // Delete's data step has run and once Quit has been accepted.
        guard lifecycle.capabilities.observersAdmitted else {
            completion(snapshot)
            return
        }
        let request = beginRefreshRequest()
        serviceRunner.loadedState { [weak self] loaded in
            guard let self else { return }
            let installed = self.isServiceInstalled
            let takeoverReading = self.beginTakeoverStatusReading()
            self.commandRunner.run(arguments: ["--config", self.configPath.path, "status"]) { result in
                self.readCollectionWindow(after: result, loaded: loaded) { windowRead in
                self.askServiceVersion(loaded: loaded) { serviceVersion in
                let settle: (Bool) -> Void = { liveReady in
                    DispatchQueue.main.async {
                        guard self.isNewestRefreshRequest(request) else {
                            completion(self.snapshot)
                            return
                        }
                        switch result {
                        case let .success(output):
                            if let status = self.parseStatus(output, takeoverReading: takeoverReading) {
                                if let previousCode = self.lastStatusFailureCode {
                                    HubAppLog.shared.record("status.recovered", category: "dashboard",
                                                            fields: ["previous_error_code": previousCode])
                                }
                                self.lastStatusFailureCode = nil
                                self.snapshot = self.statusSnapshot(status, installed: installed,
                                                                    loaded: loaded,
                                                                    serviceVersion: serviceVersion)
                                if let windowRead {
                                    let collection = HubCollectionStatus(
                                        statusOutput: output, window: windowRead,
                                        signInRefusal: self.lastSignInRefusalCode)
                                    self.snapshot.collection = collection
                                    self.snapshot.diagnosticLines += collection.diagnosticLines()
                                }
                                if !liveReady, case .loaded = loaded {
                                    self.snapshot.health = .degraded
                                    self.snapshot.service = "Development Hub · HTTPS readiness unavailable"
                                    self.snapshot.controlVehicleID = nil
                                    self.snapshot.diagnosticLines.insert("The selected process has not returned a trusted HTTPS readiness response. Stored data remains available.", at: 0)
                                }
                                if liveReady, case .loaded = loaded,
                                   let idle = HubBetweenWindows.from(self.snapshot) {
                                    self.snapshot.betweenWindows = idle
                                    self.snapshot.health = .running
                                    self.snapshot.service = self.developmentConfiguration == nil
                                        ? HubBetweenWindows.service
                                        : Self.developmentServiceDescription(.idle)
                                }
                            } else {
                                self.recordStatusFailure("invalid_status_output", installed: installed)
                                self.snapshot = self.fallbackSnapshot(installed: installed, loaded: loaded)
                            }
                        case let .failure(error):
                            self.recordStatusFailure(HubAppLog.errorCode(error), installed: installed)
                            self.snapshot = self.fallbackSnapshot(installed: installed, loaded: loaded)
                        }
                        self.snapshot.serviceVersion = serviceVersion
                        completion(self.snapshot)
                    }
                }
                if case .loaded = loaded, let live = self.serviceRunner as? HubLiveReadinessChecking {
                    live.checkLiveReadiness(completion: settle)
                } else { settle(true) }
                }
                }
            }
        }
    }

    /// The collection window for Status: `window status` from the running service, asked
    /// only when this controller observes it and `status` answered. A service that is not
    /// loaded is not asked, since the command would only be refused `service_not_running`.
    /// Read-only: nothing is opened, closed or signed in.
    private func readCollectionWindow(after status: Result<String, Error>,
                                      loaded: HubServiceLoadState,
                                      completion: @escaping (HubCollectionStatus.WindowRead?) -> Void) {
        guard observesCollectionWindow, case .success = status else { completion(nil); return }
        guard case .loaded = loaded else { completion(.serviceNotLoaded); return }
        commandRunner.run(arguments: Self.windowStatusArguments(configPath: configPath)) { result in
            switch result {
            case let .success(output): completion(.report(output))
            case let .failure(error): completion(.failed(error))
            }
        }
    }

    /// `status` runs the Hub program in this app, so its version says nothing about a service
    /// that an update has not restarted: a loaded one is asked itself.
    private func askServiceVersion(loaded: HubServiceLoadState, completion: @escaping (String?) -> Void) {
        guard let serviceVersionReader, case .loaded = loaded else { completion(nil); return }
        serviceVersionReader(configPath, completion)
    }

    private func beginRefreshRequest() -> UInt64 {
        refreshRequestLock.lock()
        defer { refreshRequestLock.unlock() }
        newestRefreshRequest &+= 1
        return newestRefreshRequest
    }

    private func isNewestRefreshRequest(_ request: UInt64) -> Bool {
        refreshRequestLock.lock()
        defer { refreshRequestLock.unlock() }
        return request == newestRefreshRequest
    }

    private func recordStatusFailure(_ code: String, installed: Bool) {
        guard lastStatusFailureCode != code else { return }
        lastStatusFailureCode = code
        HubAppLog.shared.record("status.failed", category: "dashboard", level: "WARN",
                                fields: [
                                    "error_code": code,
                                    "service_installed": installed ? "true" : "false"
                                ])
    }

    /// Stops the Hub, turns it off for login, and removes its LaunchAgent file. Data,
    /// configuration and logs stay.
    func removeBackgroundService(completion: @escaping (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard developmentConfiguration == nil else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.service.remove_development_refused",
                             fallback: "A source-run development Hub cannot remove the production service.")
            )))
            return
        }
        guard let op = admit(.remove, completion: completion) else { return }
        let started = Date()
        HubAppLog.shared.record("remove.requested", category: "service")
        runServiceCommand(op, ["service", "remove"]) { [self] result in
            switch result {
            case .success:
                HubAppLog.shared.record("remove.completed", category: "service", fields: [
                    "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000))
                ])
                refresh { _ in op.finish(.success(()), completion: completion) }
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    /// True once Delete Hub and Data has started: windows stay non-restorable.
    var hubDeletionStarted: Bool {
        let state = lifecycle.capabilities.state
        return state == .deleting || lifecycle.deletionCompleted
    }

    /// True once the data step has run: the transition may be left by Quit alone.
    var hubDeletionCompleted: Bool { lifecycle.deletionCompleted }


    /// Delete Hub and Data (section 2.3.10.4): pause status reads, then the service
    /// controller's ordered stop, plist removal and data step.
    func deleteHubAndData(completion: @escaping (Result<HubDataRemovalReport, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard developmentConfiguration == nil else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.service.delete_development_refused",
                             fallback: "A source-run development Hub cannot delete the production service or its data.")
            )))
            return
        }
        // D is acquired before the status pause. The barrier is installed under the same
        // lock, so a preference write racing the Delete is refused or finishes first.
        guard let op = admit(.delete, phase: "admitted",
                             barrier: { [restorationBarrier] in restorationBarrier.install() },
                             refused: { refusal in
            HubAppLog.shared.record("delete.refused", category: "service", level: "WARN",
                                    fields: ["error_code": Self.refusalCode(refusal)])
            let message: String
            switch refusal {
            case .busy(.diagnostics):
                message = HubL10n.text("hub.dataRemoval.diagnostics_running",
                                       fallback: "The Hub's diagnostics are running. Nothing was changed. Try again when they have finished.")
            case .deleting, .deleted, .busy(.delete):
                message = HubL10n.text("hub.dataRemoval.already_started",
                                       fallback: "Delete Hub and Data has already started. Nothing was changed.")
            default:
                message = refusal.userMessage
            }
            completion(.failure(HubActionError.commandFailed(message)))
        }) else { return }
        restorationBarrier.applyToExistingWindows()
        HubAppLog.shared.record("delete.requested", category: "service")
        let started = Date()
        // A refusal before the data step: reads resume, the barrier lifts, the status is
        // refreshed, and only then does the lifecycle open again.
        let refuse: (Error) -> Void = { [self] error in
            statusLifecycle.resume()
            restorationBarrier.remove()
            HubAppLog.shared.record("delete.refused", category: "service", level: "WARN",
                                    fields: ["error_code": HubAppLog.errorCode(error)])
            refresh { _ in op.finish(.failure(error), completion: completion) }
        }
        DispatchQueue.global(qos: .userInitiated).async { [self] in
            op.phase("status-pause")
            guard statusLifecycle.pause(waitingUpTo: statusPauseBound) else {
                DispatchQueue.main.async {
                    refuse(HubActionError.commandFailed(
                        HubL10n.text("hub.dataRemoval.reads_busy",
                                     fallback: "The app is still reading the Hub's status. Nothing was changed. Try again in a moment.")))
                }
                return
            }
            op.phase("service")
            op.deleteHubAndData { result in
                DispatchQueue.main.async {
                    switch result {
                    case let .success(report):
                        // The data step has run: no refresh, no resumed reads, no later owner.
                        HubAppLog.shared.record("delete.completed", category: "service", fields: [
                            "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000))
                        ])
                        op.finish(.success(report), terminal: .deleted, completion: completion)
                    case let .failure(error):
                        refuse(error)
                    }
                }
            }
        }
    }

    /// Launch-time reconciliation of the LaunchAgent file with the bundled program
    /// (D-E7). A no-op under a test host, in preview, in development, and before the
    /// file exists. A changed file on a loaded job restarts it, now or, when that fails, at
    /// the next launch; an unloaded job is never started. Failures are logged and shown as
    /// a status diagnostic, never as a modal.
    func reconcileLaunchAgent(completion: (() -> Void)? = nil) {
        guard !isTestHost, !previewMode, developmentConfiguration == nil,
              let launchAgent, launchAgent.isInstalled else {
            completion?()
            return
        }
        // L is acquired before the writer step. While another owner holds the lifecycle the
        // request is deferred (coalesced) and re-evaluated when it is idle again.
        switch lifecycle.acquire(.reconcile, phase: "writer") {
        case let .failure(refusal):
            guard case .busy = refusal else { completion?(); return }
            deferReconcile(completion)
        case let .success(token):
            let op = makeOperation(token)
            // The writer step and any restart run as one operation of the service
            // controller, serialised with every other lifecycle operation.
            // F7-2: it is a registered child, so a restart whose preflight cannot be shown gone keeps the owner.
            op.track({ (done: @escaping (HubReconcileOutcome) -> Void) in
                serviceRunner.reconcile(owner: token, ensure: { try launchAgent.ensureInstalled(requireConfig: false) },
                                        completion: done)
            }, stale: .completed) { [self] outcome in
                switch outcome {
                case .completed: owedRestart.settleDefinition()
                case let .writerFailed(error): recordServiceDiagnostic(error, event: "reconcile.failed")
                case let .restartFailed(error): recordServiceDiagnostic(error, event: "reconcile.restart_failed")
                case let .stateCheckFailed(error): recordServiceDiagnostic(error, event: "reconcile.state_check_failed")
                }
                op.settle { completion?() }
            }
        }
    }

    /// Launch recovery of a Hub that this app paused and could not start again, because it
    /// crashed or was closed by force. Run after the reconciliation. A Hub that runs, or
    /// that a Stop has left off since, is not touched; a start that fails stays owed.
    func resumePausedHub(completion: (() -> Void)? = nil) {
        guard !previewMode, developmentConfiguration == nil, owedRestart.resumeOwed,
              isServiceInstalled, !hasPendingMigrationHandover,
              let op = admit(.start, phase: "resume", refused: { _ in }) else {
            completion?()
            return
        }
        HubAppLog.shared.record("resume.requested", category: "service")
        let finish: (Error?) -> Void = { [self] error in
            if let error {
                recordServiceDiagnostic(HubActionError.keepingQuiescence(of: error, in: HubActionError.commandFailed(
                    HubL10n.format("hub.service.resume_failed",
                                   fallback: "Hub was paused by this app and could not be started again: %1$@ Choose Start Hub.",
                                   arguments: [HubActionError.settingQuiescenceAside(error).localizedDescription])
                )), event: "resume.failed")
            }
            DispatchQueue.main.async { op.settle { completion?() } }
        }
        op.loadedState { [self] state in
            switch state {
            case .loaded:
                owedRestart.settleResume()
                finish(nil)
            case let .unknown(error):
                finish(error)
            case .unloaded:
                verifyHistoryOnlyStartPolicy(op) { [self] policy in
                    if case let .failure(error) = policy { finish(error); return }
                    runServiceCommand(op, ["service", "start"]) { started in
                        if case let .failure(error) = started { finish(error) } else { finish(nil) }
                    }
                }
            }
        }
    }

    private func deferReconcile(_ completion: (() -> Void)?) {
        deferredLock.lock()
        deferredReconciles.append((completion, lifecycle.intentGeneration))
        deferredLock.unlock()
    }

    /// A deferred request runs only if no Stop, Remove, Delete or termination was admitted
    /// since it was made; it then reacquires and re-evaluates installation and load state.
    private func drainDeferredReconciles() {
        deferredLock.lock()
        let entries = deferredReconciles
        deferredReconciles.removeAll()
        deferredLock.unlock()
        guard !entries.isEmpty else { return }
        let current = lifecycle.intentGeneration
        let live = entries.filter { $0.intent == current }
        entries.filter { $0.intent != current }.forEach { $0.completion?() }
        guard !live.isEmpty else { return }
        reconcileLaunchAgent { live.forEach { $0.completion?() } }
    }

    private func discardDeferredReconciles() {
        deferredLock.lock()
        let entries = deferredReconciles
        deferredReconciles.removeAll()
        deferredLock.unlock()
        entries.forEach { $0.completion?() }
    }

    private func recordServiceDiagnostic(_ error: Error, event: String) {
        HubAppLog.shared.record(event, category: "service", level: "WARN",
                                fields: ["error_code": HubAppLog.errorCode(error)])
        DispatchQueue.main.async { self.serviceDiagnostic = error.localizedDescription }
    }

    /// A restart duty is outstanding while a record shows the job loaded or an action
    /// still owes its restart; Quit waits for it.
    var restartDutyOutstanding: Bool { serviceRunner.restartDutyOutstanding }

    func whenRestartDutySettled(_ callback: @escaping () -> Void) {
        serviceRunner.whenRestartDutySettled(callback)
    }

    func signOutTeslaAccount(completion: @escaping (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard !hasPendingMigrationHandover else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.1486.555", fallback: "Finish or cancel the source application migration handover before signing out.")
            )))
            return
        }
        // O is acquired before the persistent Stop (or, with no installed service, before
        // the control command) and held through the final refresh.
        guard let op = admit(.signOut, phase: "stop", completion: completion) else { return }
        HubAppLog.shared.record("sign_out.requested", category: "account")
        let signOut = { [self] in
            op.phase("control")
            op.run(["--config", configPath.path, "control", "sign-out"]) { [self] result in
                DispatchQueue.main.async {
                    switch result {
                    case .success:
                        HubAppLog.shared.record("sign_out.completed", category: "account")
                        self.refresh { _ in op.finish(.success(()), completion: completion) }
                    case let .failure(error):
                        HubAppLog.shared.record("sign_out.failed", category: "account", level: "ERROR",
                                                fields: ["error_code": HubAppLog.errorCode(error)])
                        self.refresh { _ in
                            op.finish(.failure(HubActionError.commandFailed(
                                HubL10n.format("hub.HubController.1504.567", fallback: "Disconnect did not finish cleanly. Hub status was refreshed; check whether the account is still connected. %1$@", arguments: [String(describing: error.localizedDescription)])
                            )), completion: completion)
                        }
                    }
                }
            }
        }
        // A signed-out Hub must not relaunch and fail its preflight at every login:
        // a persistent stop first, and the sign-out is abandoned when it fails.
        guard isServiceInstalled else { signOut(); return }
        op.service(["service", "stop"]) { [self] stopResult in
            switch stopResult {
            case .success:
                signOut()
            case let .failure(error):
                HubAppLog.shared.record("sign_out.stop_failed", category: "account", level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(error)])
                DispatchQueue.main.async {
                    self.refresh { _ in
                        op.finish(.failure(HubActionError.commandFailed(
                            HubL10n.format("hub.service.sign_out_stop_failed",
                                           fallback: "The Hub could not be stopped, so the account was not disconnected: %1$@",
                                           arguments: [String(describing: error.localizedDescription)])
                        )), completion: completion)
                    }
                }
            }
        }
    }

    func checkSourceCompatibility(source: String,
                                     carID: String,
                                     passwordFile: String,
                                     acceptSchemaEvidence: Bool,
                                     historyOnly: Bool = false,
                                     prepareHistoryProfile: Bool = false,
                                     completion: @escaping (Result<HubSourceCheckResult, Error>) -> Void) {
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

    private func compatibilityArguments(source: String,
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

    private func runCompatibilityCheck(_ op: HubLifecycleOperation,
                                       arguments: [String],
                                       historyOnly: Bool,
                                       completion: @escaping (Result<HubSourceCheckResult, Error>) -> Void) {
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

    func importSourceOnline(source: String,
                               carID: String,
                               passwordFile: String,
                               acceptSchemaEvidence: Bool,
                               awaitingTakeover: Bool = false,
                               progress: @escaping (HubMigrationProgress) -> Void = { _ in },
                               completion: @escaping (Result<Void, Error>) -> Void) {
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

    func importSourceHistoryOnlyOnline(source: String,
                                          carID: String,
                                          passwordFile: String,
                                          acceptSchemaEvidence: Bool,
                                          progress: @escaping (HubMigrationProgress) -> Void = { _ in },
                                          completion: @escaping (Result<Void, Error>) -> Void) {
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
    func importHistoryAfterWindows(source: String,
                                   carID: String,
                                   passwordFile: String,
                                   acceptSchemaEvidence: Bool,
                                   progress: @escaping (HubMigrationProgress) -> Void = { _ in },
                                   completion: @escaping (Result<Void, Error>) -> Void) {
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

    private func runImportAfterWindows(_ op: HubLifecycleOperation,
                                       source: String,
                                       carID: String,
                                       passwordFile: String,
                                       importConfig: String,
                                       progress: @escaping (HubMigrationProgress) -> Void,
                                       completion: @escaping (Result<Void, Error>) -> Void) {
        let finish: (Result<Void, Error>) -> Void = { result in
            DispatchQueue.main.async { completion(result) }
        }
        let installed = isServiceInstalled
        let begin = { [self] (wasLoaded: Bool) in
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

    private func runHistoryOnlyMigrate(_ op: HubLifecycleOperation,
                                       source: String,
                                       carID: String,
                                       passwordFile: String,
                                       progress: @escaping (HubMigrationProgress) -> Void,
                                       completion: @escaping (Result<Void, Error>) -> Void) {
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
                self.lastImportSummary = HubImportSummary.parse(output: output)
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
    private func settleImportAfterWindows(_ op: HubLifecycleOperation,
                                          outcome: Result<Void, Error>,
                                          wasLoaded: Bool,
                                          importRan: Bool = true,
                                          finish: @escaping (Result<Void, Error>) -> Void) {
        if var record = pendingImportRecovery {
            record.phase = "restart"
            try? writeImportRecovery(record)
        }
        let report: (Error?) -> Void = { [self] restartError in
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
    private func confirmServing(_ op: HubLifecycleOperation, completion: @escaping (Error?) -> Void) {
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

    private func writeImportRecovery(_ record: HubImportRecoveryRecord) throws {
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
    private func retireImportRecovery(event: String = "import.recovery.retired") -> Bool {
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
    func recoverInterruptedImport(completion: (() -> Void)? = nil) {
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
        let done: (Error?) -> Void = { [self] error in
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
    private func retireImportRecoveryAfterConfirmedStart() {
        guard hasPendingImportRecovery else { return }
        _ = retireImportRecovery()
    }

    /// An explicit, successful Stop Hub supersedes an import's owed restart, so a later
    /// launch leaves Hub stopped. The error when the record could not be removed.
    private func cancelImportRestartAfterStop() -> Error? {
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

    private static func syncFolder(_ folder: URL) throws {
        let descriptor = Darwin.open(folder.path, O_RDONLY | O_CLOEXEC | O_DIRECTORY)
        guard descriptor >= 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        defer { Darwin.close(descriptor) }
        guard fsync(descriptor) == 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
    }

    // MARK: History-only import configuration

    private static var unsupportedImportConfig: Error {
        HubActionError.commandFailed(
            HubL10n.text("hub.importAfterWindows.unsupportedConfig", fallback: "Hub's configuration writes collector settings in a form the import cannot rewrite safely. Nothing was changed.")
        )
    }

    // MARK: Pair a phone (DEC-152)

    /// This Mac's Bonjour name; tests replace it.
    var localHostNameProvider: () -> String? = {
        SCDynamicStoreCopyLocalHostName(nil) as String?
    }

    /// This Mac's private IPv4 addresses, best first; tests replace it.
    var privateIPv4AddressesProvider: () -> [String] = HubLocalNetwork.privateIPv4Addresses

    /// `<name>.local` for a Bonjour name the Hub accepts: one label of lowercase
    /// letters, digits and hyphens. Anything else is nil.
    static func lanHostName(from localHostName: String?) -> String? {
        guard let name = localHostName?.lowercased(), !name.isEmpty, name.count <= 63,
              !name.hasPrefix("-"), !name.hasSuffix("-"),
              name.unicodeScalars.allSatisfy({ ("a"..."z").contains($0) || ("0"..."9").contains($0) || $0 == "-" })
        else { return nil }
        return name + ".local"
    }

    /// The `lan-tls` options for this Hub. A Hub that collects listens on every address under
    /// this Mac's local name. A history-only Hub may open one private address only: the one
    /// it already serves while this Mac still has it, else the best one now, which needs a
    /// new identity when another address had one.
    private func lanTLSOptions() throws -> [String] {
        guard let content = try readConfigIfPresent(), HubConfigEditor.isHistoryOnly(content) else {
            guard let host = Self.lanHostName(from: localHostNameProvider()) else {
                throw HubPairingRefusal(message:
                    HubL10n.text("hub.pairing.noLocalName", fallback: "This Mac has no usable local network name. Set one in System Settings, General, Sharing, Local hostname."))
            }
            return ["--host", host]
        }
        let addresses = privateIPv4AddressesProvider()
        let served = HubConfigEditor.string(at: ["tls", "public_url"], in: content)
            .flatMap(URLComponents.init(string:))
        let port = served.map { ["--port", String($0.port ?? 443)] } ?? []
        if let address = served?.host, addresses.contains(address) {
            return ["--listen-ip", address] + port
        }
        guard let address = addresses.first else {
            throw HubPairingRefusal(message:
                HubL10n.text("hub.pairing.noPrivateAddress", fallback: "This Mac has no private IPv4 address that a phone could reach. Connect it to your home network, then try again."))
        }
        return ["--listen-ip", address] + port + (served == nil ? [] : ["--renew"])
    }

    /// The `status` of a `lan-tls` report: `created`, `renewed` or `existing`.
    static func lanTLSStatus(from output: String) -> String? {
        for line in output.split(whereSeparator: { $0.isNewline }).reversed() {
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let status = root["status"] as? String,
                  ["created", "renewed", "existing"].contains(status) else { continue }
            return status
        }
        return nil
    }

    /// Pair a phone: sets up the LAN TLS identity when none is configured (`lan-tls`,
    /// then a restart so the Hub listens on it), then asks the running Hub for one
    /// single-use pairing link. The link is handed to the caller only: it is never
    /// logged, written or kept by the controller.
    func pairPhone(completion: @escaping (Result<HubPairingInvitation, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard snapshot.health == .running else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.pairing.notRunning", fallback: "Start Hub before pairing a phone.")
            )))
            return
        }
        let lanTLS: [String]
        do { lanTLS = try lanTLSOptions() } catch {
            completion(.failure(error))
            return
        }
        guard let op = admit(.restart, phase: "tls", completion: completion) else { return }
        HubAppLog.shared.record("pairing.requested", category: "pairing")
        let finish: (Result<HubPairingInvitation, Error>) -> Void = { result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    HubAppLog.shared.record("pairing.link_ready", category: "pairing")
                case let .failure(error):
                    HubAppLog.shared.record("pairing.failed", category: "pairing", level: "ERROR",
                                            fields: ["error_code": HubAppLog.errorCode(error)])
                }
                op.finish(result, completion: completion)
            }
        }
        let requestLink = { [self] in
            op.phase("pair")
            op.run(["--config", configPath.path, "control", "pair", "--json"]) { result in
                switch result {
                case let .success(output):
                    guard let invitation = HubPairingInvitation.parse(output) else {
                        finish(.failure(HubActionError.commandFailed(
                            HubL10n.text("hub.pairing.unreadable", fallback: "Hub did not return a pairing link. Try again.")
                        )))
                        return
                    }
                    finish(.success(invitation))
                case let .failure(error):
                    finish(.failure(error))
                }
            }
        }
        // The link is requested only from a Hub confirmed serving the configuration on
        // disk, so its TLS listener is the one the link names. A Hub still serving an
        // older configuration (an earlier restart failed or was interrupted) is
        // restarted first, whether this run created the identity or found it.
        let restartThenLink = { [self] in
            op.phase("restart")
            op.service(["service", "restart"]) { [self] restart in
                if case let .failure(error) = restart {
                    finish(.failure(HubActionError.commandFailed(
                        HubL10n.format("hub.pairing.restartFailed", fallback: "The local network identity is set up, but Hub did not restart: %1$@", arguments: [String(describing: HubActionError.settingQuiescenceAside(error).localizedDescription)])
                    )))
                    return
                }
                confirmServing(op) { error in
                    if let error {
                        finish(.failure(HubActionError.commandFailed(
                            HubL10n.format("hub.pairing.notServing", fallback: "Hub restarted but did not confirm it is serving the local network identity: %1$@", arguments: [String(describing: HubActionError.settingQuiescenceAside(error).localizedDescription)])
                        )))
                        return
                    }
                    requestLink()
                }
            }
        }
        op.run(["--config", configPath.path, "lan-tls"] + lanTLS) { [self] result in
            switch result {
            case let .success(output):
                switch Self.lanTLSStatus(from: output) {
                case "existing":
                    op.phase("confirm")
                    op.run(Self.servingCheckArguments(configPath: configPath, waitSeconds: 5)) { check in
                        if case let .success(answer) = check, Self.isServingReport(answer) {
                            requestLink()
                        } else {
                            HubAppLog.shared.record("pairing.listener_stale", category: "pairing")
                            restartThenLink()
                        }
                    }
                case "created", "renewed":
                    HubAppLog.shared.record("pairing.lan_tls_created", category: "pairing")
                    restartThenLink()
                default:
                    finish(.failure(HubActionError.commandFailed(
                        HubL10n.text("hub.pairing.tlsUnreadable", fallback: "Hub could not report its local network identity.")
                    )))
                }
            case let .failure(error):
                finish(.failure(error))
            }
        }
    }

    /// SSH preparation (R-E1F6-9): admitted before any tunnel or temporary directory
    /// exists. The connection is a registered child; whatever it produces is accounted
    /// for here even if the window that asked has gone. The prepared session is then an
    /// idle, registered session with its own directory lease, not an active owner.
    func connectMigrationServer(host: String,
                                user: String,
                                port: Int,
                                authentication: SourceSSHAuthentication,
                                usePasswordlessSudo: Bool,
                                completion: @escaping (Result<SourceServerImportSession, Error>) -> Void)
        -> HubMigrationPreparation? {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return nil }
        guard let op = admit(.migration, phase: "ssh-preparation", completion: completion) else { return nil }
        let preparation = HubMigrationPreparation()
        let connector = migrationConnector
        op.track({ (done: @escaping (Result<SourceServerImportSession, Error>) -> Void) in
            connector(host, user, port, authentication, usePasswordlessSudo, done)
        }, stale: .failure(HubActionError.commandFailed(
            HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))),
        completion: { [self] result in
            switch result {
            case let .success(session):
                guard !preparation.isCancelled else {
                    // The window that asked is gone: nothing is left running or on disk.
                    session.close()
                    op.settle {}
                    return
                }
                registerMigrationSession(session)
                op.finish(.success(session), completion: completion)
            case let .failure(error):
                op.finish(.failure(error)) { (outcome: Result<SourceServerImportSession, Error>) in
                    if !preparation.isCancelled { completion(outcome) }
                }
            }
        })
        return preparation
    }

    // MARK: Source stop check and token takeover (M09-T05)

    /// Runs the stop check over the import tunnel's own SSH connection (its control socket):
    /// no prompt. If multiplexing fails, OpenSSH may try ordinary batch authentication.
    /// Only an explicit stopped answer is accepted; a socket alone does not prove liveness.
    static let sshSourceStopChecker: HubSourceStopChecker = { request, completion in
        guard let socket = SourceStopCheck.controlSocket(inSessionDirectory: request.sessionDirectory) else {
            completion(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.sourceTakeover.stopCheckNoConnection",
                fallback: "The connection to the source server has closed. Connect to the server again."))))
            return
        }
        let arguments = SourceStopCheck.arguments(controlSocket: socket,
                                                  destination: request.destination,
                                                  port: request.port,
                                                  usePasswordlessSudo: request.usePasswordlessSudo)
        SourceServerImporter.sshDiscoveryRunner(arguments, SourceStopCheck.script, [:]) { result in
            completion(result.flatMap { output in Result { try SourceStopCheck.parse(output) } })
        }
    }

    /// Checks that the source application's container is stopped, over the existing SSH and
    /// Docker route of the prepared session. Reads container state and variable names only.
    /// The completion runs on the main queue.
    func checkSourceStopped(session: SourceServerImportSession,
                            host: String,
                            user: String,
                            port: Int,
                            usePasswordlessSudo: Bool,
                            completion: @escaping (Result<SourceRunState, Error>) -> Void) {
        let deliver: (Result<SourceRunState, Error>) -> Void = { result in
            if Thread.isMainThread { completion(result) } else { DispatchQueue.main.async { completion(result) } }
        }
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        guard host.range(of: #"^[A-Za-z0-9._:%-]+$"#, options: .regularExpression) != nil,
              !host.hasPrefix("-"),
              user.isEmpty || user.range(of: #"^[A-Za-z_][A-Za-z0-9_-]*$"#, options: .regularExpression) != nil,
              (1...65535).contains(port) else {
            deliver(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.OnboardingWindowController.1631.2105",
                fallback: "Enter the source application server, SSH user, and port."))))
            return
        }
        guard let op = admit(.migration, phase: "source-stop-check", completion: deliver) else { return }
        let request = HubSourceStopCheckRequest(
            sessionDirectory: session.passwordFile.deletingLastPathComponent(),
            destination: user.isEmpty ? host : "\(user)@\(host)",
            port: port,
            usePasswordlessSudo: usePasswordlessSudo)
        let checker = sourceStopChecker
        op.track({ (done: @escaping (Result<SourceRunState, Error>) -> Void) in
            checker(request, done)
        }, stale: .failure(HubActionError.commandFailed(
            HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))),
        completion: { result in
            switch result {
            case let .success(state):
                HubAppLog.shared.record("source_stop_check.completed", category: "history_import",
                                        fields: ["source_running": state == .running ? "true" : "false"])
            case let .failure(error):
                HubAppLog.shared.record("source_stop_check.failed", category: "history_import",
                                        level: "WARN", fields: ["error_code": HubAppLog.errorCode(error)])
            }
            op.finish(result, completion: deliver)
        })
    }

    /// Takes over the source application's stored Tesla login after a successful import
    /// (`take-over-source-token`, M09-T04). The encryption key and the database password
    /// travel only on the command's standard input, as one JSON object with exactly
    /// `postgresPassword` and `encryptionKey`; neither is written, logged or kept here. A
    /// failure leaves the imported history as it is. The completion runs on the main queue.
    func takeOverSourceToken(session: SourceServerImportSession,
                             encryptionKey: String,
                             completion: @escaping (Result<Void, Error>) -> Void) {
        let deliver: (Result<Void, Error>) -> Void = { result in
            if Thread.isMainThread { completion(result) } else { DispatchQueue.main.async { completion(result) } }
        }
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        guard !encryptionKey.isEmpty else {
            deliver(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.sourceTakeover.keyRequired",
                fallback: "Enter the source application's encryption key."))))
            return
        }
        let standardInput: HubSensitiveInput
        do {
            try Self.validateMigrationSource(session.source)
            guard var passwordData = HubAppLog.regularFileData(of: session.passwordFile, maximumBytes: 4_096),
                  !passwordData.isEmpty else {
                throw HubActionError.commandFailed(HubL10n.text("hub.sourceTakeover.connectionClosed",
                    fallback: "The connection to the source server has closed. Connect to the server again."))
            }
            defer { passwordData.resetBytes(in: 0..<passwordData.count) }
            standardInput = try Self.sourceTakeoverInput(
                postgresPassword: String(decoding: passwordData, as: UTF8.self), encryptionKey: encryptionKey)
        } catch { deliver(.failure(error)); return }
        guard let op = admit(.migration, phase: "takeover", completion: deliver) else {
            standardInput.wipe()
            return
        }
        let arguments = ["--config", configPath.path, "take-over-source-token",
                         "--source", session.source, "--accept-source-stopped"]
        op.run(arguments, sensitiveInput: standardInput) { [self] result in
            standardInput.wipe()
            // An unreaped command may still commit. Do not race it with a status read.
            if case let .failure(error) = result, HubActionError.pendingQuiescence(of: error) != nil {
                acceptTakeoverStatus(.unknown, reading: beginTakeoverStatusReading())
                op.finish(.failure(error), completion: deliver)
                return
            }
            let reading = beginTakeoverStatusReading()
            op.run(["--config", configPath.path, "status"]) { [self] statusResult in
                applyTakeoverStatus(statusResult, reading: reading)
                if sourceTakeoverStatus.hasLogin {
                    do {
                        try advanceTakeoverPhase(to: .awaitingVerification)
                        op.finish(.success(()), completion: deliver)
                    } catch { op.finish(.failure(error), completion: deliver) }
                } else {
                    let refusal: Error
                    if case let .failure(error) = result { refusal = HubSourceTakeoverRefusal.from(error) }
                    else { refusal = HubSourceTakeoverRefusal(code: "takeover_failed",
                        message: HubSourceTakeoverRefusal.message(code: "takeover_failed")) }
                    op.finish(.failure(refusal), completion: deliver)
                }
            }
        }
    }

    static func sourceTakeoverInput(postgresPassword: String, encryptionKey: String) throws -> HubSensitiveInput {
        var data = try JSONSerialization.data(
            withJSONObject: ["postgresPassword": postgresPassword, "encryptionKey": encryptionKey], options: [.sortedKeys])
        return HubSensitiveInput(&data)
    }

    // A refresh may have sampled status before a take-over committed, then finish
    // after its reconciliation. Order all status reads at launch, across both writers.
    private let takeoverStatusLock = NSLock()
    private var takeoverStatus: HubSourceTakeoverStatus = .unknown
    private var nextTakeoverReading: UInt64 = 0
    private var acceptedTakeoverReading: UInt64 = 0

    var sourceTakeoverStatus: HubSourceTakeoverStatus {
        takeoverStatusLock.lock(); defer { takeoverStatusLock.unlock() }
        return takeoverStatus
    }

    private func beginTakeoverStatusReading() -> UInt64 {
        takeoverStatusLock.lock(); defer { takeoverStatusLock.unlock() }
        nextTakeoverReading &+= 1
        return nextTakeoverReading
    }

    private func acceptTakeoverStatus(_ status: HubSourceTakeoverStatus, reading: UInt64) {
        takeoverStatusLock.lock(); defer { takeoverStatusLock.unlock() }
        guard reading >= acceptedTakeoverReading else { return }
        acceptedTakeoverReading = reading
        takeoverStatus = status
    }

    private func applyTakeoverStatus(_ result: Result<String, Error>, reading: UInt64) {
        guard case let .success(output) = result,
              let root = try? JSONSerialization.jsonObject(with: Data(output.utf8)) as? [String: Any] else {
            acceptTakeoverStatus(.unknown, reading: reading)
            return
        }
        acceptTakeoverStatus(.read(legacy: root["legacyCredentials"] as? [String: Any]), reading: reading)
    }

    func reconcileSourceTakeover(completion: @escaping (Result<Void, Error>) -> Void) {
        guard let op = admit(.migration, phase: "takeover-status", completion: completion) else { return }
        let reading = beginTakeoverStatusReading()
        op.run(["--config", configPath.path, "status"]) { [self] result in
            applyTakeoverStatus(result, reading: reading)
            if sourceTakeoverStatus == .unknown {
                op.finish(.failure(HubActionError.commandFailed(HubL10n.text("hub.sourceTakeover.statusUnavailable",
                    fallback: "Hub could not confirm whether the login was taken over. Keep the source application stopped and check again."))), completion: completion)
            } else {
                op.finish(.success(()), completion: completion)
            }
        }
    }

    func advanceTakeoverPhase(to phase: HubMigrationHandoverPhase) throws {
        guard var handover = migrationHandoverState else { return }
        handover.phase = phase
        try writeMigrationHandoverMarker(handover)
    }

    private func sourceTakeoverAccountText(legacy: [String: Any]?, reading: UInt64) -> String? {
        acceptTakeoverStatus(.read(legacy: legacy), reading: reading)
        return sourceTakeoverStatus.accountText
    }

    private func prepareOnlineMigration(_ op: HubLifecycleOperation,
                                        source: String,
                                        carID: String,
                                        passwordFile: String,
                                        historyOnly: Bool,
                                        awaitingTakeover: Bool = false,
                                        progress: @escaping (HubMigrationProgress) -> Void,
                                        completion: @escaping (Result<Void, Error>) -> Void) {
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
        let finish: (Result<Void, Error>) -> Void = { result in
            DispatchQueue.main.async { completion(result) }
        }
        let abortBeforeImport: (Error) -> Void = { [self] error in
            finish(.failure(recoverFailedImport(error, originalConfig: originalConfig,
                                                earlierHandover: earlierHandover)))
        }
        let failStartedImport: (Error) -> Void = { error in
            finish(.failure(Self.migrationStoppedError(error)))
        }
        let runImport = { [self] in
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
                        lastImportSummary = HubImportSummary.parse(output: output)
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

    func importSource(source: String,
                         carID: String,
                         passwordFile: String,
                         acceptSchemaEvidence: Bool,
                         completion: @escaping (Result<Void, Error>) -> Void) {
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

    func configureTeslaAccount(grant: TeslaAuthCodeGrant,
                               vehicleID: Int64? = nil,
                               completion: @escaping (Result<Void, Error>) -> Void) {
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
    static func finishOwnerSignIn(_ op: HubLifecycleOperation,
                                              _ result: Result<Void, Error>,
                                              completion: @escaping (Result<Void, Error>) -> Void) {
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
    func beginLegacySignIn() -> Result<HubAccountSignIn, Error> {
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
    fileprivate func requireOpenCollectionWindow(_ op: HubLifecycleOperation,
                                                 completion: @escaping (Result<Void, Error>) -> Void) {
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
    func observeCollectionWindow(completion: @escaping (CollectionWindowOutcome) -> Void) {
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

    private var ownerSignInStartReceiptURL: URL {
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

    private func writeOwnerSignInStartReceipt(_ stage: OwnerSignInStartStage) throws {
        let data = try JSONSerialization.data(withJSONObject: ["stage": stage.rawValue], options: [.sortedKeys])
        try data.write(to: ownerSignInStartReceiptURL, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: NSNumber(value: 0o600)],
                                              ofItemAtPath: ownerSignInStartReceiptURL.path)
    }

    private func removeOwnerSignInStartReceipt() throws {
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

    private var ownerSignInStartIsPossible: Bool {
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
    fileprivate func requireOpenCollectionWindowForOwnerSignIn(
        _ op: HubLifecycleOperation,
        completion: @escaping (Result<Void, Error>) -> Void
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
    private func prepareImportedHistoryOwnerSignIn(_ op: HubLifecycleOperation,
                                                    completion: @escaping (Result<Void, Error>) -> Void) {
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
                op.track({ (done: @escaping (Result<Void, Error>) -> Void) in
                    importedHistoryHealthCheck(configPath, done)
                }, stale: .failure(HubActionError.preview)) { health in
                    if case let .failure(error) = health { completion(.failure(error)); return }
                    requireOpenCollectionWindow(op, completion: completion)
                }
            }
        }
    }

    /// Use the existing HTTPS endpoint parser and certificate trust policy, but healthz
    /// rather than collector readiness: the imported Hub has no login yet.
    static func waitForSignInHealth(configPath: URL,
                                    completion: @escaping (Result<Void, Error>) -> Void) {
        waitForSignInHealth(configPath: configPath, sessionConfiguration: .ephemeral,
                            timeout: 45, completion: completion)
    }

    // Transport seam: tests exercise the production parser and request, without a listener.
    static func waitForSignInHealth(configPath: URL, sessionConfiguration: URLSessionConfiguration,
                                    timeout: TimeInterval,
                                    completion: @escaping (Result<Void, Error>) -> Void) {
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
        func probe() {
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
    static func readServiceVersion(configPath: URL, completion: @escaping (String?) -> Void) {
        readServiceVersion(configPath: configPath, sessionConfiguration: .ephemeral, completion: completion)
    }

    static func readServiceVersion(configPath: URL, sessionConfiguration: URLSessionConfiguration,
                                   completion: @escaping (String?) -> Void) {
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

    private func refuseOwnerSignInStart(_ error: Error, reason: String,
                                        completion: @escaping (Result<Void, Error>) -> Void) {
        HubAppLog.shared.record("sign_in_start.refused", category: "service", level: "WARN",
                                fields: ["reason": reason, "error_code": HubAppLog.errorCode(error)])
        completion(.failure(error))
    }

    private func handoverRefusal() -> Error? {
        guard hasPendingMigrationHandover else { return nil }
        HubAppLog.shared.record("service.rejected", category: "service", level: "WARN",
                                fields: ["action": "start", "reason": "handover_pending"])
        return HubActionError.commandFailed(
            HubL10n.text("hub.HubController.2457.838", fallback: "Finish the source application handover before starting Hub."))
    }

    /// Confirmed absence: the configuration, then the receipt, then the Start.
    private func beginOwnerSignInStart(_ op: HubLifecycleOperation,
                                       completion: @escaping (Result<Void, Error>) -> Void) {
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
    private func resumeOwnerSignInStart(_ op: HubLifecycleOperation, stage: OwnerSignInStartStage,
                                        completion: @escaping (Result<Void, Error>) -> Void) {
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
    private func startOwnerSignInHub(_ op: HubLifecycleOperation,
                                     completion: @escaping (Result<Void, Error>) -> Void) {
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

    private enum OwnerSignInWindowAnswer {
        case answered(Result<String, Error>)
        case unanswered(Error)
    }

    /// Asks `window status` until the started service answers, within the startup deadline.
    /// Each request is sent only before the deadline and is bounded by what is left of it; an
    /// answer that arrives after the deadline counts as none. Only "not running" and "no control
    /// channel" mean the service has not answered yet.
    private func awaitOwnerSignInWindowAnswer(_ op: HubLifecycleOperation,
                                              deadline: Date,
                                              attemptsRemaining: Int,
                                              completion: @escaping (OwnerSignInWindowAnswer) -> Void) {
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
    private func withdrawOwnerSignInStart(_ op: HubLifecycleOperation, _ error: Error, reason: String,
                                          completion: @escaping (Result<Void, Error>) -> Void) {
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
    private func withdrawalFailure(_ removeError: Error) -> Error {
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
    fileprivate func performOwnerSignIn(_ op: HubLifecycleOperation,
                                        grant: TeslaAuthCodeGrant,
                                        vehicleID: Int64?,
                                        resuming: HubOwnerDiscoveryRetry? = nil,
                                        completion: @escaping (Result<Void, Error>) -> Void) {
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
        let finish: (Result<Int, Error>) -> Void = { [self] result in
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
    var canRetryOwnerDiscovery: Bool {
        guard let retry = ownerDiscoveryRetry else { return false }
        guard ownerDiscoveryRetryClock() < retry.deadline else {
            supersedeOwnerDiscoveryRetry()
            return false
        }
        return true
    }

    /// Ends whatever grant is held for a retry and moves the sign-in generation on, so a
    /// late callback of an earlier run can no longer store one.
    private func supersedeOwnerDiscoveryRetry() {
        ownerSignInGeneration &+= 1
        ownerDiscoveryRetry = nil
    }

    /// The controller's own expiry: the grant is dropped at its deadline whatever any window
    /// is doing, then windows are told so they can update.
    private func scheduleOwnerDiscoveryRetryExpiry(generation: UInt64, deadline: Date) {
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
    var ownerDiscoveryRetryDeadline: Date? { ownerDiscoveryRetry?.deadline }

    /// Re-sends the held grant so the service resumes the stored sign-in and lists the cars
    /// again (`"signIn": "resumed"`): no new Tesla page opens. Past its 10 minutes, or with
    /// nothing held (after an app restart), it asks for a new sign-in.
    func retryOwnerDiscovery(completion: @escaping (Result<Void, Error>) -> Void) {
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
    func discardOwnerDiscoveryRetry() {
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

    private static func signInRefusalText(code: String) -> String {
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

    /// A pause site failed (the pause itself, or the work after it). Runs the single typed
    /// recovery for the held record and reports the original error first and the
    /// recovery second; an unconfirmed recovery refreshes status and shows the stopped
    /// text only when status shows the service stopped.
    private func recoverThenFail(_ op: HubLifecycleOperation,
                                 _ original: Error,
                                 finish: @escaping (Result<Void, Error>) -> Void) {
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
    private func reportUnconfirmedRestart(_ original: Error, completion: @escaping (Error) -> Void) {
        unconfirmedRestartText(after: original) { completion(HubActionError.commandFailed($0)) }
    }

    private func unconfirmedRestartText(after original: Error?, completion: @escaping (String) -> Void) {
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
    private func reportServiceFailure(_ error: Error, completion: @escaping (Error) -> Void) {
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
        if diagnostic.contains("no space left on device")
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

    func startHub(completion: @escaping (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        // S is acquired before the history-only policy check: the check is part of Start.
        guard let op = admit(.start, phase: "policy", completion: completion) else { return }
        guard !hasPendingMigrationHandover else {
            HubAppLog.shared.record("service.rejected", category: "service", level: "WARN",
                                    fields: ["action": "start", "reason": "handover_pending"])
            op.finish(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2457.838", fallback: "Finish the source application handover before starting Hub.")
            )), completion: completion)
            return
        }
        verifyHistoryOnlyStartPolicy(op) { [self] result in
            switch result {
            case .success:
                let owedByImport = hasPendingImportRecovery
                runServiceCommand(op, ["service", "start"]) { [self] result in
                    // Start is recorded only once a Hub is confirmed serving, however slowly it
                    // comes up (a catalogue upgrade): the bounded serving check, not the
                    // LaunchAgent loading. An interrupted import's record is retired on the
                    // same confirmation, and only when that obligation exists.
                    guard case .success = result else {
                        op.finish(result, completion: completion)
                        return
                    }
                    confirmServing(op) { [self] error in
                        DispatchQueue.main.async { [self] in
                            if let error {
                                op.finish(.failure(Self.startNotConfirmed(error)), completion: completion)
                                return
                            }
                            if owedByImport { retireImportRecoveryAfterConfirmedStart() }
                            op.finish(.success(()), completion: completion)
                        }
                    }
                }
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    func stopHub(completion: @escaping (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard let op = admit(.stop, phase: "stop", completion: completion) else { return }
        runServiceCommand(op, ["service", "stop"]) { [self] result in
            guard case .success = result else {
                op.finish(result, completion: completion)
                return
            }
            var cleanupFailures: [String] = []
            if let error = cancelImportRestartAfterStop() {
                cleanupFailures.append(error.localizedDescription)
            }
            do {
                if let content = try readConfigIfPresent() {
                    try removeLegacyAddressLookupRestartMarker(from: content)
                }
                try owedRestart.cancel()
            } catch {
                cleanupFailures.append(HubL10n.text(
                    "hub.service.stop_not_cancelled",
                    fallback: "Hub stopped, but a restart that was still pending could not be cancelled, so Hub may start again when this app reopens."
                ))
            }
            let outcome = cleanupFailures.isEmpty
                ? result
                : .failure(HubActionError.commandFailed(cleanupFailures.joined(separator: "\n")))
            op.finish(outcome, completion: completion)
        }
    }

    func restartHub(completion: @escaping (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard let op = admit(.restart, phase: "policy", completion: completion) else { return }
        guard !hasPendingMigrationHandover else {
            HubAppLog.shared.record("service.rejected", category: "service", level: "WARN",
                                    fields: ["action": "restart", "reason": "handover_pending"])
            op.finish(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2479.850", fallback: "Finish the source application handover before restarting Hub.")
            )), completion: completion)
            return
        }
        verifyHistoryOnlyStartPolicy(op) { [self] result in
            switch result {
            case .success:
                runServiceCommand(op, ["service", "restart"]) { result in
                    op.finish(result, completion: completion)
                }
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    func acknowledgeMigrationHandoverAndStart(completion: @escaping (Result<Void, Error>) -> Void) {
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
        let finish: (Result<Void, Error>) -> Void = { result in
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
    private static func handoverStartFailure(_ startError: Error, stopped: Result<String, Error>) -> Error {
        guard case let .failure(stopError) = stopped else { return startError }
        HubAppLog.shared.record("handover_recovery.failed", category: "history_import", level: "ERROR",
                                fields: ["error_code": HubAppLog.errorCode(stopError), "reason": "start_failure_stop"])
        return HubActionError.keepingQuiescence(of: stopError, in: HubActionError.commandFailed(
            HubL10n.text("hub.HubController.2836.944", fallback: "Hub did not become ready and could not be confirmed stopped. Keep the source application disabled, stop Hub, and try again.")))
    }

    private func captureMigrationCollectorLeaseBaseline(
        _ op: HubLifecycleOperation,
        completion: @escaping (HubCollectorLeaseBaseline) -> Void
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

    private func waitForMigrationStartupReadiness(
        _ op: HubLifecycleOperation,
        baseline: HubCollectorLeaseBaseline,
        startRequestedAtMs: Int64,
        deadlineAtMs: Int64,
        collectorRequired: Bool,
        attemptsRemaining: Int,
        completion: @escaping (Result<Void, Error>) -> Void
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

    private func migrationStartupReadinessNowMilliseconds() -> Int64 {
        Int64(migrationStartupReadinessNow().timeIntervalSince1970 * 1_000)
    }

    private func isFreshMigrationStartupStatus(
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

    private func completeMigrationHandoverStart(
        _ op: HubLifecycleOperation,
        handover: HubMigrationHandoverState,
        started: Date,
        completion: @escaping (Result<Void, Error>) -> Void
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

    private func rollbackUnreadyMigrationHandoverStart(
        _ op: HubLifecycleOperation,
        handover: HubMigrationHandoverState,
        readinessError: Error,
        completion: @escaping (Result<Void, Error>) -> Void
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

    func runOnboardingChecks(expectRunning: Bool,
                             completion: @escaping (Result<[HubOnboardingCheck], Error>) -> Void) {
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
        let finish: (Result<[HubOnboardingCheck], Error>) -> Void = { result in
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

    private func performOnboardingChecks(_ op: HubLifecycleOperation,
                                         expectRunning: Bool,
                                         completion: @escaping (Result<[HubOnboardingCheck], Error>) -> Void) {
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
        let finish: (Result<String, Error>) -> Void = { [self] doctorResult in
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

    private static func conciseDiagnostic(_ message: String) -> String {
        let line = message.split(whereSeparator: { $0.isNewline }).first.map(String.init)
            ?? HubL10n.text("hub.HubController.3010.1006", fallback: "Failed")
        return String(line.prefix(160))
    }

    func performVehicleControl(_ action: HubVehicleControl,
                               vehicleID requestedVehicleID: UUID? = nil,
                               completion: @escaping (Result<Void, Error>) -> Void) {
        guard !previewMode else {
            HubAppLog.shared.record("command.rejected", category: "vehicle_control", level: "WARN",
                                    fields: ["action": action.rawValue, "reason": "preview_read_only"])
            completion(.failure(HubActionError.preview))
            return
        }
        // C is held from the accepted-snapshot validation through the known or unknown
        // outcome. Ownership is not authority to add or send any other command.
        guard let op = admit(.vehicleControl, phase: "validate", completion: completion) else { return }
        let reject: (String, String) -> Void = { reason, message in
            HubAppLog.shared.record("command.rejected", category: "vehicle_control", level: "WARN",
                                    fields: ["action": action.rawValue, "reason": reason])
            op.finish(.failure(HubActionError.commandFailed(message)), completion: completion)
        }
        guard snapshot.health == .running else {
            reject("service_not_running", HubL10n.text("hub.HubController.3026.1019", fallback: "Hub must be running before sending a vehicle command."))
            return
        }
        guard snapshot.accountState == .connected else {
            reject("account_disconnected", HubL10n.text("hub.HubController.3032.1027", fallback: "Connect Tesla before sending a vehicle command."))
            return
        }
        guard snapshot.provider == .fleet else {
            reject("provider_does_not_support_commands", HubL10n.text("hub.HubController.3040.1034", fallback: "Vehicle controls require Tesla Fleet API."))
            return
        }
        guard let vehicleID = requestedVehicleID ?? snapshot.controlVehicleID else {
            reject("vehicle_not_selected", HubL10n.text("hub.HubController.3047.1041", fallback: "Choose a vehicle before sending a command."))
            return
        }
        guard snapshot.controlVehicles.contains(where: { $0.id == vehicleID }) else {
            reject("vehicle_stale", HubL10n.text("hub.HubController.3053.1048", fallback: "The selected vehicle is no longer configured."))
            return
        }
        let started = Date()
        HubAppLog.shared.record("command.requested", category: "vehicle_control",
                                fields: ["action": action.rawValue])
        let arguments = ["--config", configPath.path, "control", "--vehicle-id",
                         vehicleID.uuidString.lowercased(), action.rawValue, "--confirm"]
        op.phase("control")
        op.run(arguments) { result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    HubAppLog.shared.record("command.accepted", category: "vehicle_control",
                                            fields: [
                                                "action": action.rawValue,
                                                "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000))
                                            ])
                    op.finish(.success(()), completion: completion)
                case let .failure(error):
                    HubAppLog.shared.record("command.failed", category: "vehicle_control", level: "ERROR",
                                            fields: [
                                                "action": action.rawValue,
                                                "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000)),
                                                "error_code": HubAppLog.errorCode(error)
                                            ])
                    op.finish(.failure(error), completion: completion)
                }
            }
        }
    }

    func logs(maximumBytes: Int = 128 * 1024, completion: @escaping (String) -> Void) {
        if previewMode {
            completion("Preview mode\n\n[INFO] Tesatlas Hub is running in the background.\n[INFO] Vehicle went offline\n[INFO] Position stored\n")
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

    func diagnostics() -> [String] {
        snapshot.diagnosticLines + (serviceDiagnostic.map { [Self.serviceDiagnosticLine($0)] } ?? [])
    }

    static func serviceDiagnosticLine(_ message: String, bundle: Bundle = .main) -> String {
        HubL10n.format("hub.service.diagnostic_line", fallback: "Service: %1$@",
                       arguments: [message], bundle: bundle)
    }

    func runFullDiagnostics(completion: @escaping (String) -> Void) {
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
        let finish: (String) -> Void = { report in
            op.settle {
                if Thread.isMainThread { completion(report) } else { DispatchQueue.main.async { completion(report) } }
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
    private func serviceRecoverySection(_ result: Result<String, Error>,
                                        completion: @escaping (String) -> Void) {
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

    private static func servicePauseFailureSection(_ error: Error) -> String {
        "== service pause (failed) ==\n\(error.localizedDescription)"
    }

    private static func serviceStateFailureSection(_ error: Error) -> String {
        "== service state check (failed) ==\n\(error.localizedDescription)"
    }

    private static func serviceResumeSection(_ result: Result<String, Error>) -> String {
        switch result {
        case .success:
            return "== service resume ==\nHub collection resumed."
        case let .failure(error):
            return "== service resume (failed) ==\n\(error.localizedDescription)"
        }
    }

    private func runFullDiagnosticsWhileStopped(_ op: HubLifecycleOperation,
                                                completion: @escaping (String) -> Void) {
        let diagnosticsStarted = Date()
        HubAppLog.shared.record("checks.started", category: "diagnostics")
        let config = ["--config", configPath.path]
        func section(_ title: String,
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

    private func supportMetadata() -> String {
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

    func showDataFolder() {
        guard !previewMode, let dataDirectory = snapshot.dataDirectory else { return }
        NSWorkspace.shared.open(dataDirectory)
    }

    private static func historyOnlyPreflightReady(_ output: String) -> Bool {
        guard let data = output.data(using: .utf8),
              let report = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return false
        }
        if HubRelease.bundledBuildConfiguration == "Release" {
            guard let expectedCommit = HubRelease.bundledSourceCommit,
                  report["sourceCommit"] as? String == expectedCommit,
                  report["buildVersion"] as? String == HubRelease.bundledVersion,
                  report["buildProfile"] as? String == "release" else { return false }
        }
        return report["status"] as? String == "ready"
            && report["credentialScope"] as? String == "history-only"
            && report["collectorEnabled"] as? Bool == false
            && (report["publishedVehicles"] as? Int ?? 0) > 0
    }

    private func verifyHistoryOnlyStartPolicy(_ op: HubLifecycleOperation,
                                              completion: @escaping (Result<Void, Error>) -> Void) {
        let selected: Bool
        do {
            selected = try HistoryOnlyControl.isSelected(for: configPath)
                || migrationHandoverState?.historyOnly == true
        } catch {
            completion(.failure(error))
            return
        }
        guard selected else { completion(.success(())); return }
        op.run(["--config", configPath.path, "preflight", "--history-only"]) { result in
            DispatchQueue.main.async {
                guard case let .success(output) = result,
                      Self.historyOnlyPreflightReady(output) else {
                    completion(.failure(HubActionError.commandFailed(
                        HubL10n.text("hub.HubController.3323.1158", fallback: "History-only Hub configuration or published history is not ready. Keep collection disabled and run verification again.")
                    )))
                    return
                }
                completion(.success(()))
            }
        }
    }

    /// One service action as a child of the owner: it neither admits nor releases.
    private func runServiceCommand(_ op: HubLifecycleOperation, _ arguments: [String],
                                   completion: @escaping (Result<Void, Error>) -> Void) {
        let action = arguments.last ?? "unknown"
        HubAppLog.shared.record("service.requested", category: "service",
                                fields: ["action": action])
        op.service(arguments) { [self] result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    HubAppLog.shared.record("service.completed", category: "service",
                                            fields: ["action": action])
                    completion(.success(()))
                case let .failure(error):
                    HubAppLog.shared.record("service.failed", category: "service", level: "ERROR",
                                            fields: [
                                                "action": action,
                                                "error_code": HubAppLog.errorCode(error)
                                            ])
                    self.reportServiceFailure(error) { completion(.failure($0)) }
                }
            }
        }
    }

    // MARK: Lifecycle admission (R-E1F6-1)

    private func makeOperation(_ token: HubLifecycleToken) -> HubLifecycleOperation {
        HubLifecycleOperation(token: token, authority: lifecycle,
                              commandRunner: commandRunner, serviceRunner: serviceRunner,
                              owedRestart: owedRestart)
    }

    static func refusalCode(_ refusal: HubLifecycleRefusal) -> String {
        switch refusal {
        case let .busy(family): return "busy_" + family.letter
        case .deleting: return "deleting"
        case .deleted: return "deleted"
        case .closing: return "closing"
        case .closed: return "closed"
        }
    }

    /// Admission before the first operational effect: acquires the owner or reports the
    /// refusal. A refused foreground request is not queued.
    private func admit(_ family: HubLifecycleFamily,
                       phase: String = "admitted",
                       barrier: (() -> Void)? = nil,
                       refused: (HubLifecycleRefusal) -> Void) -> HubLifecycleOperation? {
        switch lifecycle.acquire(family, phase: phase, installingBarrier: barrier) {
        case let .success(token):
            return makeOperation(token)
        case let .failure(refusal):
            HubAppLog.shared.record("lifecycle.refused", category: "service", level: "WARN",
                                    fields: ["family": family.letter, "reason": Self.refusalCode(refusal)])
            refused(refusal)
            return nil
        }
    }

    private func admit<Value>(_ family: HubLifecycleFamily,
                              phase: String = "admitted",
                              completion: (Result<Value, Error>) -> Void) -> HubLifecycleOperation? {
        admit(family, phase: phase, refused: { completion(.failure(HubActionError.lifecycleRefused($0))) })
    }

    /// Writes a preference only while the lifecycle is open (appearance, frame autosave).
    func performPreferenceWrite(_ body: () -> Void) -> Bool {
        lifecycle.performPreferenceWrite(body)
    }

    /// Controller-managed startup coordination: stale import directories are removed
    /// before the interface is offered, under the existing per-directory ownership.
    @discardableResult
    func runStartupCleanup() -> Int {
        guard !previewMode, lifecycle.capabilities.state == .open else { return 0 }
        let result = staleImportCleaner()
        if result.removed > 0 {
            HubAppLog.shared.record("temporary_files.removed", category: "history_import",
                                    fields: ["directories": String(result.removed)])
        }
        return result.removed
    }

    /// Accepted termination: no later admission, queued reconciliation dropped, prepared
    /// migration sessions closed.
    @discardableResult
    func beginClosing() -> HubLifecycleAuthority.ClosingEntry {
        let entry = lifecycle.beginClosing()
        guard case .entered = entry else { return entry }
        discardDeferredReconciles()
        closeRegisteredMigrationSessions()
        return entry
    }

    /// Termination is happening: observers shut down and the closed state is final.
    func completeClosing() {
        lifecycle.markClosed()
        statusLifecycle.shutdown()
        closeRegisteredMigrationSessions()
    }

    /// Calls back once, when no owner is held and no restart is owed.
    func whenLifecycleSettled(_ callback: @escaping () -> Void) {
        lifecycle.whenIdle { [self] in serviceRunner.whenRestartDutySettled(callback) }
    }

    // MARK: Prepared migration sessions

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

    private func registerMigrationSession(_ session: SourceServerImportSession) {
        sessionLock.lock()
        registeredSessions[ObjectIdentifier(session)] = session
        sessionLock.unlock()
    }

    private func closeRegisteredMigrationSessions() {
        sessionLock.lock()
        let sessions = Array(registeredSessions.values)
        registeredSessions.removeAll()
        sessionLock.unlock()
        sessions.forEach { $0.close() }
    }

    private var isServiceInstalled: Bool {
        serviceInstalledOverride ?? launchAgent?.isInstalled ?? false
    }

    private var configPath: URL {
        if let configuredConfigPath { return configuredConfigPath }
        return homeDirectory
            .appendingPathComponent("Library/Application Support/Tesatlas Hub", isDirectory: true)
            .appendingPathComponent("config.toml")
    }

    private var dataDirectory: URL {
        configuredDataDirectory
            ?? configPath.deletingLastPathComponent().appendingPathComponent("data", isDirectory: true)
    }

    /// M06-T04: the configuration and data folder the Backups and Devices sections use.
    var maintenanceConfigPath: URL { configPath }
    var maintenanceDataDirectory: URL { dataDirectory }

    func readBackupFailureAlerts(completion: @escaping ([HubBackupFailureAlerts.Run]) -> Void) {
        runMaintenanceCommand(["config-data-directory"]) { result in
            guard let output = try? result.get(),
                  let path = HubBackupStatus.jsonObject(output)?["dataDirectory"] as? String,
                  path.hasPrefix("/") else { completion([]); return }
            HubBackupFailureAlerts(dataDirectory: URL(fileURLWithPath: path, isDirectory: true))
                .readPending(completion: completion)
        }
    }

    /// M06-T04: one Hub command against this Hub's configuration (`backup-status`,
    /// `backup-now`, `control paired-devices`, `control revoke-device`). The answer
    /// comes back on the main queue. Preview mode runs nothing.
    func runMaintenanceCommand(_ arguments: [String],
                               completion: @escaping (Result<String, Error>) -> Void) {
        guard !previewMode else {
            DispatchQueue.main.async { completion(.failure(HubActionError.preview)) }
            return
        }
        commandRunner.run(arguments: ["--config", configPath.path] + arguments) { result in
            DispatchQueue.main.async { completion(result) }
        }
    }

    private var migrationHandoverMarker: URL {
        configPath.deletingLastPathComponent().appendingPathComponent(".teslamate-handover-pending")
    }

    #if DEBUG
    var migrationHandoverMarkerForTests: URL { migrationHandoverMarker }
    #endif

    private func writeHistoryOnlyControl() throws {
        try HistoryOnlyControl.write(for: configPath)
    }

    private var migrationHandoverState: HubMigrationHandoverState? {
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

    private func writeMigrationHandoverMarker(_ state: HubMigrationHandoverState) throws {
        let folder = configPath.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let data = try JSONEncoder().encode(state)
        try data.write(to: migrationHandoverMarker, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: NSNumber(value: 0o600)],
                                              ofItemAtPath: migrationHandoverMarker.path)
    }

    private func configuredCollectorIntervalSeconds() -> Int {
        guard let content = try? readConfigIfPresent(),
              let configured = HubConfigEditor.collectorIntervalSeconds(in: content),
              configured > 0 else { return 60 }
        return configured
    }

    private func configuredCollectorProvider() -> String? {
        guard let content = try? readConfigIfPresent() else {
            return nil
        }
        return HubConfigEditor.collectorProvider(in: content)
    }

    private func readConfigIfPresent() throws -> String? {
        try Self.readConfigIfPresent(at: configPath)
    }

    private static func readConfigIfPresent(at configPath: URL) throws -> String? {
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

    private func ensureConfig(provider: String? = nil,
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

    private static let historyProfileCollectorBlock = """

        [collector.legacy_auth]
        enabled = false

        [import_source]
        mode = "history-only"
        """

    private func newConfigContent(collectorBlock: String) -> String {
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

    private func cacheSavedAddressLookupPreference(_ enabled: Bool) {
        addressLookupCacheLock.withLock {
            addressLookupCacheGeneration &+= 1
            addressLookupCache = enabled
        }
    }

    /// The restart duty as versions before the address lookup record wrote it, inside the configuration.
    private static let legacyAddressLookupRestartPending = "# tesatlas-app: address lookup restart pending"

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

    private func applyAddressLookup(_ enabled: Bool, loaded: HubServiceLoadState,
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
    private func checkBeforeAddressLookupStart(_ op: HubLifecycleOperation, preflight: Bool,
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

    private func startAfterAddressLookup(_ op: HubLifecycleOperation,
                                         completion: @escaping (Result<Bool, Error>) -> Void) throws {
        guard let content = try readConfigIfPresent() else { throw POSIXError(.ENOENT) }
        try removeLegacyAddressLookupRestartMarker(from: content, preservingRestart: true)
        op.phase("address_lookup_start")
        runServiceCommand(op, ["service", "start"]) { result in completion(result.map { true }) }
    }

    private func removeLegacyAddressLookupRestartMarker(from content: String,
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
    private func replaceConfig(with updated: String) throws {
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

    private func restoreConfig(_ content: String?) throws {
        guard let content else { return }
        try Data(content.utf8).write(to: configPath, options: .atomic)
        try FileManager.default.setAttributes([.posixPermissions: NSNumber(value: 0o600)],
                                              ofItemAtPath: configPath.path)
    }

    /// Puts back the configuration and the handover marker of before this attempt.
    private func unwindFailedImport(originalConfig: String?, earlierHandover: HubMigrationHandoverState?) throws {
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

    private func recoverFailedImport(_ importError: Error, originalConfig: String?,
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

    static func logTail(of url: URL, maximumBytes: Int) -> String? {
        HubAppLog.regularFileTail(of: url, maximumBytes: maximumBytes)
    }

    /// Plain words for the registry of collection attention the Hub reports in
    /// `status` as `collectionAttention`. An unknown word, from a newer Hub, gets
    /// the general line. These are diagnostic lines like the others, not catalog
    /// strings, and the stable code stays the only thing parsed.
    static func collectionAttentionLabel(_ code: String) -> String {
        switch code {
        case "collector_api_refused": return "Owner API has refused collection"
        case "collector_provider_refused": return "The provider has refused collection"
        case "collector_fleet_access_refused": return "Fleet access has been refused"
        case "collector_billing_suspended": return "Fleet billing is suspended"
        case "collector_cap_reached": return "The local monthly cap has been reached"
        case "collector_config_error": return "Fleet configuration needs attention"
        case "collector_account_locked": return "The account is locked"
        case "collector_stream_audit_failed": return "Stream receipts cannot be written"
        case "collector_auth_waiting": return "Collection is waiting for credentials"
        case "collector_auth_configuration_error": return "Sign-in configuration needs attention"
        case "collector_auth_sign_in_required":
            return "Sign in again; collection can continue until the token expires"
        case "collector_cadence_invalid":
            return "Collection cadence needs attention; correct the setting and restart"
        case "collector_fleet_refresh_outcome_unknown":
            return "Reconnect Fleet credentials; the last refresh outcome is unknown"
        default: return "Collection needs attention"
        }
    }

    private func parseStatus(_ output: String, takeoverReading: UInt64) -> HubSnapshot? {
        guard let data = output.data(using: .utf8),
              let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        let database = root["database"] as? [String: Any]
        let vehicles = root["vehicles"] as? [[String: Any]] ?? []
        let vehicle = root["vehicle"] as? [String: Any] ?? vehicles.first
        let credentials = root["credentials"] as? [String: Any]
        let ready = root["ready"] as? Bool ?? false
        let vehicleName = vehicles.count > 1
            ? HubL10n.plural("hub.HubController.3748.1243", count: vehicles.count,
                             one: "%d vehicle", other: "%d vehicles")
            : vehicle?["displayName"] as? String ?? HubL10n.text("hub.HubController.445.371", fallback: "No configured vehicle")
        let vehicleSummary: String
        if let observed = vehicle?["latestObservedAtMs"] as? NSNumber {
            vehicleSummary = HubL10n.format("hub.HubController.3752.1247", fallback: "Last seen %1$@", arguments: [String(describing: relativeAge(milliseconds: observed.int64Value))])
        } else {
            vehicleSummary = vehicle == nil ? HubL10n.text("hub.HubController.445.371", fallback: "No configured vehicle") : HubL10n.text("hub.HubController.3754.1249", fallback: "No observations yet")
        }
        let controlVehicleID = vehicles.count == 1
            ? (vehicles[0]["vehicleId"] as? String).flatMap(UUID.init(uuidString:))
            : nil
        let controlVehicles = vehicles.compactMap { vehicle -> HubControlVehicle? in
            guard let idValue = vehicle["vehicleId"] as? String,
                  let id = UUID(uuidString: idValue) else { return nil }
            let name = (vehicle["displayName"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
            let displayName = name.flatMap { $0.isEmpty ? nil : $0 } ?? HubL10n.text("hub.HubController.1163.481", fallback: "Vehicle")
            let status: String
            if let observed = vehicle["latestObservedAtMs"] as? NSNumber {
                status = HubL10n.format("hub.HubController.3752.1247", fallback: "Last seen %1$@", arguments: [String(describing: relativeAge(milliseconds: observed.int64Value))])
            } else {
                status = HubL10n.text("hub.HubController.3754.1249", fallback: "No observations yet")
            }
            let state = (vehicle["activityState"] as? String)?
                .trimmingCharacters(in: .whitespacesAndNewlines)
            let location = (vehicle["locationName"] as? String)?
                .trimmingCharacters(in: .whitespacesAndNewlines)
            let battery = (vehicle["batteryLevel"] as? NSNumber)?.intValue
            return HubControlVehicle(
                id: id,
                displayName: displayName,
                status: status,
                activityState: state.flatMap { $0.isEmpty ? nil : $0 },
                batteryLevel: battery.flatMap { (0...100).contains($0) ? $0 : nil },
                locationName: location.flatMap { $0.isEmpty ? nil : $0 },
                telemetryStatus: (vehicle["telemetryStatus"] as? String)
                    .flatMap(HubVehicleTelemetryStatus.init(rawValue:)) ?? .unknown
            )
        }
        let dbBytes = database?["bytes"] as? NSNumber
        let dbText = dbBytes.map { HubL10n.format("hub.HubController.3787.1262", fallback: "Healthy · %1$@ MB", arguments: [String(describing: $0.int64Value / 1_048_576)]) } ?? HubL10n.text("hub.HubController.394.344", fallback: "Waiting for setup or import")
        let dataDirectory = (database?["path"] as? String).map { URL(fileURLWithPath: $0).deletingLastPathComponent() }
        let service = ready ? HubL10n.text("hub.HubController.3789.1265", fallback: "Installed and running") : HubL10n.text("hub.HubController.3789.1266", fallback: "Installed · needs attention")
        let providerValue = root["provider"] as? String
        let configuredProvider = providerValue.flatMap(HubAccountProvider.init(rawValue:))
        let legacy = root["legacyCredentials"] as? [String: Any]
        let fleet = root["fleetCredentials"] as? [String: Any]
        let selectedPresent = credentials?["present"] as? Bool == true
        let legacyPresent = legacy?["present"] as? Bool == true
        let fleetPresent = fleet?["present"] as? Bool == true
        let provider: HubAccountProvider?
        if selectedPresent {
            provider = configuredProvider
        } else if legacyPresent != fleetPresent {
            provider = legacyPresent ? .legacy : .fleet
        } else {
            provider = configuredProvider
        }
        let takeoverAccount = sourceTakeoverAccountText(legacy: legacy, reading: takeoverReading)
        let account = (selectedPresent || legacyPresent || fleetPresent)
            ? (takeoverAccount ?? HubL10n.text("hub.HubController.connected_state", fallback: "Connected"))
            : (vehicles.isEmpty ? HubL10n.text("hub.HubController.393.343", fallback: "Not configured") : HubL10n.text("hub.HubController.3807.1275", fallback: "History available · Tesla not connected"))
        let fleetScope = fleet?["scopeStatus"] as? String
        var diagnosticLines = [
            "Service: \(service)",
            "Account: \(account)",
            "Vehicle: \(vehicleSummary)",
            "Database: \(dbText)",
            "Readiness: \(root["readinessReason"] as? String ?? "ready")",
            "Provider: \(providerValue ?? "unknown")",
            "Owner tokens: \(legacyPresent ? "present" : "absent")",
            "Fleet tokens: \(fleetPresent ? "present" : "absent")"
        ]
        if let fleetScope {
            diagnosticLines.append("Fleet scopes: \(fleetScope)")
        }
        // The one condition that needs the owner while the service stays up. It is
        // shown beside the readiness line and never changes `health`: only `ready`
        // does (B2: service readiness and collection attention are separate).
        if let attention = root["collectionAttention"] as? String {
            let readinessIndex = diagnosticLines.firstIndex { $0.hasPrefix("Readiness:") }
                ?? diagnosticLines.endIndex - 1
            diagnosticLines.insert("Collection attention: \(Self.collectionAttentionLabel(attention))",
                                   at: readinessIndex + 1)
        }
        var parsed = HubSnapshot(health: ready ? .running : .degraded,
                           service: service,
                           account: account,
                           accountState: selectedPresent || legacyPresent || fleetPresent
                               ? .connected : (vehicles.isEmpty ? .notConfigured : .historyOnly),
                           provider: provider,
                           vehicleName: vehicleName,
                           vehicle: vehicleSummary,
                           hasConfiguredVehicle: vehicle != nil,
                           controlVehicleID: controlVehicleID,
                           controlVehicles: controlVehicles,
                           database: dbText,
                           databaseState: dbBytes == nil ? .awaitingSetup : .healthy,
                           activity: [],
                           version: root["version"] as? String ?? HubRelease.fallbackVersion,
                           dataDirectory: dataDirectory,
                           diagnosticLines: diagnosticLines)
        parsed.readinessReason = root["readinessReason"] as? String
        parsed.effectiveAddressLookupEnabled = root["effectiveAddressLookupEnabled"] as? Bool
        parsed.collectionAttention = root["collectionAttention"] as? String
        parsed.historyFreshness = HubHistoryFreshness.parse(root["historyFreshness"])
        parsed.recorderFreshness = HubRecorderFreshness.parse(root["recorderFreshness"])
        return parsed
    }

    private func statusSnapshot(_ status: HubSnapshot, installed: Bool, loaded: HubServiceLoadState,
                                serviceVersion: String?) -> HubSnapshot {
        guard installed else { return HubSnapshot(health: .needsInstall, service: HubL10n.text("hub.HubController.441.368", fallback: "Not installed"), account: status.account, accountState: status.accountState, provider: status.provider, vehicleName: status.vehicleName, vehicle: status.vehicle, hasConfiguredVehicle: status.hasConfiguredVehicle, controlVehicleID: nil, controlVehicles: status.controlVehicles, database: status.database, databaseState: status.databaseState, activity: status.activity, version: status.version, dataDirectory: status.dataDirectory ?? dataDirectory, diagnosticLines: status.diagnosticLines) }
        var result = status
        var descriptionState: ServiceDescriptionState
        switch loaded {
        case .loaded:
            result.health = status.health == .running ? .running : .degraded
            descriptionState = status.health == .running ? .running : .attention
            result.service = status.health == .running ? HubL10n.text("hub.HubController.3789.1265", fallback: "Installed and running") : HubL10n.text("hub.HubController.3789.1266", fallback: "Installed · needs attention")
        case .unloaded:
            result.effectiveAddressLookupEnabled = nil
            result.health = .stopped
            descriptionState = .stopped
            result.service = HubL10n.text("hub.HubController.3846.1290", fallback: "Installed but stopped")
        case .unknown:
            result.health = .degraded
            descriptionState = .serviceStateUnavailable
            result.service = HubL10n.text("hub.HubController.3849.1291", fallback: "Installed · service state unavailable")
        }
        if let serviceVersion {
            result.version = serviceVersion
        } else if serviceVersionReader != nil, case .loaded = loaded {
            result.diagnosticLines.append("Service version: unknown (the running Hub did not answer)")
        }
        if result.version != HubRelease.bundledVersion {
            result.diagnosticLines.insert(
                "Version mismatch: service \(result.version), app \(HubRelease.bundledVersion)",
                at: 0
            )
            if case .loaded = loaded {
                result.health = .degraded
                descriptionState = .versionMismatch
                result.service = HubL10n.text("hub.HubController.3858.1293", fallback: "Installed · version mismatch")
            }
        }
        if let developmentConfiguration {
            result.service = Self.developmentServiceDescription(descriptionState)
            result.diagnosticLines.insert(
                "Development runtime: \(developmentConfiguration.serviceLabel)", at: 0
            )
            result.diagnosticLines.insert("Mode: \(developmentConfiguration.mode.rawValue)", at: 1)
            result.diagnosticLines.insert("Binary: \(developmentConfiguration.binary.path)", at: 2)
            result.diagnosticLines.insert("Logs: \(developmentConfiguration.logDirectory.path)", at: 3)
            result.diagnosticLines.insert("State: \(developmentConfiguration.stateDirectory.path)", at: 4)
            result.diagnosticLines.insert("Configuration: \(developmentConfiguration.config.path)", at: 5)
        }
        return result
    }

    private enum ServiceDescriptionState {
        case running, stopped, attention, serviceStateUnavailable, versionMismatch, statusUnavailable, idle
    }

    private static func developmentServiceDescription(_ state: ServiceDescriptionState) -> String {
        switch state {
        case .running: return HubL10n.text("hub.HubController.3877.1301", fallback: "Development Hub running")
        case .stopped: return HubL10n.text("hub.HubController.3878.1303", fallback: "Development Hub stopped")
        case .attention: return HubL10n.text("hub.HubController.3879.1305", fallback: "Development Hub · needs attention")
        case .serviceStateUnavailable: return HubL10n.text("hub.HubController.3880.1307", fallback: "Development Hub · service state unavailable")
        case .versionMismatch: return HubL10n.text("hub.HubController.3881.1309", fallback: "Development Hub · version mismatch")
        case .statusUnavailable: return HubL10n.text("hub.HubController.3882.1311", fallback: "Development Hub · status unavailable")
        case .idle: return HubL10n.text("hub.HubController.idleDevelopmentService", fallback: "Development Hub · waiting for the next window")
        }
    }

    private func fallbackSnapshot(installed: Bool, loaded: HubServiceLoadState) -> HubSnapshot {
        guard installed else { return .firstRun }
        let health: HubHealth
        let service: String
        switch loaded {
        case .loaded: health = .degraded; service = HubL10n.text("hub.HubController.3882.1310", fallback: "Installed · status unavailable")
        case .unloaded: health = .stopped; service = HubL10n.text("hub.HubController.3846.1290", fallback: "Installed but stopped")
        case .unknown: health = .degraded; service = HubL10n.text("hub.HubController.3849.1291", fallback: "Installed · service state unavailable")
        }
        if let developmentConfiguration {
            let descriptionState: ServiceDescriptionState
            switch loaded {
            case .loaded: descriptionState = .statusUnavailable
            case .unloaded: descriptionState = .stopped
            case .unknown: descriptionState = .serviceStateUnavailable
            }
            let developmentService = Self.developmentServiceDescription(descriptionState)
            var retained = snapshot
            retained.health = health
            retained.service = developmentService
            retained.accountState = .unknown
            retained.account = HubL10n.text("hub.HubController.344.340", fallback: "Unknown")
            retained.controlVehicleID = nil
            retained.databaseState = .unknown
            retained.database = snapshot.databaseState == .awaitingSetup ? "Unknown"
                : snapshot.database == "Unknown" || snapshot.database.hasPrefix("Last known: ")
                    ? snapshot.database : "Last known: \(snapshot.database)"
            retained.dataDirectory = snapshot.dataDirectory ?? dataDirectory
            retained.controlVehicles = snapshot.controlVehicles.map {
                HubControlVehicle(id: $0.id, displayName: $0.displayName, status: $0.status,
                                  activityState: $0.activityState, batteryLevel: $0.batteryLevel,
                                  locationName: $0.locationName,
                                  telemetryStatus: $0.telemetryStatus == .current ? .cached : $0.telemetryStatus)
            }
            retained.diagnosticLines = [developmentService, "Development runtime: \(developmentConfiguration.serviceLabel)", "Mode: \(developmentConfiguration.mode.rawValue)", "Binary: \(developmentConfiguration.binary.path)", "Configuration: \(developmentConfiguration.config.path)", "State: \(developmentConfiguration.stateDirectory.path)", "Logs: \(developmentConfiguration.logDirectory.path)", "Hub status is unavailable. Vehicle and database summaries are last known values, not a fresh report."]
            return retained
        }
        return HubSnapshot(health: health, service: service, account: HubL10n.text("hub.HubController.344.340", fallback: "Unknown"), accountState: .unknown, provider: nil, vehicleName: HubL10n.text("hub.HubController.1163.481", fallback: "Vehicle"), vehicle: HubL10n.text("hub.HubController.344.340", fallback: "Unknown"), hasConfiguredVehicle: false, controlVehicleID: nil, controlVehicles: [], database: HubL10n.text("hub.HubController.344.340", fallback: "Unknown"), databaseState: .unknown, activity: [], version: HubRelease.fallbackVersion, dataDirectory: dataDirectory, diagnosticLines: [service, "Hub status command did not return a valid report."])
    }

    private func relativeAge(milliseconds: Int64) -> String {
        let seconds = max(0, Int(Date().timeIntervalSince1970 - Double(milliseconds) / 1_000))
        if seconds < 60 { return HubL10n.text("hub.HubController.3905.1332", fallback: "just now") }
        if seconds < 3_600 { return HubL10n.plural("hub.HubController.3906.1333", count: Int(seconds / 60), one: "%d minute ago", other: "%d minutes ago") }
        if seconds < 86_400 { return HubL10n.plural("hub.HubController.3907.1334", count: Int(seconds / 3_600), one: "%d hour ago", other: "%d hours ago") }
        return HubL10n.plural("hub.HubController.3908.1335", count: Int(seconds / 86_400), one: "%d day ago", other: "%d days ago")
    }
}

// MARK: - Fleet onboarding (M09-T12)

extension HubController {
    private var fleetApplicationURL: URL {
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

    private var fleetConsentURL: URL {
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
    var fleetConsentInEffect: Bool {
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

    private var fleetFiguresArguments: [String] { ["--config", configPath.path, "setup-fleet", "figures"] }

    /// Asks the service which Fleet figures are in effect (`setup-fleet figures`, interface
    /// section 12): read-only, nothing is sent. The completion runs on the main queue.
    func readFleetFigures(completion: @escaping (HubFleetConsentReading) -> Void) {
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

    private func noteFleetFigures(_ reading: HubFleetConsentReading) {
        lastFleetFigures = reading
        switch reading {
        case .figures: HubAppLog.shared.record("fleet_setup.figures_read", category: "account")
        case .unreadable, .failed:
            HubAppLog.shared.record("fleet_setup.figures_unavailable", category: "account", level: "ERROR")
        }
    }

    /// Asks the service for the figures in effect and answers whether the consent record
    /// matches them. The completion runs on the main queue.
    func confirmFleetConsent(completion: @escaping (Bool) -> Void) {
        readFleetFigures { [self] reading in
            guard case let .figures(figures) = reading else { completion(false); return }
            completion(Self.fleetConsent(fleetConsentRecord, covers: figures))
        }
    }

    /// Reads, without changing anything, which Fleet set-up state the Hub is in (`preflight`).
    /// The completion runs on the main queue.
    func readFleetSetupState(completion: @escaping (Result<HubFleetSetupState, Error>) -> Void) {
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
    func prepareFleetHub(completion: @escaping (Result<HubFleetPreparation, Error>) -> Void) {
        let deliver: (Result<HubFleetPreparation, Error>) -> Void = { result in
            if Thread.isMainThread { completion(result) } else { DispatchQueue.main.async { completion(result) } }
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

    private func prepareFleetHub(_ op: HubLifecycleOperation, originalConfig: String?, alreadyFleet: Bool,
                                 consented: Bool, deliver: @escaping (Result<HubFleetPreparation, Error>) -> Void) {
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
        let finish: (Result<HubFleetPreparation, Error>) -> Void = { [self] result in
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
        let failed: (Result<Void, Error>) -> Void = { finish($0.map { .ready }) }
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
        let recoverOrStayStopped: (Error) -> Void = { [self] error in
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
    private func fleetConfigurationOnDiskCannotPoll() -> Bool {
        let content: String?
        do { content = try readConfigIfPresent() } catch { return false }
        guard let content else { return true }
        guard HubConfigEditor.collectorProvider(in: content) == "fleet" else { return true }
        return HubConfigEditor.collectorIntervalSeconds(in: content) == 0
    }

    /// Saves the Hub's public key where the owner chose (`setup-fleet public-key --output`).
    /// Nothing is sent to Tesla. The completion runs on the main queue.
    func saveFleetPublicKey(to destination: URL,
                            completion: @escaping (Result<HubFleetPublicKey, Error>) -> Void) {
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
    func registerFleetDomain(_ application: HubFleetApplication, clientSecret: HubFleetSecret,
                             completion: @escaping (Result<HubFleetApplication, Error>) -> Void) {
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
    func beginFleetSignIn(_ application: HubFleetApplication,
                          completion: @escaping (Result<HubFleetSignInAttempt, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        let input: String
        do { input = try Self.fleetBeginInput(application) } catch { deliver(.failure(error)); return }
        confirmFleetConsent { [self] consented in
            guard consented else { deliver(.failure(Self.fleetConsentRequired)); return }
            runFleetBegin(application, input: input, deliver: deliver)
        }
    }

    private func runFleetBegin(_ application: HubFleetApplication, input: String,
                               deliver: @escaping (Result<HubFleetSignInAttempt, Error>) -> Void) {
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
    func redeemFleetSignIn(_ attempt: HubFleetSignInAttempt, code: String, clientSecret: HubFleetSecret,
                           now: Date = Date(),
                           completion: @escaping (Result<HubFleetSignInOutcome, Error>) -> Void) {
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

    private func runFleetRedeem(_ input: HubSensitiveInput,
                                deliver: @escaping (Result<HubFleetSignInOutcome, Error>) -> Void) {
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
    func discoverFleetVehicles(completion: @escaping (Result<Int, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        confirmFleetConsent { [self] consented in
            guard consented else { deliver(.failure(Self.fleetConsentRequired)); return }
            runFleetDiscover(deliver: deliver)
        }
    }

    private func runFleetDiscover(deliver: @escaping (Result<Int, Error>) -> Void) {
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
    func activateFleetCollection(completion: @escaping (Result<Int, Error>) -> Void) {
        let deliver = Self.mainQueue(completion)
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        confirmFleetConsent { [self] consented in
            guard consented else { deliver(.failure(Self.fleetConsentRequired)); return }
            runFleetActivate(deliver: deliver)
        }
    }

    private func runFleetActivate(deliver: @escaping (Result<Int, Error>) -> Void) {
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

    private enum FleetStdinValue {
        case text(String)
        case secret(HubFleetSecret)
    }

    /// One flat JSON object of string values, written without any escape into one allocation of
    /// its exact size (no growth leaves a partial copy behind), then moved into the wiped input.
    private static func fleetStdin(_ fields: [(String, FleetStdinValue)], refusal: String) throws -> HubSensitiveInput {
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

    private static var unpassableSecret: Error {
        HubFleetRefusalPassthrough(message: HubL10n.text("hub.fleetSetup.secretUnpassable",
            fallback: "Enter the client secret of your Tesla developer application. A secret with a quote, a backslash or a control character cannot be used."))
    }

    private static func mainQueue<Value>(_ completion: @escaping (Result<Value, Error>) -> Void)
        -> (Result<Value, Error>) -> Void {
        { result in
            if Thread.isMainThread { completion(result) } else { DispatchQueue.main.async { completion(result) } }
        }
    }

    /// Records a Fleet step by its outcome code only: never a secret, code, token, URL or VIN.
    private static func recordFleetStep<Value>(_ step: String, _ result: Result<Value, Error>) {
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
