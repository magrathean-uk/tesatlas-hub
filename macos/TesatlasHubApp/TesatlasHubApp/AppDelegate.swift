// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import os
import UserNotifications

/// Dock Quit and the application menu both enter NSApplication.terminate(_:).
/// Handle sheets here, before AppKit can silently defer termination for them.
final class HubApplication: NSApplication {
    /// The decision shared by the application menu's Quit and the Dock's: windows and the
    /// application controller's lifecycle owner, in that one place (R-E1F6-16).
    static func mayTerminate(windows: [NSWindow], controller: HubController?) -> Bool {
        AppDelegate.finishSheetsBeforeQuit(in: windows,
                                           lifecycle: controller?.lifecycleCapabilities ?? .idle)
    }

    /// What the alert of a refused Quit says. A child process that failed but cannot be shown gone
    /// holds the owner (and so refuses Quit, and a logout or restart of the Mac) until it exits: that
    /// state has its own words (F7-4).
    static func quitRefusalText(for lifecycle: HubLifecycleCapabilities) -> (title: String, detail: String) {
        if lifecycle.childHeld {
            return (HubL10n.text("hub.lifecycle.quit_held_title", fallback: "Hub is waiting for a helper process"),
                    HubL10n.text("hub.lifecycle.quit_held_detail", fallback: "Hub is waiting for a stuck helper process to exit, so it cannot quit yet. Wait a moment, then try again. Quitting the app does not stop the background Hub service."))
        }
        return (HubL10n.text("hub.AppDelegate.12.1", fallback: "Hub is finishing an operation"),
         HubL10n.text("hub.AppDelegate.13.2", fallback: "Wait for the current setup, service, vehicle, or diagnostics operation to finish, then quit. Quitting the app does not stop the background Hub service."))
    }

