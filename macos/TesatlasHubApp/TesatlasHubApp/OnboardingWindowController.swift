// SPDX-License-Identifier: AGPL-3.0-only

import AppKit

final class OnboardingWindowController: NSWindowController, NSWindowDelegate, NSTextFieldDelegate {
    let controller: HubController
    let previewRoute: String?
    let dismissalPolicy: HubOnboardingDismissalPolicy
    let onDismiss: () -> Void
    let onComplete: (HubOnboardingCompletion) -> Void
    let closesWindowOnCancel: Bool
    var didNotifyDismiss = false
    var state: HubOnboardingState
    var busy = false
    var busyMessage: String?
    var busyOperation: BusyOperation?

    enum BusyOperation {
        case setup, importing, checkingCompatibility, connecting, runningChecks, starting
        case checkingSourceStopped, takingOver
        case fleet

        var message: String {
            switch self {
            case .setup: return HubL10n.text("hub.OnboardingWindowController.558.1914", fallback: "Setting up Hub…")
            case .importing: return HubL10n.text("hub.OnboardingWindowController.304.1870", fallback: "Importing data…")
            case .checkingCompatibility: return HubL10n.text("hub.OnboardingWindowController.busy_checking_compatibility", fallback: "Checking compatibility…")
            case .connecting: return HubL10n.text("hub.OnboardingWindowController.1323.2037", fallback: "Connecting…")
            case .runningChecks: return HubL10n.text("hub.DiagnosticsWindowController.210.227", fallback: "Running checks…")
            case .starting: return HubL10n.text("hub.HubDashboardView.12.1336", fallback: "Starting Hub…")
            case .checkingSourceStopped: return HubL10n.text("hub.sourceTakeover.checkingStopped", fallback: "Checking that the source application is stopped…")
            case .takingOver: return HubL10n.text("hub.sourceTakeover.takingOver", fallback: "Taking over the Tesla login…")
            case .fleet: return HubL10n.text("hub.fleetSetup.busy", fallback: "Working on the Fleet set-up…")
            }
        }
    }
    var errorMessage: String?
    /// The service is set up and running but no collection window is open: the sign-in page
    /// shows the idle notice, not an error, and its only action is Done. Cleared on leaving
    /// the page, so a later visit asks the service again.
    var signInIdle = false
    /// The service answered the window check (any readable status): it is set up and running,
    /// so closing this window is allowed whichever page is showing. Set by the check, never by
    /// the page: Back does not clear it; a service that stops answering does.
    var serviceConfirmedRunning = false
    /// Which refresh of the window state the page still waits for, so a late answer for an
    /// earlier page visit cannot overwrite a newer one. Leaving the page moves it on.
    var windowObservation: UInt64 = 0
    var windowObservationInFlight = false
    /// A page visit or a return to the window asked while a check was still outstanding: that
    /// answer may predate the change, so it is discarded and one fresh check runs instead.
    var windowObservationPending = false
    var errorFromWindowCheck = false
    var lastRenderedRoute: HubOnboardingRoute?
    var migrationDiagnostic: SourceSSHDiagnostic?
    var compatibility: HubSourceCheckResult?
    var checks: [HubOnboardingCheck] = []
    var verificationFinished = false
    var handoverAcknowledged = false
    /// DEC-246: the owner's address-lookup answer, off until they tick it. Read once
    /// from the configuration so a second visit shows the answer already written.
    let addressLookupChoice = NSButton(checkboxWithTitle: "", target: nil, action: nil)
    var addressLookupChoiceLoaded = false
    var authWindow: TeslaAuthWindowController?
    var logsWindow: LogsWindowController?
    weak var logsReturnResponder: NSView?

    let continueButton = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.168.1852", fallback: "Continue"), target: nil, action: nil)
    let backButton = HubActionButton(title: HubL10n.text("hub.HubUtilityWindow.24.1603", fallback: "Back"), target: nil, action: nil)
    let cancelButton = HubActionButton(title: HubL10n.text("hub.ImportSheetController.112.1706", fallback: "Cancel"), target: nil, action: nil)
    let spinner = NSProgressIndicator()
    let migrationProgress = NSProgressIndicator()
    let migrationProgressCaption = NSTextField(labelWithString: "")
    var migrationProgressPhase: String?
    let footerSpinner = NSProgressIndicator()
    let footerStatus = NSTextField(labelWithString: "")
    var continueWidthConstraint: NSLayoutConstraint?
    var continueHeightConstraint: NSLayoutConstraint?
    var backWidthConstraint: NSLayoutConstraint?
    var footerLogsButton: NSButton?

    // Fleet route (M09-T12). The client secret lives only in its secure field: it goes to the
    // command line on standard input, is cleared as each call starts and whenever its step ends,
    // and is never written to disk, a log, a preference or the pasteboard.
    let fleetClientID = NSTextField(string: "")
    let fleetClientSecret = NSSecureTextField(string: "")
    let fleetRedirectURI = NSTextField(string: "")
    let fleetDomain = NSTextField(string: "")
    let fleetRegion = HubFormPopUpButton(frame: .zero)
    let fleetChecklist: [NSButton] = (0..<3).map { _ in NSButton(checkboxWithTitle: "", target: nil, action: nil) }
    let fleetConsent = NSButton(checkboxWithTitle: "", target: nil, action: nil)
    var fleetStep: HubFleetStep = .prerequisites
    /// The waiting state's line (what the Hub waits for and the next step), from `preflight`.
    var fleetNotice: String?
    /// `preflight` named a set-up state this app does not know: shown, and no next step offered.
    var fleetStateUnknown: String?
    /// The Fleet preparation failed (R1): its text is shown and Continue offers to try it again.
    var fleetPreparationFailed: String?
    /// The figures the consent page rendered (R3): acceptance records exactly these, and only
    /// while they are still the figures in effect.
    var fleetConsentShown: HubFleetConsentFigures?
    /// The service's answer to `setup-fleet figures` the consent page shows (R2); nil until it
    /// is read on this visit of the page.
    var fleetConsentAnswer: HubFleetConsentReading?
    var fleetFiguresReading = false
    /// Where an accepted consent page continues: the sign-in on a first set-up, or the step a
    /// waiting state names on a return.
    var fleetResumeAfterConsent: HubFleetStep = .signIn
    var fleetPublicKey: HubFleetPublicKey?
    var fleetStateReading: UInt64 = 0
    var lastRenderedFleetStep: HubFleetStep?
    /// The client secret of the sign-in attempt waiting for the Tesla window (between `begin` and
    /// the redeem), held only in the attempt's wiping buffer, never in a control. Its identity is
    /// the attempt's: a callback for any other attempt is ignored. `endFleetSignIn` wipes it.
    var fleetSignInSecret: HubFleetSecret?
    /// Changed on the main thread only; `deinit` reads it when nothing else refers to this window.
    nonisolated(unsafe) var quitObservation: NSObjectProtocol?
    #if DEBUG
    /// Every secret buffer the Fleet route made, so tests can check each was wiped.
    var fleetSecretsForTests: [HubFleetSecret] = []
    #endif
    /// Test seam: opens the Fleet sign-in's browser leg; throwing stands for a window that could
    /// not be built. Nil opens `TeslaAuthWindowController`.
    var presentFleetSignIn: ((FleetOAuthFlow, @escaping (Result<TeslaAuthCodeGrant, Error>) -> Void) throws -> Void)?
    /// Test seam: asks where to save the public key.
    var presentFleetKeySavePanel: (NSSavePanel, NSWindow, @escaping (URL?) -> Void) -> Void = { panel, window, completion in
        panel.beginSheetModal(for: window) { response in completion(response == .OK ? panel.url : nil) }
    }

    let migrationServer = NSTextField(string: "")
    let migrationUser = NSTextField(string: "user")
    let migrationPort = NSTextField(string: "22")
    let migrationAuthentication = HubFormPopUpButton(frame: .zero)
    let migrationIdentityFile = NSTextField(string: "")
    let migrationSSHPassword = NSSecureTextField(string: "")
    let migrationUseSudo = NSButton(
        checkboxWithTitle: HubL10n.text("hub.OnboardingWindowController.195.1856", fallback: "Use passwordless sudo for Docker access"),
        target: nil,
        action: nil
    )
    let migrationUseLocalHistory = NSButton(
        checkboxWithTitle: HubL10n.text("hub.OnboardingWindowController.200.1857", fallback: "Use a local PostgreSQL snapshot (history only)"), target: nil, action: nil
    )
    let migrationVersionAcknowledgement = NSButton(
        checkboxWithTitle: HubL10n.text("hub.import.ackRelease", fallback: "I confirm that the source application is at release 4.6.0 or later and will not be updated during the import."),
        target: nil,
        action: nil
    )
    var migrationConnectButton: NSButton?
    var migrationKeyViews: [NSView] = []
    var pageKeyViews: [NSView] = []
    let migrationSource = NSTextField(string: "")
    let migrationCarID = NSTextField(string: "")
    let migrationPasswordFile = NSTextField(string: "")
    var migrationSession: SourceServerImportSession?
    var migrationPreparation: HubMigrationPreparation?
    /// The source application's encryption key (M09-T05): typed once, passed on standard
    /// input to the takeover and cleared as that call starts. Never stored or logged.
    let sourceEncryptionKey = NSSecureTextField(string: "")
    /// What the last stop check saw for the connected session; nil before one finished.
    var sourceRunState: SourceRunState?
    var sourceStopCheckError: String?
    /// The import finished and its session is kept for the takeover (and its Retry).
    var importedAwaitingTakeover = false
    /// The takeover after a finished import failed: Retry, or Sign in with Tesla instead.
    var takeoverFailure: HubSourceTakeoverRefusal?
    /// The owner chose Sign in with Tesla instead; resume the ordinary sign-in page.
    var takeoverDeclined = false
    var accountSignIn: HubAccountSignIn?
    /// Hears the controller drop the held discovery retry at its deadline, to update the page.
    var discoveryRetryExpiryObserver: NSObjectProtocol?
    /// How many cars the owner sign-in configured, shown on the verification page.
    var configuredCarsNote: String?
    var lifecycleObservation: HubLifecycleAuthority.Observation?
    var connectedMigrationIdentity: String?
    let historyFirstRun: Bool
    /// The window opened straight on the history form, with no page before it. Reached from
    /// Welcome instead, the form offers Back and the switch to the server connection.
    var historyOpensDirectly: Bool
    var onboardingContainer: HubOnboardingContainerView!
    var onboardingToolbar: HubOnboardingToolbar?
    var renderedStep: Int?
    var diagnosticView: NSView?
    var filePanelOpen = false
    let presentFilePanel: (NSOpenPanel, NSWindow, @escaping (URL?) -> Void) -> Void

