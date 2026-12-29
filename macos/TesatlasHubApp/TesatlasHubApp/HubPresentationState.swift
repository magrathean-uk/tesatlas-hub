// SPDX-License-Identifier: AGPL-3.0-only

import AppKit

struct HubHistoryFreshness: Decodable, Equatable {
    enum Outcome: String, Decodable, Equatable {
        case current
        case sourceUnavailable = "source_unavailable"
        case needsAttention = "needs_attention"
        /// The service's word for a stored outcome it does not know, written by a later build.
        case unknown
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
        if stale {
            return HubL10n.text("hub.historyStatus.stale",
                                fallback: "History is due for a refresh. Showing the last imported records.")
        }
        if outcome == .unknown {
            return HubL10n.text("hub.overview.statusUnavailable", fallback: "Status unavailable")
        }
        if latestDriveEndMs == nil && latestChargeEndMs == nil {
            return HubL10n.text("hub.historyStatus.empty",
                                fallback: "There are no completed drives or charges in the Hub yet.")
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

/// What the recorder last wrote, as reported by `status` `recorderFreshness`.
/// Separate from service health and from imported history.
struct HubRecorderFreshness: Decodable, Equatable {
    enum Kind: Equatable {
        case fresh
        /// The Hub's own collector has gone quiet.
        case stale
        /// A history-only or Windows source has produced nothing new.
        case noNewData
        case unavailable
    }

    let recorderLastWroteMs: Int64?
    let recorderStale: Bool
    let recorderStatusReason: String?

    var kind: Kind {
        switch recorderStatusReason {
        case "recorder_stale": return .stale
        case "no_new_data": return .noNewData
        case "recorder_observation_unavailable": return .unavailable
        default: break
        }
        if recorderStale { return .stale }
        return recorderLastWroteMs == nil ? .unavailable : .fresh
    }

    var rowValue: String {
        let date = HubHistoryFreshness.dateLabel(recorderLastWroteMs)
        switch kind {
        case .fresh: return date
        case .stale: return HubL10n.format("hub.recorderStatus.stale", fallback: "Stale · last wrote %1$@", arguments: [date])
        case .noNewData: return HubL10n.format("hub.recorderStatus.noNewData", fallback: "No new data · last wrote %1$@", arguments: [date])
        case .unavailable: return HubL10n.text("hub.recorderStatus.unavailable", fallback: "Not yet observed")
        }
    }

    static func parse(_ value: Any?) -> Self? {
        guard let dictionary = value as? [String: Any],
              let data = try? JSONSerialization.data(withJSONObject: dictionary) else { return nil }
        return try? JSONDecoder().decode(Self.self, from: data)
    }
}

enum HubOverviewAction: Equatable {
    case none
    case setup
    case start
    case diagnostics
}

/// One model for the Overview headline, tone, symbol, subtitle and action, so they cannot disagree.
struct HubOverviewStatus: Equatable {
    let title: String
    let subtitle: String
    let symbol: String
    let tone: HubStatusTone
    let action: HubOverviewAction

    static func make(for snapshot: HubSnapshot) -> HubOverviewStatus {
        if snapshot.checkingStatus {
            return HubOverviewStatus(
                title: HubL10n.text("hub.overview.checking", fallback: "Checking Hub"),
                subtitle: HubL10n.text("hub.overview.checkingSubtitle", fallback: "Waiting for the initial Hub status report."),
                symbol: "clock", tone: .neutral, action: .none)
        }
        switch snapshot.health {
        case .needsInstall:
            return HubOverviewStatus(title: snapshot.statusTitle,
                                     subtitle: HubL10n.text("hub.HubDashboardView.516.1391", fallback: "Choose how Hub connects to Tesla."),
                                     symbol: "wrench.and.screwdriver", tone: .neutral, action: .setup)
        case .stopped:
            // Fresh imported history must never hide a stopped service.
            return HubOverviewStatus(title: snapshot.statusTitle,
                                     subtitle: HubL10n.text("hub.HubDashboardView.515.1390", fallback: "Vehicle data is not being collected."),
                                     symbol: "pause.circle", tone: .warning, action: .start)
        case .degraded:
            if let idle = snapshot.betweenWindows {
                return HubOverviewStatus(title: snapshot.statusTitle, subtitle: idle.subtitle(),
                                         symbol: "moon.zzz", tone: .neutral, action: .none)
            }
            return HubOverviewStatus(title: snapshot.statusTitle,
                                     subtitle: HubL10n.text("hub.HubDashboardView.517.1392", fallback: "Open diagnostics for details."),
                                     symbol: "exclamationmark.triangle", tone: .danger, action: .diagnostics)
        case .running:
            return running(snapshot)
        }
    }

    private static func running(_ snapshot: HubSnapshot) -> HubOverviewStatus {
        if let idle = snapshot.betweenWindows {
            return HubOverviewStatus(title: snapshot.statusTitle, subtitle: idle.subtitle(),
                                     symbol: "moon.zzz", tone: .neutral, action: .none)
        }
        if snapshot.collectionAttention != nil {
            return HubOverviewStatus(title: snapshot.statusTitle,
                                     subtitle: HubL10n.text("hub.HubDashboardView.517.1392", fallback: "Open diagnostics for details."),
                                     symbol: "exclamationmark.triangle", tone: .danger, action: .diagnostics)
        }
        let recorder = snapshot.recorderFreshness
        if recorder?.kind == .stale, snapshot.historyFreshness?.importing != true {
            let date = HubHistoryFreshness.dateLabel(recorder?.recorderLastWroteMs)
            return HubOverviewStatus(
                title: HubL10n.text("hub.overview.recorderStale", fallback: "Hub is running, but recording has stalled"),
                subtitle: HubL10n.format("hub.overview.recorderStaleSubtitle", fallback: "The recorder last wrote data on %1$@. Run diagnostics to find out why.", arguments: [date]),
                symbol: "exclamationmark.triangle", tone: .warning, action: .diagnostics)
        }
        if let history = snapshot.historyFreshness {
            let healthy = !history.stale && (history.outcome == nil || history.outcome == .current)
            let tone: HubStatusTone = healthy ? .success : .warning
            let action: HubOverviewAction = history.outcome == .needsAttention ? .diagnostics : .none
            return HubOverviewStatus(title: snapshot.statusTitle, subtitle: history.subtitle,
                                     symbol: tone == .success ? "checkmark.shield" : "exclamationmark.triangle",
                                     tone: tone, action: action)
        }
        if recorder?.kind == .noNewData {
            return HubOverviewStatus(
                title: snapshot.statusTitle,
                subtitle: HubL10n.text("hub.overview.noNewData", fallback: "The source has not produced new data recently."),
                symbol: "clock", tone: .neutral, action: .none)
        }
        return HubOverviewStatus(title: snapshot.statusTitle,
                                 subtitle: HubL10n.text("hub.HubDashboardView.514.1389", fallback: "Hub runs in the background. You can close this window."),
                                 symbol: "checkmark.shield", tone: .success, action: .none)
    }
}

/// How wide Overview lays out: one reading column, or a bounded two-column body with the
/// main state above both. Paragraphs never stretch across the whole window.
enum HubOverviewLayout: Equatable {
    case singleColumn
    case twoColumns

    /// Content width (not window width) from which two columns are used.
    static let twoColumnMinimumWidth: CGFloat = 1_100
    static let twoColumnContentWidth: CGFloat = 1_080

    static func make(forWidth width: CGFloat) -> HubOverviewLayout {
        width >= twoColumnMinimumWidth ? .twoColumns : .singleColumn
    }

    /// The content column's width inside `width` points, keeping the page inset on both sides.
    func contentWidth(forWidth width: CGFloat) -> CGFloat {
        let preferred = self == .twoColumns ? Self.twoColumnContentWidth : HubMetrics.contentWidth
        return max(0, min(preferred, width - 2 * HubMetrics.pageInset))
    }
}

/// Which section an embedded utility (Diagnostics, Logs, Service Details) returns to.
enum HubEmbeddedOrigin {
    /// The page the owner was on when they opened it. A utility opened while another is
    /// already shown keeps that first page. A direct entry (a notification) has no
    /// originating page and uses the utility's natural home.
    static func parent(selected: HubMainSection, existing: HubMainSection?,
                       directEntry: Bool, home: HubMainSection) -> HubMainSection {
        if directEntry { return home }
        return existing ?? selected
    }
}

/// Section titles sized to their translations: icons go first when the group would be too wide.
enum HubNavigationSizing {
    static let horizontalInset: CGFloat = 16
    static let iconAndGap: CGFloat = 18 + 6
    static let spacing: CGFloat = 4
    static let labelCellPadding: CGFloat = 4
    static let minimumButtonWidth: CGFloat = 96
    static let maximumGroupWidth: CGFloat = 560

    struct Layout: Equatable {
        let widths: [CGFloat]
        let showsIcons: Bool
        var total: CGFloat { widths.reduce(0, +) + spacing * CGFloat(max(0, widths.count - 1)) }
    }

    static func layout(titleWidths: [CGFloat], maximumWidth: CGFloat = maximumGroupWidth) -> Layout {
        func widths(icons: Bool) -> [CGFloat] {
            titleWidths.map { max(minimumButtonWidth, ceil($0) + 2 * horizontalInset + (icons ? iconAndGap : 0)) }
        }
        let withIcons = Layout(widths: widths(icons: true), showsIcons: true)
        if withIcons.total <= maximumWidth { return withIcons }
        let compact = Layout(widths: widths(icons: false), showsIcons: false)
        if compact.total <= maximumWidth { return compact }
        // Still too wide: share the room in proportion; the longest titles truncate last.
        let gaps = spacing * CGFloat(max(0, compact.widths.count - 1))
        let scale = max(0, maximumWidth - gaps) / max(1, compact.widths.reduce(0, +))
        return Layout(widths: compact.widths.map { floor($0 * scale) }, showsIcons: false)
    }
}

/// Which Import History route a Hub offers. The File menu, the Settings row and the Overview
/// button all ask this one place, so they cannot disagree about availability.
enum HubImportRoute: Equatable {
    case none
    /// A Hub that has not been set up: import is part of first-run setup.
    case firstSetup
    /// A signed-in Hub with a working database: import runs from a sheet.
    case afterWindows

    static func route(for snapshot: HubSnapshot) -> HubImportRoute {
        if snapshot.shouldOfferSourceImport { return .firstSetup }
        if snapshot.shouldOfferImportAfterWindows { return .afterWindows }
        return .none
    }

    var isAvailable: Bool { self != .none }

    var settingsDetail: String {
        switch self {
        case .afterWindows:
            return HubL10n.text("hub.settings.import.afterWindows", fallback: "Add history from your earlier source to this Hub.")
        case .firstSetup, .none:
            return HubL10n.text("hub.HubNavigationBar.464.1503", fallback: "Import your existing vehicle history.")
        }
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
    /// Events kept for the Activity page; Overview shows only the newest `overviewPreviewCount`.
    static let sessionLimit = 50
    static let overviewPreviewCount = 3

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

    /// The Overview preview: the newest few of the session list.
    var overviewPreview: [HubActivity] { Array(activities.prefix(Self.overviewPreviewCount)) }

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
