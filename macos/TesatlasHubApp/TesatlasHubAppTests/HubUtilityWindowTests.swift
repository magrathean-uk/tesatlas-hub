// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import XCTest
@testable import Tesatlas_Hub

@MainActor
final class HubUtilityWindowTests: XCTestCase {
    func testUtilityDestinationsRenderInsideMainWindow() throws {
        for (scene, identifier, section): (HubPreviewScene, String, HubMainSection) in [
            (.diagnostics, "hub.embedded.diagnostics", .vehicles),
            (.logs, "hub.embedded.activity-logs", .activity),
            (.serviceDetails, "hub.embedded.service-details", .settings)
        ] {
            let controller = HubController(
                environment: ["TESATLAS_HUB_UI_PREVIEW": "1"],
                initialSnapshot: .previewRunning
            )
            let main = MainWindowController(controller: controller)
            defer { main.close() }
            let window = try XCTUnwrap(main.window)
            let windowCount = NSApp.windows.count

            main.configurePreviewScene(scene)
            window.contentView?.layoutSubtreeIfNeeded()

            XCTAssertEqual(main.selectedSection, section)
            XCTAssertNil(main.activeModalKind)
            XCTAssertEqual(NSApp.windows.count, windowCount)
            XCTAssertNotNil(descendants(window.contentView).first {
                $0.identifier?.rawValue == identifier
            })
            XCTAssertTrue(descendants(window.contentView).compactMap { $0 as? NSButton }
                .contains { $0.title == "Back" })
        }
    }

    func testSourceImportIsOfferedInSettingsAfterWindowsAndInFirstSetup() throws {
        var workingSnapshot = HubSnapshot.previewRunning
        workingSnapshot.database = "Healthy · 24 MB"
        let running = MainWindowController(controller: HubController(
            environment: ["TESATLAS_HUB_UI_PREVIEW": "1"],
            initialSnapshot: workingSnapshot
        ))
        defer { running.close() }
        running.selectMainSection(.settings)
        let runningRow = try XCTUnwrap(descendants(running.window?.contentView).first {
            $0.identifier?.rawValue == "hub.settings.import-history"
        })
        // #344: a signed-in Hub with a healthy database imports history from Settings (the
        // after-Windows route); only the first-setup toolbar button stays hidden.
        XCTAssertFalse(runningRow.isHidden)
        XCTAssertTrue(running.importButton.isHidden)

        let firstRun = MainWindowController(controller: HubController(
            environment: ["TESATLAS_HUB_UI_PREVIEW": "1"],
            initialSnapshot: .firstRun
        ))
        defer { firstRun.close() }
        firstRun.selectMainSection(.settings)
        let firstRunRow = try XCTUnwrap(descendants(firstRun.window?.contentView).first {
            $0.identifier?.rawValue == "hub.settings.import-history"
        })
        XCTAssertFalse(firstRunRow.isHidden)
        XCTAssertFalse(firstRun.importButton.isHidden)
    }

    func testConfiguredHubDoesNotOfferImportAfterStoppingOrFailure() {
        for health: HubHealth in [.running, .stopped, .degraded] {
            var snapshot = HubSnapshot.previewRunning
            snapshot.health = health
            snapshot.accountState = .connected
            snapshot.databaseState = .healthy
            snapshot.database = "Healthy · 24 MB"
            XCTAssertFalse(snapshot.shouldOfferSourceImport)
        }
        // The decision reads the typed states, not the display strings.
        var unknown = HubSnapshot.firstRun
        unknown.health = .degraded
        unknown.account = "Unknown"
        unknown.accountState = .unknown
        unknown.database = "Unknown"
        unknown.databaseState = .unknown
        XCTAssertFalse(unknown.shouldOfferSourceImport)
        XCTAssertTrue(HubSnapshot.firstRun.shouldOfferSourceImport)
    }

