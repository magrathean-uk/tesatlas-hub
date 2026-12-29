// SPDX-License-Identifier: AGPL-3.0-only

import XCTest
@testable import Tesatlas_Hub

@MainActor
final class HubPresentationStateTests: XCTestCase {
    func testHistoryFreshnessDistinguishesEmptyCurrentStaleOfflineAndImporting() throws {
        let dates = [
            "lastSourceObservationMs": 1_800_000_000_000,
            "lastSuccessMs": 1_800_000_001_000,
            "latestDriveEndMs": 1_799_999_000_000,
            "latestChargeEndMs": 1_799_999_030_000,
        ]
        func status(_ outcome: String?, stale: Bool = false, importing: Bool = false,
                    recorded: Bool = true) throws -> HubHistoryFreshness {
            var payload: [String: Any] = ["stale": stale, "importing": importing]
            if let outcome { payload["outcome"] = outcome }
            if recorded { dates.forEach { payload[$0.key] = $0.value } }
            return try XCTUnwrap(HubHistoryFreshness.parse(payload))
        }
        let empty = try status(nil, recorded: false)
        let current = try status("current")
        let stale = try status("current", stale: true)
        let offline = try status("source_unavailable", stale: true)
        let attention = try status("needs_attention", stale: true)
        let importing = try status("current", stale: true, importing: true)
        XCTAssertEqual(Set([empty, current, stale, offline, attention, importing].map(\.subtitle)).count, 6)
        // Missing dates alone never prove empty history: a stale report without dates says stale.
        let staleWithoutDates = try status(nil, stale: true, recorded: false)
        XCTAssertEqual(staleWithoutDates.subtitle, stale.subtitle)
        XCTAssertNotEqual(staleWithoutDates.subtitle, empty.subtitle)
        XCTAssertEqual(importing.latestDriveEndMs, current.latestDriveEndMs)
        XCTAssertEqual(offline.latestChargeEndMs, current.latestChargeEndMs)
        XCTAssertEqual(attention.latestDriveEndMs, current.latestDriveEndMs)
        XCTAssertEqual(attention.latestChargeEndMs, current.latestChargeEndMs)
        XCTAssertEqual(attention.subtitle, "Hub could not refresh this source. Your saved history is still available. Check your source connection or see Refresh a large history manually in the Mac setup guide.")
        XCTAssertNil(empty.latestDriveEndMs)
    }

    private func overviewSnapshot(health: HubHealth = .running,
                                  history: [String: Any]? = nil,
                                  recorder: [String: Any]? = nil,
                                  checking: Bool = false) -> HubSnapshot {
        var snapshot = HubSnapshot(health: health, service: "Service", account: "Account", accountState: .connected,
                                   provider: nil, vehicleName: "Vehicle", vehicle: "Vehicle", hasConfiguredVehicle: true,
                                   controlVehicleID: nil, controlVehicles: [], database: "Database",
                                   databaseState: .healthy, activity: [], version: HubRelease.bundledVersion,
                                   dataDirectory: nil, diagnosticLines: [])
        snapshot.checkingStatus = checking
        snapshot.historyFreshness = HubHistoryFreshness.parse(history)
        snapshot.recorderFreshness = HubRecorderFreshness.parse(recorder)
        return snapshot
    }

    func testOverviewStatusKeepsStoppedServiceVisibleDespiteFreshHistory() {
        let fresh: [String: Any] = ["stale": false, "importing": false, "outcome": "current",
                                    "latestDriveEndMs": 1_799_999_000_000]
        let status = HubOverviewStatus.make(for: overviewSnapshot(health: .stopped, history: fresh))
        XCTAssertEqual(status.action, .start)
        XCTAssertEqual(status.tone, .warning)
        XCTAssertNotEqual(status.subtitle, HubHistoryFreshness.parse(fresh)?.subtitle)
    }

    func testOverviewStatusOffersDiagnosticsForStaleRecorderOnRunningService() {
        let stale: [String: Any] = ["recorderLastWroteMs": 1_700_000_000_000, "recorderStale": true,
                                    "recorderStatusReason": "recorder_stale"]
        let status = HubOverviewStatus.make(for: overviewSnapshot(recorder: stale))
        XCTAssertEqual(status.action, .diagnostics)
        XCTAssertEqual(status.tone, .warning)
        XCTAssertEqual(status.symbol, "exclamationmark.triangle")
    }

