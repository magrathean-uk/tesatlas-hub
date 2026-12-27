// SPDX-License-Identifier: AGPL-3.0-only

import XCTest
@testable import Tesatlas_Hub

/// The app changes `config.toml` in place or not at all: it never adds a second definition of
/// a table the owner wrote in another form.
@MainActor
final class HubConfigEditorTests: XCTestCase {
    private typealias Edit = (name: String, table: String, run: (String) throws -> String)

    private let edits: [Edit] = [
        ("provider", "collector", { try HubConfigEditor.settingCollectorProvider("fleet", in: $0) }),
        ("interval", "collector", { try HubConfigEditor.settingCollectorInterval(0, in: $0) }),
        ("address lookup", "geocoder", { try HubConfigEditor.settingAddressLookup(true, in: $0) }),
        ("offline defaults", "terrain", { try HubConfigEditor.addingOfflineDefaults(to: $0) })
    ]

    func testSpacedAndQuotedHeadersAreEditedInPlace() throws {
        for header in ["[ %@ ]", "[\"%@\"] # mine", "  [ '%@' ]"] {
            for edit in edits {
                let line = header.replacingOccurrences(of: "%@", with: edit.table)
                let updated = try edit.run("data_dir = \"/d\"\n\n\(line)\nother = 1\n")
                let headers = updated.split(separator: "\n")
                    .compactMap { try? HubConfigEditor.header(String($0)) }
                    .filter { $0.path == [edit.table] }
                XCTAssertEqual(headers.count, 1, "\(edit.name) \(header): \(updated)")
                XCTAssertTrue(updated.contains(line), "\(edit.name): the owner's header stays")
                XCTAssertTrue(updated.contains("other = 1"), "\(edit.name): other keys stay")
            }
        }
    }

    func testFormsThatWouldNeedASecondDefinitionAreRefused() {
        for form in ["%@.enabled = true\n", "%@ = { enabled = true }\n", "[[%@]]\nenabled = true\n",
                     "[%@]\n[terrain.sub]\n[%@]\n", "[%@\n", "[%@]\nnote = '''\n[%@]\n'''\n",
                     "[%@]\r\nenabled = true\r\n"] {
            for edit in edits {
                let content = form.replacingOccurrences(of: "%@", with: edit.table)
                XCTAssertThrowsError(try edit.run(content), "\(edit.name): \(content)") {
                    XCTAssertEqual($0 as? HubConfigEditor.Refusal, .unsupportedForm)
                }
            }
        }
        XCTAssertThrowsError(try HubConfigEditor.settingAddressLookup(true, in: "[geocoder]\nenabled = true\nenabled = false\n"))
    }

    func testValuesAreReadWithoutTheirCommentsAndInEveryHeaderForm() {
        let content = "[ \"collector\" ]\nprovider = \"fleet\" # \"legacy\"\ninterval_seconds = 1_800 # half an hour\n"
            + "[geocoder]\nendpoint = \"https://geo.example.test/#a\"\nenabled = true\n"
        XCTAssertEqual(HubConfigEditor.collectorProvider(in: content), "fleet")
        XCTAssertEqual(HubConfigEditor.collectorIntervalSeconds(in: content), 1_800)
        XCTAssertTrue(HubConfigEditor.addressLookupEnabled(in: content))
        XCTAssertEqual(HubConfigEditor.string(at: ["geocoder", "endpoint"], in: content), "https://geo.example.test/#a")
        XCTAssertFalse(HubConfigEditor.isHistoryOnly(content))
        XCTAssertTrue(HubConfigEditor.isHistoryOnly("import_source.mode = 'history-only'\n"))
    }

    func testAChangeTheHubDoesNotAcceptLeavesTheConfigurationAndTheRunningHubAlone() throws {
        let home = HubTestScratch.fixtureRoot("config-check")
        defer { try? FileManager.default.removeItem(at: home) }
        let folder = home.appendingPathComponent("Library/Application Support/Tesatlas Hub", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let config = folder.appendingPathComponent("config.toml")
        let original = "data_dir = \"/d\"\n[geocoder]\nenabled = false\n"
        try original.write(to: config, atomically: true, encoding: .utf8)
        let checked = LockedValue<[String]>([])
        let controller = HubController(homeDirectory: home, serviceInstalledOverride: false, configCheck: { candidate in
            checked.withValue { $0.append((try? String(contentsOf: candidate, encoding: .utf8)) ?? "") }
            throw HubConfigEditor.Refusal.refusedByHub
        })
        XCTAssertThrowsError(try controller.setAddressLookup(true))
        XCTAssertEqual(checked.value.count, 1)
        XCTAssertTrue(checked.value.first?.contains("enabled = true") == true, "the Hub is shown the edited text")
        XCTAssertEqual(try String(contentsOf: config, encoding: .utf8), original)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folder.path), ["config.toml"],
                       "the private copy is removed")
    }
}
