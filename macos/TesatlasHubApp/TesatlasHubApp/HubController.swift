// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation
import SystemConfiguration

/// Used from the main thread and from the queues its commands complete on. Values that belong to
/// the main thread are marked `@MainActor`; the others are constants or guarded by the lock named
/// beside them, so the class itself may cross threads.
final class HubController: @unchecked Sendable {
    /// The final report of the last completed import, for the surface that ends it.
    @MainActor var lastImportSummary: HubImportSummary?

    /// The one lifecycle owner of the application (R-E1F6-1): every surface asks it, and
    /// it alone decides which operation may run. The application's one controller is
    /// authoritative; surfaces that share an operation share this controller.
    let lifecycle = HubLifecycleAuthority()

    var lifecycleCapabilities: HubLifecycleCapabilities { lifecycle.capabilities }

    /// Called on the main queue at acquisition, at phase changes and at settlement.
    func observeLifecycle(_ block: @escaping @MainActor @Sendable (HubLifecycleCapabilities) -> Void)
        -> HubLifecycleAuthority.Observation {
        lifecycle.observe(block)
    }

    /// Custody survives an entry-point window closing, until the service resume
    /// callback settles. Every application termination path asks the same controller.
    var diagnosticsPreventQuit: Bool { lifecycle.capabilities.diagnosticsHeld }

    #if DEBUG
    static let previewOnboardingChecks = [
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1161.477", fallback: "Service"), detail: HubL10n.text("hub.HubController.1161.478", fallback: "Launch agent installed and responsive"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1162.479", fallback: "Tesla account"), detail: HubL10n.text("hub.HubController.1162.480", fallback: "Credentials stored and valid"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1163.481", fallback: "Vehicle"), detail: HubL10n.text("hub.HubController.1163.482", fallback: "1 vehicle reachable"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.DiagnosticsWindowController.374.248", fallback: "Database"), detail: HubL10n.text("hub.HubController.1164.484", fallback: "SQLite schema at revision 42"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.AppDelegate.123.39", fallback: "Diagnostics"), detail: HubL10n.text("hub.HubController.1165.486", fallback: "Preflight checks passed"), passed: true),
        HubOnboardingCheck(title: HubL10n.text("hub.HubController.1166.487", fallback: "Logs"), detail: HubL10n.text("hub.DiagnosticsWindowController.377.255", fallback: "No errors in the last hour"), passed: true)
    ]
    #endif

    let previewMode: Bool
    let previewScene: HubPreviewScene?
    let onboardingPreviewRoute: String?
    let developmentConfiguration: DevelopmentHubConfiguration?
    /// Remove Background Service and Delete Hub and Data act on the production service
    /// only, never in preview or against a source-run development Hub.
    var allowsServiceRemoval: Bool { developmentConfiguration == nil && !previewMode }
    let commandRunner: HubCommandRunning
    let serviceRunner: HubServiceControlling
    let launchAgent: HubLaunchAgentManaging?
    let dataRemover: HubDataRemoving?
    let isTestHost: Bool
    let statusLifecycle: HubStatusProcessLifecycle
    let statusPauseBound: TimeInterval
    let restorationBarrier: HubRestorationBarrier
    let staleImportCleaner: @Sendable () -> SourceServerImporter.StaleTemporaryCleanup
    let migrationConnector: HubMigrationConnector
    let sourceStopChecker: HubSourceStopChecker
    let importedHistoryHealthCheck: @Sendable (URL, @escaping @Sendable (Result<Void, Error>) -> Void) -> Void
    /// Background reconciliation requested while another owner held the lifecycle.
    let deferredLock = NSLock()
    var deferredReconciles: [(completion: (@Sendable () -> Void)?, intent: UInt64)] = []
    /// Prepared (idle) migration sessions: their tunnel and directory lease belong here.
    let sessionLock = NSLock()
    var registeredSessions: [ObjectIdentifier: SourceServerImportSession] = [:]
    @MainActor var serviceDiagnostic: String?
    /// The restart this app still owes the Hub, kept across launches.
    let owedRestart: HubOwedRestart
    /// Has the Hub read an edited configuration before it replaces the present one (the
    /// application controller sets it; test doubles have no Hub program to ask).
    let configCheck: (@Sendable (URL) throws -> Void)?
    /// Asks the running service for its version (the application controller sets it).
    let serviceVersionReader: HubServiceVersionReader?
    let homeDirectory: URL
    let configuredConfigPath: URL?
    let configuredDataDirectory: URL?
    let configuredLogDirectory: URL?
    let serviceInstalledOverride: Bool?
    let migrationStartupReadinessPollInterval: TimeInterval
    let migrationStartupReadinessTimeout: TimeInterval
    let migrationStartupReadinessMaxAttempts: Int
    let migrationStartupReadinessNow: @Sendable () -> Date
    let migrationStartupReadinessSchedule: (
        _ delay: TimeInterval,
        _ action: @escaping @Sendable () -> Void
    ) -> Void
    @MainActor private(set) var snapshot: HubSnapshot
    @MainActor var lastStatusFailureCode: String?
    /// Whether `refresh` also reads `window status` for Status (the application
    /// controller does; test doubles opt in, so their command sequences stay as written).
    let observesCollectionWindow: Bool
    /// The last sign-in refusal Status keeps showing (`sign_in_unavailable`); main thread.
    @MainActor var lastSignInRefusalCode: String?
    /// The grant of a sign-in whose car discovery failed (DEC-090), held only in memory so
    /// a retry can resume it without a new Tesla page; main thread. Never written to disk,
    /// defaults, logs or the UI, and cleared on success, expiry, discard and a new sign-in.
    @MainActor var ownerDiscoveryRetry: HubOwnerDiscoveryRetry?
    /// The clock the discovery retry is measured on; tests replace it.
    @MainActor var ownerDiscoveryRetryClock: @Sendable () -> Date = Date.init
    /// Runs the retry's expiry after the delay, on the main queue; tests replace it.
    @MainActor var ownerDiscoveryRetryScheduler: @Sendable (_ delay: TimeInterval, _ fire: @escaping @MainActor @Sendable () -> Void) -> Void = { delay, fire in
        DispatchQueue.main.asyncAfter(wallDeadline: .now() + delay, execute: fire)
    }
    /// Moves on with each admitted sign-in, discard and expiry; main thread.
    @MainActor var ownerSignInGeneration: UInt64 = 0
    /// How many cars the last owner sign-in configured, when its report said; main thread.
    @MainActor var lastVehiclesConfigured: Int?
    /// The service's last answer to `setup-fleet figures` (M09-T12 R2); main queue.
    @MainActor var lastFleetFigures: HubFleetConsentReading?
    let refreshRequestLock = NSLock()
    var newestRefreshRequest: UInt64 = 0
    let addressLookupCacheLock = NSLock()
    var addressLookupCache: Bool?
    var addressLookupProviderCache = HubController.addressLookupProviderName
    var addressLookupCacheGeneration: UInt64 = 0

