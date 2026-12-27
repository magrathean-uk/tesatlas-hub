// SPDX-License-Identifier: AGPL-3.0-only

import XCTest
@testable import Tesatlas_Hub

/// The app's side of the rename hand-over (DEC-160) with injected runs, stores
/// and environments: nothing touches the real home, launchd or the Keychain.
@MainActor
final class HubRenameMigrationTests: XCTestCase {
    private let earlierVariable = "TESLATLAS_HUB_REDUCE_MOTION" // rename:keep
    private let earlierDomain = "eu.teslatlas.hub.app" // rename:keep

    func testSpellingsAreDerivedOnlyFromTheCurrentForm() {
        XCTAssertEqual(HubRenameMigration.earlier("eu.tesatlas.hub.app"), earlierDomain)
        XCTAssertNil(HubRenameMigration.earlier(earlierDomain))
        XCTAssertEqual(HubRenameMigration.current(earlierVariable), "TESATLAS_HUB_REDUCE_MOTION")
        XCTAssertNil(HubRenameMigration.current("HOME"))
    }

    func testEarlierEnvironmentVariablesAreAddedOnlyWhereTheCurrentNameIsUnset() {
        let additions = HubRenameMigration.environmentAdditions([
            earlierVariable: "1",
            "TESLATLAS_HUB_INCREASE_CONTRAST": "1", // rename:keep
            "TESATLAS_HUB_INCREASE_CONTRAST": "0",
            "HOME": "/Users/owner",
        ])
        XCTAssertEqual(additions, ["TESATLAS_HUB_REDUCE_MOTION": "1"])
    }

    func testSettingsAreCopiedOnceWithRenamedKeysTheCurrentValuesWinAndTheEarlierDomainStays() {
        var domains: [String: [String: Any]] = [
            earlierDomain: ["TeslatlasHubAppearance": "dark", "NSWindow Frame main": "1 2 3 4"], // rename:keep
            "eu.tesatlas.hub.app": ["NSWindow Frame main": "5 6 7 8"],
        ]
        HubRenameMigration.adoptEarlierPreferences(currentDomain: "eu.tesatlas.hub.app",
                                                   read: { domains[$0] },
                                                   write: { domains[$1] = $0 })
        let current = domains["eu.tesatlas.hub.app"]
        XCTAssertEqual(current?["TesatlasHubAppearance"] as? String, "dark")
        XCTAssertEqual(current?["NSWindow Frame main"] as? String, "5 6 7 8", "same key, different value: current wins")
        XCTAssertEqual(current?[HubRenameMigration.adoptedMarker] as? Bool, true)
        XCTAssertEqual(domains[earlierDomain]?["NSWindow Frame main"] as? String, "1 2 3 4", "the earlier domain is kept")
        // A second launch finds the marker and writes nothing, even after the
        // owner removed an adopted key.
        domains["eu.tesatlas.hub.app"]?["TesatlasHubAppearance"] = nil
        HubRenameMigration.adoptEarlierPreferences(currentDomain: "eu.tesatlas.hub.app",
                                                   read: { domains[$0] },
                                                   write: { _, _ in XCTFail("adopted once only") })
    }

    func testAnInterruptedSettingsCopyIsMadeAgainAndNothingIsLost() {
        var domains: [String: [String: Any]] = [earlierDomain: ["TeslatlasHubAppearance": "dark"]] // rename:keep
        // The write never became durable (the app died first).
        HubRenameMigration.adoptEarlierPreferences(currentDomain: "eu.tesatlas.hub.app",
                                                   read: { domains[$0] },
                                                   write: { _, _ in })
        XCTAssertNotNil(domains[earlierDomain])
        HubRenameMigration.adoptEarlierPreferences(currentDomain: "eu.tesatlas.hub.app",
                                                   read: { domains[$0] },
                                                   write: { domains[$1] = $0 })
        XCTAssertEqual(domains["eu.tesatlas.hub.app"]?["TesatlasHubAppearance"] as? String, "dark")
        XCTAssertNotNil(domains[earlierDomain])
    }

    func testBeforeTheRenameNoSettingsMove() {
        HubRenameMigration.adoptEarlierPreferences(currentDomain: earlierDomain,
                                                   read: { _ in XCTFail("no read"); return nil },
                                                   write: { _, _ in XCTFail("no write") })
    }