    init(controller: HubController,
         resumeMigrationHandoverPhase: HubMigrationHandoverPhase? = nil,
         initialRoute: HubOnboardingRoute? = nil,
         previewRoute: String? = nil,
         dismissalPolicy: HubOnboardingDismissalPolicy = .accountManagement,
         closesWindowOnCancel: Bool = true,
         onDismiss: @escaping () -> Void = {},
         presentFilePanel: @escaping (NSOpenPanel, NSWindow, @escaping (URL?) -> Void) -> Void = { panel, window, completion in
             panel.beginSheetModal(for: window) { response in
                 completion(response == .OK ? panel.url : nil)
             }
         },
         onComplete: @escaping (HubOnboardingCompletion) -> Void) {
        let effectivePreviewRoute = controller.previewMode ? previewRoute : nil
        self.controller = controller
        let historyFirstRun = dismissalPolicy == .firstRun
            && effectivePreviewRoute == nil
            && (initialRoute == nil || initialRoute == .welcome)
            && controller.offersHistoryFirstRun
        self.historyFirstRun = historyFirstRun
        self.historyOpensDirectly = historyFirstRun
        self.previewRoute = effectivePreviewRoute
        self.dismissalPolicy = dismissalPolicy
        self.closesWindowOnCancel = closesWindowOnCancel
        self.onDismiss = onDismiss
        self.onComplete = onComplete
        self.presentFilePanel = presentFilePanel
        let shouldAutoVerify: Bool
        let resumeMessage: String?
        if let resumeMigrationHandoverPhase {
            let route: HubOnboardingRoute
            switch resumeMigrationHandoverPhase {
            case .importing:
                route = .migration
                shouldAutoVerify = false
                resumeMessage = HubL10n.text("hub.OnboardingWindowController.252.1859", fallback: "The previous import did not finish. Check the source application and run the import again.")
            case .awaitingTakeover:
                route = .migration
                shouldAutoVerify = false
                resumeMessage = nil
                importedAwaitingTakeover = true
            case .awaitingSignIn:
                route = .legacy
                shouldAutoVerify = false
                resumeMessage = nil
                takeoverDeclined = true
            case .awaitingVerification:
                route = .verify
                shouldAutoVerify = true
                resumeMessage = nil
            case .awaitingHandover:
                route = .finish
                shouldAutoVerify = false
                resumeMessage = nil
            }
            state = HubOnboardingState(
                route: route,
                path: .migration,
                provider: .legacy
            )
        } else if historyFirstRun {
            state = HubOnboardingState(route: .migration, path: .migration)
            shouldAutoVerify = false
            resumeMessage = nil
        } else {
            state = HubFleetOnboarding.offered(Self.previewState(route: effectivePreviewRoute)
                ?? initialRoute.map { Self.initialState(route: $0) }
                ?? HubOnboardingState())
            shouldAutoVerify = false
            resumeMessage = nil
        }
        let window = HubOnboardingSheetStyle.makeWindow(
            contentSize: HubMetrics.windowSize,
            dismissible: dismissalPolicy == .accountManagement
        )
        window.center()
        super.init(window: window)
        if historyFirstRun || (resumeMigrationHandoverPhase != nil && controller.pendingMigrationHandoverIsHistoryOnly) {
            migrationUseLocalHistory.state = .on
        }
        let onboardingToolbar = HubOnboardingToolbar()
        self.onboardingToolbar = onboardingToolbar
        window.toolbar = onboardingToolbar.toolbar
        window.toolbarStyle = .unified
        window.titlebarSeparatorStyle = .automatic
        if effectivePreviewRoute == "migration-connected" {
            migrationServer.stringValue = "server.local"
            compatibility = HubSourceCheckResult(
                compatible: true,
                message: HubL10n.text("hub.OnboardingWindowController.292.1862", fallback: "Ready to import."),
                reasonCode: "preview",
                requiredVersion: HubSourceCheckResult.requiredSourceRelease, schemaRecognised: true,
                schemaSetLabel: HubSourceCheckResult.reviewedSchemaSetLabel
            )
        } else if effectivePreviewRoute == "migration-error" {
            migrationDiagnostic = SourceSSHDiagnostic(
                reasonCode: "preview", title: HubL10n.text("hub.OnboardingWindowController.298.1866", fallback: "Source application connection failed"),
                summary: HubL10n.text("hub.OnboardingWindowController.299.1867", fallback: "This account cannot access Docker."),
                suggestions: [HubL10n.text("hub.OnboardingWindowController.300.1868", fallback: "Check the server account and Docker access, then try again.")],
                recoveryActions: [.openLogs])
        } else if effectivePreviewRoute == "importing" {
            busy = true
            busyOperation = .importing
            busyMessage = BusyOperation.importing.message
            migrationProgress.isIndeterminate = false
            migrationProgress.minValue = 0
            migrationProgress.maxValue = 1
            migrationProgress.doubleValue = 0.62
        } else if effectivePreviewRoute == "verify-loading" {
            busy = true
        } else if effectivePreviewRoute == "verify" {
            #if DEBUG
            checks = HubController.previewOnboardingChecks
            #endif
            verificationFinished = true
        }
        window.delegate = self
        errorMessage = resumeMessage
        configureContainer(in: window)
        configureFields()
        render()
        updateWindowCloseAvailability()
        if let resumeMigrationHandoverPhase, resumeMigrationHandoverPhase != .importing,
           !controller.previewMode && !controller.pendingMigrationHandoverIsHistoryOnly {
            resumeTakeover(thenVerify: shouldAutoVerify)
        } else if shouldAutoVerify {
            DispatchQueue.main.async { [weak self] in self?.runVerification() }
        }
        lifecycleObservation = controller.observeLifecycle { [weak self] _ in self?.updateFooter() }
        // Quitting ends a sign-in attempt and wipes its secret.
        quitObservation = NotificationCenter.default.addObserver(
            forName: NSApplication.willTerminateNotification, object: nil, queue: .main
        ) { [weak self] _ in MainActor.assumeIsolated { self?.fleetApplicationWillTerminate() } }
    }

    /// Reads where a reopened handover stands and goes on from there.
    func resumeTakeover(thenVerify shouldAutoVerify: Bool) {
        setBusy(true, operation: .takingOver)
        controller.reconcileSourceTakeover { [weak self] result in
            guard let self else { return }
            if case let .failure(error) = result,
               case HubActionError.lifecycleRefused(.busy(.reconcile)) = error {
                // Launch-time reconciliation is short and runs by itself: this waits for it
                // instead of reporting a failure.
                self.controller.lifecycle.whenIdle { [weak self] in
                    DispatchQueue.main.async { self?.resumeTakeover(thenVerify: shouldAutoVerify) }
                }
                return
            }
            self.setBusy(false)
            if case let .failure(error) = result { self.errorMessage = error.localizedDescription }
            if (self.importedAwaitingTakeover || self.takeoverDeclined) && self.controller.sourceTakeoverStatus.hasLogin {
                do {
                    if self.takeoverDeclined && self.controller.sourceTakeoverStatus == .otherLogin {
                        try self.controller.completeImportedHistorySignIn()
                        self.state.path = .newInstallation
                    } else { try self.controller.advanceTakeoverPhase(to: .awaitingVerification) }
                    self.takeoverDeclined = false
                    self.closeMigrationSession()
                    self.importedAwaitingTakeover = false
                    self.state.route = .verify
                    self.render()
                    self.runVerification()
                } catch { self.showInlineError(error.localizedDescription) }
            } else {
                self.render()
                if shouldAutoVerify { self.runVerification() }
            }
        }
    }

    static func previewState(route: String?) -> HubOnboardingState? {
        switch route {
        case "welcome": return HubOnboardingState(route: .welcome)
        case "choose": return HubOnboardingState(route: .choose)
        case "choose-migration": return HubOnboardingState(route: .choose, path: .migration)
        case "provider": return HubOnboardingState(route: .provider)
        case "fleet": return HubOnboardingState(route: .fleet, provider: .fleet)
        case "legacy": return HubOnboardingState(route: .legacy, provider: .legacy)
        case "migration", "migration-error": return HubOnboardingState(route: .migration, path: .migration)
        case "migration-connected": return HubOnboardingState(route: .migration, path: .migration)
        case "importing": return HubOnboardingState(route: .migration, path: .migration)
        case "verify", "verify-loading": return HubOnboardingState(route: .verify)
        case "finish": return HubOnboardingState(route: .finish)
        case "finish-migration": return HubOnboardingState(route: .finish, path: .migration)
        default: return nil
        }
    }