    func testEmbeddedEntryPointsReturnWithoutCreatingUtilityWindows() throws {
        let controller = HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"])
        let main = MainWindowController(controller: controller)
        defer { main.close() }
        let count = NSApp.windows.count
        for open in [main.showEmbeddedLogs, main.showEmbeddedDiagnostics, main.showEmbeddedServiceDetails] {
            open()
            XCTAssertEqual(NSApp.windows.count, count)
            XCTAssertNil(main.activeModalKind)
            let back = try XCTUnwrap(descendants(main.window?.contentView).compactMap { $0 as? NSButton }
                .first { $0.title == "Back" })
            XCTAssertTrue(main.window?.firstResponder === back)
            back.performClick(nil)
            XCTAssertFalse(descendants(main.window?.contentView).contains {
                $0.identifier?.rawValue.hasPrefix("hub.embedded.") == true
            })
        }
    }

    func testEmbeddedBackRestoresTheInvokingControl() throws {
        let main = MainWindowController(controller: HubController(
            environment: ["TESATLAS_HUB_UI_PREVIEW": "1"], initialSnapshot: .previewRunning
        ))
        defer { main.close() }
        main.selectMainSection(.activity)
        let invokingControl = try XCTUnwrap(descendants(main.activityPage).compactMap { $0 as? NSButton }.first)
        XCTAssertTrue(main.window?.makeFirstResponder(invokingControl) == true)

        main.showEmbeddedLogs()
        let back = try XCTUnwrap(descendants(main.window?.contentView).compactMap { $0 as? NSButton }
            .first { $0.title == "Back" })
        XCTAssertTrue(main.window?.firstResponder === back)
        back.performClick(nil)

        XCTAssertTrue(main.window?.firstResponder === invokingControl)
    }

    func testSameSectionSelectionClearsEmbeddedPageAndReplacesItsResponder() throws {
        let main = MainWindowController(controller: HubController(
            environment: ["TESATLAS_HUB_UI_PREVIEW": "1"], initialSnapshot: .previewRunning
        ))
        defer { main.close() }
        // The toolbar's navigation view joins the window on its first layout; an inactive
        // accessory test host (R-E1F6-21) does not run that layout before the test body.
        main.window?.layoutIfNeeded()
        main.selectMainSection(.activity)
        main.showEmbeddedLogs()
        let back = try XCTUnwrap(descendants(main.window?.contentView).compactMap { $0 as? NSButton }
            .first { $0.title == "Back" })
        XCTAssertTrue(main.window?.firstResponder === back)

        main.selectMainSection(.activity)

        XCTAssertFalse(descendants(main.window?.contentView).contains {
            $0.identifier?.rawValue == "hub.embedded.activity-logs"
        })
        XCTAssertFalse(main.window?.firstResponder === back)
        let destination = try XCTUnwrap(main.window?.firstResponder as? NSButton)
        XCTAssertEqual(destination.title, "Activity")
        XCTAssertTrue(destination.window === main.window)
    }

    func testNavigationHonorsDisabledState() {
        let actions = HubNavigationActions(select: { _ in }, diagnostics: {}, logs: {}, serviceDetails: {},
            importSource: {}, connectTesla: {}, accountMenu: { NSMenu() })
        let navigation = HubNavigationBar(actions: actions)
        navigation.apply(snapshot: .previewRunning, enabled: false)
        XCTAssertTrue(descendants(navigation).compactMap { $0 as? NSButton }.allSatisfy { !$0.isEnabled })
        navigation.apply(snapshot: .previewRunning, enabled: true)
        XCTAssertTrue(descendants(navigation).compactMap { $0 as? NSButton }.allSatisfy { $0.isEnabled })
    }

    func testNavigationExposesOneTabGroupOfTabButtons() throws {
        let (navigation, buttons) = navigationFixture()
        XCTAssertEqual(buttons.count, 4)
        let groups = descendants(navigation).filter { $0.accessibilityRole() == .tabGroup }
        XCTAssertEqual(groups.count, 1)
        let group = try XCTUnwrap(groups.first)
        XCTAssertTrue(group.isAccessibilityElement())
        XCTAssertEqual((group.accessibilityTabs() ?? []).map { ObjectIdentifier($0 as AnyObject) },
                       buttons.map { ObjectIdentifier($0) })
        for button in buttons {
            XCTAssertEqual(button.accessibilityRole(), .radioButton)
            XCTAssertEqual(button.accessibilitySubrole(), NSAccessibility.Subrole(rawValue: "AXTabButton"))
        }
    }