    private func recordingStartUp(_ effects: Box) -> HubRenameMigration.StartUp {
        HubRenameMigration.StartUp(environment: { [earlierVariable] in [earlierVariable: "1", "XCTestConfigurationFilePath": "/x"] },
                                   setEnvironment: { name, _ in effects.items.append("setenv \(name)") },
                                   adoptPreferences: { effects.items.append("settings") },
                                   handOver: { effects.items.append("hand-over"); return false })
    }

    private final class Box { var items: [String] = [] }

    /// REV-CX-M08-T12A finding 8: this build (before the swap) changes no
    /// environment variable, copies no settings and runs no helper.
    func testTheCurrentBuildTakesNoStartUpStep() {
        let beforeTheSwap = HubRenameMigration.productName == "Teslatlas Hub" // rename:keep
        XCTAssertEqual(HubRenameMigration.isRenamedBuild, !beforeTheSwap)
        let effects = Box()
        HubRenameMigration.prepareBeforeLaunch(renamed: false, steps: recordingStartUp(effects))
        XCTAssertEqual(effects.items, [])
        if beforeTheSwap {
            HubRenameMigration.prepareBeforeLaunch(steps: recordingStartUp(effects))
            XCTAssertEqual(effects.items, [], "the default follows this build's own name")
        }
        // A renamed build in a test host sets the variables only.
        HubRenameMigration.prepareBeforeLaunch(renamed: true, steps: recordingStartUp(effects))
        XCTAssertEqual(effects.items, ["setenv TESATLAS_HUB_REDUCE_MOTION"])
    }

    func testADeferralShowsTheStepsOwnReason() {
        let outcome = HubRenameMigration.handOver(run: { _ in (75, HubRenameMigrationTests.report("deferred", detail: "window claim held")) },
                                                  installAgent: { XCTFail("not after a deferral") },
                                                  prepareLogs: {})
        XCTAssertEqual(outcome, .retry("window claim held"))
    }

    nonisolated private static func report(_ status: String, install: Bool = false, start: Bool = false, detail: String? = nil) -> Data {
        var object: [String: Any] = ["status": status, "install": install, "start": start]
        if let detail { object["detail"] = detail }
        return try! JSONSerialization.data(withJSONObject: object)
    }