    override func terminate(_ sender: Any?) {
        guard Self.mayTerminate(windows: windows, controller: (delegate as? AppDelegate)?.hubController) else {
            HubApplicationActivation.activate()
            let alert = NSAlert()
            let text = Self.quitRefusalText(for: (delegate as? AppDelegate)?.hubController?.lifecycleCapabilities ?? .idle)
            alert.messageText = text.title
            alert.informativeText = text.detail
            alert.addButton(withTitle: HubL10n.text("hub.AppDelegate.14.3", fallback: "OK"))
            _ = HubUIPresentation.response(to: alert)
            return
        }
        super.terminate(sender)
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuItemValidation, UNUserNotificationCenterDelegate {
    private static let windowMenuTag = 104
    private static let launchSignposter = OSSignposter(subsystem: "eu.tesatlas.hub.app", category: "Launch")
    nonisolated private static let backupFailureNotificationPrefix = "hub.backup.failure."
    private var mainWindowController: MainWindowController?
    private var backupStatusTimer: Timer?
    private var checkingBackupAlerts = false
    private var openBackupSettingsAfterLaunch = false
    /// The application controller. Tests may set it to reach `applicationShouldTerminate`
    /// without replacing global application state.
    var hubController: HubController!
    private let keyWindow: @MainActor () -> NSWindow?
    private let replyToTerminate: @MainActor (Bool) -> Void
    private let terminateApplication: @MainActor (Any?) -> Void
    private let applicationWindows: ((NSApplication) -> [NSWindow])?
    private let launchPresentation: LaunchPresentation?

    init(keyWindow: @escaping @MainActor () -> NSWindow? = { NSApp.keyWindow },
         replyToTerminate: @escaping @MainActor (Bool) -> Void = HubProductionEffects.terminationReply(),
         terminateApplication: @escaping @MainActor (Any?) -> Void = { NSApp.terminate($0) },
         applicationWindows: ((NSApplication) -> [NSWindow])? = nil,
         launchPresentation: LaunchPresentation? = nil) {
        self.keyWindow = keyWindow
        self.replyToTerminate = replyToTerminate
        self.terminateApplication = terminateApplication
        self.applicationWindows = applicationWindows
        self.launchPresentation = launchPresentation
        super.init()
    }

    func applicationWillTerminate(_ notification: Notification) {
        backupStatusTimer?.invalidate()
        if let hubController {
            hubController.completeClosing()
        } else {
            HubStatusProcessLifecycle.shared.shutdown()
        }
        DevelopmentEventLog.drainAll()
    }

    func applicationWillFinishLaunching(_ notification: Notification) {
        HubApplicationActivation.yieldFocus()
        NSApp.mainMenu = Self.makeMainMenu(actionTarget: self)
        NSApp.windowsMenu = NSApp.mainMenu?.item(withTag: Self.windowMenuTag)?.submenu
        if !HubUIPresentation.isSilentTestHost {
            UNUserNotificationCenter.current().delegate = self
        }
    }

    static func makeMainMenu(actionTarget: AnyObject? = nil) -> NSMenu {
        let mainMenu = NSMenu()

        let applicationItem = NSMenuItem()
        let applicationMenu = NSMenu()
        applicationItem.submenu = applicationMenu
        mainMenu.addItem(applicationItem)
        applicationMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.44.5", fallback: "About Tesatlas Hub"),
                                action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)),
                                keyEquivalent: "")
        let legal = applicationMenu.addItem(
            withTitle: HubL10n.text("hub.AppDelegate.48.6", fallback: "Legal & Licence…"),
            action: #selector(showLegalNotice(_:)),
            keyEquivalent: ""
        )
        legal.target = actionTarget
        if HubRelease.bundledSourceCommit != nil {
            let source = applicationMenu.addItem(
                withTitle: HubL10n.text("hub.AppDelegate.55.7", fallback: "Corresponding Source…"),
                action: #selector(openCorrespondingSource(_:)),
                keyEquivalent: ""
            )
            source.target = actionTarget
        }
        applicationMenu.addItem(.separator())
        applicationMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.62.8", fallback: "Hide Tesatlas Hub"),
                                action: #selector(NSApplication.hide(_:)),
                                keyEquivalent: "h")
        let hideOthers = applicationMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.65.10", fallback: "Hide Others"),
                                                 action: #selector(NSApplication.hideOtherApplications(_:)),
                                                 keyEquivalent: "h")
        hideOthers.keyEquivalentModifierMask = [.command, .option]
        applicationMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.69.12", fallback: "Show All"),
                                action: #selector(NSApplication.unhideAllApplications(_:)),
                                keyEquivalent: "")
        applicationMenu.addItem(.separator())
        let quit = applicationMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.73.13", fallback: "Quit Tesatlas Hub"),
                                           action: #selector(quitApplication(_:)),
                                           keyEquivalent: "q")
        quit.target = actionTarget

        let editItem = NSMenuItem()
        let editMenu = NSMenu(title: HubL10n.text("hub.AppDelegate.79.15", fallback: "Edit"))
        editItem.submenu = editMenu
        mainMenu.addItem(editItem)
        editMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.82.16", fallback: "Undo"), action: Selector(("undo:")), keyEquivalent: "z")
        let redo = editMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.83.19", fallback: "Redo"), action: Selector(("redo:")), keyEquivalent: "Z")
        redo.keyEquivalentModifierMask = [.command, .shift]
        editMenu.addItem(.separator())
        editMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.86.22", fallback: "Cut"), action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        editMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.87.24", fallback: "Copy"), action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        editMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.88.26", fallback: "Paste"), action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        editMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.89.28", fallback: "Delete"), action: #selector(NSText.delete(_:)), keyEquivalent: "")
        editMenu.addItem(.separator())
        editMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.91.29", fallback: "Select All"), action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        // The first responder answers: the log page's text view opens its own find bar.
        let find = editMenu.addItem(withTitle: HubL10n.text("hub.logs.find", fallback: "Find…"), action: #selector(NSResponder.performTextFinderAction(_:)), keyEquivalent: "f")
        find.tag = NSTextFinder.Action.showFindInterface.rawValue

        let fileItem = NSMenuItem()
        let fileMenu = NSMenu(title: HubL10n.text("hub.AppDelegate.94.31", fallback: "File"))
        fileItem.submenu = fileMenu
        mainMenu.addItem(fileItem)
        let importData = fileMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.97.32", fallback: "Import History…"),
                                          action: #selector(importData(_:)),
                                          keyEquivalent: "i")
        importData.target = actionTarget

        let viewItem = NSMenuItem()
        let viewMenu = NSMenu(title: HubL10n.text("hub.AppDelegate.103.34", fallback: "View"))
        viewItem.submenu = viewMenu
        mainMenu.addItem(viewItem)
        let overview = viewMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.106.35", fallback: "Overview"),
                                        action: #selector(showOverview(_:)),
                                        keyEquivalent: "1")
        overview.target = actionTarget
        let vehicles = viewMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.110.36", fallback: "Vehicles"),
                                        action: #selector(showVehicles(_:)),
                                        keyEquivalent: "2")
        vehicles.target = actionTarget
        let activity = viewMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.114.37", fallback: "Activity"),
                                        action: #selector(showActivity(_:)),
                                        keyEquivalent: "3")
        activity.target = actionTarget
        let settings = viewMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.118.38", fallback: "Settings"),
                                        action: #selector(showSettings(_:)),
                                        keyEquivalent: "4")
        settings.target = actionTarget
        viewMenu.addItem(.separator())
        let diagnostics = viewMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.123.39", fallback: "Diagnostics"),
                                           action: #selector(showDiagnostics(_:)),
                                           keyEquivalent: "d")
        diagnostics.keyEquivalentModifierMask = [.command, .shift]
        diagnostics.target = actionTarget
        let logs = viewMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.128.41", fallback: "Activity & Logs"),
                                    action: #selector(showLogs(_:)),
                                    keyEquivalent: "l")
        logs.target = actionTarget
        let service = viewMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.132.43", fallback: "Service Details"),
                                       action: #selector(showServiceDetails(_:)),
                                       keyEquivalent: "i")
        service.keyEquivalentModifierMask = [.command, .option]
        service.target = actionTarget

        let windowItem = NSMenuItem()
        windowItem.tag = windowMenuTag
        let windowMenu = NSMenu(title: HubL10n.text("hub.AppDelegate.139.45", fallback: "Window"))
        windowItem.submenu = windowMenu
        mainMenu.addItem(windowItem)
        // AppKit disables performClose: for attached sheets before asking the
        // window to validate it. Route Close explicitly to the key window so an
        // idle account sheet can use its guarded Cancel action instead.
        let close = windowMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.145.46", fallback: "Close"), action: #selector(closeKeyWindow(_:)), keyEquivalent: "w")
        close.target = actionTarget
        windowMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.147.48", fallback: "Minimize"), action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        windowMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.148.50", fallback: "Zoom"), action: #selector(NSWindow.performZoom(_:)), keyEquivalent: "")

        let helpItem = NSMenuItem()
        let helpMenu = NSMenu(title: HubL10n.text("hub.AppDelegate.151.51", fallback: "Help"))
        helpItem.submenu = helpMenu
        mainMenu.addItem(helpItem)
        let help = helpMenu.addItem(withTitle: HubL10n.text("hub.AppDelegate.154.52", fallback: "Tesatlas Hub Help"),
                                    action: #selector(showHelp(_:)),
                                    keyEquivalent: "?")
        help.target = actionTarget

        return mainMenu
    }

    @objc func closeKeyWindow(_ sender: Any?) {
        guard let window = keyWindow() else { return }
        if let onboarding = window.windowController as? OnboardingWindowController {
            onboarding.cancelOperation(sender)
        } else {
            window.performClose(sender)
        }
    }

    func validateMenuItem(_ menuItem: NSMenuItem) -> Bool {
        if menuItem.action == #selector(importData(_:)) {
            return mainWindowController?.canImportSource == true
        }
        let navigationActions: [Selector] = [#selector(showOverview(_:)), #selector(showVehicles(_:)),
            #selector(showActivity(_:)), #selector(showSettings(_:)), #selector(showDiagnostics(_:)),
            #selector(showLogs(_:)), #selector(showServiceDetails(_:))]
        if let action = menuItem.action, navigationActions.contains(action) {
            return mainWindowController?.navigationAvailable == true
        }
        guard menuItem.action == #selector(closeKeyWindow(_:)) else { return true }
        guard let window = keyWindow() else { return false }
        if let onboarding = window.windowController as? OnboardingWindowController {
            return onboarding.canCancel
        }
        if let main = window.windowController as? MainWindowController,
           main.operationPreventsQuit {
            return false
        }
        return window.styleMask.contains(.closable) && window.attachedSheet == nil
    }

    @objc func quitApplication(_ sender: Any?) {
        terminateApplication(sender)
    }

    /// NSApplication's standard termination can be suppressed by an attached
    /// sheet. End idle sheets explicitly; don't interrupt an owned operation.
    static func finishSheetsBeforeQuit(in windows: [NSWindow],
                                       lifecycle: HubLifecycleCapabilities) -> Bool {
        // The lifecycle owner first: a foreground owner refuses whether or not a window
        // shows it (sign-out, diagnostics from a closed Logs page, account work...).
        guard !lifecycle.preventsQuit else { return false }
        guard !windows.contains(where: {
            ($0.delegate as? OnboardingWindowController)?.operationPreventsQuit == true
                || ($0.windowController as? MainWindowController)?.operationPreventsQuit == true
                || ($0.windowController as? DiagnosticsWindowController)?.operationInProgress == true
        }) else { return false }
        func depth(_ window: NSWindow) -> Int {
            var count = 0
            var parent = window.sheetParent
            while let current = parent { count += 1; parent = current.sheetParent }
            return count
        }
        let sheets = windows.filter { $0.sheetParent != nil }.sorted { depth($0) > depth($1) }
        for sheet in sheets {
            sheet.sheetParent?.endSheet(sheet, returnCode: .cancel)
            sheet.close()
        }
        return true
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        HubApplicationActivation.yieldFocus()
        guard !HubUIPresentation.isSilentTestHost else { return }
        launchGate.launch { [weak self] in self?.completeLaunch() }
    }

    /// Holds the launch work while the rename hand-over runs before launch
    /// (`main.swift`).
    let launchGate = HubRenameMigration.LaunchGate()

    /// After a rename hand-over that needed Try Again: the window a normal
    /// launch shows, at the front. AppKit orders it in, but on this launch path
    /// the window server keeps the app's windows off screen until LaunchServices
    /// opens the app again (M08-T21), so the app asks for that open itself.
    func presentLaunchWindow() {
        guard hubController != nil else { return }
        Self.presentAfterTryAgain(show: { [self] in
            showLaunchWindow()
        }, activate: { HubApplicationActivation.activate() },
           openThroughLaunchServices: {
            HubAppLog.shared.record("launch.window_after_retry", category: "app")
            HubApplicationActivation.openThroughLaunchServices()
        })
    }

    /// The window a launch or a reopen shows.
    enum LaunchWindow: Equatable {
        /// The launch work has not run yet (the rename hand-over still runs).
        case none
        case dashboard
        /// The onboarding window already open, brought forward unchanged:
        /// first-run or account management (Import History and the like).
        case openOnboarding
        /// No onboarding is open and the Hub needs its first-run setup.
        case firstRunOnboarding
    }

    /// An open onboarding window comes forward as it is; with none open, the
    /// first-run onboarding when the Hub needs it, otherwise the dashboard;
    /// nothing before the launch work has run.
    static func launchWindow(launched: Bool, onboardingOpen: Bool, needsFirstRun: Bool) -> LaunchWindow {
        guard launched else { return .none }
        if onboardingOpen { return .openOnboarding }
        return needsFirstRun ? .firstRunOnboarding : .dashboard
    }

    /// What a launch window shows, as effects: the app's windows here, recorded
    /// in a test so that nothing is ordered in.
    struct LaunchPresentation {
        var onboardingOpen: () -> Bool
        var needsFirstRun: () -> Bool
        var bringOnboardingForward: () -> Void
        /// False when the dashboard refuses first-run onboarding (a service
        /// transition such as Delete Hub and Data is under way).
        var showFirstRunOnboarding: () -> Bool
        var showDashboard: () -> Void
        var activate: () -> Void
    }

    private var presentation: LaunchPresentation {
        if let launchPresentation { return launchPresentation }
        return LaunchPresentation(
            onboardingOpen: { [weak self] in self?.mainWindowController?.activeModalKind == .onboarding },
            needsFirstRun: { [weak self] in self?.hubController?.shouldShowOnboardingBeforeInitialRefresh ?? false },
            bringOnboardingForward: { [weak self] in self?.mainWindowController?.bringOnboardingForward() },
            showFirstRunOnboarding: { [weak self] in self?.mainWindowController?.showFirstRunOnboarding() != nil },
            showDashboard: { [weak self] in self?.showDashboard() },
            activate: { HubApplicationActivation.activate() })
    }

    /// Shows the launch window and activates the app. False when there is none yet.
    @discardableResult
    private func showLaunchWindow() -> Bool {
        let presentation = presentation
        switch Self.launchWindow(launched: !launchGate.launchPending && hubController != nil,
                                 onboardingOpen: presentation.onboardingOpen(),
                                 needsFirstRun: presentation.needsFirstRun()) {
        case .none:
            return false
        case .openOnboarding:
            presentation.bringOnboardingForward()
            presentation.activate()
        case .firstRunOnboarding:
            if presentation.showFirstRunOnboarding() {
                presentation.activate()
            } else {
                presentation.showDashboard()
            }
        case .dashboard:
            presentation.showDashboard()
        }
        return true
    }

    /// A click on the Dock icon, or an open of the running app: the launch
    /// window comes forward whether or not AppKit counts a window visible (a
    /// window it counts can be on another Space). Before the launch work has
    /// run, AppKit's own handling is kept.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        let shown = showLaunchWindow()
        HubAppLog.shared.record("app.reopen", category: "app",
                                fields: ["shown": shown ? "true" : "false", "visible_windows": flag ? "true" : "false"])
        return !shown
    }

    /// The order after a Try Again: the window is ordered in, the app activates,
    /// then LaunchServices opens the app so the window server shows the window.
    static func presentAfterTryAgain(show: () -> Void,
                                     activate: () -> Void,
                                     openThroughLaunchServices: () -> Void) {
        show()
        activate()
        openThroughLaunchServices()
    }

    private func completeLaunch() {
        do {
            hubController = try HubController.applicationController()
        } catch {
            let alert = NSAlert()
            alert.alertStyle = .critical
            alert.messageText = HubL10n.text("hub.AppDelegate.227.53", fallback: "Local Hub development configuration was rejected")
            alert.informativeText = error.localizedDescription
            alert.addButton(withTitle: HubL10n.text("hub.AppDelegate.229.54", fallback: "Quit"))
            _ = HubUIPresentation.response(to: alert)
            NSApp.terminate(nil)
            return
        }
        hubController.runStartupCleanup()
        let appVersion = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString")
            as? String ?? "development"
        let appBuild = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion")
            as? String ?? "development"
        HubAppLog.shared.record("launch.completed", category: "app", fields: [
            "app_build": appBuild,
            "app_version": appVersion
        ])
        // A pause or an import lost to a crash or force quit is recovered once reconciliation is done.
        hubController.reconcileLaunchAgent { [weak self] in
            DispatchQueue.main.async {
                self?.hubController.resumePausedHub { [weak self] in
                    DispatchQueue.main.async { self?.hubController.recoverInterruptedImport() }
                }
            }
        }
        presentStartupWindow { self.showDashboard(makeVisible: $0, onInitialRefresh: $1) }
        if openBackupSettingsAfterLaunch {
            openBackupSettingsAfterLaunch = false
            showBackupSettings()
        }
        if !hubController.previewMode, !HubUIPresentation.isSilentTestHost {
            checkForBackupFailures(allowPermissionPrompt: false)
            let interval: TimeInterval = 60
            let timer = Timer(fire: Date(timeIntervalSinceNow: interval), interval: interval, repeats: true) { [weak self] _ in
                // The timer runs on the main run loop below.
                MainActor.assumeIsolated { self?.checkForBackupFailures(allowPermissionPrompt: true) }
            }
            RunLoop.main.add(timer, forMode: .common)
            backupStatusTimer = timer
        }
    }

    private func checkForBackupFailures(allowPermissionPrompt: Bool) {
        guard !checkingBackupAlerts else { return }
        checkingBackupAlerts = true
        let finish: @Sendable () -> Void = { [weak self] in DispatchQueue.main.async { self?.checkingBackupAlerts = false } }
        hubController.readBackupFailureAlerts { runs in
            guard !runs.isEmpty else { finish(); return }
            let post: @Sendable () -> Void = {
                let deliveries = DispatchGroup()
                for run in runs {
                    deliveries.enter()
                    HubBackupFailureAlerts.post(run, using: { id, completion in
                        Self.postBackupFailure(runID: id, completion: completion)
                    }) { error in
                        if error != nil { HubAppLog.shared.record("backup.notification_failed", category: "app") }
                        deliveries.leave()
                    }
                }
                deliveries.notify(queue: .main, execute: finish)
            }
            UNUserNotificationCenter.current().getNotificationSettings { settings in
                switch settings.authorizationStatus {
                case .authorized, .provisional:
                    post()
                case .notDetermined where allowPermissionPrompt:
                    UNUserNotificationCenter.current().requestAuthorization(options: [.alert]) { granted, _ in
                        if granted { post() } else { finish() }
                    }
                default:
                    finish()
                }
            }
        }
    }

    nonisolated private static func postBackupFailure(runID: UUID, completion: @escaping @Sendable (Error?) -> Void) {
        let content = UNMutableNotificationContent()
        content.title = HubL10n.text("hub.backup.notification.title", fallback: "Scheduled backup failed")
        content.body = HubL10n.text("hub.backup.notification.body", fallback: "Open Backup settings to review the failure.")
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: backupFailureNotificationPrefix + runID.uuidString,
                                         content: content, trigger: nil), withCompletionHandler: completion)
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        let isBackupAlert = notification.request.identifier.hasPrefix(Self.backupFailureNotificationPrefix)
        completionHandler(isBackupAlert ? [.banner, .list] : [])
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                withCompletionHandler completionHandler: @escaping () -> Void) {
        guard response.actionIdentifier == UNNotificationDefaultActionIdentifier,
              response.notification.request.identifier.hasPrefix(Self.backupFailureNotificationPrefix) else {
            completionHandler()
            return
        }
        // The system accepts this one call from any thread.
        nonisolated(unsafe) let completed = completionHandler
        DispatchQueue.main.async { [weak self] in
            self?.showBackupSettings()
            completed()
        }
    }

    private func showBackupSettings() {
        guard hubController != nil else {
            openBackupSettingsAfterLaunch = true
            return
        }
        showDashboard(makeVisible: false)
        mainWindowController?.showEmbeddedBackupSettings { [weak self] in self?.showDashboard() }
    }

    func presentStartupWindow(prepareDashboard: (Bool, @escaping (HubSnapshot) -> Void) -> Void) {
        let showOnboardingImmediately = hubController.shouldShowOnboardingBeforeInitialRefresh
        prepareDashboard(!showOnboardingImmediately) { [weak self] snapshot in
            guard let self else { return }
            if let scene = self.hubController.previewScene {
                self.mainWindowController?.configurePreviewScene(scene)
                if self.mainWindowController?.activeModalKind != .onboarding {
                    self.showDashboard()
                }
            } else if self.hubController.shouldShowOnboarding(for: snapshot) {
                if self.mainWindowController?.activeModalKind != .onboarding {
                    self.mainWindowController?.showFirstRunOnboarding()
                }
            } else if showOnboardingImmediately {
                if !self.presentation.onboardingOpen() { self.showDashboard() }
            }
        }
        if showOnboardingImmediately {
            mainWindowController?.showFirstRunOnboarding()
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        Self.terminatesAfterLastWindowClosed(launchPending: launchGate.launchPending,
                                             preventsQuit: hubController?.lifecycleCapabilities.preventsQuit ?? false)
    }

    /// Closing the last window quits, unless an operation prevents it. While the
    /// launch work is still to run, the only window closed is the rename
    /// hand-over's progress window, which does not quit the app.
    static func terminatesAfterLastWindowClosed(launchPending: Bool, preventsQuit: Bool) -> Bool {
        !launchPending && !preventsQuit
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        let lifecycle = hubController?.lifecycleCapabilities ?? .idle
        var reply = Self.terminationReply(windows: applicationWindows?(sender) ?? sender.windows, lifecycle: lifecycle,
                                          restartDutyOutstanding: hubController?.restartDutyOutstanding ?? false)
        guard reply != .terminateCancel else { return reply }
        // Accepted: the lifecycle closes to new admissions before anything is settled. The decision to
        // close is taken by the authority, under its own lock, because the snapshot above may be stale:
        // a foreground owner admitted since refuses the Quit, a background owner admitted since is
        // awaited.
        switch hubController?.beginClosing() {
        case .refused?:
            return .terminateCancel
        case .entered(ownerHeld: true)?:
            reply = .terminateLater
        default:
            break
        }
        if reply == .terminateLater {
            // One reply, on the main queue after this method has returned `.terminateLater`,
            // once background reconciliation and any restart owed have been settled.
            let once = HubCompletionOnce<Void> { [replyToTerminate] _ in
                DispatchQueue.main.async { replyToTerminate(true) }
            }
            hubController?.whenLifecycleSettled { once.complete(()) }
        }
        return reply
    }

    /// The lifecycle owner and the existing operation and sheet guards first (a pending
    /// operation cancels the quit); then background work or an outstanding restart duty
    /// defers it; otherwise it proceeds.
    static func terminationReply(windows: [NSWindow],
                                 lifecycle: HubLifecycleCapabilities,
                                 restartDutyOutstanding: Bool) -> NSApplication.TerminateReply {
        guard finishSheetsBeforeQuit(in: windows, lifecycle: lifecycle) else { return .terminateCancel }
        let backgroundOwned = lifecycle.owner?.isBackground == true
        return (restartDutyOutstanding || backgroundOwned) ? .terminateLater : .terminateNow
    }

    @objc func showLogs(_ sender: Any?) {
        guard hubController != nil else { return }
        HubAppLog.shared.record("window.opened", category: "logs", fields: ["source": "keyboard_or_menu"])
        showDashboard()
        mainWindowController?.showEmbeddedLogs()
    }

    @objc func showOverview(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.selectMainSection(.dashboard)
    }

    @objc func showVehicles(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.selectMainSection(.vehicles)
    }

    @objc func showActivity(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.selectMainSection(.activity)
    }

    @objc func showSettings(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.selectMainSection(.settings)
    }

    @objc func showDiagnostics(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.showEmbeddedDiagnostics()
    }

    @objc func showServiceDetails(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.showEmbeddedServiceDetails()
    }

    @objc func importData(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.showImport()
    }

    @objc func toggleSidebar(_ sender: Any?) {
        guard hubController != nil else { return }
        showDashboard()
        mainWindowController?.toggleSidebar()
    }

    @objc func showHelp(_ sender: Any?) {
        let alert = NSAlert()
        alert.messageText = HubL10n.text("hub.AppDelegate.154.52", fallback: "Tesatlas Hub Help")
        alert.informativeText = HubL10n.text("hub.AppDelegate.332.71", fallback: "Overview shows Hub health at a glance. Activity keeps recent events together, and Settings contains connections, diagnostics, imports and service details.")
        alert.addButton(withTitle: HubL10n.text("hub.AppDelegate.14.3", fallback: "OK"))
        HubUIPresentation.presentInformation(alert)
    }

    @objc func openCorrespondingSource(_ sender: Any?) {
        guard let url = HubRelease.correspondingSourceURL() else { return }
        NSWorkspace.shared.open(url)
    }

    @objc func showLegalNotice(_ sender: Any?) {
        let alert = NSAlert()
        alert.messageText = HubL10n.format("hub.AppDelegate.344.73", fallback: "Tesatlas Hub v%1$@", arguments: [String(describing: HubRelease.bundledVersion)])
        alert.informativeText = Self.legalNoticeText
        alert.addButton(withTitle: HubL10n.text("hub.AppDelegate.14.3", fallback: "OK"))
        alert.addButton(withTitle: HubL10n.text("hub.AppDelegate.347.75", fallback: "View Licence"))
        if HubRelease.bundledSourceCommit != nil {
            alert.addButton(withTitle: HubL10n.text("hub.AppDelegate.349.76", fallback: "Corresponding Source"))
        }
        switch HubUIPresentation.response(to: alert) {
        case .alertSecondButtonReturn:
            if let bundled = Bundle.main.url(forResource: "LICENSE", withExtension: nil) {
                NSWorkspace.shared.open(bundled)
            } else if let remote = HubRelease.licenceURL() {
                NSWorkspace.shared.open(remote)
            }
        case .alertThirdButtonReturn:
            openCorrespondingSource(sender)
        default:
            break
        }
    }

    static var legalNoticeText: String {
        let source: String
        if let url = HubRelease.correspondingSourceURL() {
            source = "Corresponding Source: \(url.absoluteString)"
        } else {
            source = "UNBOUND DEVELOPMENT BUILD; non-distributable until rebuilt with an exact pushed source commit."
        }
        return """
        Licence: AGPL-3.0-only
        Copyright © 2026 MAGRATHEAN UK LTD.
        Tesatlas Hub — originally authored by György Bolyki and published by MAGRATHEAN UK LTD. Source: https://github.com/magrathean-uk/tesatlas-hub
        \(source)
        Unofficial; not affiliated with Tesla, Inc. or with the makers of software it can import from; no warranty.
        """
    }

    private func showDashboard(makeVisible: Bool = true,
                               onInitialRefresh: ((HubSnapshot) -> Void)? = nil) {
        // Record direct raises as well as raises through the launch presentation.
        if makeVisible, onInitialRefresh == nil, let launchPresentation {
            launchPresentation.showDashboard()
            return
        }
        if mainWindowController == nil {
            let construction = Self.launchSignposter.beginInterval("First Window Construction")
            defer { Self.launchSignposter.endInterval("First Window Construction", construction) }
            mainWindowController = MainWindowController(controller: hubController,
                                                        onInitialRefresh: onInitialRefresh)
        }
        guard makeVisible else { return }
        mainWindowController?.showWindow(nil)
        mainWindowController?.window?.makeKeyAndOrderFront(nil)
        HubApplicationActivation.activate()
    }
}