    func testOverviewStatusKeepsRecorderObservationsDistinct() {
        func recorder(_ reason: String?, stale: Bool, wrote: Int64?) -> [String: Any] {
            var payload: [String: Any] = ["recorderStale": stale]
            if let wrote { payload["recorderLastWroteMs"] = wrote }
            if let reason { payload["recorderStatusReason"] = reason }
            return payload
        }
        let stale = HubRecorderFreshness.parse(recorder("recorder_stale", stale: true, wrote: 1))
        let quiet = HubRecorderFreshness.parse(recorder("no_new_data", stale: true, wrote: 1))
        let unknown = HubRecorderFreshness.parse(recorder("recorder_observation_unavailable", stale: false, wrote: nil))
        let fresh = HubRecorderFreshness.parse(recorder(nil, stale: false, wrote: 1))
        XCTAssertEqual([stale, quiet, unknown, fresh].map { $0?.kind }, [.stale, .noNewData, .unavailable, .fresh])
        XCTAssertEqual(Set([stale, quiet, unknown, fresh].compactMap { $0?.rowValue }).count, 4)
        // No new data and an unknown observation never raise a diagnostics action.
        XCTAssertEqual(HubOverviewStatus.make(for: overviewSnapshot(recorder: recorder("no_new_data", stale: true, wrote: 1))).action, .none)
        XCTAssertEqual(HubOverviewStatus.make(for: overviewSnapshot(recorder: recorder("recorder_observation_unavailable", stale: false, wrote: nil))).action, .none)
    }

    func testOverviewStatusChecksImportsAndRecoversConsistently() {
        let checking = HubOverviewStatus.make(for: overviewSnapshot(checking: true))
        XCTAssertEqual(checking.tone, .neutral)
        XCTAssertEqual(checking.action, .none)
        let importing: [String: Any] = ["stale": true, "importing": true, "outcome": "current"]
        let stalledRecorder: [String: Any] = ["recorderStale": true, "recorderStatusReason": "recorder_stale"]
        let whileImporting = HubOverviewStatus.make(for: overviewSnapshot(history: importing, recorder: stalledRecorder))
        XCTAssertEqual(whileImporting.subtitle, HubHistoryFreshness.parse(importing)?.subtitle)
        let degraded = HubOverviewStatus.make(for: overviewSnapshot(health: .degraded))
        XCTAssertEqual(degraded.action, .diagnostics)
        XCTAssertEqual(degraded.tone, .danger)
        let normal = HubOverviewStatus.make(for: overviewSnapshot())
        XCTAssertEqual(normal.tone, .success)
        XCTAssertEqual(normal.action, .none)
    }

    /// The service reads an outcome that a later build stored as `unknown`. The dates beside it stay valid.
    func testUnknownRefreshOutcomeKeepsTheDatesAndWarns() throws {
        func report(outcome: String = "unknown", stale: Bool = false, importing: Bool = false) -> [String: Any] {
            ["outcome": outcome, "stale": stale, "importing": importing, "lastSourceObservationMs": 5,
             "lastSuccessMs": 7, "latestDriveEndMs": 3, "latestChargeEndMs": 4]
        }
        for (stale, importing) in [(false, false), (true, false), (false, true), (true, true)] {
            let payload = report(stale: stale, importing: importing)
            let history = try XCTUnwrap(HubHistoryFreshness.parse(payload))
            XCTAssertEqual(history.lastSourceObservationMs, 5)
            XCTAssertEqual(history.lastSuccessMs, 7)
            XCTAssertEqual(history.latestDriveEndMs, 3)
            XCTAssertEqual(history.latestChargeEndMs, 4)
            // Fresh: status unavailable. Stale and importing: the same words as for a known outcome.
            let known = try XCTUnwrap(HubHistoryFreshness.parse(report(outcome: "current", stale: stale, importing: importing)))
            let expected = stale || importing ? known.subtitle
                : HubL10n.text("hub.overview.statusUnavailable", fallback: "Status unavailable")
            XCTAssertEqual(history.subtitle, expected)

            let running = HubOverviewStatus.make(for: overviewSnapshot(history: payload))
            XCTAssertEqual(running.tone, .warning)
            XCTAssertEqual(running.symbol, "exclamationmark.triangle")
            XCTAssertEqual(running.subtitle, expected)
            XCTAssertEqual(running.action, .none)
            let stopped = HubOverviewStatus.make(for: overviewSnapshot(health: .stopped, history: payload))
            XCTAssertEqual(stopped, HubOverviewStatus.make(for: overviewSnapshot(health: .stopped)))
            XCTAssertEqual(stopped.action, .start)
        }
        // Without dates it is still not reported as an empty history.
        let undated = HubHistoryFreshness.parse(["outcome": "unknown", "stale": false, "importing": false])
        XCTAssertEqual(undated?.subtitle, HubL10n.text("hub.overview.statusUnavailable", fallback: "Status unavailable"))
        // Only the documented fallback is accepted; a malformed report stays invalid.
        XCTAssertNil(HubHistoryFreshness.parse(report(outcome: "some_future_outcome")))
        var malformed = report()
        malformed["lastSuccessMs"] = "7"
        XCTAssertNil(HubHistoryFreshness.parse(malformed))
    }