    func testAHandOverInstallsTheCurrentAgentThenCompletesWithStart() {
        var runs: [[String]] = []
        var steps: [String] = []
        let outcome = HubRenameMigration.handOver(run: { arguments in
            runs.append(arguments)
            return arguments.count == 1 ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true)) : (0, HubRenameMigrationTests.report("done"))
        }, installAgent: { steps.append("install") }, prepareLogs: { steps.append("logs") })
        XCTAssertEqual(outcome, .proceed)
        XCTAssertEqual(runs, [["migrate-names"], ["migrate-names", "--complete", "--start"]])
        XCTAssertEqual(steps, ["install", "logs"])
    }

    func testTheHandOverRunsOffTheMainThreadWhileTheMainRunLoopKeepsTurning() {
        XCTAssertTrue(Thread.isMainThread)
        let mainTurned = DispatchSemaphore(value: 0)
        // Runs only if the main run loop turns while the attempt is under way.
        DispatchQueue.main.async { mainTurned.signal() }
        var pumps = 0
        let ranOnMain = LockedValue<Bool?>(nil)
        let stepsShown = LockedValue<[String]>([])
        let outcome = HubRenameMigration.waitOffMain(on: DispatchQueue(label: "hand-over test"), {
            () -> (HubRenameMigration.Outcome, Bool) in
            ranOnMain.withValue { $0 = Thread.isMainThread }
            let saw = mainTurned.wait(timeout: .now() + 5) == .success
            let outcome = HubRenameMigration.handOver(run: { arguments in
                arguments.count == 1 ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true)) : (0, HubRenameMigrationTests.report("done"))
            }, installAgent: {}, prepareLogs: {}, step: { value in stepsShown.withValue { $0.append(value) } })
            return (outcome, saw)
        }, pump: {
            pumps += 1
            RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
        })
        XCTAssertEqual(ranOnMain.value, false, "the attempt runs off the main thread")
        XCTAssertTrue(outcome.1, "the main run loop kept turning while the attempt waited")
        XCTAssertGreaterThan(pumps, 0)
        XCTAssertEqual(outcome.0, .proceed)
        XCTAssertEqual(stepsShown.value, [HubRenameMigration.preparingMessage, HubRenameMigration.startingMessage])
    }

    func testAFailedServingCheckSaysWhyInPlainWordsAndNamesTheCertificate() {
        let reason = "the Hub service answers on its listener with a different TLS certificate from the one in its configuration; restart the Hub service, and if that does not help, renew the LAN certificate"
        let outcome = HubRenameMigration.handOver(run: { arguments in
            arguments.count == 1
                ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true))
                : (1, HubRenameMigrationTests.report("failed", detail: reason))
        }, installAgent: {}, prepareLogs: {})
        guard case let .retry(detail) = outcome else { return XCTFail("a failed check is offered again") }
        XCTAssertTrue(detail.hasPrefix("The Hub service answers"), detail)
        XCTAssertTrue(detail.contains("TLS certificate"), detail)
        XCTAssertTrue(detail.hasSuffix("."), detail)
        XCTAssertEqual(HubRenameMigration.sentence("  done.  "), "Done.")
        XCTAssertEqual(HubRenameMigration.sentence(""), "")
    }

    func testAStoppedHubIsInstalledWithoutStarting() {
        var runs: [[String]] = []
        let outcome = HubRenameMigration.handOver(run: { arguments in
            runs.append(arguments)
            return arguments.count == 1 ? (0, HubRenameMigrationTests.report("prepared", install: true)) : (0, HubRenameMigrationTests.report("done"))
        }, installAgent: {}, prepareLogs: { XCTFail("no logs without a start") })
        XCTAssertEqual(outcome, .proceed)
        XCTAssertEqual(runs.last, ["migrate-names", "--complete"])
    }

    func testNothingToHandOverProceedsAfterOneRun() {
        var runs = 0
        let outcome = HubRenameMigration.handOver(run: { _ in runs += 1; return (0, HubRenameMigrationTests.report("inert")) },
                                                  installAgent: { XCTFail("nothing to install") },
                                                  prepareLogs: {})
        XCTAssertEqual(outcome, .proceed)
        XCTAssertEqual(runs, 1)
    }

    func testADeferredOrFailedStepIsOfferedAgainAndNeverProceeds() {
        let deferred = HubRenameMigration.handOver(run: { _ in (75, HubRenameMigrationTests.report("deferred")) },
                                                   installAgent: { XCTFail("not after a deferral") },
                                                   prepareLogs: {})
        guard case .retry = deferred else { return XCTFail("a deferral is retried") }
        let failed = HubRenameMigration.handOver(run: { _ in (1, HubRenameMigrationTests.report("failed", detail: "disk full")) },
                                                 installAgent: { XCTFail("not after a failure") },
                                                 prepareLogs: {})
        XCTAssertEqual(failed, .retry("Disk full."), "the step's own reason, as a sentence")
        let unreadable = HubRenameMigration.handOver(run: { _ in (0, Data("not json".utf8)) },
                                                     installAgent: { XCTFail("not without a report") },
                                                     prepareLogs: {})
        guard case .retry = unreadable else { return XCTFail("an unreadable report is retried") }
    }

    func testAFailedInstallOrStartIsRetriedAndTheSecondAttemptFinishes() {
        struct WriteFailed: Error {}
        var attempt = 0
        let first = HubRenameMigration.handOver(run: { _ in (0, HubRenameMigrationTests.report("prepared", install: true, start: true)) },
                                                installAgent: { throw WriteFailed() },
                                                prepareLogs: {})
        guard case .retry = first else { return XCTFail("a failed install is retried") }
        let second = HubRenameMigration.handOver(run: { arguments in
            attempt += 1
            return arguments.count == 1
                ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true))
                : (1, HubRenameMigrationTests.report("failed", detail: "not ready"))
        }, installAgent: {}, prepareLogs: {})
        XCTAssertEqual(second, .retry("Not ready."))
        let third = HubRenameMigration.handOver(run: { arguments in
            arguments.count == 1 ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true)) : (0, HubRenameMigrationTests.report("done"))
        }, installAgent: {}, prepareLogs: {})
        XCTAssertEqual(third, .proceed)
        XCTAssertEqual(attempt, 2)
    }

    func testAReplacementWithARealFaultIsOfferedAgainWithTheStepsOwnReason() {
        let fault = "the Hub service did not start under its current name: "
            + "the Hub service is running but cannot serve its history (catalogue_unavailable)"
        let outcome = HubRenameMigration.handOver(run: { arguments in
            arguments.count == 1
                ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true))
                : (1, HubRenameMigrationTests.report("failed", detail: fault))
        }, installAgent: {}, prepareLogs: {})
        XCTAssertEqual(outcome, .retry(HubRenameMigration.sentence(fault)))
    }

    func testAStepStillRunningIsOfferedAgainAsInProgressAndNothingFollows() {
        let preparing = HubRenameMigration.handOver(run: { _ in nil },
                                                    installAgent: { XCTFail("nothing while the move runs") },
                                                    prepareLogs: {})
        XCTAssertEqual(preparing, .retry(HubRenameMigration.inProgressMessage))
        var runs: [[String]] = []
        let completing = HubRenameMigration.handOver(run: { arguments in
            runs.append(arguments)
            return arguments.count == 1 ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true)) : nil
        }, installAgent: {}, prepareLogs: {})
        XCTAssertEqual(completing, .retry(HubRenameMigration.inProgressMessage))
        XCTAssertEqual(runs.count, 2)
    }

    func testAStepPastTheLimitIsLeftAloneAndATryAgainStartsNoSecondMove() throws {
        let folder = HubTestScratch.fixtureRoot("rename-step-limit")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let marks = folder.appendingPathComponent("marks").path
        let slow = folder.appendingPathComponent("slow").path
        FileManager.default.createFile(atPath: slow, contents: Data())
        // A stand-in for the bundled binary: slow while `slow` exists.
        let script = """
        echo "started $1" >> '\(marks)'
        if [ -f '\(slow)' ]; then sleep 2; fi
        echo "ended $1" >> '\(marks)'
        echo '{"status":"inert","install":false,"start":false}'
        """
        let runner = HubRenameMigration.StepRunner(executable: URL(fileURLWithPath: "/bin/sh"),
                                                   leadingArguments: ["-c", script, "sh"],
                                                   limit: 0.3)
        let lines = { (try? String(contentsOfFile: marks, encoding: .utf8))?.split(separator: "\n").map(String.init) ?? [] }

        let started = Date()
        XCTAssertNil(runner.run(["migrate-names"]), "past its limit the run is left going")
        XCTAssertLessThan(Date().timeIntervalSince(started), 1.5, "the app stops waiting at the limit")
        XCTAssertNil(runner.run(["migrate-names"]), "a Try Again while it runs")
        XCTAssertEqual(lines(), ["started migrate-names"], "no second move starts")

        // Never terminated: the late step ends by itself.
        let deadline = Date().addingTimeInterval(10)
        while !lines().contains("ended migrate-names"), Date() < deadline { Thread.sleep(forTimeInterval: 0.05) }
        XCTAssertEqual(lines(), ["started migrate-names", "ended migrate-names"])
        Thread.sleep(forTimeInterval: 0.3)

        try FileManager.default.removeItem(atPath: slow)
        let next = try XCTUnwrap(runner.run(["migrate-names"]), "once it has ended, Try Again runs again")
        XCTAssertEqual(next.0, 0)
        XCTAssertEqual(try JSONDecoder().decode(HubRenameMigration.StepReport.self, from: next.1).status, "inert")
    }

    /// DOCK-REOPEN: the progress window was ordered out but never closed, and
    /// stayed open off-Space with its spinner after the hand-over had finished.
    /// Every outcome closes it before the next step: nothing to do, a hand-over,
    /// a failure (before its alert) then Quit, and a failure then Try Again. The
    /// modal session is recorded, so nothing is ordered in. The window is also
    /// released when each attempt ends, before any alert: a retained panel, or
    /// one kept alive by autoreleased references without the attempt's own pool
    /// (no pool drains before `application.run()`), fails here (REV-CX-DOCK-REOPEN 3).
    func testTheProgressWindowClosesOnEveryOutcomeBeforeAnyAlert() {
        let nothingToDo: ([String]) -> (Int32, Data)? = { _ in (0, HubRenameMigrationTests.report("inert")) }
        let handedOver: ([String]) -> (Int32, Data)? = { arguments in
            arguments.count == 1 ? (0, HubRenameMigrationTests.report("prepared", install: true, start: true)) : (0, HubRenameMigrationTests.report("done"))
        }
        let refused: ([String]) -> (Int32, Data)? = { _ in (1, HubRenameMigrationTests.report("failed", detail: "not ready")) }
        let cases: [(name: String, runs: [([String]) -> (Int32, Data)?], tryAgain: Bool,
                     expected: [String], retried: Bool?)] = [
            ("nothing to do", [nothingToDo], false, ["begin", "end", "closed"], false),
            ("hand-over", [handedOver], false, ["begin", "end", "closed"], false),
            ("failure then Quit", [refused], false, ["begin", "end", "closed", "alert"], nil),
            ("failure then Try Again", [refused, handedOver], true,
             ["begin", "end", "closed", "alert", "begin", "end", "closed"], true),
        ]
        for item in cases {
            let effects = LockedValue<[String]>([])
            var runs = item.runs
            var observers: [NSObjectProtocol] = []
            weak var shown: NSWindow?
            let progress = HubRenameMigration.Progress(modal: .init(
                begin: { window in
                    effects.withValue { $0.append("begin") }
                    shown = window
                    XCTAssertFalse(window.isReleasedWhenClosed, "\(item.name): the app owns the window, not AppKit")
                    observers.append(NotificationCenter.default.addObserver(
                        forName: NSWindow.willCloseNotification, object: window, queue: nil
                    ) { _ in effects.withValue { $0.append("closed") } })
                },
                run: {},
                end: { effects.withValue { $0.append("end") } }))
            let retried = HubRenameMigration.attemptUntilDone({
                let run = runs.removeFirst()
                let outcome = HubRenameMigration.withProgress(progress) {
                    XCTAssertNotNil(progress.window, "\(item.name): shown while the attempt runs")
                    XCTAssertNotNil(shown, "\(item.name): the window of this attempt")
                    return HubRenameMigration.handOver(run: run, installAgent: {}, prepareLogs: {})
                }
                XCTAssertNil(shown, "\(item.name): released when the attempt ends")
                return outcome
            }, offerRetry: { _ in
                XCTAssertNil(progress.window, "\(item.name): no progress window under the alert")
                XCTAssertNil(shown, "\(item.name): the window is released before the alert")
                effects.withValue { $0.append("alert") }
                return item.tryAgain
            })
            for observer in observers { NotificationCenter.default.removeObserver(observer) }
            XCTAssertEqual(retried, item.retried, item.name)
            XCTAssertEqual(effects.value, item.expected, item.name)
            XCTAssertNil(progress.window, "\(item.name): nothing left open")
            XCTAssertNil(shown, "\(item.name): nothing left alive")
            progress.hide()
            XCTAssertEqual(effects.value, item.expected, "\(item.name): hiding again does nothing")
        }
    }

    /// REV2-CX-M08-T16 B2: a hand-over that completes after Try Again says so,
    /// so the app goes on to show its window; Quit is told apart.
    func testAHandOverThatCompletesAfterTryAgainSaysItNeededOne() {
        var attempts: [HubRenameMigration.Outcome] = [.retry("the Hub service did not confirm in time"), .proceed]
        var offered: [String] = []
        let retried = HubRenameMigration.attemptUntilDone({ attempts.removeFirst() },
                                                          offerRetry: { offered.append($0); return true })
        XCTAssertEqual(retried, true)
        XCTAssertEqual(offered, ["the Hub service did not confirm in time"])
        XCTAssertEqual(HubRenameMigration.attemptUntilDone({ .proceed }, offerRetry: { _ in XCTFail("no alert"); return false }), false)
        var tries = 0
        XCTAssertNil(HubRenameMigration.attemptUntilDone({ tries += 1; return .retry("x") }, offerRetry: { _ in false }))
        XCTAssertEqual(tries, 1, "Quit attempts nothing more")
    }

    /// The retry alert let AppKit finish launching: the launch work waits for
    /// the hand-over, then runs, then the window comes to the front.
    func testLaunchWorkHeldDuringTheHandOverRunsAfterItAndTheWindowComesForward() {
        let gate = HubRenameMigration.LaunchGate()
        var effects: [String] = []
        var scheduled: [() -> Void] = []
        gate.hold()
        gate.launch { effects.append("launch") }
        XCTAssertEqual(effects, [], "no Hub path is read while the data moves")
        gate.release(afterRetry: true, present: { effects.append("present") }, schedule: { scheduled.append($0) })
        XCTAssertEqual(effects, [], "once the application runs")
        scheduled.forEach { $0() }
        XCTAssertEqual(effects, ["launch", "present"])
    }

    /// AppKit finishes launching only in `application.run()`: the window
    /// comes to the front right after that launch work.
    func testAfterTryAgainTheWindowComesForwardAfterALaterLaunch() {
        let gate = HubRenameMigration.LaunchGate()
        var effects: [String] = []
        gate.hold()
        gate.release(afterRetry: true, present: { effects.append("present") }, schedule: { _ in XCTFail("nothing held") })
        XCTAssertEqual(effects, [])
        gate.launch { effects.append("launch") }
        XCTAssertEqual(effects, ["launch", "present"])
        gate.launch { effects.append("again") }
        XCTAssertEqual(effects, ["launch", "present", "again"], "presented once")
    }

    /// Without a Try Again the launch is as before: nothing extra is shown.
    func testWithoutTryAgainTheLaunchIsUnchanged() {
        let gate = HubRenameMigration.LaunchGate()
        var effects: [String] = []
        gate.hold()
        gate.release(afterRetry: false, present: { effects.append("present") }, schedule: { $0() })
        gate.launch { effects.append("launch") }
        XCTAssertEqual(effects, ["launch"])

        let held = HubRenameMigration.LaunchGate()
        var heldEffects: [String] = []
        held.hold()
        held.launch { heldEffects.append("launch") }
        held.release(afterRetry: false, present: { heldEffects.append("present") }, schedule: { $0() })
        XCTAssertEqual(heldEffects, ["launch"])
    }

    /// M08-T21: after a Try Again the window server held the app's windows off
    /// screen while AppKit reported them visible, the app active and not hidden;
    /// only an open through LaunchServices showed them. AppKit gives a test no
    /// view of the window server's hold, so these tests pin the order and the
    /// request, and the lab guest shows the window.
    func testAfterTryAgainTheWindowIsShownThenTheAppIsOpenedThroughLaunchServices() {
        var effects: [String] = []
        AppDelegate.presentAfterTryAgain(show: { effects.append("show") },
                                         activate: { effects.append("activate") },
                                         openThroughLaunchServices: { effects.append("open") })
        XCTAssertEqual(effects, ["show", "activate", "open"])
    }

    /// Records what a launch window shows; nothing is ordered in.
    private final class LaunchRecorder {
        var onboardingOpen = false
        var needsFirstRun = false
        var firstRunRefused = false
        var effects: [String] = []

        var presentation: AppDelegate.LaunchPresentation {
            .init(onboardingOpen: { self.onboardingOpen },
                  needsFirstRun: { self.needsFirstRun },
                  bringOnboardingForward: { self.effects.append("open onboarding forward") },
                  showFirstRunOnboarding: {
                      self.effects.append(self.firstRunRefused ? "first-run onboarding refused" : "first-run onboarding")
                      return !self.firstRunRefused
                  },
                  showDashboard: { self.effects.append("dashboard") },
                  activate: { self.effects.append("activate") })
        }
    }

    private func recordedDelegate(_ recorder: LaunchRecorder) -> AppDelegate {
        AppDelegate(keyWindow: { nil }, replyToTerminate: { _ in },
                    terminateApplication: { _ in XCTFail("nothing quits") },
                    applicationWindows: { _ in [] },
                    launchPresentation: recorder.presentation)
    }

    func testInitialRefreshOnlyPresentsADashboardThatLaunchHeldBack() throws {
        let rig = try OwnerRig()
        defer { rig.tearDown() }
        let heldConfig = rig.home.appendingPathComponent("held-config.toml")
        for configuredAtLaunch in [true, false] {
            if !configuredAtLaunch {
                try FileManager.default.moveItem(at: rig.configPath, to: heldConfig)
            }
            let recorder = LaunchRecorder()
            let delegate = recordedDelegate(recorder)
            delegate.hubController = rig.controller
            var completeRefresh: ((HubSnapshot) -> Void)?
            delegate.presentStartupWindow { visible, completion in
                if visible { recorder.effects.append("dashboard") }
                completeRefresh = completion
            }
            XCTAssertEqual(recorder.effects, configuredAtLaunch ? ["dashboard"] : [])
            if !configuredAtLaunch {
                try FileManager.default.moveItem(at: heldConfig, to: rig.configPath)
            }
            let finishRefresh = try XCTUnwrap(completeRefresh)
            finishRefresh(.previewRunning)
            XCTAssertEqual(recorder.effects, ["dashboard"],
                           configuredAtLaunch
                               ? "A configured launch presents the dashboard exactly once, including initial refresh"
                               : "Initial refresh presents the dashboard held back at launch")

            XCTAssertFalse(delegate.applicationShouldHandleReopen(NSApp, hasVisibleWindows: true))
            XCTAssertEqual(recorder.effects, ["dashboard", "dashboard"])
        }
    }

    /// DOCK-REOPEN: a Dock click or a reopen, through AppKit's own callback,
    /// shows the window a launch shows; before the launch work has run (the
    /// gate held by `main.swift`) it leaves AppKit's handling alone. An open
    /// onboarding window, first-run or account management (Import History),
    /// comes forward as it is and is never replaced by first-run onboarding
    /// (REV-CX-DOCK-REOPEN 1 and 2).
    func testADockReopenThroughTheDelegateShowsTheLaunchWindowOnceTheLaunchWorkHasRun() {
        let recorder = LaunchRecorder()
        let delegate = recordedDelegate(recorder)
        let application: NSApplicationDelegate = delegate
        delegate.hubController = HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"])
        var scheduled: [() -> Void] = []
        delegate.launchGate.hold()
        delegate.launchGate.launch {}
        recorder.needsFirstRun = true
        for visible in [true, false] {
            XCTAssertEqual(application.applicationShouldHandleReopen?(NSApp, hasVisibleWindows: visible), true,
                           "the hand-over still runs: AppKit's own handling")
        }
        delegate.launchGate.release(afterRetry: false, present: {}, schedule: { scheduled.append($0) })
        XCTAssertEqual(application.applicationShouldHandleReopen?(NSApp, hasVisibleWindows: true), true,
                       "released, the held launch work still to run")
        XCTAssertEqual(recorder.effects, [], "nothing shown before the launch work")
        scheduled.forEach { $0() }

        recorder.needsFirstRun = false
        for visible in [true, false] {
            recorder.effects = []
            XCTAssertEqual(application.applicationShouldHandleReopen?(NSApp, hasVisibleWindows: visible), false,
                           "the app showed its window, whatever AppKit counts visible")
            XCTAssertEqual(recorder.effects, ["dashboard"])
        }

        recorder.effects = []
        recorder.onboardingOpen = true
        recorder.needsFirstRun = true
        XCTAssertEqual(application.applicationShouldHandleReopen?(NSApp, hasVisibleWindows: true), false)
        XCTAssertEqual(recorder.effects, ["open onboarding forward", "activate"],
                       "the open onboarding window as it is, never first-run onboarding in its place")

        recorder.effects = []
        recorder.onboardingOpen = false
        XCTAssertEqual(application.applicationShouldHandleReopen?(NSApp, hasVisibleWindows: false), false)
        XCTAssertEqual(recorder.effects, ["first-run onboarding", "activate"],
                       "no onboarding open and the Hub needs it")

        XCTAssertEqual(AppDelegate.launchWindow(launched: false, onboardingOpen: true, needsFirstRun: true), .none)
        XCTAssertEqual(AppDelegate.launchWindow(launched: true, onboardingOpen: true, needsFirstRun: false),
                       .openOnboarding)
    }

    /// A reopen while the dashboard refuses first-run onboarding (Delete Hub
    /// and Data has removed the configuration but its transition still runs):
    /// the refusal reaches the reopen, which raises the dashboard instead of
    /// consuming the Dock click (REV-CX-RECHECK-DOCK-REOPEN, new finding).
    func testADockReopenRaisesTheDashboardWhenFirstRunOnboardingIsRefused() {
        let recorder = LaunchRecorder()
        let delegate = recordedDelegate(recorder)
        let application: NSApplicationDelegate = delegate
        delegate.hubController = HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"])
        recorder.needsFirstRun = true
        recorder.firstRunRefused = true
        for visible in [true, false] {
            recorder.effects = []
            XCTAssertEqual(application.applicationShouldHandleReopen?(NSApp, hasVisibleWindows: visible), false,
                           "the app showed its window")
            XCTAssertEqual(recorder.effects, ["first-run onboarding refused", "dashboard"],
                           "a refused first-run window falls back to the dashboard")
        }
    }

    /// Closing the progress window before the launch work has run is not the
    /// owner closing the app's last window: through AppKit's own callback it
    /// does not quit while `main.swift` holds the gate (REV-CX-DOCK-REOPEN 2).
    func testClosingTheProgressWindowBeforeLaunchDoesNotQuit() {
        let recorder = LaunchRecorder()
        let unheld: NSApplicationDelegate = recordedDelegate(recorder)
        XCTAssertEqual(unheld.applicationShouldTerminateAfterLastWindowClosed?(NSApp), true,
                       "a delegate made without main.swift: closing the last window quits")

        let delegate = recordedDelegate(recorder)
        let application: NSApplicationDelegate = delegate
        var scheduled: [() -> Void] = []
        delegate.launchGate.hold()
        XCTAssertEqual(application.applicationShouldTerminateAfterLastWindowClosed?(NSApp), false,
                       "the hand-over's progress window closing")
        delegate.launchGate.launch {}
        delegate.launchGate.release(afterRetry: false, present: {}, schedule: { scheduled.append($0) })
        XCTAssertEqual(application.applicationShouldTerminateAfterLastWindowClosed?(NSApp), false,
                       "until the held launch work has run")
        scheduled.forEach { $0() }
        XCTAssertEqual(application.applicationShouldTerminateAfterLastWindowClosed?(NSApp), true)

        let later = recordedDelegate(recorder)
        let laterApplication: NSApplicationDelegate = later
        later.launchGate.hold()
        later.launchGate.release(afterRetry: false, present: {}, schedule: { _ in XCTFail("nothing held") })
        XCTAssertEqual(laterApplication.applicationShouldTerminateAfterLastWindowClosed?(NSApp), false,
                       "released, the launch work still to come")
        later.launchGate.launch {}
        XCTAssertEqual(laterApplication.applicationShouldTerminateAfterLastWindowClosed?(NSApp), true)

        XCTAssertFalse(AppDelegate.terminatesAfterLastWindowClosed(launchPending: false, preventsQuit: true))
        XCTAssertEqual(recorder.effects, [], "no window shown")
    }

    func testTheOpenThroughLaunchServicesNamesThisAppAndNeverRunsInATestHost() {
        let bundle = URL(fileURLWithPath: "/Applications/Tesatlas Hub.app", isDirectory: true)
        var opened: [URL] = []
        HubApplicationActivation.openThroughLaunchServices(environment: [:], bundleURL: bundle,
                                                           effect: { opened.append($0) })
        XCTAssertEqual(opened, [bundle])
        for key in ["XCTestConfigurationFilePath", "XCTestBundlePath", "XCInjectBundleInto"] {
            HubApplicationActivation.openThroughLaunchServices(environment: [key: "/x"], bundleURL: bundle,
                                                               effect: { opened.append($0) })
        }
        XCTAssertEqual(opened, [bundle], "a test host never asks LaunchServices to open it")
    }

    func testOnlyTheInstalledAppRunsTheHandOver() {
        XCTAssertFalse(HubRenameMigration.appliesTo(environment: ["XCTestConfigurationFilePath": "/x"]))
        XCTAssertFalse(HubRenameMigration.appliesTo(environment: [DevelopmentHubConfiguration.enableVariable: "1"]))
    }
}
