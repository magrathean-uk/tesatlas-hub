// SPDX-License-Identifier: AGPL-3.0-only

import XCTest
@testable import Tesatlas_Hub

/// A Hub that this app paused is started again, also when the app dies in between. The
/// launchd state is scripted; "another launch" is a new controller over the same folder.
@MainActor
final class HubOwedRestartTests: XCTestCase {
    /// Answers every command except the held ones, whose answer never comes.
    private final class Runner: HubCommandRunning, @unchecked Sendable {
        var held: Set<String> = []
        var results: [String: Result<String, Error>] = [:]
        private(set) var commands: [String] = []

        func run(arguments: [String], completion: @escaping @Sendable (Result<String, Error>) -> Void) {
            let command = arguments.first { !$0.hasPrefix("-") && !$0.hasSuffix("config.toml") } ?? ""
            commands.append(command)
            guard !held.contains(command) else { return }
            completion(results[command] ?? .success("{}"))
        }
    }

    private var home: URL!
    private var rig: LifecycleRig!
    private var config: URL { home.appendingPathComponent("Library/Application Support/Tesatlas Hub/config.toml") }
    private var owed: HubOwedRestart { HubOwedRestart(config: config) }

    override func setUpWithError() throws {
        home = HubTestScratch.fixtureRoot("owed-restart")
        try FileManager.default.createDirectory(at: config.deletingLastPathComponent(), withIntermediateDirectories: true)
        try "data_dir = \"/tmp/hub\"\n[geocoder]\nenabled = false\n".write(to: config, atomically: true, encoding: .utf8)
        rig = LifecycleRig(loaded: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: home)
        rig = nil
    }

    /// A controller as a new launch of the app has it: nothing is remembered in memory.
    private func launch(_ runner: Runner = Runner()) -> HubController {
        let clock = rig.clock, scheduler = rig.scheduler, preflight = rig.preflightResult
        let service = LaunchctlServiceController(
            agent: rig.agent, launchctl: rig.launchctl, preflight: { $0(preflight) }, uid: getuid(),
            plist: URL(fileURLWithPath: "/fixture/Library/LaunchAgents/com.tesatlas.hub.plist"),
            clock: { clock.now }, schedule: { scheduler.schedule($0, $1) }, executor: { $0() })
        return HubController(environment: [:], commandRunner: runner, serviceRunner: service,
                             launchAgent: rig.agent, dataRemover: nil, homeDirectory: home,
                             serviceInstalledOverride: true)
    }

    private func resume(_ controller: HubController) {
        let done = expectation(description: "launch recovery finished")
        controller.resumePausedHub { done.fulfill() }
        wait(for: [done], timeout: 3)
    }

    private func applyLookup(_ controller: HubController) -> Result<Bool, Error> {
        let done = expectation(description: "address lookup finished")
        var outcome: Result<Bool, Error> = .failure(HubActionError.commandFailed("not run"))
        controller.applyAddressLookup(true) { outcome = $0; done.fulfill() }
        wait(for: [done], timeout: 3)
        return outcome
    }

    func testAnAppThatDiesDuringDiagnosticsStartsTheHubAgainAtItsNextLaunch() {
        let runner = Runner()
        runner.held = ["doctor"]
        launch(runner).runFullDiagnostics { _ in XCTFail("the checks never finish") }
        XCTAssertEqual(runner.commands, ["doctor"])
        XCTAssertFalse(rig.launchctl.loaded, "the Hub is paused for the checks")
        XCTAssertTrue(owed.resumeOwed)

        resume(launch())
        XCTAssertTrue(rig.launchctl.loaded)
        XCTAssertFalse(owed.isRecorded, "a started Hub is owed nothing")

        // The next launch finds a running Hub and nothing to do.
        rig.events = []
        resume(launch())
        XCTAssertEqual(rig.launchctlEvents, [])
    }

    func testDiagnosticsThatFinishLeaveNoRecord() {
        let done = expectation(description: "diagnostics finished")
        launch().runFullDiagnostics { _ in done.fulfill() }
        wait(for: [done], timeout: 3)
        XCTAssertTrue(rig.launchctl.loaded)
        XCTAssertFalse(owed.isRecorded)
    }

    func testAStartThatFailsAtLaunchStaysOwedAndAStopCancelsIt() throws {
        try owed.oweResume()
        rig.launchctl.loaded = false
        rig.preflightResult = .failure(HubActionError.commandFailed("not ready"))
        let controller = launch()
        resume(controller)
        XCTAssertFalse(rig.launchctl.loaded)
        XCTAssertTrue(owed.resumeOwed)
        XCTAssertTrue(controller.diagnostics().contains { $0.contains("could not be started again") })

        rig.preflightResult = .success("")
        let stopped = expectation(description: "stopped")
        let second = launch()
        second.stopHub { result in
            if case let .failure(error) = result { XCTFail(error.localizedDescription) }
            stopped.fulfill()
        }
        wait(for: [stopped], timeout: 3)
        XCTAssertFalse(owed.isRecorded)
        resume(second)
        XCTAssertFalse(rig.launchctl.loaded, "a Hub the owner stopped stays stopped")
    }

    func testARecordOfAnEarlierVersionIsHonouredAndOneOfAnotherHubIsNot() throws {
        rig.launchctl.loaded = false
        try HubController.writeDurablePrivateFile(Data(), to: owed.earlierURL)
        resume(launch())
        XCTAssertTrue(rig.launchctl.loaded)
        XCTAssertFalse(owed.isRecorded)

        rig.launchctl.loaded = false
        let other = home.appendingPathComponent("Other/config.toml")
        try HubOwedRestart(config: other).oweResume()
        try FileManager.default.copyItem(at: HubOwedRestart(config: other).url, to: owed.url)
        resume(launch())
        XCTAssertFalse(rig.launchctl.loaded)
    }

    func testAddressLookupChecksFirstAndLeavesARunningHubRunningWhenTheyFail() throws {
        let runner = Runner()
        runner.results["preflight"] = .failure(HubActionError.commandFailed("not ready"))
        let before = try Data(contentsOf: config)
        XCTAssertThrowsError(try applyLookup(launch(runner)).get())
        XCTAssertTrue(rig.launchctl.loaded)
        XCTAssertFalse(rig.launchctlEvents.contains("bootout"), "\(rig.launchctlEvents)")
        XCTAssertEqual(try Data(contentsOf: config), before)
        XCTAssertFalse(owed.isRecorded)
    }

    func testAddressLookupWhoseStartFailsStartsTheHubAgainAndNeverDisablesIt() throws {
        // The service's own checks fail although the ones made before the pause passed.
        rig.preflightResult = .failure(HubActionError.commandFailed("not ready"))
        XCTAssertThrowsError(try applyLookup(launch()).get())
        XCTAssertTrue(rig.launchctl.loaded)
        XCTAssertFalse(rig.launchctlEvents.contains("disable"), "\(rig.launchctlEvents)")
        XCTAssertFalse(owed.resumeOwed)
    }

    func testAddressLookupRestartsTheHubWithTheNewChoice() throws {
        XCTAssertTrue(try applyLookup(launch()).get())
        XCTAssertTrue(rig.launchctl.loaded)
        XCTAssertTrue(HubConfigEditor.addressLookupEnabled(in: try String(contentsOf: config, encoding: .utf8)))
        XCTAssertFalse(rig.launchctlEvents.contains("disable"), "\(rig.launchctlEvents)")
        XCTAssertFalse(owed.isRecorded)
    }
}
