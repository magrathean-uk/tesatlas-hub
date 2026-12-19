// SPDX-License-Identifier: AGPL-3.0-only

import AppKit

struct HubHistoryFreshness: Decodable, Equatable {
    enum Outcome: String, Decodable, Equatable {
        case current
        case sourceUnavailable = "source_unavailable"
        case needsAttention = "needs_attention"
    }

    let outcome: Outcome?
    let stale: Bool
    let importing: Bool
    let lastSourceObservationMs: Int64?
    let lastSuccessMs: Int64?
    let latestDriveEndMs: Int64?
    let latestChargeEndMs: Int64?

    var subtitle: String {
        if importing {
            return HubL10n.text("hub.historyStatus.importing",
                                fallback: "Updating history. Your saved drives and charges are still available.")
        }
        if outcome == .sourceUnavailable {
            return HubL10n.text("hub.historyStatus.offline",
                                fallback: "The source is unreachable. Showing the last imported history.")
        }
        if outcome == .needsAttention {
            return HubL10n.text("hub.historyStatus.attention",
                                fallback: "Hub could not refresh this source. Your saved history is still available. Check your source connection or see Refresh a large history manually in the Mac setup guide.")
        }
        if latestDriveEndMs == nil && latestChargeEndMs == nil {
            return HubL10n.text("hub.historyStatus.empty",
                                fallback: "There are no completed drives or charges in the Hub yet.")
        }
        if stale {
            return HubL10n.text("hub.historyStatus.stale",
                                fallback: "History is due for a refresh. Showing the last imported records.")
        }
        return HubL10n.text("hub.historyStatus.current",
                            fallback: "History is up to date.")
    }

    static func parse(_ value: Any?) -> Self? {
        guard let dictionary = value as? [String: Any],
              let data = try? JSONSerialization.data(withJSONObject: dictionary) else { return nil }
        return try? JSONDecoder().decode(Self.self, from: data)
    }

    static func dateLabel(_ milliseconds: Int64?) -> String {
        guard let milliseconds else { return HubL10n.text("hub.historyStatus.noDate", fallback: "No record") }
        return Date(timeIntervalSince1970: TimeInterval(milliseconds) / 1_000)
            .formatted(date: .abbreviated, time: .shortened)
    }
}

enum HubMainSection: Equatable {
    case dashboard
    case vehicles
    case activity
    case settings
}

enum HubModalKind: Equatable {
    case onboarding
    case diagnostics
    case logs
    case serviceDetails
}

enum HubModalTransition: Equatable {
    case present(HubModalKind)
    case reuse(HubModalKind)
    case replace(old: HubModalKind, new: HubModalKind)
}

struct HubModalState {
    private(set) var active: HubModalKind?

    mutating func request(_ kind: HubModalKind) -> HubModalTransition {
        if active == kind { return .reuse(kind) }
        if let active {
            let old = active
            self.active = kind
            return .replace(old: old, new: kind)
        }
        active = kind
        return .present(kind)
    }

    mutating func dismiss(_ kind: HubModalKind) {
        if active == kind { active = nil }
    }
}

enum HubSessionEvent: Equatable {
    case hubSetUp
    case historyImported
    case hubStarted
    case hubStopped
    case hubRestarted
    case accountChanged(HubAccountProvider)
    case accountDisconnected
    case vehicleCommandAccepted(HubVehicleControl, vehicle: String)
}

struct HubSessionActivityStore {
    let limit: Int
    let now: () -> Date
    private var entries: [(event: HubSessionEvent, recordedAt: Date)] = []

    /// Each entry's age is worked out when it is read, so it does not stay "just now".
    var activities: [HubActivity] {
        let current = now()
        return entries.map {
            HubActivity(message: $0.event.message, age: Self.age(from: $0.recordedAt, to: current), color: $0.event.color)
        }
    }

    mutating func record(_ event: HubSessionEvent) {
        entries.insert((event, now()), at: 0)
        entries = Array(entries.prefix(limit))
    }

    static func age(from recorded: Date, to current: Date) -> String {
        guard current.timeIntervalSince(recorded) >= 60 else {
            return HubL10n.text("hub.HubController.3905.1332", fallback: "just now")
        }
        let formatter = RelativeDateTimeFormatter()
        formatter.unitsStyle = .short
        return formatter.localizedString(for: recorded, relativeTo: current)
    }
}

private extension HubSessionEvent {
    var message: String {
        switch self {
        case .hubSetUp: return HubL10n.text("hub.HubPresentationState.69.1522", fallback: "Hub set up and started")
        case .historyImported: return HubL10n.text("hub.HubPresentationState.70.1523", fallback: "Imported history")
        case .hubStarted: return HubL10n.text("hub.HubPresentationState.71.1524", fallback: "Hub service started")
        case .hubStopped: return HubL10n.text("hub.HubPresentationState.72.1525", fallback: "Hub service stopped")
        case .hubRestarted: return HubL10n.text("hub.HubPresentationState.73.1526", fallback: "Hub service restarted")
        case let .accountChanged(provider): return HubL10n.format("hub.HubPresentationState.74.1527", fallback: "Now using %1$@", arguments: [String(describing: provider.displayName)])
        case .accountDisconnected: return HubL10n.text("hub.HubPresentationState.75.1528", fallback: "Tesla account disconnected")
        case let .vehicleCommandAccepted(command, vehicle):
            return HubL10n.format("hub.HubPresentationState.77.1529", fallback: "%1$@ accepted for %2$@", arguments: [String(describing: command.title), String(describing: vehicle)])
        }
    }

    var color: NSColor {
        switch self {
        case .hubStopped, .accountDisconnected: return .systemOrange
        case .historyImported, .hubSetUp, .hubStarted, .hubRestarted,
             .accountChanged, .vehicleCommandAccepted: return .systemGreen
        }
    }
}