    static func initialState(route: HubOnboardingRoute) -> HubOnboardingState {
        switch route {
        case .migration:
            return HubOnboardingState(route: .migration, path: .migration, provider: .legacy)
        case .legacy:
            return HubOnboardingState(route: .legacy, path: .newInstallation, provider: .legacy)
        case .fleet:
            return HubOnboardingState(route: .fleet, path: .newInstallation, provider: .fleet)
        default:
            return HubOnboardingState(route: route)
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    var currentRoute: HubOnboardingRoute { state.route }
    var operationPreventsQuit: Bool { interactionBlocked }
    var canCancel: Bool {
        (dismissalPolicy == .accountManagement || serviceConfirmedRunning) && !closeBlocked
    }
    var signInIsIdle: Bool { signInIdle }
    var serviceIsConfirmedRunning: Bool { serviceConfirmedRunning }

    func windowDidBecomeKey(_ notification: Notification) {
        // The owner came back to the window: the collection window may have opened or closed.
        refreshCollectionWindowState()
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        guard canCancel else {
            HubUIPresentation.playRefusalSound()
            return false
        }
        return true
    }

    /// The app is quitting: a Fleet sign-in attempt ends and its secret is wiped. (A secret
    /// buffer released with this window wipes itself as well.)
    func fleetApplicationWillTerminate() {
        endFleetSignIn()
    }

    /// A wizard that goes away takes its termination observer with it; recreated wizards must not pile up blocks.
    func removeQuitObservation() {
        if let quitObservation { NotificationCenter.default.removeObserver(quitObservation) }
        quitObservation = nil
    }

    var hasQuitObservationForTests: Bool { quitObservation != nil }

    deinit {
        if let quitObservation { NotificationCenter.default.removeObserver(quitObservation) }
    }

    func windowWillClose(_ notification: Notification) {
        removeQuitObservation()
        sourceEncryptionKey.stringValue = ""
        endFleetSignIn()
        fleetStateReading &+= 1
        resetMigrationProgress()
        closeMigrationSession()
        discardDiscoveryRetry()
        guard !didNotifyDismiss else { return }
        didNotifyDismiss = true
        onDismiss()
    }

    /// The prepared session and any preparation still running belong to the controller:
    /// a window going away cancels its interest and the controller closes what remains.
    func closeMigrationSession() {
        sourceEncryptionKey.stringValue = ""
        migrationSSHPassword.stringValue = ""
        sourceRunState = nil
        sourceStopCheckError = nil
        migrationPreparation?.cancel()
        migrationPreparation = nil
        if let session = migrationSession { controller.closeMigrationSession(session) }
        migrationSession = nil
    }

    static func routeChangeAllowed(busy: Bool,
                                   authenticationActive: Bool,
                                   migrationHandoverPending: Bool) -> Bool {
        !busy && !authenticationActive && !migrationHandoverPending
    }

    func navigate(to route: HubOnboardingRoute) {
        guard Self.routeChangeAllowed(
            busy: busy,
            authenticationActive: authWindow != nil,
            migrationHandoverPending: controller.hasPendingMigrationHandover
        ) else {
            authWindow?.window?.makeKeyAndOrderFront(nil)
            return
        }
        state = HubFleetOnboarding.offered(Self.initialState(route: route))
        historyOpensDirectly = false
        errorMessage = nil
        errorFromWindowCheck = false
        signInIdle = false
        compatibility = nil
        migrationVersionAcknowledgement.state = .off
        closeMigrationSession()
        connectedMigrationIdentity = nil
        checks = []
        verificationFinished = false
        handoverAcknowledged = false
        importedAwaitingTakeover = false
        takeoverFailure = nil
        endFleetSignIn()
        fleetStep = .prerequisites
        fleetResumeAfterConsent = .signIn
        fleetNotice = nil
        fleetStateUnknown = nil
        fleetPreparationFailed = nil
        fleetConsentShown = nil
        fleetConsentAnswer = nil
        fleetPublicKey = nil
        sourceEncryptionKey.stringValue = ""
        render()
    }

    func configureContainer(in window: NSWindow) {
        let header = NSView()
        header.identifier = NSUserInterfaceItemIdentifier("onboarding.header")

        let footer = HubOnboardingChromeView()
        footer.identifier = NSUserInterfaceItemIdentifier("onboarding.footer")
        let footerLine = NSBox()
        footerLine.boxType = .separator
        footerLine.translatesAutoresizingMaskIntoConstraints = false
        footer.addSubview(footerLine)

        NSLayoutConstraint.activate([
            footerLine.leadingAnchor.constraint(equalTo: footer.leadingAnchor),
            footerLine.trailingAnchor.constraint(equalTo: footer.trailingAnchor),
            footerLine.topAnchor.constraint(equalTo: footer.topAnchor),
        ])

        onboardingContainer = HubOnboardingContainerView(
            headerView: header,
            headerHeight: 0,
            footerView: footer
        )
        window.contentView = onboardingContainer
    }

    func configureFields() {
        configureFormPopup(fleetRegion, identifier: "onboarding.fleet-region")
        configureFormPopup(migrationAuthentication, identifier: "onboarding.migration-authentication")
        fleetRegion.addItems(withTitles: [
            HubL10n.text("hub.OnboardingWindowController.437.1892", fallback: "Europe, Middle East and Africa"),
            HubL10n.text("hub.OnboardingWindowController.438.1893", fallback: "North America and Asia Pacific"),
            HubL10n.text("hub.OnboardingWindowController.china_region", fallback: "China")
        ])
        migrationAuthentication.addItems(withTitles: [HubL10n.text("hub.OnboardingWindowController.441.1895", fallback: "SSH key"),
                                                 HubL10n.text("hub.OnboardingWindowController.password_label", fallback: "Password")])
        migrationAuthentication.target = self
        migrationAuthentication.action = #selector(migrationAuthenticationChanged)
        migrationUseSudo.state = .off
        migrationUseSudo.title = ""
        migrationUseSudo.setAccessibilityLabel("This user needs sudo to read the source database")
        migrationUseSudo.controlSize = .regular
        migrationUseLocalHistory.target = self
        migrationUseLocalHistory.action = #selector(localHistorySelectionChanged)
        migrationUseLocalHistory.identifier = NSUserInterfaceItemIdentifier("onboarding.local-history")
        migrationVersionAcknowledgement.title = ""
        migrationVersionAcknowledgement.setAccessibilityLabel(localHistoryAcknowledgement)
        migrationVersionAcknowledgement.controlSize = .regular
        migrationVersionAcknowledgement.target = self
        migrationVersionAcknowledgement.action = #selector(migrationVersionAcknowledgementChanged)
        migrationServer.delegate = self
        sourceEncryptionKey.delegate = self
        sourceEncryptionKey.identifier = NSUserInterfaceItemIdentifier("onboarding.source-encryption-key")
        sourceEncryptionKey.placeholderString = HubL10n.text("hub.sourceTakeover.keyPlaceholder", fallback: "Paste the encryption key")
        sourceEncryptionKey.setAccessibilityLabel(HubL10n.text("hub.sourceTakeover.keyLabel", fallback: "Encryption key"))
        migrationUser.delegate = self
        migrationPort.delegate = self
        migrationSSHPassword.delegate = self
        migrationServer.identifier = NSUserInterfaceItemIdentifier("onboarding.source-server")
        migrationUser.identifier = NSUserInterfaceItemIdentifier("onboarding.source-user")
        migrationPort.identifier = NSUserInterfaceItemIdentifier("onboarding.source-port")
        migrationSSHPassword.identifier = NSUserInterfaceItemIdentifier("onboarding.source-password")
        for field in [fleetClientID, fleetClientSecret, fleetRedirectURI, fleetDomain] {
            field.delegate = self
        }
        fleetClientID.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.client-id")
        fleetClientSecret.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.client-secret")
        fleetRedirectURI.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.redirect-uri")
        fleetDomain.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.domain")
        fleetClientSecret.placeholderString = HubL10n.text("hub.fleetSetup.secretPlaceholder", fallback: "Client secret")
        fleetClientSecret.setAccessibilityLabel(HubL10n.text("hub.fleetSetup.secretLabel", fallback: "Client secret"))
        fleetRedirectURI.placeholderString = "https://example.com/tesla/callback"
        fleetDomain.placeholderString = "example.com"
        for (index, box) in fleetChecklist.enumerated() {
            box.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.prerequisite.\(index)")
            box.target = self
            box.action = #selector(fleetChecklistChanged)
            box.controlSize = .regular
        }
        fleetConsent.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.consent-accept")
        fleetConsent.target = self
        fleetConsent.action = #selector(fleetChecklistChanged)
        fleetConsent.controlSize = .regular
        fleetConsent.setAccessibilityLabel(Self.fleetConsentText)
        for field in [fleetClientID, fleetClientSecret, fleetRedirectURI, fleetDomain,
                      migrationServer, migrationUser, migrationPort,
                      migrationIdentityFile, migrationSSHPassword, sourceEncryptionKey,
                      migrationSource, migrationCarID, migrationPasswordFile] {
            field.controlSize = .regular
            field.font = HubTypography.body
            field.heightAnchor.constraint(equalToConstant: HubMetrics.compactControlHeight).isActive = true
        }
        migrationSource.placeholderString = historyFirstRun
            ? HubL10n.text("hub.historySetup.sourcePlaceholder", fallback: "PostgreSQL URL without a password")
            : HubL10n.text("hub.OnboardingWindowController.475.1901", fallback: "Password-free local PostgreSQL URL")
        migrationCarID.placeholderString = HubL10n.text("hub.ImportSheetController.65.1695", fallback: "Car ID")
        migrationPasswordFile.placeholderString = HubL10n.text("hub.OnboardingWindowController.477.1903", fallback: "Owner-only PostgreSQL password file")
        migrationSource.delegate = self
        migrationCarID.delegate = self
        migrationPasswordFile.delegate = self
        fleetClientID.placeholderString = HubL10n.text("hub.OnboardingWindowController.482.1905", fallback: "Tesla application client ID")
        migrationServer.placeholderString = "server.local"
        migrationIdentityFile.placeholderString = HubL10n.text("hub.OnboardingWindowController.486.1909", fallback: "Optional — uses SSH agent or default keys")
        migrationSSHPassword.placeholderString = HubL10n.text("hub.OnboardingWindowController.487.1910", fallback: "SSH password")
    }

    func configureFormPopup(_ popup: NSPopUpButton, identifier: String) {
        popup.identifier = NSUserInterfaceItemIdentifier(identifier)
        // The stock bezel is shorter than its constrained frame. These remain
        // native pop-up controls; HubFormPopUpButton only paints the same
        // full-height form surface used by the adjacent text fields.
        popup.heightAnchor.constraint(equalToConstant: HubMetrics.compactControlHeight).isActive = true
    }

    func render() {
        guard let window else { return }
        state = HubFleetOnboarding.offered(state)
        let previousStep = renderedStep
        renderedStep = state.step
        diagnosticView = nil
        let operation = focusedOperation
        if previousStep == nil || !window.isVisible {
            window.setContentSize(currentSheetSize)
        }
        let previousField: NSView? = {
            if let editor = window.firstResponder as? NSTextView,
               let delegate = editor.delegate as? NSView { return delegate }
            return window.firstResponder as? NSView
        }()
        window.initialFirstResponder = nil
        window.makeFirstResponder(nil)
        migrationKeyViews = []
        pageKeyViews = []

        let content: NSView
        if let operation {
            content = operationBody(operation)
        } else {
            let pageHeader = onboardingPageHeader()
            let body = pageBody()
            let page = NSStackView(views: [pageHeader, body])
            page.identifier = NSUserInterfaceItemIdentifier(
                state.route == .welcome ? "onboarding.welcome.body" : "onboarding.body"
            )
            page.orientation = .vertical
            page.alignment = .leading
            page.spacing = 24
            NSLayoutConstraint.activate([
                pageHeader.widthAnchor.constraint(equalTo: page.widthAnchor),
                body.widthAnchor.constraint(equalTo: page.widthAnchor)
            ])
            content = page
        }
        content.translatesAutoresizingMaskIntoConstraints = false

        let footerContent = footerView()
        onboardingContainer.replaceBody(content)
        onboardingContainer.replaceFooterContent(footerContent)
        updateFooter()
        window.recalculateKeyViewLoop()
        configureKeyViewLoop(previousField: previousField)
        onboardingContainer.alphaValue = 1
        if let diagnosticView {
            onboardingContainer.reveal(diagnosticView)
        }
        if let previousStep {
            HubMotion.transition(onboardingContainer.bodyDocumentView,
                                 forward: previousStep == state.step ? nil : state.step > previousStep)
        }
        let entering = state.route == .legacy && lastRenderedRoute != .legacy
        let leaving = state.route != .legacy && lastRenderedRoute == .legacy
        let enteringFleet = state.route == .fleet && lastRenderedRoute != .fleet
        lastRenderedRoute = state.route
        // The client secret belongs to the step it was typed on: a step that ends clears it.
        let fleetPage: HubFleetStep? = state.route == .fleet ? fleetStep : nil
        if fleetPage != lastRenderedFleetStep {
            fleetClientSecret.stringValue = ""
            if fleetPage != .consent {
                // The next visit of the consent page asks the service for its figures again.
                fleetConsent.state = .off
                fleetConsentShown = nil
                fleetConsentAnswer = nil
            }
        }
        lastRenderedFleetStep = fleetPage
        if enteringFleet {
            DispatchQueue.main.async { [weak self] in self?.refreshFleetSetupState() }
        }
        if leaving {
            // An answer still outstanding belongs to the visit that just ended.
            windowObservation &+= 1
            windowObservationPending = false
        }
        if entering { refreshCollectionWindowState() }
    }

    var currentSheetSize: NSSize { HubMetrics.windowSize }

    var focusedOperation: HubOnboardingOperation? {
        if busyOperation == .importing { return .importing }
        if state.path == .newInstallation, busyOperation == .setup { return .setup }
        return nil
    }

    func operationBody(_ operation: HubOnboardingOperation) -> NSView {
        switch operation {
        case .importing:
            return migrationProgressBody()
        case .setup:
            spinner.style = .spinning
            spinner.controlSize = .regular
            spinner.startAnimation(nil)
            let title = NSTextField(labelWithString: HubL10n.text("hub.OnboardingWindowController.558.1914", fallback: "Setting up Hub…"))
            title.font = HubTypography.heading
            title.textColor = HubPalette.foreground
            let subtitle = NSTextField(labelWithString: HubL10n.text("hub.OnboardingWindowController.573.1916", fallback: "Saving your connection and preparing Hub."))
            subtitle.font = HubTypography.body
            subtitle.textColor = HubPalette.mutedForeground
            let stack = NSStackView(views: [title, subtitle, spinner])
            stack.orientation = .vertical
            stack.alignment = .leading
            stack.spacing = 0
            stack.setCustomSpacing(4, after: title)
            stack.setCustomSpacing(14, after: subtitle)
            return stack
        }
    }

    var pageTitle: String {
        switch state.route {
        case .welcome: return HubL10n.text("hub.OnboardingWindowController.588.1917", fallback: "Welcome to Tesatlas Hub")
        case .choose: return HubL10n.text("hub.OnboardingWindowController.589.1918", fallback: "How would you like to start?")
        case .provider: return HubL10n.text("hub.OnboardingWindowController.590.1919", fallback: "Choose how Hub connects")
        case .fleet: return fleetPageTitle
        case .legacy: return HubL10n.text("hub.OnboardingWindowController.592.1921", fallback: "Sign in with Tesla")
        case .migration:
            return historyFirstRun && migrationUseLocalHistory.state == .on
                ? HubL10n.text("hub.historySetup.heading", fallback: "Connect history")
                : HubL10n.text("hub.OnboardingWindowController.593.1922", fallback: "Import History…")
        case .verify: return HubL10n.text("hub.OnboardingWindowController.594.1923", fallback: "Checking your Hub")
        case .finish: return state.path == .migration ? HubL10n.text("hub.OnboardingWindowController.595.1924", fallback: "Migration complete") : HubL10n.text("hub.OnboardingWindowController.595.1925", fallback: "Tesatlas Hub is ready")
        }
    }

    var pageSubtitle: String {
        switch state.route {
        case .welcome:
            return HubL10n.text("hub.OnboardingWindowController.602.1926", fallback: "Your own vehicle telemetry collector, running privately on this Mac.")
        case .choose:
            return HubL10n.text("hub.OnboardingWindowController.604.1927", fallback: "Set up a fresh Hub or bring your history over from the source application.")
        case .provider:
            return HubL10n.text("hub.OnboardingWindowController.606.1928", fallback: "Sign in with your Tesla owner account to start.")
        case .fleet:
            return fleetPageSubtitle
        case .legacy:
            return HubL10n.text("hub.signIn.pageSubtitle", fallback: "Sign in with Tesla while a collection window is open.")
        case .migration:
            return historyFirstRun && migrationUseLocalHistory.state == .on
                ? HubL10n.text("hub.historySetup.subtitle", fallback: "Keep your source recorder running. Connect to its PostgreSQL database with a read-only account.")
                : HubL10n.text("hub.OnboardingWindowController.612.1931", fallback: "Connect to your source application server to import its vehicle history.")
        case .verify:
            return HubL10n.text("hub.OnboardingWindowController.614.1932", fallback: "Making sure everything is wired up correctly.")
        case .finish:
            return state.path == .migration
                ? HubL10n.text("hub.OnboardingWindowController.617.1933", fallback: "Your vehicle history has been imported into Hub.")
                : HubL10n.text("hub.OnboardingWindowController.618.1934", fallback: "Hub is set up and ready to start collecting vehicle data.")
        }
    }

    var pageSymbol: String {
        switch state.route {
        case .welcome: return "checkmark.shield"
        case .choose: return "arrow.triangle.branch"
        case .provider, .fleet: return "antenna.radiowaves.left.and.right"
        case .legacy: return "key"
        case .migration: return "square.and.arrow.down"
        case .verify: return "stethoscope"
        case .finish: return "checkmark.circle"
        }
    }

    func onboardingPageHeader() -> NSView {
        let tile = HubIconTileView(symbol: pageSymbol, accessibilityDescription: pageTitle,
                                   size: 48, symbolSize: 24, weight: .medium,
                                   fill: .elevated,
                                   tint: [.welcome, .finish].contains(state.route)
                                       ? HubPalette.success : .labelColor,
                                   radius: 12)
        let title = NSTextField(labelWithString: pageTitle)
        title.font = HubTypography.heading
        title.textColor = HubPalette.foreground
        title.alignment = .natural
        let subtitle = NSTextField(wrappingLabelWithString: pageSubtitle)
        subtitle.font = .systemFont(ofSize: 14)
        subtitle.textColor = HubPalette.mutedForeground
        subtitle.alignment = .natural
        subtitle.maximumNumberOfLines = 2
        let copy = NSStackView(views: [title, subtitle])
        copy.orientation = .vertical
        copy.alignment = .leading
        copy.spacing = 2
        if [.welcome, .choose, .provider, .legacy, .finish].contains(state.route) {
            title.alignment = .center
            subtitle.alignment = .center
            copy.alignment = .centerX
            let column = NSStackView(views: [tile, copy])
            column.orientation = .vertical
            column.alignment = .centerX
            column.spacing = 12
            copy.widthAnchor.constraint(equalTo: column.widthAnchor).isActive = true
            return column
        }
        let row = NSStackView(views: [tile, copy])
        row.spacing = 16
        row.alignment = .centerY
        return row
    }

    func pageBody() -> NSView {
        switch state.route {
        case .welcome: return welcomeBody()
        case .choose: return chooseBody()
        case .provider: return providerBody()
        case .fleet: return fleetBody()
        case .legacy: return legacyBody()
        case .migration: return migrationBody()
        case .verify: return verifyBody()
        case .finish: return finishBody()
        }
    }

    func welcomeBody() -> NSView {
        let card = HubCardView()
        let rows = [
            onboardingFeatureRow(symbol: "car.side", title: HubL10n.text("hub.OnboardingWindowController.687.1943", fallback: "Connect your Tesla"),
                                 subtitle: HubL10n.text("hub.OnboardingWindowController.688.1944", fallback: "Collect vehicle data in the background.")),
            onboardingFeatureRow(symbol: "cylinder", title: HubL10n.text("hub.OnboardingWindowController.689.1946", fallback: "Keep your history here"),
                                 subtitle: HubL10n.text("hub.OnboardingWindowController.690.1947", fallback: "Store data locally on this Mac.")),
            onboardingFeatureRow(symbol: "square.and.arrow.down", title: HubL10n.text("hub.OnboardingWindowController.691.1949", fallback: "Bring your existing history"),
                                 subtitle: HubL10n.text("hub.OnboardingWindowController.692.1950", fallback: "Import from the source application when you are ready."))
        ]
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.spacing = 0
        for (index, row) in rows.enumerated() {
            if index > 0 { stack.addArrangedSubview(separator()) }
            stack.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        stack.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: card.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: card.trailingAnchor),
            stack.topAnchor.constraint(equalTo: card.topAnchor),
            stack.bottomAnchor.constraint(equalTo: card.bottomAnchor)
        ])
        return card
    }