    func testNavigationAccessibilitySelectionFollowsProgramAndClicks() throws {
        var selections: [HubMainSection] = []
        let (navigation, buttons) = navigationFixture { selections.append($0) }
        let group = try XCTUnwrap(descendants(navigation).first { $0.accessibilityRole() == .tabGroup })
        func assertSelected(_ index: Int, line: UInt = #line) {
            XCTAssertEqual(buttons.map { ($0.accessibilityValue() as? NSNumber)?.intValue },
                           buttons.indices.map { $0 == index ? 1 : 0 }, line: line)
            XCTAssertEqual((group.accessibilitySelectedChildren() ?? []).map { ObjectIdentifier($0 as AnyObject) },
                           [ObjectIdentifier(buttons[index])], line: line)
        }

        assertSelected(0)
        navigation.select(.activity)
        assertSelected(2)
        XCTAssertEqual(selections, [])
        buttons[1].performClick(nil)
        assertSelected(1)
        XCTAssertEqual(selections, [.vehicles])
        XCTAssertTrue(buttons[3].accessibilityPerformPress())
        assertSelected(3)
        XCTAssertEqual(selections, [.vehicles, .settings])
    }

    func testNavigationTooltipSurvivesAppearanceUpdatesAndReachesStatusHelp() {
        let (navigation, buttons) = navigationFixture()
        for snapshot: HubSnapshot in [.previewRunning, .firstRun] {
            navigation.apply(snapshot: snapshot, enabled: true)
            navigation.select(.settings)
            for button in buttons {
                let tooltip = HubL10n.format("hub.HubNavigationBar.53.1462", fallback: "Show %1$@",
                                             arguments: [button.title])
                button.updateHubAppearance()
                XCTAssertEqual(button.toolTip, tooltip)
                let help = button.accessibilityHelp() ?? ""
                XCTAssertTrue(help.contains(snapshot.statusTitle), help)
                XCTAssertTrue(help.contains(tooltip), help)
            }
        }
    }

    func testNavigationArrowKeysSwitchOnceWithoutWrappingOrModifiers() throws {
        var selections: [HubMainSection] = []
        let (navigation, buttons) = navigationFixture { selections.append($0) }
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 492, height: 36),
                              styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = navigation
        defer { window.close() }
        // Hardware arrow events carry these two flags even with no modifier held.
        let plain: NSEvent.ModifierFlags = [.numericPad, .function]
        func press(on index: Int, right: Bool, extra: NSEvent.ModifierFlags = []) {
            XCTAssertTrue(window.makeFirstResponder(buttons[index]))
            buttons[index].keyDown(with: key(right ? "\u{F703}" : "\u{F702}", code: right ? 124 : 123,
                                             modifiers: plain.union(extra)))
        }

        // Diagnostics can take control while the last enabled presentation is still on screen.
        navigation.allowsSelection = { false }
        press(on: 0, right: true)
        XCTAssertTrue(window.firstResponder === buttons[0])
        buttons[1].performClick(nil)
        XCTAssertFalse(buttons[1].accessibilityPerformPress())
        XCTAssertEqual(selections, [])
        XCTAssertEqual(buttons.map { ($0.accessibilityValue() as? NSNumber)?.intValue }, [1, 0, 0, 0])
        navigation.allowsSelection = { true }

        press(on: 0, right: false)
        XCTAssertEqual(selections, [])
        press(on: 0, right: true)
        press(on: 1, right: true)
        press(on: 2, right: true)
        press(on: 3, right: true)
        XCTAssertEqual(selections, [.vehicles, .activity, .settings])
        press(on: 3, right: false)
        XCTAssertEqual(selections, [.vehicles, .activity, .settings, .activity])

        selections = []
        for modifier: NSEvent.ModifierFlags in [.command, .option, .control, .shift] {
            press(on: 2, right: false, extra: modifier)
            press(on: 2, right: true, extra: modifier)
        }
        XCTAssertEqual(selections, [])