    func testOverviewLayoutUsesTwoBoundedColumnsOnlyWhenThereIsRoom() {
        XCTAssertEqual(HubOverviewLayout.make(forWidth: 820), .singleColumn)
        XCTAssertEqual(HubOverviewLayout.make(forWidth: 960), .singleColumn)
        XCTAssertEqual(HubOverviewLayout.make(forWidth: 1_099), .singleColumn)
        XCTAssertEqual(HubOverviewLayout.make(forWidth: 1_200), .twoColumns)
        XCTAssertEqual(HubOverviewLayout.make(forWidth: 1_440), .twoColumns)
        // The reading column keeps its inset at the minimum and never stretches past the bound.
        XCTAssertEqual(HubOverviewLayout.singleColumn.contentWidth(forWidth: 820), HubMetrics.contentWidth)
        XCTAssertEqual(HubOverviewLayout.singleColumn.contentWidth(forWidth: 760), 760 - 2 * HubMetrics.pageInset)
        XCTAssertEqual(HubOverviewLayout.twoColumns.contentWidth(forWidth: 1_100), 1_100 - 2 * HubMetrics.pageInset)
        XCTAssertEqual(HubOverviewLayout.twoColumns.contentWidth(forWidth: 1_200), HubOverviewLayout.twoColumnContentWidth)
        XCTAssertEqual(HubOverviewLayout.twoColumns.contentWidth(forWidth: 1_440), HubOverviewLayout.twoColumnContentWidth)
        XCTAssertLessThan(HubOverviewLayout.twoColumnContentWidth, 1_440 - 2 * HubMetrics.pageInset)
        XCTAssertEqual(HubOverviewLayout.twoColumns.contentWidth(forWidth: 0), 0)
    }

    func testPrivacyNoteAgreesWithTheAddressLookupSettingInEveryState() {
        let unavailable = HubPrivacyNote.text(addressLookup: nil)
        let on = HubPrivacyNote.text(addressLookup: HubAddressLookupPreference(enabled: true, appliesAfterRestart: false))
        let off = HubPrivacyNote.text(addressLookup: HubAddressLookupPreference(enabled: false, appliesAfterRestart: false))
        let pending = HubPrivacyNote.text(addressLookup: HubAddressLookupPreference(enabled: true, appliesAfterRestart: true))
        XCTAssertEqual(unavailable, "History is stored on this Mac.")
        XCTAssertTrue(on.hasPrefix(unavailable))
        XCTAssertTrue(on.contains(HubController.addressLookupProviderName), "names who receives positions")
        XCTAssertTrue(off.contains("Address lookup is off"))
        XCTAssertFalse(off.contains(HubController.addressLookupProviderName))
        XCTAssertFalse(off.contains("leave this Mac"), "the switch covers address lookup only")
        let own = HubPrivacyNote.text(addressLookup: HubAddressLookupPreference(
            enabled: true, appliesAfterRestart: false, provider: "geocoder.example"))
        XCTAssertTrue(own.contains("geocoder.example"))
        XCTAssertFalse(own.contains(HubController.addressLookupProviderName))
        XCTAssertTrue(pending.contains("Applies after restart."))
        XCTAssertEqual(Set([unavailable, on, off, pending]).count, 4)
        XCTAssertFalse(unavailable.contains("stays on this Mac"), "no unconditional claim")
    }