    /// Stands for "build the production writer for `homeDirectory`" in the initializer
    /// defaults, which cannot read another argument; an explicit nil means none.
    static let automaticLaunchAgent: HubLaunchAgentManaging = HubAutomaticLaunchAgent()
    static let automaticDataRemover: HubDataRemoving = HubAutomaticDataRemover()

    init(environment: [String: String] = ProcessInfo.processInfo.environment,
         commandRunner: HubCommandRunning = EmbeddedHubCommandRunner(),
         serviceRunner: HubServiceControlling? = nil,
         launchAgent: HubLaunchAgentManaging? = HubController.automaticLaunchAgent,
         dataRemover: HubDataRemoving? = HubController.automaticDataRemover,
         homeDirectory: URL = URL(fileURLWithPath: NSHomeDirectory(), isDirectory: true),
         serviceInstalledOverride: Bool? = nil,
         initialSnapshot: HubSnapshot? = nil,
         migrationStartupReadinessPollInterval: TimeInterval = 0.5,
         migrationStartupReadinessTimeout: TimeInterval = 60,
         migrationStartupReadinessMaxAttempts: Int = 121,
         migrationStartupReadinessNow: @escaping @Sendable () -> Date = Date.init,
         migrationStartupReadinessSchedule: @escaping @Sendable (
             _ delay: TimeInterval,
             _ action: @escaping @Sendable () -> Void
         ) -> Void = { delay, action in
             DispatchQueue.global(qos: .userInitiated).asyncAfter(
                 deadline: .now() + delay,
                 execute: action
             )
         },
         developmentConfiguration: DevelopmentHubConfiguration? = nil,
         observesCollectionWindow: Bool = false,
         statusLifecycle: HubStatusProcessLifecycle = .shared,
         statusPauseBound: TimeInterval = 10,
         restorationBarrier: HubRestorationBarrier = HubWindowRestorationBarrier(),
         staleImportCleaner: @escaping @Sendable () -> SourceServerImporter.StaleTemporaryCleanup = {
             SourceServerImporter.cleanupStaleTemporaryDirectoriesReporting()
         },
         migrationConnector: @escaping HubMigrationConnector = { host, user, port, authentication, sudo, completion in
             SourceServerImporter.connect(host: host, user: user, port: port,
                                             authentication: authentication,
                                             usePasswordlessSudo: sudo, completion: completion)
         },
         sourceStopChecker: @escaping HubSourceStopChecker = HubController.sshSourceStopChecker,
         importedHistoryHealthCheck: @escaping @Sendable (URL, @escaping @Sendable (Result<Void, Error>) -> Void) -> Void = HubController.waitForSignInHealth,
         configCheck: (@Sendable (URL) throws -> Void)? = nil,
         serviceVersionReader: HubServiceVersionReader? = nil) {
        self.statusLifecycle = statusLifecycle
        self.statusPauseBound = statusPauseBound
        self.observesCollectionWindow = observesCollectionWindow
        self.restorationBarrier = restorationBarrier
        self.staleImportCleaner = staleImportCleaner
        self.migrationConnector = migrationConnector
        self.sourceStopChecker = sourceStopChecker
        self.importedHistoryHealthCheck = importedHistoryHealthCheck
        self.configCheck = configCheck
        self.serviceVersionReader = serviceVersionReader
        let owedRestart = HubOwedRestart(config: developmentConfiguration?.config
            ?? homeDirectory.appendingPathComponent("Library/Application Support/Tesatlas Hub/config.toml"))
        self.owedRestart = owedRestart
        // The design preview shows made-up status, so a release build cannot enter it.
        #if DEBUG
        let scene = HubPreviewScene(environmentValue: environment["TESATLAS_HUB_PREVIEW_SCENE"])
        let isPreview = environment["TESATLAS_HUB_UI_PREVIEW"] == "1" || scene != nil
        let previewRoute = isPreview
            ? (scene?.onboardingRoute ?? environment["TESATLAS_HUB_ONBOARDING_PREVIEW"])
            : nil
        #else
        let scene: HubPreviewScene? = nil
        let isPreview = false
        let previewRoute: String? = nil
        #endif
        previewMode = isPreview
        // Preview fixtures have no stored login and never inspect the owner's vault.
        if isPreview { takeoverStatus = .absent }
        previewScene = scene
        onboardingPreviewRoute = previewRoute
        self.developmentConfiguration = developmentConfiguration
        self.commandRunner = commandRunner
        isTestHost = HubTestHost.isXCTest(environment: environment)
        let production = developmentConfiguration == nil && !isPreview
        let resolvedAgent: HubLaunchAgentManaging?
        if launchAgent === Self.automaticLaunchAgent {
            resolvedAgent = production
                ? HubLaunchAgentWriter(configuration: {
                    try HubLaunchAgentConfiguration.production(bundle: .main, home: homeDirectory)
                }, owedRestart: owedRestart)
                : nil
        } else {
            resolvedAgent = launchAgent
        }
        let resolvedRemover: HubDataRemoving?
        if dataRemover === Self.automaticDataRemover {
            resolvedRemover = production ? HubDataRemover.production(home: homeDirectory) : nil
        } else {
            resolvedRemover = dataRemover
        }
        self.launchAgent = resolvedAgent
        self.dataRemover = resolvedRemover
        if let serviceRunner {
            self.serviceRunner = serviceRunner
        } else {
            self.serviceRunner = LaunchctlServiceController(
                agent: resolvedAgent ?? HubInertLaunchAgent(),
                preflight: { [commandRunner, homeDirectory] completion in
                    commandRunner.run(
                        arguments: ["--config",
                                    homeDirectory.appendingPathComponent("Library/Application Support/Tesatlas Hub/config.toml").path,
                                    "preflight"],
                        completion: completion)
                },
                dataRemover: resolvedRemover,
                plist: homeDirectory.appendingPathComponent("Library/LaunchAgents/\(HubLaunchAgentContract.plistName)")
            )
        }
        self.homeDirectory = homeDirectory
        configuredConfigPath = developmentConfiguration?.config
        configuredDataDirectory = developmentConfiguration?.stateDirectory
        configuredLogDirectory = developmentConfiguration?.logDirectory
        self.serviceInstalledOverride = serviceInstalledOverride
        self.migrationStartupReadinessPollInterval = max(0, migrationStartupReadinessPollInterval)
        self.migrationStartupReadinessTimeout = max(0, migrationStartupReadinessTimeout)
        self.migrationStartupReadinessMaxAttempts = max(1, migrationStartupReadinessMaxAttempts)
        self.migrationStartupReadinessNow = migrationStartupReadinessNow
        self.migrationStartupReadinessSchedule = migrationStartupReadinessSchedule
        #if DEBUG
        let firstRunPreviewRoutes = [
            "welcome", "choose", "choose-migration", "provider", "fleet", "legacy",
            "migration", "migration-connected", "importing", "verify", "finish", "finish-migration"
        ]
        let previewSnapshot: HubSnapshot = firstRunPreviewRoutes.contains(previewRoute ?? "")
            ? .firstRun : .previewRunning
        snapshot = initialSnapshot ?? (isPreview ? previewSnapshot : .firstRun)
        #else
        snapshot = initialSnapshot ?? .firstRun
        #endif
        // Deferred reconciliation is drained after the interface has had its completion.
        lifecycle.onIdle = { [weak self] in
            DispatchQueue.main.async { self?.drainDeferredReconciles() }
        }
    }

