// SPDX-License-Identifier: AGPL-3.0-only

import XCTest
@testable import Tesatlas_Hub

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
        XCTAssertEqual(importing.latestDriveEndMs, current.latestDriveEndMs)
        XCTAssertEqual(offline.latestChargeEndMs, current.latestChargeEndMs)
        XCTAssertEqual(attention.latestDriveEndMs, current.latestDriveEndMs)
        XCTAssertEqual(attention.latestChargeEndMs, current.latestChargeEndMs)
        XCTAssertEqual(attention.subtitle, "Hub could not refresh this source. Your saved history is still available. Check your source connection or see Refresh a large history manually in the Mac setup guide.")
        XCTAssertNil(empty.latestDriveEndMs)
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