    func testAddressLookupProviderIsTheHostOfTheConfiguredEndpoint() {
        let offered = HubController.addressLookupProviderName
        func provider(_ endpoint: String) -> String {
            HubController.addressLookupProvider(in: "data_dir = \"/tmp/hub\"\n\n[geocoder]\nenabled = true\n\(endpoint)\n")
        }
        XCTAssertEqual(HubController.addressLookupProvider(in: nil), offered)
        XCTAssertEqual(provider(""), offered)
        XCTAssertEqual(provider("endpoint = \"\(HubController.addressLookupEndpoint)\""), offered)
        XCTAssertEqual(provider("endpoint = \"https://geocoder.example/search\" # own server"), "geocoder.example")
        XCTAssertEqual(provider("[terrain]\nendpoint = \"https://tiles.example/\""), offered, "another table's endpoint")
    }

    func testEmbeddedUtilitiesReturnToTheActualStartingPage() {
        for start in [HubMainSection.dashboard, .vehicles, .activity, .settings] {
            XCTAssertEqual(HubEmbeddedOrigin.parent(selected: start, existing: nil, directEntry: false, home: .settings), start)
        }
        // A second utility opened from the first still returns to the first page.
        XCTAssertEqual(HubEmbeddedOrigin.parent(selected: .settings, existing: .dashboard, directEntry: false, home: .settings), .dashboard)
        // A notification has no starting page, so it uses the utility's home.
        XCTAssertEqual(HubEmbeddedOrigin.parent(selected: .dashboard, existing: nil, directEntry: true, home: .settings), .settings)
    }

    func testNavigationSizingFitsTranslatedTitlesAndDropsIconsBeforeTruncating() {
        let english = HubNavigationSizing.layout(titleWidths: [30, 30, 30, 30])
        XCTAssertTrue(english.showsIcons)
        XCTAssertEqual(english.widths, [96, 96, 96, 96], "very short titles keep the minimum width")
        // German "Einstellungen" needs more than the old fixed 120 points.
        let german = HubNavigationSizing.layout(titleWidths: [56, 66, 58, 92])
        XCTAssertTrue(german.showsIcons)
        XCTAssertGreaterThan(german.widths[3], 120)
        XCTAssertEqual(german.widths[3], 92 + 32 + 24)
        // Long titles: the compact form has no icons and every title still fits whole.
        let long = HubNavigationSizing.layout(titleWidths: [90, 100, 95, 130])
        XCTAssertFalse(long.showsIcons)
        XCTAssertEqual(long.widths, [122, 132, 127, 162])
        XCTAssertLessThanOrEqual(long.total, HubNavigationSizing.maximumGroupWidth)
        // Beyond that the group never exceeds the bound.
        let huge = HubNavigationSizing.layout(titleWidths: [300, 300, 300, 300])
        XCTAssertLessThanOrEqual(huge.total, HubNavigationSizing.maximumGroupWidth)
        XCTAssertEqual(huge.widths.count, 4)
    }

    func testImportRouteIsOneDecisionSharedByFileSettingsAndOverview() {
        var snapshot = overviewSnapshot(health: .stopped)
        snapshot.accountState = .notConfigured
        snapshot.databaseState = .awaitingSetup
        XCTAssertEqual(HubImportRoute.route(for: snapshot), .firstSetup)
        XCTAssertTrue(HubImportRoute.route(for: snapshot).isAvailable)

        // A signed-in Hub with a working database imports from the sheet; Settings used to hide this.
        let signedIn = overviewSnapshot(health: .running)
        XCTAssertEqual(HubImportRoute.route(for: signedIn), .afterWindows)
        XCTAssertTrue(HubImportRoute.route(for: signedIn).isAvailable)
        XCTAssertNotEqual(HubImportRoute.afterWindows.settingsDetail, HubImportRoute.firstSetup.settingsDetail)

        // Neither route: a running Hub with no account, or an unknown database.
        var running = overviewSnapshot(health: .running)
        running.accountState = .notConfigured
        running.databaseState = .awaitingSetup
        XCTAssertEqual(HubImportRoute.route(for: running), .none)
        var unknown = overviewSnapshot(health: .stopped)
        unknown.accountState = .unknown
        unknown.databaseState = .unknown
        XCTAssertEqual(HubImportRoute.route(for: unknown), .none)
        XCTAssertFalse(HubImportRoute.none.isAvailable)
    }