        let stack = try XCTUnwrap(navigation.subviews.compactMap { $0 as? NSStackView }.first)
        stack.userInterfaceLayoutDirection = .rightToLeft
        press(on: 2, right: true)
        press(on: 1, right: false)
        XCTAssertEqual(selections, [.vehicles, .activity])
        selections = []
        XCTAssertTrue(window.makeFirstResponder(buttons[2]))
        navigation.apply(snapshot: .previewRunning, enabled: false)
        buttons[2].keyDown(with: key("\u{F702}", code: 123, modifiers: plain))
        buttons[2].keyDown(with: key("\u{F703}", code: 124, modifiers: plain))
        XCTAssertEqual(selections, [])
        XCTAssertEqual(buttons.map { ($0.accessibilityValue() as? NSNumber)?.intValue }, [0, 0, 1, 0])
    }

    private func navigationFixture(select: @escaping (HubMainSection) -> Void = { _ in })
        -> (HubNavigationBar, [HubActionButton]) {
        let navigation = HubNavigationBar(actions: HubNavigationActions(select: select, diagnostics: {},
            logs: {}, serviceDetails: {}, importSource: {}, connectTesla: {}, accountMenu: { NSMenu() }))
        return (navigation, descendants(navigation).compactMap { $0 as? HubActionButton })
    }

    func testAppChromeShowsBundledVersionWhenServiceReportsOlderRelease() throws {
        var snapshot = HubSnapshot.firstRun
        snapshot.version = "1.0.0"
        let main = MainWindowController(controller: HubController(
            environment: ["TESATLAS_HUB_UI_PREVIEW": "1"], initialSnapshot: snapshot))
        defer { main.close() }
        let labels = descendants(main.window?.contentView).compactMap { $0 as? NSTextField }.map(\.stringValue)
        XCTAssertTrue(labels.contains("Tesatlas Hub \(HubRelease.bundledVersion)"))
        XCTAssertFalse(labels.contains("Tesatlas Hub 1.0.0"))
    }

    func testSystemQuitUsesHubApplicationEntryPoint() {
        XCTAssertTrue(NSApp is HubApplication, "Dock Quit must use the same sheet preflight as menu Quit")
    }

    func testMigrationKeyPickerIsVisibleAndPreservesPathOnCancel() throws {
        var selection: URL? = URL(fileURLWithPath: "/tmp/fixture-ssh-key")
        var presentations = 0
        let owner = OnboardingWindowController(
            controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]),
            initialRoute: .migration,
            presentFilePanel: { panel, _, completion in
                presentations += 1
                XCTAssertTrue(panel.showsHiddenFiles)
                XCTAssertTrue(panel.canChooseFiles)
                XCTAssertFalse(panel.canChooseDirectories)
                XCTAssertFalse(panel.allowsMultipleSelection)
                XCTAssertEqual(panel.directoryURL?.lastPathComponent, ".ssh")
                completion(selection)
            }, onComplete: { _ in })
        defer { owner.close() }
        let views = descendants(owner.window?.contentView)
        let chooser = try XCTUnwrap(views.compactMap { $0 as? NSButton }.first {
            $0.identifier?.rawValue == "onboarding.choose-ssh-key"
        })
        XCTAssertFalse(chooser.isHidden)
        chooser.performClick(nil)
        XCTAssertEqual(presentations, 1)
        let field = try XCTUnwrap(views.compactMap { $0 as? NSTextField }.first {
            $0.stringValue == "/tmp/fixture-ssh-key"
        })
        XCTAssertEqual(field.font?.pointSize, HubTypography.body.pointSize)
        XCTAssertEqual(field.toolTip, field.stringValue)
        selection = nil
        chooser.performClick(nil)
        XCTAssertEqual(presentations, 2)
        XCTAssertEqual(field.stringValue, "/tmp/fixture-ssh-key")
        owner.setBusy(true)
        XCTAssertFalse(chooser.isEnabled)
    }

    func testMigrationErrorIsRevealedAboveFixedFooter() throws {
        let owner = OnboardingWindowController(
            controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]),
            previewRoute: "migration-error", onComplete: { _ in })
        defer { owner.close() }
        let container = try XCTUnwrap(owner.window?.contentView as? HubOnboardingContainerView)
        container.layoutSubtreeIfNeeded()
        let error = try XCTUnwrap(descendants(container).first {
            $0.identifier?.rawValue == "onboarding.connection-error"
        })
        container.reveal(error)
        container.layoutSubtreeIfNeeded()
        let rect = error.convert(error.bounds, to: container.bodyDocumentView)
        XCTAssertTrue(container.bodyDocumentView.visibleRect.contains(rect), "Error and recovery actions must be visible: \(rect)")
        let labels = descendants(error).compactMap { $0 as? NSTextField }
        XCTAssertTrue(labels.allSatisfy {
            guard let size = $0.font?.pointSize else { return false }
            return size >= 12 && size <= 14
        })
        XCTAssertEqual(container.footerView.frame.height, 64)
    }

    func testQuitAllowsIdleFullWindowOnboardingButDoesNotInterruptBusySetup() throws {
        for busy in [false, true] {
            let main = MainWindowController(controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]))
            let setup = try XCTUnwrap(main.showFirstRunOnboarding())
            let sheet = try XCTUnwrap(setup.window)
            defer { setup.close(); main.close() }
            setup.setBusy(busy)
            XCTAssertNil(sheet.sheetParent)
            XCTAssertEqual(AppDelegate.finishSheetsBeforeQuit(in: [sheet], lifecycle: .idle), !busy)
            XCTAssertEqual(main.activeModalKind, .onboarding)
        }
        let delegate = AppDelegate()
        let quit = try XCTUnwrap(AppDelegate.makeMainMenu(actionTarget: delegate)
            .items.first?.submenu?.item(withTitle: "Quit Tesatlas Hub"))
        XCTAssertTrue(quit.target === delegate)
        XCTAssertEqual(quit.action, #selector(AppDelegate.quitApplication(_:)))
        XCTAssertEqual(quit.keyEquivalent, "q")
        XCTAssertEqual(quit.keyEquivalentModifierMask, .command)
    }

    func testVehiclesDoesNotRetainHiddenDashboardDefaultButton() throws {
        let main = MainWindowController(controller: HubController(
            environment: ["TESATLAS_HUB_UI_PREVIEW": "1"], initialSnapshot: .firstRun))
        defer { main.close() }
        XCTAssertNotNil(main.window?.defaultButtonCell)
        main.selectMainSection(.vehicles)
        XCTAssertNil(main.window?.defaultButtonCell)
        main.selectMainSection(.dashboard)
        XCTAssertNotNil(main.window?.defaultButtonCell)
    }

    func testWindowMenuClosesKeyUtilityThroughResponderChain() throws {
        let main = MainWindowController(controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]))
        defer { main.close() }
        main.showWindow(nil)
        let utility = try XCTUnwrap(main.showLogs())
        let window = try XCTUnwrap(utility.window)
        window.makeKeyAndOrderFront(nil)
        let delegate = AppDelegate(keyWindow: { window })
        let menu = AppDelegate.makeMainMenu(actionTarget: delegate)
        let windowMenu = try XCTUnwrap(menu.items.compactMap(\.submenu).first { $0.title == "Window" })
        let close = try XCTUnwrap(windowMenu.item(withTitle: "Close"))
        XCTAssertEqual(close.keyEquivalent, "w")
        XCTAssertEqual(close.keyEquivalentModifierMask, .command)
        XCTAssertTrue(close.target === delegate)
        XCTAssertTrue(windowMenu.performKeyEquivalent(with: key("w", code: 13, modifiers: .command)))
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        XCTAssertNil(main.activeModalKind)
        XCTAssertNotNil(windowMenu.item(withTitle: "Minimize"))
    }

    func testReturnAndKeypadEnterAdvanceWelcome() throws {
        for (character, code): (String, UInt16) in [("\r", 36), ("\u{3}", 76)] {
            let owner = OnboardingWindowController(
                controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]),
                previewRoute: "welcome", dismissalPolicy: .firstRun, onComplete: { _ in })
            let window = try XCTUnwrap(owner.window)
            defer { owner.close() }
            window.makeKeyAndOrderFront(nil)
            XCTAssertTrue(window.performKeyEquivalent(with: key(character, code: code)))
            XCTAssertEqual(owner.currentRoute, .choose)
        }
    }

    func testEscapeCancelsIdleAccountSetupButNotFirstRunOrBusySetup() throws {
        for (policy, busy, shouldClose): (HubOnboardingDismissalPolicy, Bool, Bool) in [
            (.accountManagement, false, true), (.firstRun, false, false), (.accountManagement, true, false)
        ] {
            let owner = OnboardingWindowController(
                controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]),
                initialRoute: .provider, dismissalPolicy: policy, onComplete: { _ in })
            let window = try XCTUnwrap(owner.window)
            defer { owner.close() }
            window.makeKeyAndOrderFront(nil)
            owner.setBusy(busy)
            _ = window.performKeyEquivalent(with: key("\u{1b}", code: 53))
            XCTAssertEqual(window.isVisible, !shouldClose)
        }
    }

    func testCommandCloseUsesSheetCancellationPolicy() throws {
        for (policy, busy): (HubOnboardingDismissalPolicy, Bool) in [
            (.accountManagement, false), (.accountManagement, true), (.firstRun, false)
        ] {
            let parent = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 630),
                                  styleMask: [.titled, .closable], backing: .buffered, defer: false)
            parent.isReleasedWhenClosed = false
            let owner = OnboardingWindowController(
                controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]),
                initialRoute: .provider, dismissalPolicy: policy, onComplete: { _ in })
            let window = try XCTUnwrap(owner.window)
            defer { parent.endSheet(window); owner.close(); parent.close() }
            owner.setBusy(busy)
            parent.makeKeyAndOrderFront(nil)
            parent.beginSheet(window)
            window.makeKeyAndOrderFront(nil)
            // The active app can change during a hosted test run. Keep the
            // menu/action path real, but supply its selected window explicitly.
            let delegate = AppDelegate(keyWindow: { window })
            let menu = AppDelegate.makeMainMenu(actionTarget: delegate)
            let windowMenu = try XCTUnwrap(menu.items.compactMap(\.submenu).first { $0.title == "Window" })
            windowMenu.update()
            XCTAssertEqual(windowMenu.item(withTitle: "Close")?.isEnabled, policy == .accountManagement && !busy)
            _ = windowMenu.performKeyEquivalent(with: key("w", code: 13, modifiers: .command))
            RunLoop.main.run(until: Date().addingTimeInterval(0.1))
            XCTAssertEqual(window.isVisible, policy == .firstRun || busy)
        }
    }

    func testReturnFromFieldEditorHonoursDisabledAndEnabledDefaultButton() throws {
        let owner = OnboardingWindowController(
            controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]),
            initialRoute: .migration, dismissalPolicy: .accountManagement, onComplete: { _ in })
        let window = try XCTUnwrap(owner.window)
        defer { owner.close() }
        let field = try XCTUnwrap(descendants(window.contentView).compactMap { $0 as? NSTextField }
            .first { $0.placeholderString == "server.local" })
        let button = try XCTUnwrap(descendants(window.contentView).compactMap { $0 as? NSButton }
            .first { $0.title == "Connect to Server" })
        let recorder = KeyboardActionRecorder()
        button.target = recorder
        button.action = #selector(KeyboardActionRecorder.invoke(_:))
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(field)
        XCTAssertFalse(button.isEnabled)
        _ = window.performKeyEquivalent(with: key("\r", code: 36))
        XCTAssertEqual(recorder.count, 0)
        field.stringValue = "server.local"
        owner.controlTextDidChange(Notification(name: NSControl.textDidChangeNotification, object: field))
        XCTAssertTrue(button.isEnabled)
        for (character, code): (String, UInt16) in [("\r", 36), ("\u{3}", 76)] {
            XCTAssertTrue(window.performKeyEquivalent(with: key(character, code: code)))
        }
        XCTAssertEqual(recorder.count, 2)
    }

    private func key(_ character: String, code: UInt16,
                     modifiers: NSEvent.ModifierFlags = []) -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: modifiers,
                        timestamp: 0, windowNumber: 0, context: nil,
                        characters: character, charactersIgnoringModifiers: character,
                        isARepeat: false, keyCode: code)!
    }

    func testUtilitiesHaveMovableResizableNativeWindowsAndCloseThroughCoordinator() throws {
        let main = MainWindowController(controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]))
        defer { main.close() }
        main.selectMainSection(.vehicles)
        for kind in [HubModalKind.logs, .diagnostics, .serviceDetails] {
            let owner: NSWindowController?
            switch kind {
            case .logs: owner = main.showLogs()
            case .diagnostics: owner = main.showDiagnostics()
            default: owner = main.showServiceDetails()
            }
            let window = try XCTUnwrap(owner?.window)
            XCTAssertNil(window.sheetParent)
            XCTAssertTrue(window.styleMask.contains([.titled, .closable, .resizable]))
            XCTAssertTrue(window.isMovable)
            let close = try XCTUnwrap(window.standardWindowButton(.closeButton))
            XCTAssertFalse(close.isHidden)
            XCTAssertTrue(close.isEnabled)
            let origin = window.frame.origin
            window.setFrameOrigin(NSPoint(x: origin.x + 30, y: origin.y + 20))
            XCTAssertEqual(window.frame.origin.x, origin.x + 30, accuracy: 0.5)
            XCTAssertFalse(descendants(window.contentView).contains { $0.identifier?.rawValue == "hub.modal.close" })
            window.performClose(nil)
            XCTAssertNil(main.activeModalKind)
            XCTAssertEqual(main.selectedSection, .vehicles)
        }
    }

    func testLongLogsReachTheirFinalLineAndReflowOnResize() throws {
        let logs = LogsWindowController(controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]))
        defer { logs.close() }
        let window = try XCTUnwrap(logs.window)
        let text = (1...500).map { "Record \($0): a deterministic line of diagnostic output for scroll verification." }.joined(separator: "\n")
        logs.renderLogs(text)
        window.contentView?.layoutSubtreeIfNeeded()
        let scroll = logs.scrollViewForTesting
        let document = logs.textViewForTesting
        XCTAssertTrue(scroll.hasVerticalScroller)
        XCTAssertFalse(scroll.hasHorizontalScroller)
        XCTAssertGreaterThan(document.frame.height, scroll.contentSize.height * 2)
        // The newest entries are last, so the page opens there.
        XCTAssertGreaterThan(scroll.contentView.bounds.origin.y, 0)
        XCTAssertGreaterThanOrEqual(scroll.documentVisibleRect.maxY, document.bounds.maxY - 2)
        let oldWidth = document.frame.width
        window.setContentSize(NSSize(width: 780, height: 480))
        window.contentView?.layoutSubtreeIfNeeded()
        (document as? HubReportTextView)?.fitDocument()
        XCTAssertGreaterThan(document.frame.width, oldWidth)
        XCTAssertEqual(document.frame.width, scroll.contentSize.width, accuracy: 1)
        XCTAssertTrue(document.string.contains("Record 500:"))
    }

    func testLogRefreshWorksOffTheMainThreadAndEndsWithTheServiceLog() throws {
        let home = HubTestScratch.fixtureRoot("LogRefresh")
        defer { try? FileManager.default.removeItem(at: home) }
        let folder = home.appendingPathComponent("Library/Logs/Tesatlas Hub", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try "Newest service line\n".write(to: folder.appendingPathComponent("hub.err.log"), atomically: true, encoding: .utf8)
        let appLog = ThreadRecordingAppLog()
        let logs = LogsWindowController(controller: HubController(homeDirectory: home, serviceInstalledOverride: false),
                                        appLog: appLog)
        defer { logs.close() }

        spinUntil { logs.textViewForTesting.string.contains("== Hub service logs ==") }

        XCTAssertEqual(appLog.readsOnMainThread, [false], "one read, and none of it on the main thread")
        XCTAssertTrue(logs.textViewForTesting.string.hasSuffix("  Newest service line"), logs.textViewForTesting.string)
        XCTAssertTrue(logs.textViewForTesting.usesFindBar)
        XCTAssertTrue(logs.secondaryActionsMenu.items.contains { $0.title == "Find…" && $0.isEnabled })
    }

    private func descendants(_ view: NSView?) -> [NSView] {
        guard let view else { return [] }
        return [view] + view.subviews.flatMap { descendants($0) }
    }
}

private final class ThreadRecordingAppLog: HubAppLogging, @unchecked Sendable {
    private let lock = NSLock()
    private var reads: [Bool] = []
    var readsOnMainThread: [Bool] { lock.lock(); defer { lock.unlock() }; return reads }

    func record(_ name: String, category: String, level: String, fields: [String: String]) {}
    func recentText(maximumBytes: Int) -> String {
        lock.lock(); defer { lock.unlock() }
        reads.append(Thread.isMainThread)
        return "An app line\n"
    }
}

private final class KeyboardActionRecorder: NSObject {
    var count = 0
    @objc func invoke(_ sender: Any?) { count += 1 }
}
