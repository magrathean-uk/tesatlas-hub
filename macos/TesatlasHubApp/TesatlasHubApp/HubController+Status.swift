// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// The status report the windows show.
extension HubController {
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

    func parseStatus(_ output: String, takeoverReading: UInt64) -> HubSnapshot? {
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

    func statusSnapshot(_ status: HubSnapshot, installed: Bool, loaded: HubServiceLoadState,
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

    enum ServiceDescriptionState {
        case running, stopped, attention, serviceStateUnavailable, versionMismatch, statusUnavailable, idle
    }

    static func developmentServiceDescription(_ state: ServiceDescriptionState) -> String {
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

    @MainActor func fallbackSnapshot(installed: Bool, loaded: HubServiceLoadState) -> HubSnapshot {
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

    func relativeAge(milliseconds: Int64) -> String {
        let seconds = max(0, Int(Date().timeIntervalSince1970 - Double(milliseconds) / 1_000))
        if seconds < 60 { return HubL10n.text("hub.HubController.3905.1332", fallback: "just now") }
        if seconds < 3_600 { return HubL10n.plural("hub.HubController.3906.1333", count: Int(seconds / 60), one: "%d minute ago", other: "%d minutes ago") }
        if seconds < 86_400 { return HubL10n.plural("hub.HubController.3907.1334", count: Int(seconds / 3_600), one: "%d hour ago", other: "%d hours ago") }
        return HubL10n.plural("hub.HubController.3908.1335", count: Int(seconds / 86_400), one: "%d day ago", other: "%d days ago")
    }
}