    func onboardingFeatureRow(symbol: String, title: String, subtitle: String) -> NSView {
        let tile = HubIconTileView(symbol: symbol, accessibilityDescription: title)
        tile.imageView.identifier = NSUserInterfaceItemIdentifier("onboarding.welcome.feature-icon")
        let label = NSTextField(labelWithString: title)
        label.font = .systemFont(ofSize: 14, weight: .medium)
        label.textColor = HubPalette.foreground
        let detail = NSTextField(labelWithString: subtitle)
        detail.font = .systemFont(ofSize: 12)
        detail.textColor = .secondaryLabelColor
        let copy = NSStackView(views: [label, detail])
        copy.orientation = .vertical
        copy.alignment = .leading
        copy.spacing = 1
        let row = NSStackView(views: [tile, copy, spacer()])
        row.edgeInsets = NSEdgeInsets(top: 10, left: HubMetrics.rowHorizontalInset,
                                     bottom: 10, right: HubMetrics.rowHorizontalInset)
        row.spacing = 12
        row.alignment = .centerY
        row.heightAnchor.constraint(equalToConstant: HubMetrics.rowHeight).isActive = true
        return row
    }

    func chooseBody() -> NSView {
        let fresh = choiceButton(title: HubL10n.text("hub.OnboardingWindowController.736.1952", fallback: "New installation"),
                                 subtitle: HubL10n.text("hub.OnboardingWindowController.737.1953", fallback: "Start with a fresh database."),
                                 selected: state.path == .newInstallation,
                                 action: #selector(selectNewInstallation))
        let migration = choiceButton(title: HubL10n.text("hub.OnboardingWindowController.593.1922", fallback: "Import History…"),
                                     subtitle: HubL10n.text("hub.OnboardingWindowController.741.1955", fallback: "Bring your existing vehicle history."),
                                     selected: state.path == .migration,
                                     action: #selector(selectMigration))
        return verticalChoices([fresh, migration])
    }

    func providerBody() -> NSView {
        // The owner sign-in is offered first and is the default; Fleet stays one click away.
        let legacy = choiceButton(title: HubL10n.text("hub.OnboardingWindowController.752.1958", fallback: "Owner sign-in"),
                                  subtitle: HubL10n.text("hub.OnboardingWindowController.753.1959", fallback: "Sign in with Tesla. Hub keeps its own login."),
                                  selected: state.provider == .legacy,
                                  action: #selector(selectLegacy))
        guard HubFleetOnboarding.isOffered else { return verticalChoices([legacy]) }
        let fleet = choiceButton(title: HubL10n.text("hub.fleetSetup.cardTitle", fallback: "Fleet API"),
                                 subtitle: HubL10n.text("hub.fleetSetup.cardDetail", fallback: "Polling through Tesla's Fleet API. Needs your own Tesla developer application and a domain."),
                                 selected: state.provider == .fleet,
                                 action: #selector(selectFleet))
        return verticalChoices([legacy, fleet])
    }

    func legacyBody() -> NSView {
        // One sign-in action: the footer's primary. Sign-in is the code exchange only: no
        // token field exists.
        let privacy = featureRow(HubL10n.text("hub.signIn.privacy", fallback: "Your Tesla password goes only to Tesla. Hub keeps its own login, encrypted on this Mac."), "lock.fill")
        var views: [NSView] = []
        if signInIdle {
            views.append(signInIdleNotice())
        } else if controller.canRetryOwnerDiscovery {
            // A failed car discovery is resumed with the held sign-in, without a new Tesla page.
            let retry = HubActionButton(title: HubL10n.text("hub.signIn.discovery.retry", fallback: "Retry finding cars"),
                                        target: self, action: #selector(retryOwnerDiscovery))
            retry.identifier = NSUserInterfaceItemIdentifier("onboarding.legacy.retryDiscovery")
            configureFlatButton(retry, symbol: "arrow.clockwise")
            let buttons = NSStackView(views: [retry])
            buttons.spacing = 12
            buttons.alignment = .centerY
            views.append(buttons)
        }
        views.append(privacy)
        if serviceConfirmedRunning && !signInIdle {
            views.append(featureRow(closeKeepsRunningText, "info.circle", color: HubPalette.mutedForeground))
        }
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        if signInIdle {
            views[0].widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        privacy.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        if let last = views.last, last !== privacy {
            last.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return withError(stack)
    }

    /// No open window, nothing wrong: the service runs and waits for one.
    func signInIdleNotice() -> NSView {
        noticeView(symbol: "checkmark.circle.fill", tone: .success,
                   title: HubL10n.text("hub.signIn.idle.title", fallback: "Hub is set up and running on this Mac"),
                   message: HubL10n.text("hub.signIn.idle.detail", fallback: "Tesla sign-in opens only during a collection window. Closing this window leaves Hub running."),
                   identifier: "onboarding.signin.idle")
    }

    func sourceImportIntroduction() -> NSView {
        let intro = NSTextField(wrappingLabelWithString: HubL10n.text("hub.import.intro", fallback: "Import history from the PostgreSQL database of the vehicle-data software you used before (the source database). Hub checks the database first and tells you whether this release can import it. Importing only reads the source database; it never changes it."))
        let explanation = NSTextField(wrappingLabelWithString: HubL10n.text("hub.import.ackExplain", fallback: "A schema check cannot show which release of the source application wrote this database: more than one release shares this schema."))
        explanation.textColor = .secondaryLabelColor
        let stack = NSStackView(views: [intro, explanation])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 8
        for view in stack.arrangedSubviews {
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return stack
    }

    func sourceStatusRow(_ report: HubSourceCheckResult) -> NSView {
        let row = featureRow(sourceRecognitionTitle(report),
            report.mayImport ? "checkmark.circle.fill" : "exclamationmark.triangle.fill",
            color: report.mayImport ? .systemGreen : .systemOrange)
        row.identifier = NSUserInterfaceItemIdentifier(report.recognitionKey ?? "hub.import.guidance")
        return row
    }

    #if DEBUG
    func configureLocalHistoryForTests(source: String, carID: String, passwordFile: String) {
        migrationUseLocalHistory.state = .on
        localHistorySelectionChanged()
        migrationSource.stringValue = source
        migrationCarID.stringValue = carID
        migrationPasswordFile.stringValue = passwordFile
        migrationVersionAcknowledgement.state = .on
        compatibility = nil
        render()
    }
    func showSourceConnectionFormForTests() { migrationUseLocalHistory.state = .off; render() }
    func checkLocalHistoryForTests() { checkLocalHistory() }
    func importLocalHistoryForTests() { importLocalHistory() }
    var localHistoryReportForTests: HubSourceCheckResult? { compatibility }
    func connectToSourceForTests(server: String, user: String = "user") {
        migrationServer.stringValue = server
        migrationUser.stringValue = user
        checkMigrationCompatibility()
    }
    func acknowledgeSourceReleaseForTests() {
        migrationVersionAcknowledgement.state = .on
        migrationVersionAcknowledgementChanged()
    }
    func enterSourceKeyForTests(_ key: String) {
        sourceEncryptionKey.stringValue = key
        updateFooter()
    }
    var sourceKeyFieldValueForTests: String { sourceEncryptionKey.stringValue }
    var sourceRunStateForTests: SourceRunState? { sourceRunState }
    var takeoverFailureCodeForTests: String? { takeoverFailure?.code }
    var awaitingTakeoverForTests: Bool { importedAwaitingTakeover }
    var hasMigrationSessionForTests: Bool { migrationSession != nil }
    var isBusyForTests: Bool { busy }
    var continueTitleForTests: String { continueButton.title }
    var continueEnabledForTests: Bool { continueButton.isEnabled }
    var backHiddenForTests: Bool { backButton.isHidden }
    func continueForTests() { continuePressed() }
    /// The field that has focus, resolving the shared field editor to the field it edits.
    var focusedFieldForTests: NSView? {
        if let editor = window?.firstResponder as? NSTextView, let owner = editor.delegate as? NSView { return owner }
        return window?.firstResponder as? NSView
    }
    func checkSourceAgainForTests() { checkSourceStoppedPressed() }
    func declineTakeoverForTests() { declineTakeover() }
    func abandonSourceForTests() { closeMigrationSession() }
    var takeoverDeclinedForTests: Bool { takeoverDeclined }

    #endif

    var localHistoryAcknowledgement: String {
        historyFirstRun
            ? HubL10n.text("hub.historySetup.acknowledgeSchema", fallback: "I agree to check the source schema before importing its history.")
            : HubL10n.text("hub.import.ackRelease", fallback: "I confirm that the source application is at release 4.6.0 or later and will not be updated during the import.")
    }

    var isPreviewConnectedMigration: Bool {
        controller.previewMode && previewRoute == "migration-connected"
    }

    var migrationProgressCaptionText: String {
        if migrationProgressPhase == "finalizing" || migrationProgressPhase == "complete" {
            return HubL10n.text("hub.OnboardingWindowController.migration_preparing_history",
                                fallback: "Preparing imported history…")
        }
        return HubL10n.text("hub.OnboardingWindowController.1016.2012",
                            fallback: "Copying your vehicle history into Hub.")
    }

    func verifyBody() -> NSView {
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 0
        if let configuredCarsNote {
            let note = featureRow(configuredCarsNote, "car.side")
            note.identifier = NSUserInterfaceItemIdentifier("onboarding.verify.carsConfigured")
            stack.addArrangedSubview(note)
            stack.setCustomSpacing(12, after: note)
        }
        if busy && checks.isEmpty {
            let row = NSStackView(views: [spinner, NSTextField(labelWithString: HubL10n.text("hub.DiagnosticsWindowController.210.227", fallback: "Running checks…"))])
            row.spacing = 10
            row.alignment = .centerY
            stack.addArrangedSubview(row)
        } else {
            let card = HubCardView()
            let rows = NSStackView()
            rows.orientation = .vertical
            rows.alignment = .leading
            rows.spacing = 0
            rows.translatesAutoresizingMaskIntoConstraints = false
            card.addSubview(rows)
            for (index, check) in checks.enumerated() {
                if index > 0 {
                    let line = HubOnboardingHairlineView()
                    line.heightAnchor.constraint(equalToConstant: 1).isActive = true
                    rows.addArrangedSubview(line)
                    line.widthAnchor.constraint(equalTo: rows.widthAnchor).isActive = true
                }
                rows.addArrangedSubview(verificationRow(check))
            }
            NSLayoutConstraint.activate([
                card.heightAnchor.constraint(equalToConstant: 318),
                rows.leadingAnchor.constraint(equalTo: card.leadingAnchor),
                rows.trailingAnchor.constraint(equalTo: card.trailingAnchor),
                rows.topAnchor.constraint(equalTo: card.topAnchor),
                rows.bottomAnchor.constraint(equalTo: card.bottomAnchor)
            ])
            stack.addArrangedSubview(card)
            card.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return withError(stack)
    }

    func verificationRow(_ check: HubOnboardingCheck) -> NSView {
        let icon = NSImageView(image: symbolImage(
            check.passed ? "checkmark.circle" : "xmark.circle",
            description: check.passed ? HubL10n.text("hub.OnboardingWindowController.1165.2025", fallback: "Passed") : HubL10n.text("hub.OnboardingWindowController.1165.2026", fallback: "Failed")
        ))
        icon.image = icon.image?.withSymbolConfiguration(
            NSImage.SymbolConfiguration(pointSize: 16, weight: .medium)
        )
        icon.contentTintColor = check.passed ? HubPalette.success : HubPalette.danger
        icon.widthAnchor.constraint(equalToConstant: 16).isActive = true
        icon.heightAnchor.constraint(equalToConstant: 16).isActive = true
        let title = NSTextField(labelWithString: check.title)
        title.font = HubTypography.emphasis
        let detail = NSTextField(labelWithString: check.detail)
        detail.font = HubTypography.body
        detail.textColor = HubPalette.mutedForeground
        let copy = NSStackView(views: [title, detail])
        copy.orientation = .vertical
        copy.alignment = .leading
        copy.spacing = 1
        let row = NSStackView(views: [icon, copy])
        row.identifier = NSUserInterfaceItemIdentifier("onboarding.verify.row")
        row.spacing = 11
        row.alignment = .centerY
        row.edgeInsets = NSEdgeInsets(top: 7, left: 14, bottom: 7, right: 14)
        row.heightAnchor.constraint(equalToConstant: 52).isActive = true
        return row
    }

    func finishBody() -> NSView {
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        if state.path == .migration {
            if let summary = controller.lastImportSummary {
                let label = NSTextField(wrappingLabelWithString: summary.text())
                label.identifier = NSUserInterfaceItemIdentifier("importSummary")
                label.font = HubTypography.body
                label.maximumNumberOfLines = 0
                stack.addArrangedSubview(label)
                label.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            }
            let tookOver = migrationUseLocalHistory.state != .on
                && (controller.sourceTakeoverStatus.isTakenOver || controller.sourceTakeoverStatus == .unknown)
            if tookOver {
                for (identifier, text) in takeoverFinishCopy {
                    let label = NSTextField(wrappingLabelWithString: text)
                    label.identifier = NSUserInterfaceItemIdentifier(identifier)
                    label.font = HubTypography.body
                    label.maximumNumberOfLines = 0
                    stack.addArrangedSubview(label)
                    label.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
                }
            } else if takeoverDeclined {
                let next = NSTextField(wrappingLabelWithString: HubL10n.text(
                    "hub.sourceTakeover.finishSignInNext",
                    fallback: "After Hub starts, sign in with Tesla on the next page so Hub has its own login."))
                next.font = HubTypography.body
                next.maximumNumberOfLines = 0
                stack.addArrangedSubview(next)
                next.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            }
            let handoverTitle = migrationUseLocalHistory.state == .on
                ? HubL10n.text("hub.OnboardingWindowController.1198.2028", fallback: "I understand collection remains disabled; this Hub serves imported history only")
                : tookOver
                    ? HubL10n.text("hub.sourceTakeover.acknowledgement", fallback: "I will keep the source application stopped")
                    : HubL10n.text("hub.OnboardingWindowController.1199.2029", fallback: "I have disabled Tesla access in the source application to avoid duplicate requests")
            let acknowledgement = NSButton(checkboxWithTitle: "",
                                           target: self,
                                           action: #selector(handoverChanged(_:)))
            acknowledgement.state = handoverAcknowledged ? .on : .off
            acknowledgement.controlSize = .regular
            acknowledgement.setAccessibilityLabel(
                handoverTitle
            )
            let acknowledgementRow = wrappingCheckbox(
                acknowledgement,
                title: handoverTitle
            )
            stack.addArrangedSubview(acknowledgementRow)
            acknowledgementRow.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        let lookup = addressLookupOffer()
        stack.addArrangedSubview(lookup)
        lookup.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        return withError(stack)
    }

    /// The disclosure the address-lookup offer shows: the provider by name, what it is
    /// sent, and that nothing leaves the Mac while the box stays unticked.
    static var addressLookupDisclosure: String {
        HubL10n.format("hub.onboarding.addressLookup.appliedDisclosure",
                       fallback: "Hub can show street addresses for your drives and charges. To find one, it sends the position (latitude and longitude) to %1$@, run by the OpenStreetMap Foundation. After Hub applies Off, no position leaves this Mac for address lookup. You can change this later in Settings.",
                       arguments: [HubController.addressLookupProviderName])
    }

    static var addressLookupChoiceTitle: String {
        HubL10n.format("hub.onboarding.addressLookup.choice",
                       fallback: "Look up addresses with %1$@",
                       arguments: [HubController.addressLookupProviderName])
    }

    /// DEC-246: the one onboarding step that offers address lookup. Off by default.
    func addressLookupOffer() -> NSView {
        if !addressLookupChoiceLoaded {
            addressLookupChoiceLoaded = true
            addressLookupChoice.state = !controller.previewMode && controller.addressLookupEnabled ? .on : .off
        }
        let title = NSTextField(labelWithString: HubL10n.text("hub.onboarding.addressLookup.title",
                                                              fallback: "Address lookup (optional)"))
        title.font = HubTypography.emphasis
        let disclosure = NSTextField(wrappingLabelWithString: Self.addressLookupDisclosure)
        disclosure.identifier = NSUserInterfaceItemIdentifier("onboarding.finish.addressLookupDisclosure")
        disclosure.font = HubTypography.body
        disclosure.textColor = HubPalette.mutedForeground
        disclosure.maximumNumberOfLines = 0
        disclosure.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        addressLookupChoice.identifier = NSUserInterfaceItemIdentifier("onboarding.finish.addressLookup")
        addressLookupChoice.controlSize = .regular
        addressLookupChoice.setAccessibilityLabel(Self.addressLookupChoiceTitle)
        addressLookupChoice.isEnabled = !interactionBlocked
        let choice = wrappingCheckbox(addressLookupChoice, title: Self.addressLookupChoiceTitle)
        let stack = NSStackView(views: [title, disclosure, choice])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 6
        disclosure.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        choice.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        return stack
    }

    var addressLookupChoiceForTests: NSButton { addressLookupChoice }

    var takeoverFinishCopy: [(String, String)] {
        var copy = [("onboarding.takeover.holds", HubL10n.text("hub.sourceTakeover.keepStopped",
            fallback: "Keep the source application stopped. Running both on one login can lock you out."))]
        if let progress = controller.sourceTakeoverStatus.accountText {
            copy.append(("onboarding.takeover.progress", progress))
        } else {
            copy.append(("onboarding.takeover.progress", HubL10n.text("hub.sourceTakeover.confirmOwnership",
                fallback: "Hub could not confirm the login state. Keep the source application stopped and check again.")))
        }
        if controller.sourceTakeoverStatus == .takenOver(progress: "none_sent") {
            copy.append(("onboarding.takeover.backBefore", HubL10n.text("hub.sourceTakeover.untouched",
                fallback: "No refresh has been sent: the source login is untouched. To go back, sign out in Hub before starting the source application.")))
        } else if controller.sourceTakeoverStatus == .takenOver(progress: "completed") {
            copy.append(("onboarding.takeover.backAfter", HubL10n.text("hub.sourceTakeover.returnAfterRefresh",
                fallback: "To go back, sign out in Hub, start the source application and sign in there again.")))
        }
        return copy
    }

    func footerView() -> NSView {
        cancelButton.target = self
        cancelButton.action = #selector(cancelPressed)
        cancelButton.identifier = NSUserInterfaceItemIdentifier("onboarding.cancel")
        configureFlatButton(cancelButton)
        cancelButton.controlSize = .regular
        cancelButton.keyEquivalent = "\u{1b}"
        cancelButton.keyEquivalentModifierMask = []
        backButton.target = self
        backButton.action = #selector(backPressed)
        configureFlatButton(backButton)
        backButton.hubStyle = .neutral
        backButton.image = NSImage(systemSymbolName: "chevron.left", accessibilityDescription: "Back")
        backButton.imagePosition = .imageLeading
        backButton.controlSize = .regular
        backWidthConstraint?.isActive = false
        backWidthConstraint = backButton.widthAnchor.constraint(equalToConstant: HubMetrics.actionMinimumWidth)
        backWidthConstraint?.isActive = true
        continueButton.identifier = NSUserInterfaceItemIdentifier("onboarding.continue")
        continueButton.target = self
        continueButton.action = #selector(continuePressed)
        configurePrimaryButton(continueButton)
        continueButton.controlSize = .regular
        continueWidthConstraint?.isActive = false
        continueWidthConstraint = continueButton.widthAnchor.constraint(equalToConstant: 240)
        continueWidthConstraint?.isActive = true
        continueHeightConstraint?.isActive = false
        continueHeightConstraint = continueButton.heightAnchor.constraint(equalToConstant: HubMetrics.onboardingPrimaryHeight)
        continueHeightConstraint?.isActive = true

        footerSpinner.style = .spinning
        footerSpinner.controlSize = .small
        footerSpinner.isDisplayedWhenStopped = false
        footerSpinner.toolTip = HubL10n.text("hub.OnboardingWindowController.1250.2034", fallback: "Hub setup is working")
        let logs = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.1251.2035", fallback: "View Logs"), target: self, action: #selector(openLogs))
        configureFlatButton(logs)
        logs.controlSize = .regular
        footerLogsButton = logs
        footerStatus.identifier = NSUserInterfaceItemIdentifier("onboarding.footer-status")
        footerStatus.font = HubTypography.body
        footerStatus.textColor = HubPalette.mutedForeground
        footerStatus.lineBreakMode = .byTruncatingTail
        footerStatus.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        let status = NSStackView(views: [footerSpinner, footerStatus])
        status.spacing = 8
        status.alignment = .centerY
        let footer = NSView()
        let leading = NSStackView(views: [backButton, cancelButton])
        leading.spacing = 8
        leading.alignment = .centerY
        for view in [leading, continueButton, logs, status] {
            view.translatesAutoresizingMaskIntoConstraints = false
            footer.addSubview(view)
            view.centerYAnchor.constraint(equalTo: footer.centerYAnchor).isActive = true
        }
        NSLayoutConstraint.activate([
            footer.heightAnchor.constraint(equalToConstant: HubMetrics.compactControlHeight),
            leading.leadingAnchor.constraint(equalTo: footer.leadingAnchor),
            continueButton.centerXAnchor.constraint(equalTo: footer.centerXAnchor),
            logs.trailingAnchor.constraint(equalTo: footer.trailingAnchor),
            leading.trailingAnchor.constraint(lessThanOrEqualTo: continueButton.leadingAnchor, constant: -8),
            logs.leadingAnchor.constraint(greaterThanOrEqualTo: continueButton.trailingAnchor, constant: 8),
            status.trailingAnchor.constraint(equalTo: footer.trailingAnchor),
            status.leadingAnchor.constraint(greaterThanOrEqualTo: continueButton.trailingAnchor, constant: 8)
        ])
        return footer
    }

    /// Another owner holds the lifecycle (diagnostics from Logs, background reconciliation)
    /// while this window is idle: the buttons that would start work wait for it.
    var lifecycleHeldElsewhere: Bool {
        !busy && authWindow == nil && !controller.previewMode && !controller.lifecycleCapabilities.isIdle
    }

    /// The page body already has a progress row for the running operation.
    var pageShowsProgress: Bool {
        switch busyOperation {
        case .runningChecks, .checkingSourceStopped, .takingOver: return true
        case .checkingCompatibility: return migrationSession != nil
        default: return false
        }
    }

    func updateFooter() {
        let formBlocked = interactionBlocked
        let blocked = interactionBlocked || lifecycleHeldElsewhere
        addressLookupChoice.isEnabled = !blocked
        let focused = focusedOperation != nil
        let importing = focusedOperation == .importing
        cancelButton.isHidden = dismissalPolicy != .accountManagement || signInIdle
        cancelButton.isEnabled = !closeBlocked
        backButton.isHidden = state.route == .welcome
            || (historyOpensDirectly && state.route == .migration)
            || state.route == .finish
            || (state.route == .verify && state.path == .newInstallation)
            || importing
            || importedAwaitingTakeover
        backButton.isEnabled = !formBlocked
        footerLogsButton?.isHidden = state.route != .verify || !verificationFinished
        footerLogsButton?.isEnabled = !formBlocked
        continueButton.isHidden = importing
        // The focused operation body owns its status copy. Keep the footer's
        // control label stable so shared chrome does not repeat that status.
        continueButton.title = continueTitle
        continueButton.image = nil
        switch state.route {
        case .fleet:
            continueButton.isEnabled = fleetContinueEnabled && !blocked
        case .migration:
            if migrationUseLocalHistory.state == .on {
                continueButton.isEnabled = localHistoryInputsValid && !blocked
            } else if isPreviewConnectedMigration {
                continueButton.isEnabled = migrationVersionAcknowledgement.state == .on && !blocked
            } else if importedAwaitingTakeover {
                continueButton.isEnabled = !blocked && (migrationSession == nil
                    ? migrationConnectionInputsValid : !sourceEncryptionKey.stringValue.isEmpty)
            } else if migrationSession != nil {
                continueButton.isEnabled = compatibility?.mayImport == true
                    && sourceRunState == .stopped
                    && !sourceEncryptionKey.stringValue.isEmpty && !blocked
            } else {
                continueButton.isEnabled = migrationConnectionInputsValid && !blocked
            }
        case .verify:
            continueButton.isEnabled = verificationFinished && !blocked
        case .finish where state.path == .migration:
            continueButton.isEnabled = handoverAcknowledged && !blocked
                && (migrationUseLocalHistory.state == .on || controller.sourceTakeoverStatus != .unknown)
        default:
            continueButton.isEnabled = !blocked
        }
        if busy {
            spinner.style = .spinning
            spinner.controlSize = .small
            spinner.startAnimation(nil)
            let status = busyMessage ?? HubL10n.text("hub.OnboardingWindowController.1250.2034", fallback: "Hub setup is working")
            footerStatus.toolTip = status
            footerSpinner.toolTip = status
            // While connecting, the button itself carries the text.
            footerStatus.isHidden = focused || pageShowsProgress || busyOperation == .connecting
            footerStatus.stringValue = footerStatus.isHidden ? "" : status
            footerSpinner.isHidden = focused || pageShowsProgress
            if footerSpinner.isHidden {
                footerSpinner.stopAnimation(nil)
            } else {
                footerSpinner.startAnimation(nil)
            }
        } else {
            spinner.stopAnimation(nil)
            footerSpinner.stopAnimation(nil)
            footerStatus.isHidden = true
        }
        migrationConnectButton = state.route == .migration ? continueButton : nil
        migrationConnectButton?.isEnabled = continueButton.isEnabled
        for case let control as NSControl in migrationKeyViews {
            control.isEnabled = !formBlocked
        }
        if let migrationConnectButton {
            migrationConnectButton.title = busyOperation == .connecting
                ? (busyMessage ?? BusyOperation.connecting.message) : continueTitle
            updatePrimaryAppearance(migrationConnectButton)
        }
        updatePrimaryAppearance(continueButton)
        backWidthConstraint?.constant = HubMetrics.actionMinimumWidth
        continueWidthConstraint?.constant = 240
        updateWindowCloseAvailability()
        window?.defaultButtonCell = blocked || continueButton.isHidden || !continueButton.isEnabled
            ? nil
            : continueButton.cell as? NSButtonCell
    }

    var continueTitle: String {
        switch state.route {
        case .welcome: return HubL10n.text("hub.OnboardingWindowController.1354.2041", fallback: "Get Started")
        case .fleet: return fleetContinueTitle
        case .legacy:
            return signInIdle ? HubL10n.text("hub.signIn.done", fallback: "Done")
                : HubL10n.text("hub.MainWindowController.26.1772", fallback: "Connect Tesla")
        case .migration:
            if migrationUseLocalHistory.state == .on {
                if compatibility?.mayImport == true {
                    return HubL10n.text("hub.OnboardingWindowController.1359.2044", fallback: "Import History")
                }
                if historyFirstRun, errorMessage != nil || compatibility?.compatible == false {
                    return HubL10n.text("hub.historySetup.retry", fallback: "Retry")
                }
                return historyFirstRun
                    ? HubL10n.text("hub.historySetup.connect", fallback: "Connect")
                    : HubL10n.text("hub.OnboardingWindowController.1359.2045", fallback: "Check Snapshot")
            }
            if importedAwaitingTakeover {
                return migrationSession == nil
                    ? HubL10n.text("hub.sourceTakeover.reconnectButton", fallback: "Reconnect to Server")
                    : HubL10n.text("hub.sourceTakeover.retry", fallback: "Retry")
            }
            return isPreviewConnectedMigration || migrationSession != nil
                ? HubL10n.text("hub.OnboardingWindowController.1362.2046", fallback: "Import Data") : HubL10n.text("hub.OnboardingWindowController.1362.2047", fallback: "Connect to Server")
        case .verify:
            return verificationFinished && !checks.isEmpty && checks.allSatisfy(\.passed)
                ? HubL10n.text("hub.OnboardingWindowController.168.1852", fallback: "Continue") : HubL10n.text("hub.DiagnosticsWindowController.21.204", fallback: "Run Again")
        case .finish: return HubL10n.text("hub.HubDashboardView.119.1362", fallback: "Start Hub")
        default: return HubL10n.text("hub.OnboardingWindowController.168.1852", fallback: "Continue")
        }
    }

    @objc func selectNewInstallation() {
        state.path = .newInstallation
        render()
    }

    @objc func selectMigration() {
        state.path = .migration
        render()
    }

    @objc func selectFleet() {
        guard HubFleetOnboarding.isOffered else { return }
        state.provider = .fleet
        render()
    }

    @objc func selectLegacy() {
        state.provider = .legacy
        render()
    }

    @objc func backPressed() {
        guard !historyOpensDirectly || state.route != .migration else { return }
        guard !interactionBlocked else {
            authWindow?.window?.makeKeyAndOrderFront(nil)
            return
        }
        // A completed takeover continues through verification or handover; Back must not reopen import.
        if state.route == .verify, controller.hasPendingMigrationHandover { return }
        errorMessage = nil
        errorFromWindowCheck = false
        signInIdle = false
        if state.route == .migration, !importedAwaitingTakeover, !controller.hasPendingMigrationHandover {
            // Leaving a prepared migration closes its session and clears its connection state.
            closeMigrationSession()
            connectedMigrationIdentity = nil
            compatibility = nil
            migrationVersionAcknowledgement.state = .off
        }
        if state.route == .fleet { endFleetSignIn() }
        if state.route == .fleet, fleetPreparationFailed != nil {
            // Back from a failed preparation leaves the route; entering it again prepares again.
            fleetPreparationFailed = nil
            state.back()
            render()
            return
        }
        if state.route == .fleet, let previous = fleetStep.previous {
            fleetStep = previous
            fleetNotice = nil
            render()
            return
        }
        state.back()
        render()
    }

    @objc func cancelPressed() {
        guard let window, windowShouldClose(window) else {
            authWindow?.window?.makeKeyAndOrderFront(nil)
            return
        }
        if !closesWindowOnCancel {
            endFleetSignIn()
            resetMigrationProgress()
            closeMigrationSession()
            discardDiscoveryRetry()
            guard !didNotifyDismiss else { return }
            didNotifyDismiss = true
            onDismiss()
            return
        }
        close()
    }

    override func cancelOperation(_ sender: Any?) {
        cancelPressed()
    }

    @objc func continuePressed() {
        guard !interactionBlocked else {
            authWindow?.window?.makeKeyAndOrderFront(nil)
            return
        }
        switch state.route {
        case .welcome, .choose, .provider:
            if state.route == .choose, state.path == .newInstallation, !discardUnusedHistoryProfile() { return }
            state.advance()
            errorMessage = nil
            render()
        case .fleet:
            fleetContinue()
        case .legacy:
            if signInIdle {
                // Done closes set-up; the service is not touched and keeps running.
                onComplete(.configured)
            } else {
                configureLegacy()
            }
        case .migration:
            if migrationUseLocalHistory.state == .on {
                if compatibility?.mayImport == true {
                    importLocalHistory()
                } else {
                    checkLocalHistory()
                }
            } else if isPreviewConnectedMigration {
                return
            } else if importedAwaitingTakeover {
                retryTakeover()
            } else if migrationSession != nil {
                importMigration()
            } else {
                checkMigrationCompatibility()
            }
        case .verify:
            if verificationFinished && !checks.isEmpty && checks.allSatisfy(\.passed) {
                state.advance()
                render()
            } else {
                runVerification()
            }
        case .finish:
            finishOnboarding()
        }
    }

    func configureLegacy() {
        startLegacySignIn()
    }

    @objc func startLegacySignIn() {
        guard authWindow == nil else {
            authWindow?.window?.makeKeyAndOrderFront(nil)
            return
        }
        // The account context is the controller's, and exists before authentication begins.
        let signIn: HubAccountSignIn
        switch controller.beginLegacySignIn() {
        case let .success(context): signIn = context
        case let .failure(error):
            showInlineError(error.localizedDescription)
            return
        }
        accountSignIn = signIn
        // Sign-in needs an open collection window; check it before the Tesla page opens.
        setBusy(true, operation: .setup)
        signIn.requireOpenWindow { [weak self] windowResult in
            guard let self else { signIn.cancel(); return }
            self.setBusy(false)
            switch windowResult {
            case .success:
                self.openTeslaLogin(signIn)
            case let .failure(error):
                signIn.cancel()
                self.accountSignIn = nil
                HubAppLog.shared.record("authentication.refused", category: "account", level: "WARN",
                                        fields: [
                                            "provider": "legacy",
                                            "error_code": HubAppLog.errorCode(error)
                                        ])
                self.showWindowRefusal(error)
            }
        }
    }

    /// A refused window check, by the service's refusal code (never its line): the ordinary
    /// "no open window" is the idle state; every other refusal, a faulted window included, shows
    /// its own line and is never the healthy notice.
    func showWindowRefusal(_ error: Error) {
        let code = HubController.signInRefusalCode(error)
        if code == "window_closed" {
            errorMessage = nil
            errorFromWindowCheck = false
            applyWindowOutcome(.closed)
        } else {
            if let code, Self.answeringCodes.contains(code) { serviceConfirmedRunning = true }
            if code == "service_not_running" { serviceConfirmedRunning = false }
            signInIdle = false
            showInlineError(error.localizedDescription)
            errorFromWindowCheck = code.map { !Self.quietCodes.contains($0) } ?? false
            updateWindowCloseAvailability()
        }
    }

    /// Refusals that say nothing about the collection window itself.
    static let quietCodes: Set<String> = ["service_not_running", "control_channel_busy"]

    /// Refusals that come from a service that answered the window check.
    static let answeringCodes: Set<String> = [
        "window_faulted", "credential_recovery_pending", "sign_in_unavailable"
    ]

    var closeKeepsRunningText: String {
        HubL10n.text("hub.setup.closeKeepsRunning", fallback: "Closing this window leaves Hub running.")
    }

    /// Asks the running service, read-only, whether a collection window is open, and brings the
    /// sign-in page into line: idle with no open window, the normal page with one, its own line
    /// for a faulted window or any other refusal. Runs when the page shows and when the owner
    /// returns to the window; no timer.
    func refreshCollectionWindowState() {
        // Nothing to ask while no Hub is installed: the first Connect Tesla starts it.
        guard state.route == .legacy, !controller.previewMode,
              !controller.ownerSignInStartsHub else { return }
        guard !windowObservationInFlight else {
            // The outstanding answer may predate this visit or return: ask again once it lands.
            windowObservationPending = true
            return
        }
        windowObservationInFlight = true
        windowObservation &+= 1
        let observation = windowObservation
        controller.observeCollectionWindow { [weak self] outcome in
            guard let self else { return }
            self.windowObservationInFlight = false
            if self.windowObservationPending {
                self.windowObservationPending = false
                self.refreshCollectionWindowState()
                return
            }
            guard observation == self.windowObservation, self.state.route == .legacy,
                  !self.busy, self.authWindow == nil else { return }
            self.applyWindowOutcome(outcome)
        }
    }

    func applyWindowOutcome(_ outcome: HubController.CollectionWindowOutcome) {
        var line: String?
        var idle = false
        switch outcome {
        case .open:
            serviceConfirmedRunning = true
        case .closed:
            serviceConfirmedRunning = true
            // A held sign-in whose car discovery failed keeps its retry page.
            idle = !controller.canRetryOwnerDiscovery
        case let .refused(code):
            if Self.answeringCodes.contains(code) { serviceConfirmedRunning = true }
            if code == "service_not_running" { serviceConfirmedRunning = false }
            // A service that is not running or is busy is not a window state: the page stays as
            // it is, and Connect Tesla starts or asks again.
            if !Self.quietCodes.contains(code) {
                line = HubController.signInRefusal(code: code).localizedDescription
            }
        }
        let before = (signInIdle, errorMessage)
        signInIdle = idle
        if let line {
            errorMessage = line
            errorFromWindowCheck = true
        } else if errorFromWindowCheck {
            errorMessage = nil
            errorFromWindowCheck = false
        }
        updateWindowCloseAvailability()
        if before.0 != signInIdle || before.1 != errorMessage { render() } else { updateFooter() }
    }

    func openTeslaLogin(_ signIn: HubAccountSignIn) {
        HubAppLog.shared.record("authentication.started", category: "account",
                                fields: ["provider": "legacy"])
        do {
            let auth = try TeslaAuthWindowController { [weak self] result in
                guard let self else { signIn.cancel(); return }
                self.authWindow = nil
                self.updateWindowCloseAvailability()
                self.updateFooter()
                switch result {
                case let .success(grant):
                    HubAppLog.shared.record("authentication.completed", category: "account",
                                            fields: ["provider": "legacy"])
                    self.setBusy(true, operation: .setup)
                    signIn.configure(grant: grant) { [weak self] setup in
                        self?.accountSignIn = nil
                        self?.setupFinished(setup)
                    }
                case let .failure(error):
                    signIn.cancel()
                    self.accountSignIn = nil
                    if error as? TeslaAuthError == .cancelled {
                        HubAppLog.shared.record("authentication.cancelled", category: "account",
                                                fields: ["provider": "legacy"])
                    } else {
                        HubAppLog.shared.record("authentication.failed", category: "account",
                                                level: "ERROR", fields: [
                                                    "provider": "legacy",
                                                    "error_code": HubAppLog.errorCode(error)
                                                ])
                        self.showInlineError(error.localizedDescription)
                    }
                }
            }
            authWindow = auth
            updateWindowCloseAvailability()
            updateFooter()
            auth.showWindow(nil)
            auth.window?.makeKeyAndOrderFront(nil)
        } catch {
            signIn.cancel()
            accountSignIn = nil
            HubAppLog.shared.record("authentication.failed", category: "account", level: "ERROR",
                                    fields: [
                                        "provider": "legacy",
                                        "error_code": HubAppLog.errorCode(error)
                                    ])
            showInlineError(error.localizedDescription)
        }
    }

    @objc func retryOwnerDiscovery() {
        guard authWindow == nil, !busy else { return }
        HubAppLog.shared.record("authentication.resumed", category: "account",
                                fields: ["provider": "legacy"])
        setBusy(true, operation: .setup)
        controller.retryOwnerDiscovery { [weak self] result in
            self?.setupFinished(result)
        }
    }

    func discardDiscoveryRetry() {
        stopObservingDiscoveryRetryExpiry()
        controller.discardOwnerDiscoveryRetry()
    }

    func stopObservingDiscoveryRetryExpiry() {
        if let discoveryRetryExpiryObserver {
            NotificationCenter.default.removeObserver(discoveryRetryExpiryObserver)
        }
        discoveryRetryExpiryObserver = nil
    }

    /// The controller drops the grant at its deadline by itself; the page only follows,
    /// hiding the retry and asking for a new sign-in. While busy only the page update waits.
    func observeDiscoveryRetryExpiry() {
        guard discoveryRetryExpiryObserver == nil else { return }
        discoveryRetryExpiryObserver = NotificationCenter.default.addObserver(
            forName: HubController.ownerDiscoveryRetryExpiredNotification, object: controller, queue: .main
        ) { [weak self] _ in
            // Delivered on the main queue named above.
            MainActor.assumeIsolated {
                guard let self else { return }
                self.stopObservingDiscoveryRetryExpiry()
                guard !self.busy else { return }
                self.errorMessage = Self.discoveryRetryExpiredMessage
                self.render()
            }
        }
    }

    static var discoveryRetryExpiredMessage: String {
        HubL10n.text("hub.signIn.discovery.expired",
                     fallback: "This sign-in can no longer be resumed. Sign in with Tesla again.")
    }

    static func configuredCarsMessage(_ count: Int, bundle: Bundle = .main, locale: Locale = .current) -> String {
        HubL10n.format("hub.signIn.discovery.configured", fallback: "Cars configured: %1$@",
                       arguments: [count.formatted(.number.locale(locale))], bundle: bundle, locale: locale)
    }

    func setupFinished(_ result: Result<Void, Error>) {
        resetMigrationProgress()
        setBusy(false)
        switch result {
        case .success:
            if takeoverDeclined && controller.pendingMigrationHandoverPhase == .awaitingSignIn {
                do { try controller.completeImportedHistorySignIn() }
                catch { showInlineError(error.localizedDescription); return }
                state.path = .newInstallation
                takeoverDeclined = false
            }
            stopObservingDiscoveryRetryExpiry()
            configuredCarsNote = controller.lastVehiclesConfigured.map {
                Self.configuredCarsMessage($0)
            }
            state.advance()
            checks = []
            verificationFinished = false
            render()
            runVerification()
        case let .failure(error):
            // A failed car discovery is not success: the page stays, with the retry while the
            // controller still holds the sign-in, and asks for a new one once it does not.
            if error is HubOwnerDiscoveryFailure {
                guard controller.canRetryOwnerDiscovery else {
                    stopObservingDiscoveryRetryExpiry()
                    showInlineError(Self.discoveryRetryExpiredMessage)
                    return
                }
                observeDiscoveryRetryExpiry()
            }
            showInlineError(error.localizedDescription)
        }
    }

    var localHistoryInputsValid: Bool {
        !migrationSource.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && Int64(migrationCarID.stringValue).map { $0 > 0 } == true
            && !migrationPasswordFile.stringValue.isEmpty
            && migrationVersionAcknowledgement.state == .on
    }

    /// Checking a PostgreSQL address on a fresh Mac saves the history-only profile. Any other
    /// way to set up Hub must not start from it, because it keeps collection off.
    func discardUnusedHistoryProfile() -> Bool {
        guard historyFirstRun else { return true }
        do {
            try controller.discardUnusedHistoryProfile()
            return true
        } catch {
            showInlineError(error.localizedDescription)
            return false
        }
    }

    var migrationInputsComplete: Bool {
        !migrationSource.stringValue.isEmpty
            && Int64(migrationCarID.stringValue).map { $0 > 0 } == true
            && !migrationPasswordFile.stringValue.isEmpty
    }

    var currentMigrationIdentity: String {
        let values = [
            migrationServer.stringValue.trimmingCharacters(in: .whitespacesAndNewlines),
            migrationUser.stringValue.trimmingCharacters(in: .whitespacesAndNewlines),
            migrationPort.stringValue.trimmingCharacters(in: .whitespacesAndNewlines),
            String(migrationAuthentication.indexOfSelectedItem),
            migrationIdentityFile.stringValue.trimmingCharacters(in: .whitespacesAndNewlines),
            migrationUseSudo.state == .on ? "sudo" : "direct"
        ]
        return values.joined(separator: "\u{0}")
    }

    var migrationConnectionInputsValid: Bool {
        let host = migrationServer.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        let user = migrationUser.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        return !host.isEmpty
            && !user.isEmpty
            && Int(migrationPort.stringValue).map { (1...65535).contains($0) } == true
            && (migrationAuthentication.indexOfSelectedItem == 0 || !migrationSSHPassword.stringValue.isEmpty)
    }

    func runVerification() {
        checks = []
        verificationFinished = false
        busy = true
        busyOperation = .runningChecks
        busyMessage = BusyOperation.runningChecks.message
        errorMessage = nil
        render()
        controller.runOnboardingChecks(expectRunning: state.path == .newInstallation) { [weak self] result in
            DispatchQueue.main.async {
                guard let self else { return }
                self.setBusy(false)
                self.verificationFinished = true
                switch result {
                case let .success(checks):
                    self.checks = checks
                    self.errorMessage = checks.allSatisfy(\.passed) ? nil : HubL10n.text("hub.OnboardingWindowController.1820.2143", fallback: "One or more checks need attention.")
                case let .failure(error):
                    if case HubActionError.lifecycleRefused(.busy(.reconcile)) = error {
                        // Launch-time reconciliation is short and runs by itself: verification
                        // waits for it instead of reporting a failure.
                        self.controller.lifecycle.whenIdle { [weak self] in
                            DispatchQueue.main.async { self?.runVerification() }
                        }
                        return
                    }
                    self.checks = []
                    self.errorMessage = error.localizedDescription
                }
                self.render()
            }
        }
    }

    func finishOnboarding() {
        let enabled = addressLookupChoice.state == .on
        guard state.path == .migration else {
            guard !controller.previewMode else { onComplete(.configured); return }
            setBusy(true, message: HubL10n.text("hub.onboarding.addressLookup.applying",
                                               fallback: "Applying address lookup…"))
            controller.applyAddressLookup(enabled) { [weak self] result in
                guard let self else { return }
                switch result {
                case .success:
                    self.setBusy(false)
                    self.onComplete(.configured)
                case let .failure(error): self.showInlineError(error.localizedDescription)
                }
            }
            return
        }
        guard handoverAcknowledged else { return }
        // The handover starts the Hub, which then reads the answer.
        do {
            if !controller.previewMode { try controller.setAddressLookup(enabled) }
        } catch {
            showInlineError(error.localizedDescription)
            return
        }
        setBusy(true, operation: .starting)
        controller.acknowledgeMigrationHandoverAndStart { [weak self] result in
            guard let self else { return }
            self.setBusy(false)
            switch result {
            case .success: self.onComplete(.hubStarted)
            case let .failure(error): self.showInlineError(error.localizedDescription)
            }
        }
    }

    @objc func handoverChanged(_ sender: NSButton) {
        handoverAcknowledged = sender.state == .on
        updateFooter()
    }

    @objc func openFleetGuide() {
        if let url = URL(string: "https://developer.tesla.com") {
            NSWorkspace.shared.open(url)
        }
    }

    @objc func openHistorySetupGuide() {
        guard let url = URL(string: "https://github.com/magrathean-uk/tesatlas-hub/blob/main/docs/guides/getting-started.md") else {
            return
        }
        NSWorkspace.shared.open(url)
    }

    @objc func openLogs() {
        guard !interactionBlocked, let window else { return }
        logsReturnResponder = normalizedResponderView()
        let logs = LogsWindowController(controller: controller, embedded: true)
        logsWindow = logs
        let page = logs.makeEmbeddedPage { [weak self] in
            guard let self, let window = self.window else { return }
            window.contentView = self.onboardingContainer
            self.logsWindow = nil
            self.updateFooter()
            window.recalculateKeyViewLoop()
            self.configureKeyViewLoop(previousField: self.logsReturnResponder)
            self.logsReturnResponder = nil
            HubMotion.transition(self.onboardingContainer, forward: false)
        }
        window.contentView = page
        window.defaultButtonCell = nil
        (page as? HubEmbeddedUtilityPage)?.focusInitialResponder(in: window)
        HubMotion.transition(page, forward: true)
    }

    func normalizedResponderView() -> NSView? {
        if let editor = window?.firstResponder as? NSTextView,
           let delegate = editor.delegate as? NSView {
            return delegate
        }
        return window?.firstResponder as? NSView
    }

    @objc func chooseMigrationPassword() {
        chooseFile(for: migrationPasswordFile)
    }

    @objc func chooseMigrationIdentity() {
        chooseFile(for: migrationIdentityFile)
    }

    @objc func useMigrationPassword() {
        migrationAuthentication.selectItem(at: 1)
        migrationAuthenticationChanged()
        window?.makeFirstResponder(migrationSSHPassword)
    }

    @objc func useMigrationKey() {
        migrationAuthentication.selectItem(at: 0)
        migrationAuthenticationChanged()
        window?.makeFirstResponder(migrationIdentityFile)
    }

    @objc func copyMigrationDiagnostic() {
        guard let migrationDiagnostic else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(migrationDiagnostic.safeReport, forType: .string)
    }

    @objc func migrationAuthenticationChanged() {
        compatibility = nil
        errorMessage = nil
        migrationDiagnostic = nil
        migrationVersionAcknowledgement.state = .off
        closeMigrationSession()
        connectedMigrationIdentity = nil
        render()
    }

    func controlTextDidChange(_ notification: Notification) {
        guard let field = notification.object as? NSTextField else { return }
        if field === fleetClientID || field === fleetClientSecret
            || field === fleetRedirectURI || field === fleetDomain {
            updateFooter()
            return
        }
        if field === sourceEncryptionKey || field === migrationSSHPassword {
            updateFooter()
            return
        }
        if field === migrationSource || field === migrationCarID || field === migrationPasswordFile {
            compatibility = nil
            updateFooter()
            return
        }
        guard field === migrationServer || field === migrationUser || field === migrationPort else { return }
        updateFooter()
    }

    @objc func changeMigrationServer() {
        closeMigrationSession()
        connectedMigrationIdentity = nil
        compatibility = nil
        migrationVersionAcknowledgement.state = .off
        errorMessage = nil
        render()
    }

    @objc func migrationVersionAcknowledgementChanged() {
        if migrationUseLocalHistory.state == .on {
            compatibility = nil
            render()
            return
        }
        guard let session = migrationSession else {
            render()
            return
        }
        compatibility = nil
        if migrationVersionAcknowledgement.state == .on {
            setBusy(true, operation: .checkingCompatibility)
            checkConnectedMigrationSession(session)
        } else {
            render()
        }
    }

    func chooseFile(for field: NSTextField) {
        guard let window, !interactionBlocked, !filePanelOpen else { return }
        let panel = NSOpenPanel()
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        if field === migrationIdentityFile {
            panel.title = HubL10n.text("hub.OnboardingWindowController.1980.2147", fallback: "Choose SSH Key")
            panel.prompt = HubL10n.text("hub.OnboardingWindowController.1981.2148", fallback: "Choose Key")
            panel.showsHiddenFiles = true
            panel.directoryURL = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".ssh")
        }
        filePanelOpen = true
        presentFilePanel(panel, window) { [weak self, weak field] url in
            guard let self else { return }
            self.filePanelOpen = false
            guard let field, let url else { return }
            field.stringValue = url.path
            field.toolTip = url.path
            if field === self.migrationPasswordFile {
                self.compatibility = nil
            }
            self.updateFooter()
        }
    }

    func setBusy(_ value: Bool, message: String? = nil, operation: BusyOperation? = nil) {
        let wasFocused = focusedOperation != nil
        let wasBusy = busy
        let previousMessage = busyMessage
        if value, !wasBusy, case .importing? = operation {
            migrationProgressPhase = nil
            migrationProgressCaption.stringValue = migrationProgressCaptionText
        }
        busy = value
        busyOperation = value ? operation : nil
        busyMessage = value ? (message ?? operation?.message) : nil
        updateWindowCloseAvailability()
        if wasFocused || focusedOperation != nil {
            render()
        } else {
            updateFooter()
        }
        let announcementSource: Any = onboardingContainer.map { $0 as Any } ?? self
        if value, !wasBusy {
            HubAccessibility.announce(busyMessage ?? "Setup operation started.", from: announcementSource)
        } else if !value, wasBusy {
            HubAccessibility.announce("\(previousMessage ?? "Setup operation") finished.",
                                      from: announcementSource)
        }
    }

    func updateWindowCloseAvailability() {
        let close = window?.standardWindowButton(.closeButton)
        close?.isEnabled = canCancel
        close?.toolTip = canCancel && serviceConfirmedRunning ? closeKeepsRunningText : nil
    }

    var interactionBlocked: Bool { busy || authWindow != nil }

    var closeBlocked: Bool { interactionBlocked || controller.hasPendingMigrationHandover }

    /// The first connection field the form cannot accept, in reading order.
    var firstInvalidMigrationConnectionField: NSView? {
        if migrationServer.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return migrationServer }
        if migrationUser.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return migrationUser }
        if Int(migrationPort.stringValue).map({ (1...65535).contains($0) }) != true { return migrationPort }
        return nil
    }

    /// Shows a recoverable error. `focus` is the field to correct: the rebuilt page keeps the
    /// control that was pressed in focus otherwise, which would leave the field out of reach.
    func showInlineError(_ message: String, focus: NSView? = nil) {
        setBusy(false)
        errorMessage = message
        render()
        if let focus, let window, focus.window === window, !focus.isHiddenOrHasHiddenAncestor {
            window.makeFirstResponder(focus)
        }
        let announcementSource: Any = onboardingContainer.map { $0 as Any } ?? self
        HubAccessibility.announce("Setup failed: \(message)", from: announcementSource)
    }

    func withError(_ view: NSView) -> NSView {
        guard let errorMessage else { return view }
        let error = noticeView(symbol: "exclamationmark.triangle.fill", tone: .warning, title: nil,
                               message: errorMessage, identifier: "onboarding.notice.error")
        let stack = NSStackView(views: [view, error])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        error.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        return stack
    }

    /// The app's notice: a card with a status icon, an optional heading and the message.
    func noticeView(symbol: String, tone: HubStatusTone, title: String?,
                            message: String, identifier: String) -> NSView {
        let icon = NSImageView(image: symbolImage(symbol, description: nil))
        icon.symbolConfiguration = NSImage.SymbolConfiguration(pointSize: 18, weight: .medium)
        icon.contentTintColor = tone.color
        icon.setAccessibilityElement(false)
        icon.setContentHuggingPriority(.required, for: .horizontal)
        icon.widthAnchor.constraint(equalToConstant: 20).isActive = true
        icon.heightAnchor.constraint(equalToConstant: 20).isActive = true
        var labels: [NSTextField] = []
        if let title {
            let heading = NSTextField(wrappingLabelWithString: title)
            heading.font = HubTypography.emphasis
            heading.textColor = HubPalette.foreground
            heading.maximumNumberOfLines = 0
            labels.append(heading)
        }
        let body = NSTextField(wrappingLabelWithString: message)
        body.font = HubTypography.body
        body.textColor = title == nil ? HubPalette.foreground : HubPalette.mutedForeground
        body.maximumNumberOfLines = 0
        labels.append(body)
        let copy = NSStackView(views: labels)
        copy.orientation = .vertical
        copy.alignment = .leading
        copy.spacing = 3
        for label in labels { label.widthAnchor.constraint(equalTo: copy.widthAnchor).isActive = true }
        let row = NSStackView(views: [icon, copy])
        row.alignment = .top
        row.spacing = 12
        row.translatesAutoresizingMaskIntoConstraints = false
        let card = HubCardView()
        card.identifier = NSUserInterfaceItemIdentifier(identifier)
        card.addSubview(row)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 14),
            row.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -14),
            row.topAnchor.constraint(equalTo: card.topAnchor, constant: 12),
            row.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -12)
        ])
        return card
    }

    func verticalChoices(_ choices: [NSView]) -> NSView {
        let stack = NSStackView(views: choices)
        stack.orientation = .vertical
        stack.spacing = 8
        stack.alignment = .leading
        for choice in choices {
            choice.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return stack
    }

    func choiceButton(title: String,
                              subtitle: String,
                              selected: Bool,
                              action: Selector) -> NSView {
        let card = HubCardView()
        card.isSelected = selected
        let symbol: String
        switch action {
        case #selector(selectNewInstallation): symbol = "cylinder"
        case #selector(selectMigration): symbol = "square.and.arrow.down"
        case #selector(selectFleet): symbol = "antenna.radiowaves.left.and.right"
        default: symbol = "key"
        }
        let icon = HubIconTileView(symbol: symbol, accessibilityDescription: nil)
        let label = NSTextField(labelWithString: title)
        label.font = HubTypography.emphasis
        let detail = NSTextField(wrappingLabelWithString: subtitle)
        detail.font = HubTypography.caption
        detail.textColor = .secondaryLabelColor
        detail.maximumNumberOfLines = 2
        let copy = NSStackView(views: [label, detail])
        copy.orientation = .vertical
        copy.alignment = .leading
        copy.spacing = 3
        let indicator = HubIconTileView(symbol: selected ? "largecircle.fill.circle" : "circle",
                                        accessibilityDescription: nil, size: 18, symbolSize: 14,
                                        tint: selected ? HubPalette.accent : .secondaryLabelColor)
        let row = NSStackView(views: [icon, copy, spacer(), indicator])
        row.alignment = .centerY
        row.spacing = 12
        row.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(row)
        let radio = HubChoiceRowButton(radioButtonWithTitle: title, target: self, action: action)
        radio.state = selected ? .on : .off
        radio.isTransparent = true
        // The selected card shows its own highlight; the transparent radio draws no ring of its own.
        radio.focusRingType = .none
        radio.setAccessibilityHelp(subtitle)
        radio.setAccessibilityValue(selected ? "Selected" : "Not selected")
        radio.translatesAutoresizingMaskIntoConstraints = false
        pageKeyViews.append(radio)
        card.addSubview(radio)
        NSLayoutConstraint.activate([
            card.heightAnchor.constraint(equalToConstant: 64),
            row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 16),
            row.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -16),
            row.centerYAnchor.constraint(equalTo: card.centerYAnchor),
            radio.leadingAnchor.constraint(equalTo: card.leadingAnchor),
            radio.trailingAnchor.constraint(equalTo: card.trailingAnchor),
            radio.topAnchor.constraint(equalTo: card.topAnchor),
            radio.bottomAnchor.constraint(equalTo: card.bottomAnchor)
        ])
        return card
    }

    func verticalField(_ title: String, _ field: NSView, width: CGFloat? = nil) -> NSView {
        let label = NSTextField(labelWithString: title)
        label.font = HubTypography.label
        label.textColor = HubPalette.mutedForeground
        if let width {
            field.widthAnchor.constraint(equalToConstant: width).isActive = true
        }
        if let control = field as? NSControl {
            control.controlSize = .regular
            control.font = HubTypography.body
        }
        let stack = NSStackView(views: [label, field])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 4
        if width == nil {
            field.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return stack
    }

    func wrappingCheckbox(_ checkbox: NSButton, title: String) -> NSView {
        let label = NSTextField(wrappingLabelWithString: title)
        label.font = HubTypography.body
        label.maximumNumberOfLines = 0
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        let row = NSStackView(views: [checkbox, label])
        row.alignment = .firstBaseline
        row.spacing = 7
        return row
    }

    func featureRow(_ title: String,
                            _ symbol: String,
                            color: NSColor = .secondaryLabelColor) -> NSView {
        let image = NSImageView(image: symbolImage(symbol, description: nil))
        image.setAccessibilityElement(false)
        image.image = image.image?.withSymbolConfiguration(
            NSImage.SymbolConfiguration(pointSize: 24, weight: .medium)
        )
        image.contentTintColor = color
        image.widthAnchor.constraint(equalToConstant: 18).isActive = true
        image.heightAnchor.constraint(equalToConstant: 18).isActive = true
        let label = NSTextField(wrappingLabelWithString: title)
        label.font = HubTypography.body
        label.maximumNumberOfLines = 2
        let row = NSStackView(views: [image, label])
        row.spacing = 12
        row.alignment = .centerY
        return row
    }

    func configureKeyViewLoop(previousField: NSView?) {
        guard let window else { return }
        var candidates = pageKeyViews
        switch state.route {
        case .fleet:
            candidates.append(contentsOf: fleetKeyViews)
        case .legacy:
            break
        case .migration:
            candidates.append(contentsOf: migrationKeyViews)
        case .welcome, .choose, .provider, .verify, .finish:
            break
        }
        var keyViews = candidates.filter { view in
            !view.isHidden && (view as? NSControl)?.isEnabled != false
        }
        if !backButton.isHidden && backButton.isEnabled { keyViews.append(backButton) }
        if !cancelButton.isHidden && cancelButton.isEnabled { keyViews.append(cancelButton) }
        if !continueButton.isHidden && continueButton.isEnabled { keyViews.append(continueButton) }
        if let footerLogsButton, !footerLogsButton.isHidden, footerLogsButton.isEnabled {
            keyViews.append(footerLogsButton)
        }
        guard !keyViews.isEmpty else { return }
        for index in keyViews.indices {
            keyViews[index].nextKeyView = keyViews[(index + 1) % keyViews.count]
        }
        guard let responder = previousField.flatMap({ previous in
            keyViews.first { $0 === previous }
        }) ?? keyViews.first, responder.window === window else { return }
        window.initialFirstResponder = responder
        window.makeFirstResponder(responder)
    }

    func formRow(_ title: String, _ field: NSView) -> NSView {
        let label = NSTextField(labelWithString: title)
        label.font = HubTypography.body
        label.textColor = HubPalette.foreground
        label.widthAnchor.constraint(equalToConstant: HubMetrics.formLabelWidth).isActive = true
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.widthAnchor.constraint(equalToConstant:
            HubMetrics.onboardingContentWidth
                - (HubMetrics.rowHorizontalInset * 2)
                - HubMetrics.formLabelWidth
                - 16
        ).isActive = true
        let row = NSStackView(views: [label, field])
        row.spacing = 16
        row.alignment = .centerY
        row.distribution = .fill
        row.edgeInsets = NSEdgeInsets(top: 10, left: HubMetrics.rowHorizontalInset,
                                     bottom: 10, right: HubMetrics.rowHorizontalInset)
        row.heightAnchor.constraint(equalToConstant: HubMetrics.rowHeight).isActive = true
        return row
    }

    func onboardingForm(_ fields: [(String, NSView)]) -> NSView {
        let card = HubCardView()
        let rows = NSStackView()
        rows.orientation = .vertical
        rows.spacing = 0
        rows.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(rows)
        for (index, item) in fields.enumerated() {
            if index > 0 {
                let line = HubOnboardingHairlineView()
                rows.addArrangedSubview(line)
                line.widthAnchor.constraint(equalTo: rows.widthAnchor).isActive = true
            }
            let row = formRow(item.0, item.1)
            rows.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: rows.widthAnchor).isActive = true
        }
        NSLayoutConstraint.activate([
            rows.leadingAnchor.constraint(equalTo: card.leadingAnchor),
            rows.trailingAnchor.constraint(equalTo: card.trailingAnchor),
            rows.topAnchor.constraint(equalTo: card.topAnchor),
            rows.bottomAnchor.constraint(equalTo: card.bottomAnchor)
        ])
        return card
    }

    func configureFlatButton(_ button: NSButton,
                                     symbol: String? = nil,
                                     tint: NSColor = .labelColor) {
        button.isBordered = false
        button.image = symbol.flatMap {
            NSImage(systemSymbolName: $0, accessibilityDescription: button.title)
        }
        button.imagePosition = .imageLeading
        button.contentTintColor = .labelColor
        (button as? HubActionButton)?.hubStyle = .flat
        button.font = HubTypography.action
        (button as? HubActionButton)?.hubFont = HubTypography.action
        button.focusRingType = .default
    }

    func configurePrimaryButton(_ button: NSButton, symbol: String? = nil) {
        button.isBordered = false
        (button as? HubActionButton)?.hubStyle = .primary
        button.image = symbol.flatMap {
            NSImage(systemSymbolName: $0, accessibilityDescription: button.title)
        }
        button.imagePosition = .imageTrailing
        button.contentTintColor = .white
        button.font = HubTypography.action
        (button as? HubActionButton)?.hubFont = HubTypography.action
        button.keyEquivalent = "\r"
        updatePrimaryAppearance(button)
    }

    func updatePrimaryAppearance(_ button: NSButton) {
        if let button = button as? HubActionButton {
            button.updateHubAppearance()
        }
    }

    func separator() -> NSBox {
        let line = NSBox()
        line.boxType = .separator
        return line
    }

    func spacer() -> NSView {
        let view = NSView()
        view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        return view
    }

    func symbolImage(_ name: String, description: String?) -> NSImage {
        if let image = NSImage(systemSymbolName: name, accessibilityDescription: description) {
            return image
        }
        let fallback = NSImage(named: NSImage.infoName) ?? NSImage(size: NSSize(width: 16, height: 16))
        fallback.accessibilityDescription = description
        return fallback
    }
}