    static func applicationController(
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) throws -> HubController {
        guard let development = try DevelopmentHubConfiguration.from(environment: environment) else {
            return HubController(environment: environment, observesCollectionWindow: true,
                                 configCheck: HubConfigEditor.hubCheck(program: {
                                     guard let program = Bundle.main.url(forResource: "tesatlas-hub", withExtension: nil) else {
                                         throw HubActionError.missingResource("tesatlas-hub")
                                     }
                                     return program
                                 }),
                                 serviceVersionReader: HubController.readServiceVersion)
        }
        let runner = DevelopmentHubCommandRunner(configuration: development)
        return HubController(
            environment: environment,
            commandRunner: runner,
            serviceRunner: DevelopmentLaunchctlServiceController(configuration: development),
            launchAgent: nil,
            dataRemover: nil,
            serviceInstalledOverride: true,
            developmentConfiguration: development,
            observesCollectionWindow: true,
            configCheck: HubConfigEditor.hubCheck(program: { development.binary }),
            serviceVersionReader: HubController.readServiceVersion
        )
    }

    var hasPendingMigrationHandover: Bool {
        !previewMode && FileManager.default.fileExists(atPath: migrationHandoverMarker.path)
    }

    var pendingMigrationHandoverPhase: HubMigrationHandoverPhase? {
        previewMode ? nil : migrationHandoverState?.phase
    }

    var pendingMigrationHandoverIsHistoryOnly: Bool {
        !previewMode && migrationHandoverState?.historyOnly == true
    }

    var historyOnlyControlActive: Bool {
        guard !previewMode else { return false }
        if migrationHandoverState?.historyOnly == true { return true }
        return (try? HistoryOnlyControl.isSelected(for: configPath)) ?? true
    }

    /// Existing collector configurations keep their onboarding and recovery paths.
    var offersHistoryFirstRun: Bool {
        guard !previewMode, developmentConfiguration == nil else { return false }
        do {
            if let content = try readConfigIfPresent() {
                return HubConfigEditor.isHistoryOnly(content)
            }
            return !FileManager.default.fileExists(atPath: dataDirectory.appendingPathComponent("hub.sqlite").path)
        } catch {
            return false
        }
    }

    /// Reasons that are safe to decide synchronously before the first status refresh.
    /// Keeping the main window hidden for these paths prevents ready-app chrome from
    /// flashing before onboarding takes over.
    var shouldShowOnboardingBeforeInitialRefresh: Bool {
        if developmentConfiguration != nil {
            return onboardingPreviewRoute != nil || hasPendingMigrationHandover
        }
        return onboardingPreviewRoute != nil
            || hasPendingMigrationHandover
            || !FileManager.default.fileExists(atPath: configPath.path)
    }

    func shouldShowOnboarding(for snapshot: HubSnapshot) -> Bool {
        if developmentConfiguration != nil {
            return onboardingPreviewRoute != nil || hasPendingMigrationHandover
        }
        return onboardingPreviewRoute != nil
            || hasPendingMigrationHandover
            || !FileManager.default.fileExists(atPath: configPath.path)
            || snapshot.health == .needsInstall
            || snapshot.accountState == .notConfigured
    }