    func testActivityKeepsASessionListWhileOverviewPreviewsThree() {
        var store = HubSessionActivityStore(limit: HubSessionActivityStore.sessionLimit, now: { Date(timeIntervalSince1970: 100) })
        [HubSessionEvent.hubSetUp, .hubStarted, .hubStopped, .hubRestarted, .accountDisconnected].forEach { store.record($0) }
        XCTAssertEqual(store.activities.count, 5, "the fourth and fifth events stay in the session list")
        XCTAssertEqual(store.overviewPreview.count, HubSessionActivityStore.overviewPreviewCount)
        XCTAssertEqual(store.overviewPreview.map(\.message), Array(store.activities.map(\.message).prefix(3)))
        XCTAssertTrue(store.activities.map(\.message).contains("Hub set up and started"))
        XCTAssertFalse(store.overviewPreview.map(\.message).contains("Hub set up and started"))
    }

    func testDiagnosticsLeadsWithTheFirstFailingCheckItsAgeAndAnAction() {
        let rows = [
            HubDiagnosticRow(title: "Database", detail: "Readable.", outcome: .passed),
            HubDiagnosticRow(title: "Credentials", detail: "Sign in again.\nMore text", outcome: .failed),
            HubDiagnosticRow(title: "Backups", detail: "Folder missing.", outcome: .failed)
        ]
        let ranAt = Date(timeIntervalSince1970: 1_000)
        let lead = HubDiagnosticsPresentation.leadSummary(rows: rows, ranAt: ranAt, now: ranAt.addingTimeInterval(5))
        XCTAssertEqual(lead, "Needs attention first: Credentials. Sign in again. Other checks that failed: 1. Checked just now. Open its row below for details, fix it, then run diagnostics again.")
        XCTAssertNil(HubDiagnosticsPresentation.leadSummary(rows: [rows[0]], ranAt: ranAt, now: ranAt))
        XCTAssertNil(HubDiagnosticsPresentation.leadSummary(rows: [], ranAt: nil, now: ranAt))
        XCTAssertFalse(HubDiagnosticsPresentation.leadSummary(rows: [rows[2]], ranAt: nil, now: ranAt)!.contains("Checked"), "age only when known")
    }

    func testModalStateReusesSameKindAndReplacesDifferentKind() {
        var state = HubModalState()
        XCTAssertEqual(state.request(.logs), .present(.logs))
        XCTAssertEqual(state.request(.logs), .reuse(.logs))
        XCTAssertEqual(state.request(.diagnostics), .replace(old: .logs, new: .diagnostics))
        state.dismiss(.diagnostics)
        XCTAssertNil(state.active)
    }

    func testActivityIsNewestFirstBoundedAndRealEventOnly() {
        var store = HubSessionActivityStore(limit: 3, now: { Date(timeIntervalSince1970: 100) })
        store.record(.hubStarted)
        store.record(.hubStopped)
        store.record(.hubRestarted)
        store.record(.accountDisconnected)

        XCTAssertEqual(store.activities.count, 3)
        XCTAssertEqual(store.activities.map(\.message), [
            "Tesla account disconnected", "Hub service restarted", "Hub service stopped"
        ])
    }

    func testActivityAgeAdvancesWithTheClock() {
        var clock = Date(timeIntervalSince1970: 1_000)
        var store = HubSessionActivityStore(limit: 3, now: { clock })
        store.record(.hubStarted)
        XCTAssertEqual(store.activities.first?.age, "just now")
        clock = clock.addingTimeInterval(600)
        XCTAssertNotEqual(store.activities.first?.age, "just now")
    }
}