    func refresh(completion: @escaping @MainActor @Sendable (HubSnapshot) -> Void) {
        guard !previewMode else {
            onMainThread { completion(self.snapshot) }
            return
        }
        // Observation overlaps ordinary lifecycle work (R-E1F6-14). It stops once a
        // Delete's data step has run and once Quit has been accepted.
        guard lifecycle.capabilities.observersAdmitted else {
            onMainThread { completion(self.snapshot) }
            return
        }
        let request = beginRefreshRequest()
        serviceRunner.loadedState { [weak self] loaded in
            guard let self else { return }
            let installed = self.isServiceInstalled
            let takeoverReading = self.beginTakeoverStatusReading()
            self.commandRunner.run(arguments: ["--config", self.configPath.path, "status"]) { result in
                self.readCollectionWindow(after: result, loaded: loaded) { windowRead in
                self.askServiceVersion(loaded: loaded) { serviceVersion in
                let settle: @Sendable (Bool) -> Void = { liveReady in
                    DispatchQueue.main.async {
                        guard self.isNewestRefreshRequest(request) else {
                            completion(self.snapshot)
                            return
                        }
                        switch result {
                        case let .success(output):
                            if let status = self.parseStatus(output, takeoverReading: takeoverReading) {
                                if let previousCode = self.lastStatusFailureCode {
                                    HubAppLog.shared.record("status.recovered", category: "dashboard",
                                                            fields: ["previous_error_code": previousCode])
                                }
                                self.lastStatusFailureCode = nil
                                self.snapshot = self.statusSnapshot(status, installed: installed,
                                                                    loaded: loaded,
                                                                    serviceVersion: serviceVersion)
                                if let windowRead {
                                    let collection = HubCollectionStatus(
                                        statusOutput: output, window: windowRead,
                                        signInRefusal: self.lastSignInRefusalCode)
                                    self.snapshot.collection = collection
                                    self.snapshot.diagnosticLines += collection.diagnosticLines()
                                }
                                if !liveReady, case .loaded = loaded {
                                    self.snapshot.health = .degraded
                                    self.snapshot.service = "Development Hub · HTTPS readiness unavailable"
                                    self.snapshot.controlVehicleID = nil
                                    self.snapshot.diagnosticLines.insert("The selected process has not returned a trusted HTTPS readiness response. Stored data remains available.", at: 0)
                                }
                                if liveReady, case .loaded = loaded,
                                   let idle = HubBetweenWindows.from(self.snapshot) {
                                    self.snapshot.betweenWindows = idle
                                    self.snapshot.health = .running
                                    self.snapshot.service = self.developmentConfiguration == nil
                                        ? HubBetweenWindows.service
                                        : Self.developmentServiceDescription(.idle)
                                }
                            } else {
                                self.recordStatusFailure("invalid_status_output", installed: installed)
                                self.snapshot = self.fallbackSnapshot(installed: installed, loaded: loaded)
                            }
                        case let .failure(error):
                            self.recordStatusFailure(HubAppLog.errorCode(error), installed: installed)
                            self.snapshot = self.fallbackSnapshot(installed: installed, loaded: loaded)
                        }
                        self.snapshot.serviceVersion = serviceVersion
                        completion(self.snapshot)
                    }
                }
                if case .loaded = loaded, let live = self.serviceRunner as? HubLiveReadinessChecking {
                    live.checkLiveReadiness(completion: settle)
                } else { settle(true) }
                }
                }
            }
        }
    }

    /// The collection window for Status: `window status` from the running service, asked
    /// only when this controller observes it and `status` answered. A service that is not
    /// loaded is not asked, since the command would only be refused `service_not_running`.
    /// Read-only: nothing is opened, closed or signed in.
    func readCollectionWindow(after status: Result<String, Error>,
                                      loaded: HubServiceLoadState,
                                      completion: @escaping @Sendable (HubCollectionStatus.WindowRead?) -> Void) {
        guard observesCollectionWindow, case .success = status else { completion(nil); return }
        guard case .loaded = loaded else { completion(.serviceNotLoaded); return }
        commandRunner.run(arguments: Self.windowStatusArguments(configPath: configPath)) { result in
            switch result {
            case let .success(output): completion(.report(output))
            case let .failure(error): completion(.failed(error))
            }
        }
    }

    /// `status` runs the Hub program in this app, so its version says nothing about a service
    /// that an update has not restarted: a loaded one is asked itself.
    func askServiceVersion(loaded: HubServiceLoadState, completion: @escaping @Sendable (String?) -> Void) {
        guard let serviceVersionReader, case .loaded = loaded else { completion(nil); return }
        serviceVersionReader(configPath, completion)
    }

    func beginRefreshRequest() -> UInt64 {
        refreshRequestLock.lock()
        defer { refreshRequestLock.unlock() }
        newestRefreshRequest &+= 1
        return newestRefreshRequest
    }

    func isNewestRefreshRequest(_ request: UInt64) -> Bool {
        refreshRequestLock.lock()
        defer { refreshRequestLock.unlock() }
        return request == newestRefreshRequest
    }

    @MainActor func recordStatusFailure(_ code: String, installed: Bool) {
        guard lastStatusFailureCode != code else { return }
        lastStatusFailureCode = code
        HubAppLog.shared.record("status.failed", category: "dashboard", level: "WARN",
                                fields: [
                                    "error_code": code,
                                    "service_installed": installed ? "true" : "false"
                                ])
    }

    /// Stops the Hub, turns it off for login, and removes its LaunchAgent file. Data,
    /// configuration and logs stay.
    @MainActor func removeBackgroundService(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard developmentConfiguration == nil else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.service.remove_development_refused",
                             fallback: "A source-run development Hub cannot remove the production service.")
            )))
            return
        }
        guard let op = admit(.remove, completion: completion) else { return }
        let started = Date()
        HubAppLog.shared.record("remove.requested", category: "service")
        runServiceCommand(op, ["service", "remove"]) { [self] result in
            switch result {
            case .success:
                HubAppLog.shared.record("remove.completed", category: "service", fields: [
                    "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000))
                ])
                refresh { _ in op.finish(.success(()), completion: completion) }
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    /// True once Delete Hub and Data has started: windows stay non-restorable.
    var hubDeletionStarted: Bool {
        let state = lifecycle.capabilities.state
        return state == .deleting || lifecycle.deletionCompleted
    }

    /// True once the data step has run: the transition may be left by Quit alone.
    var hubDeletionCompleted: Bool { lifecycle.deletionCompleted }

    /// Delete Hub and Data (section 2.3.10.4): pause status reads, then the service
    /// controller's ordered stop, plist removal and data step.
    @MainActor func deleteHubAndData(completion: @escaping @MainActor @Sendable (Result<HubDataRemovalReport, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard developmentConfiguration == nil else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.service.delete_development_refused",
                             fallback: "A source-run development Hub cannot delete the production service or its data.")
            )))
            return
        }
        // D is acquired before the status pause. The barrier is installed under the same
        // lock, so a preference write racing the Delete is refused or finishes first.
        guard let op = admit(.delete, phase: "admitted",
                             barrier: { [restorationBarrier] in restorationBarrier.install() },
                             refused: { refusal in
            HubAppLog.shared.record("delete.refused", category: "service", level: "WARN",
                                    fields: ["error_code": Self.refusalCode(refusal)])
            let message: String
            switch refusal {
            case .busy(.diagnostics):
                message = HubL10n.text("hub.dataRemoval.diagnostics_running",
                                       fallback: "The Hub's diagnostics are running. Nothing was changed. Try again when they have finished.")
            case .deleting, .deleted, .busy(.delete):
                message = HubL10n.text("hub.dataRemoval.already_started",
                                       fallback: "Delete Hub and Data has already started. Nothing was changed.")
            default:
                message = refusal.userMessage
            }
            completion(.failure(HubActionError.commandFailed(message)))
        }) else { return }
        restorationBarrier.applyToExistingWindows()
        HubAppLog.shared.record("delete.requested", category: "service")
        let started = Date()
        // A refusal before the data step: reads resume, the barrier lifts, the status is
        // refreshed, and only then does the lifecycle open again.
        let refuse: @Sendable (Error) -> Void = { [self] error in
            statusLifecycle.resume()
            restorationBarrier.remove()
            HubAppLog.shared.record("delete.refused", category: "service", level: "WARN",
                                    fields: ["error_code": HubAppLog.errorCode(error)])
            refresh { _ in op.finish(.failure(error), completion: completion) }
        }
        DispatchQueue.global(qos: .userInitiated).async { [self] in
            op.phase("status-pause")
            guard statusLifecycle.pause(waitingUpTo: statusPauseBound) else {
                DispatchQueue.main.async {
                    refuse(HubActionError.commandFailed(
                        HubL10n.text("hub.dataRemoval.reads_busy",
                                     fallback: "The app is still reading the Hub's status. Nothing was changed. Try again in a moment.")))
                }
                return
            }
            op.phase("service")
            op.deleteHubAndData { result in
                DispatchQueue.main.async {
                    switch result {
                    case let .success(report):
                        // The data step has run: no refresh, no resumed reads, no later owner.
                        HubAppLog.shared.record("delete.completed", category: "service", fields: [
                            "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000))
                        ])
                        op.finish(.success(report), terminal: .deleted, completion: completion)
                    case let .failure(error):
                        refuse(error)
                    }
                }
            }
        }
    }

    /// Launch-time reconciliation of the LaunchAgent file with the bundled program
    /// (D-E7). A no-op under a test host, in preview, in development, and before the
    /// file exists. A changed file on a loaded job restarts it, now or, when that fails, at
    /// the next launch; an unloaded job is never started. Failures are logged and shown as
    /// a status diagnostic, never as a modal.
    func reconcileLaunchAgent(completion: (@Sendable () -> Void)? = nil) {
        guard !isTestHost, !previewMode, developmentConfiguration == nil,
              let launchAgent, launchAgent.isInstalled else {
            completion?()
            return
        }
        // L is acquired before the writer step. While another owner holds the lifecycle the
        // request is deferred (coalesced) and re-evaluated when it is idle again.
        switch lifecycle.acquire(.reconcile, phase: "writer") {
        case let .failure(refusal):
            guard case .busy = refusal else { completion?(); return }
            deferReconcile(completion)
        case let .success(token):
            let op = makeOperation(token)
            // The writer step and any restart run as one operation of the service
            // controller, serialised with every other lifecycle operation.
            // F7-2: it is a registered child, so a restart whose preflight cannot be shown gone keeps the owner.
            op.track({ (done: @escaping @Sendable (HubReconcileOutcome) -> Void) in
                serviceRunner.reconcile(owner: token, ensure: { try launchAgent.ensureInstalled(requireConfig: false) },
                                        completion: done)
            }, stale: .completed) { [self] outcome in
                switch outcome {
                case .completed: owedRestart.settleDefinition()
                case let .writerFailed(error): recordServiceDiagnostic(error, event: "reconcile.failed")
                case let .restartFailed(error): recordServiceDiagnostic(error, event: "reconcile.restart_failed")
                case let .stateCheckFailed(error): recordServiceDiagnostic(error, event: "reconcile.state_check_failed")
                }
                op.settle { completion?() }
            }
        }
    }

    /// Launch recovery of a Hub that this app paused and could not start again, because it
    /// crashed or was closed by force. Run after the reconciliation. A Hub that runs, or
    /// that a Stop has left off since, is not touched; a start that fails stays owed.
    func resumePausedHub(completion: (@Sendable () -> Void)? = nil) {
        guard !previewMode, developmentConfiguration == nil, owedRestart.resumeOwed,
              isServiceInstalled, !hasPendingMigrationHandover,
              let op = admit(.start, phase: "resume", refused: { _ in }) else {
            completion?()
            return
        }
        HubAppLog.shared.record("resume.requested", category: "service")
        let finish: @Sendable (Error?) -> Void = { [self] error in
            if let error {
                recordServiceDiagnostic(HubActionError.keepingQuiescence(of: error, in: HubActionError.commandFailed(
                    HubL10n.format("hub.service.resume_failed",
                                   fallback: "Hub was paused by this app and could not be started again: %1$@ Choose Start Hub.",
                                   arguments: [HubActionError.settingQuiescenceAside(error).localizedDescription])
                )), event: "resume.failed")
            }
            DispatchQueue.main.async { op.settle { completion?() } }
        }
        op.loadedState { [self] state in
            switch state {
            case .loaded:
                owedRestart.settleResume()
                finish(nil)
            case let .unknown(error):
                finish(error)
            case .unloaded:
                verifyHistoryOnlyStartPolicy(op) { [self] policy in
                    if case let .failure(error) = policy { finish(error); return }
                    runServiceCommand(op, ["service", "start"]) { started in
                        if case let .failure(error) = started { finish(error) } else { finish(nil) }
                    }
                }
            }
        }
    }

    func deferReconcile(_ completion: (@Sendable () -> Void)?) {
        deferredLock.lock()
        deferredReconciles.append((completion, lifecycle.intentGeneration))
        deferredLock.unlock()
    }

    /// A deferred request runs only if no Stop, Remove, Delete or termination was admitted
    /// since it was made; it then reacquires and re-evaluates installation and load state.
    func drainDeferredReconciles() {
        deferredLock.lock()
        let entries = deferredReconciles
        deferredReconciles.removeAll()
        deferredLock.unlock()
        guard !entries.isEmpty else { return }
        let current = lifecycle.intentGeneration
        let live = entries.filter { $0.intent == current }
        entries.filter { $0.intent != current }.forEach { $0.completion?() }
        guard !live.isEmpty else { return }
        reconcileLaunchAgent { live.forEach { $0.completion?() } }
    }

    func discardDeferredReconciles() {
        deferredLock.lock()
        let entries = deferredReconciles
        deferredReconciles.removeAll()
        deferredLock.unlock()
        entries.forEach { $0.completion?() }
    }

    func recordServiceDiagnostic(_ error: Error, event: String) {
        HubAppLog.shared.record(event, category: "service", level: "WARN",
                                fields: ["error_code": HubAppLog.errorCode(error)])
        DispatchQueue.main.async { self.serviceDiagnostic = error.localizedDescription }
    }

    /// A restart duty is outstanding while a record shows the job loaded or an action
    /// still owes its restart; Quit waits for it.
    var restartDutyOutstanding: Bool { serviceRunner.restartDutyOutstanding }

    func whenRestartDutySettled(_ callback: @escaping @Sendable () -> Void) {
        serviceRunner.whenRestartDutySettled(callback)
    }

    @MainActor func signOutTeslaAccount(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard !hasPendingMigrationHandover else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.1486.555", fallback: "Finish or cancel the source application migration handover before signing out.")
            )))
            return
        }
        // O is acquired before the persistent Stop (or, with no installed service, before
        // the control command) and held through the final refresh.
        guard let op = admit(.signOut, phase: "stop", completion: completion) else { return }
        HubAppLog.shared.record("sign_out.requested", category: "account")
        let signOut: @Sendable () -> Void = { [self] in
            op.phase("control")
            op.run(["--config", configPath.path, "control", "sign-out"]) { [self] result in
                DispatchQueue.main.async {
                    switch result {
                    case .success:
                        HubAppLog.shared.record("sign_out.completed", category: "account")
                        self.refresh { _ in op.finish(.success(()), completion: completion) }
                    case let .failure(error):
                        HubAppLog.shared.record("sign_out.failed", category: "account", level: "ERROR",
                                                fields: ["error_code": HubAppLog.errorCode(error)])
                        self.refresh { _ in
                            op.finish(.failure(HubActionError.commandFailed(
                                HubL10n.format("hub.HubController.1504.567", fallback: "Disconnect did not finish cleanly. Hub status was refreshed; check whether the account is still connected. %1$@", arguments: [String(describing: error.localizedDescription)])
                            )), completion: completion)
                        }
                    }
                }
            }
        }
        // A signed-out Hub must not relaunch and fail its preflight at every login:
        // a persistent stop first, and the sign-out is abandoned when it fails.
        guard isServiceInstalled else { signOut(); return }
        op.service(["service", "stop"]) { [self] stopResult in
            switch stopResult {
            case .success:
                signOut()
            case let .failure(error):
                HubAppLog.shared.record("sign_out.stop_failed", category: "account", level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(error)])
                DispatchQueue.main.async {
                    self.refresh { _ in
                        op.finish(.failure(HubActionError.commandFailed(
                            HubL10n.format("hub.service.sign_out_stop_failed",
                                           fallback: "The Hub could not be stopped, so the account was not disconnected: %1$@",
                                           arguments: [String(describing: error.localizedDescription)])
                        )), completion: completion)
                    }
                }
            }
        }
    }

    /// This Mac's Bonjour name; tests replace it.
    @MainActor var localHostNameProvider: @Sendable () -> String? = {
        SCDynamicStoreCopyLocalHostName(nil) as String?
    }

    /// This Mac's private IPv4 addresses, best first; tests replace it.
    @MainActor var privateIPv4AddressesProvider: @Sendable () -> [String] = HubLocalNetwork.privateIPv4Addresses

    // A refresh may have sampled status before a take-over committed, then finish
    // after its reconciliation. Order all status reads at launch, across both writers.
    let takeoverStatusLock = NSLock()
    var takeoverStatus: HubSourceTakeoverStatus = .unknown
    var nextTakeoverReading: UInt64 = 0
    var acceptedTakeoverReading: UInt64 = 0

    @MainActor func startHub(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        // S is acquired before the history-only policy check: the check is part of Start.
        guard let op = admit(.start, phase: "policy", completion: completion) else { return }
        guard !hasPendingMigrationHandover else {
            HubAppLog.shared.record("service.rejected", category: "service", level: "WARN",
                                    fields: ["action": "start", "reason": "handover_pending"])
            op.finish(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2457.838", fallback: "Finish the source application handover before starting Hub.")
            )), completion: completion)
            return
        }
        verifyHistoryOnlyStartPolicy(op) { [self] result in
            switch result {
            case .success:
                let owedByImport = hasPendingImportRecovery
                runServiceCommand(op, ["service", "start"]) { [self] result in
                    // Start is recorded only once a Hub is confirmed serving, however slowly it
                    // comes up (a catalogue upgrade): the bounded serving check, not the
                    // LaunchAgent loading. An interrupted import's record is retired on the
                    // same confirmation, and only when that obligation exists.
                    guard case .success = result else {
                        op.finish(result, completion: completion)
                        return
                    }
                    confirmServing(op) { [self] error in
                        DispatchQueue.main.async { [self] in
                            if let error {
                                op.finish(.failure(Self.startNotConfirmed(error)), completion: completion)
                                return
                            }
                            if owedByImport { retireImportRecoveryAfterConfirmedStart() }
                            op.finish(.success(()), completion: completion)
                        }
                    }
                }
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    @MainActor func stopHub(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard let op = admit(.stop, phase: "stop", completion: completion) else { return }
        runServiceCommand(op, ["service", "stop"]) { [self] result in
            guard case .success = result else {
                op.finish(result, completion: completion)
                return
            }
            var cleanupFailures: [String] = []
            if let error = cancelImportRestartAfterStop() {
                cleanupFailures.append(error.localizedDescription)
            }
            do {
                if let content = try readConfigIfPresent() {
                    try removeLegacyAddressLookupRestartMarker(from: content)
                }
                try owedRestart.cancel()
            } catch {
                cleanupFailures.append(HubL10n.text(
                    "hub.service.stop_not_cancelled",
                    fallback: "Hub stopped, but a restart that was still pending could not be cancelled, so Hub may start again when this app reopens."
                ))
            }
            let outcome = cleanupFailures.isEmpty
                ? result
                : .failure(HubActionError.commandFailed(cleanupFailures.joined(separator: "\n")))
            op.finish(outcome, completion: completion)
        }
    }

    @MainActor func restartHub(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard let op = admit(.restart, phase: "policy", completion: completion) else { return }
        guard !hasPendingMigrationHandover else {
            HubAppLog.shared.record("service.rejected", category: "service", level: "WARN",
                                    fields: ["action": "restart", "reason": "handover_pending"])
            op.finish(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.HubController.2479.850", fallback: "Finish the source application handover before restarting Hub.")
            )), completion: completion)
            return
        }
        verifyHistoryOnlyStartPolicy(op) { [self] result in
            switch result {
            case .success:
                runServiceCommand(op, ["service", "restart"]) { result in
                    op.finish(result, completion: completion)
                }
            case let .failure(error):
                op.finish(.failure(error), completion: completion)
            }
        }
    }

    @MainActor func performVehicleControl(_ action: HubVehicleControl,
                               vehicleID requestedVehicleID: UUID? = nil,
                               completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard !previewMode else {
            HubAppLog.shared.record("command.rejected", category: "vehicle_control", level: "WARN",
                                    fields: ["action": action.rawValue, "reason": "preview_read_only"])
            completion(.failure(HubActionError.preview))
            return
        }
        // C is held from the accepted-snapshot validation through the known or unknown
        // outcome. Ownership is not authority to add or send any other command.
        guard let op = admit(.vehicleControl, phase: "validate", completion: completion) else { return }
        let reject: @Sendable (String, String) -> Void = { reason, message in
            HubAppLog.shared.record("command.rejected", category: "vehicle_control", level: "WARN",
                                    fields: ["action": action.rawValue, "reason": reason])
            op.finish(.failure(HubActionError.commandFailed(message)), completion: completion)
        }
        guard snapshot.health == .running else {
            reject("service_not_running", HubL10n.text("hub.HubController.3026.1019", fallback: "Hub must be running before sending a vehicle command."))
            return
        }
        guard snapshot.accountState == .connected else {
            reject("account_disconnected", HubL10n.text("hub.HubController.3032.1027", fallback: "Connect Tesla before sending a vehicle command."))
            return
        }
        guard snapshot.provider == .fleet else {
            reject("provider_does_not_support_commands", HubL10n.text("hub.HubController.3040.1034", fallback: "Vehicle controls require Tesla Fleet API."))
            return
        }
        guard let vehicleID = requestedVehicleID ?? snapshot.controlVehicleID else {
            reject("vehicle_not_selected", HubL10n.text("hub.HubController.3047.1041", fallback: "Choose a vehicle before sending a command."))
            return
        }
        guard snapshot.controlVehicles.contains(where: { $0.id == vehicleID }) else {
            reject("vehicle_stale", HubL10n.text("hub.HubController.3053.1048", fallback: "The selected vehicle is no longer configured."))
            return
        }
        let started = Date()
        HubAppLog.shared.record("command.requested", category: "vehicle_control",
                                fields: ["action": action.rawValue])
        let arguments = ["--config", configPath.path, "control", "--vehicle-id",
                         vehicleID.uuidString.lowercased(), action.rawValue, "--confirm"]
        op.phase("control")
        op.run(arguments) { result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    HubAppLog.shared.record("command.accepted", category: "vehicle_control",
                                            fields: [
                                                "action": action.rawValue,
                                                "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000))
                                            ])
                    op.finish(.success(()), completion: completion)
                case let .failure(error):
                    HubAppLog.shared.record("command.failed", category: "vehicle_control", level: "ERROR",
                                            fields: [
                                                "action": action.rawValue,
                                                "duration_ms": String(Int(Date().timeIntervalSince(started) * 1000)),
                                                "error_code": HubAppLog.errorCode(error)
                                            ])
                    op.finish(.failure(error), completion: completion)
                }
            }
        }
    }

    @MainActor func showDataFolder() {
        guard !previewMode, let dataDirectory = snapshot.dataDirectory else { return }
        NSWorkspace.shared.open(dataDirectory)
    }

    static func historyOnlyPreflightReady(_ output: String) -> Bool {
        guard let data = output.data(using: .utf8),
              let report = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return false
        }
        if HubRelease.bundledBuildConfiguration == "Release" {
            guard let expectedCommit = HubRelease.bundledSourceCommit,
                  report["sourceCommit"] as? String == expectedCommit,
                  report["buildVersion"] as? String == HubRelease.bundledVersion,
                  report["buildProfile"] as? String == "release" else { return false }
        }
        return report["status"] as? String == "ready"
            && report["credentialScope"] as? String == "history-only"
            && report["collectorEnabled"] as? Bool == false
            && (report["publishedVehicles"] as? Int ?? 0) > 0
    }

    func verifyHistoryOnlyStartPolicy(_ op: HubLifecycleOperation,
                                              completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        let selected: Bool
        do {
            selected = try HistoryOnlyControl.isSelected(for: configPath)
                || migrationHandoverState?.historyOnly == true
        } catch {
            completion(.failure(error))
            return
        }
        guard selected else { completion(.success(())); return }
        op.run(["--config", configPath.path, "preflight", "--history-only"]) { result in
            DispatchQueue.main.async {
                guard case let .success(output) = result,
                      Self.historyOnlyPreflightReady(output) else {
                    completion(.failure(HubActionError.commandFailed(
                        HubL10n.text("hub.HubController.3323.1158", fallback: "History-only Hub configuration or published history is not ready. Keep collection disabled and run verification again.")
                    )))
                    return
                }
                completion(.success(()))
            }
        }
    }

    /// One service action as a child of the owner: it neither admits nor releases.
    func runServiceCommand(_ op: HubLifecycleOperation, _ arguments: [String],
                                   completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        let action = arguments.last ?? "unknown"
        HubAppLog.shared.record("service.requested", category: "service",
                                fields: ["action": action])
        op.service(arguments) { [self] result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    HubAppLog.shared.record("service.completed", category: "service",
                                            fields: ["action": action])
                    completion(.success(()))
                case let .failure(error):
                    HubAppLog.shared.record("service.failed", category: "service", level: "ERROR",
                                            fields: [
                                                "action": action,
                                                "error_code": HubAppLog.errorCode(error)
                                            ])
                    self.reportServiceFailure(error) { completion(.failure($0)) }
                }
            }
        }
    }

    // MARK: Lifecycle admission (R-E1F6-1)

    func makeOperation(_ token: HubLifecycleToken) -> HubLifecycleOperation {
        HubLifecycleOperation(token: token, authority: lifecycle,
                              commandRunner: commandRunner, serviceRunner: serviceRunner,
                              owedRestart: owedRestart)
    }

    static func refusalCode(_ refusal: HubLifecycleRefusal) -> String {
        switch refusal {
        case let .busy(family): return "busy_" + family.letter
        case .deleting: return "deleting"
        case .deleted: return "deleted"
        case .closing: return "closing"
        case .closed: return "closed"
        }
    }

    /// Admission before the first operational effect: acquires the owner or reports the
    /// refusal. A refused foreground request is not queued.
    func admit(_ family: HubLifecycleFamily,
                       phase: String = "admitted",
                       barrier: (@Sendable () -> Void)? = nil,
                       refused: (HubLifecycleRefusal) -> Void) -> HubLifecycleOperation? {
        switch lifecycle.acquire(family, phase: phase, installingBarrier: barrier) {
        case let .success(token):
            return makeOperation(token)
        case let .failure(refusal):
            HubAppLog.shared.record("lifecycle.refused", category: "service", level: "WARN",
                                    fields: ["family": family.letter, "reason": Self.refusalCode(refusal)])
            refused(refusal)
            return nil
        }
    }

    func admit<Value>(_ family: HubLifecycleFamily,
                              phase: String = "admitted",
                              completion: (Result<Value, Error>) -> Void) -> HubLifecycleOperation? {
        admit(family, phase: phase, refused: { completion(.failure(HubActionError.lifecycleRefused($0))) })
    }

    /// Writes a preference only while the lifecycle is open (appearance, frame autosave).
    func performPreferenceWrite(_ body: () -> Void) -> Bool {
        lifecycle.performPreferenceWrite(body)
    }

    /// Controller-managed startup coordination: stale import directories are removed
    /// before the interface is offered, under the existing per-directory ownership.
    @discardableResult
    func runStartupCleanup() -> Int {
        guard !previewMode, lifecycle.capabilities.state == .open else { return 0 }
        let result = staleImportCleaner()
        if result.removed > 0 {
            HubAppLog.shared.record("temporary_files.removed", category: "history_import",
                                    fields: ["directories": String(result.removed)])
        }
        return result.removed
    }

    /// Accepted termination: no later admission, queued reconciliation dropped, prepared
    /// migration sessions closed.
    @discardableResult
    func beginClosing() -> HubLifecycleAuthority.ClosingEntry {
        let entry = lifecycle.beginClosing()
        guard case .entered = entry else { return entry }
        discardDeferredReconciles()
        closeRegisteredMigrationSessions()
        return entry
    }

    /// Termination is happening: observers shut down and the closed state is final.
    func completeClosing() {
        lifecycle.markClosed()
        statusLifecycle.shutdown()
        closeRegisteredMigrationSessions()
    }

    /// Calls back once, when no owner is held and no restart is owed.
    func whenLifecycleSettled(_ callback: @escaping @Sendable () -> Void) {
        lifecycle.whenIdle { [self] in serviceRunner.whenRestartDutySettled(callback) }
    }

    // MARK: Prepared migration sessions

    var isServiceInstalled: Bool {
        serviceInstalledOverride ?? launchAgent?.isInstalled ?? false
    }

    var configPath: URL {
        if let configuredConfigPath { return configuredConfigPath }
        return homeDirectory
            .appendingPathComponent("Library/Application Support/Tesatlas Hub", isDirectory: true)
            .appendingPathComponent("config.toml")
    }

    var dataDirectory: URL {
        configuredDataDirectory
            ?? configPath.deletingLastPathComponent().appendingPathComponent("data", isDirectory: true)
    }

    /// M06-T04: the configuration and data folder the Backups and Devices sections use.
    var maintenanceConfigPath: URL { configPath }
    var maintenanceDataDirectory: URL { dataDirectory }

    func readBackupFailureAlerts(completion: @escaping @Sendable ([HubBackupFailureAlerts.Run]) -> Void) {
        runMaintenanceCommand(["config-data-directory"]) { result in
            guard let output = try? result.get(),
                  let path = HubBackupStatus.jsonObject(output)?["dataDirectory"] as? String,
                  path.hasPrefix("/") else { completion([]); return }
            HubBackupFailureAlerts(dataDirectory: URL(fileURLWithPath: path, isDirectory: true))
                .readPending(completion: completion)
        }
    }

    /// M06-T04: one Hub command against this Hub's configuration (`backup-status`,
    /// `backup-now`, `control paired-devices`, `control revoke-device`). The answer
    /// comes back on the main queue. Preview mode runs nothing.
    func runMaintenanceCommand(_ arguments: [String],
                               completion: @escaping @MainActor @Sendable (Result<String, Error>) -> Void) {
        guard !previewMode else {
            DispatchQueue.main.async { completion(.failure(HubActionError.preview)) }
            return
        }
        commandRunner.run(arguments: ["--config", configPath.path] + arguments) { result in
            DispatchQueue.main.async { completion(result) }
        }
    }

    static func logTail(of url: URL, maximumBytes: Int) -> String? {
        HubAppLog.regularFileTail(of: url, maximumBytes: maximumBytes)
    }

}
