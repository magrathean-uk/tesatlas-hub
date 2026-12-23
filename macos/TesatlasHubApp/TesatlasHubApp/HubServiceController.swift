// SPDX-License-Identifier: AGPL-3.0-only

import Darwin
import Foundation

// MARK: - Service lifecycle

enum HubServiceAction: Equatable {
    case start
    case stop
    case pause
    case restart
    case remove
    case delete
}

enum HubServiceLoadState {
    case loaded
    case unloaded
    case unknown(Error)
}

extension HubServiceLoadState: HubQuiescenceReporting {
    var pendingQuiescence: HubChildQuiescence? {
        guard case let .unknown(error) = self else { return nil }
        return HubActionError.pendingQuiescence(of: error)
    }
}

/// The outcome of a restart duty that followed a failed action (section 2.3.11.1).
struct HubServiceRestartReport: LocalizedError {
    enum Outcome: Equatable {
        case restarted(appliesNewDefinition: Bool)
        case unconfirmed
    }

    let original: Error
    let outcome: Outcome
    /// The error of the recovery step that could not complete, when its command may still be running (F7-2).
    var recoveryFailure: Error?

    var errorDescription: String? {
        let first = original.localizedDescription
        switch outcome {
        case let .restarted(appliesNewDefinition):
            var text = first + " " + HubL10n.text("hub.service.restarted_after_failure",
                                                    fallback: "The Hub was started again.")
            if appliesNewDefinition {
                text += " " + HubL10n.text("hub.service.restart_applies_new_definition",
                                           fallback: "Restart Hub applies the new definition.")
            }
            return text
        case .unconfirmed:
            return first + " " + HubL10n.text("hub.service.restart_unconfirmed",
                                              fallback: "The restart could not be confirmed.")
        }
    }

    var isUnconfirmed: Bool { outcome == .unconfirmed }
}

enum HubReconcileOutcome {
    case completed
    case writerFailed(Error)
    case restartFailed(Error)
    /// The loaded-state query failed, perhaps with a process that may still run (F8-4). A
    /// restart may still be owed.
    case stateCheckFailed(Error)
}

extension HubReconcileOutcome: HubQuiescenceReporting {
    var pendingQuiescence: HubChildQuiescence? {
        switch self {
        case let .restartFailed(error), let .stateCheckFailed(error): return HubActionError.pendingQuiescence(of: error)
        case .completed, .writerFailed: return nil
        }
    }
}

/// Every call carries the owner it acts for (R-E1F6-3): the held restart record belongs
/// to the owner that made it, and no other owner can consume or clear it.
protocol HubServiceControlling: Sendable {
    func loadedState(completion: @escaping @Sendable (HubServiceLoadState) -> Void)
    func run(arguments: [String], owner: HubLifecycleToken,
             completion: @escaping @Sendable (Result<String, Error>) -> Void)
    /// The typed recovery of a pause site (section 2.3.11.1 step 3): one attempt for the
    /// owner's held record, then the record is cleared. With none, one showing the job
    /// unloaded, or one that belongs to another owner, nothing is issued and the result
    /// is an empty success.
    func recoverAfterPause(owner: HubLifecycleToken,
                           completion: @escaping @Sendable (Result<String, Error>) -> Void)
    /// Clears the owner's held record without a command (the custody site's refused start).
    func releaseRestartRecord(owner: HubLifecycleToken)
    /// Whether the held record belongs to this owner.
    func restartRecordHeld(by owner: HubLifecycleToken) -> Bool
    func deleteHubAndData(owner: HubLifecycleToken,
                          completion: @escaping @Sendable (Result<HubDataRemovalReport, Error>) -> Void)
    /// Launch-time reconciliation of the service file (D-E7) as one complete lifecycle
    /// operation: the writer step, and a restart only of a changed, loaded job. It adds
    /// no work once Delete Hub and Data owns the lifecycle.
    func reconcile(owner: HubLifecycleToken,
                   ensure: @escaping @Sendable () throws -> HubLaunchAgentChange,
                   completion: @escaping @Sendable (HubReconcileOutcome) -> Void)
    /// A held record showing the job loaded, or an action still owing its restart.
    var restartDutyOutstanding: Bool { get }
    /// Calls back once, immediately when nothing is outstanding.
    func whenRestartDutySettled(_ callback: @escaping @Sendable () -> Void)
}

/// A wall-clock share on the controller's injected monotonic clock. Synchronous
/// writer and log work is excluded: it extends the share by the time it took.
///
/// Confined to the lifecycle queue: every step that reads or extends it runs inside `execute`.
private final class HubServiceShare: @unchecked Sendable {
    private(set) var deadline: TimeInterval

    init(deadline: TimeInterval) { self.deadline = deadline }

    func excludeSynchronousWork<T>(clock: () -> TimeInterval, _ work: () throws -> T) rethrows -> T {
        let started = clock()
        defer { deadline += max(0, clock() - started) }
        return try work()
    }
}

/// The action-start share begins when the first `bootstrap` or `kickstart` is about to
/// run, and the final `print` belongs to the same share.
///
/// Confined to the lifecycle queue, as `HubServiceShare` is.
private final class HubServiceStartShare: @unchecked Sendable {
    private var share: HubServiceShare?

    func current(clock: () -> TimeInterval) -> HubServiceShare {
        if let share { return share }
        let created = HubServiceShare(deadline: clock() + HubLaunchAgentContract.replaceActionStartShare)
        share = created
        return created
    }
}

/// Whether one start or restart still owes the job it stopped a new start.
///
/// Confined to the lifecycle queue, as `HubServiceShare` is.
private final class HubServiceOwnDuty: @unchecked Sendable {
    var owing = false
}

/// The unload poll reached its deadline (or the end of its share).
private struct HubServiceStopDeadline: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

/// `stateLock` guards every stored variable; the rest is constant.
final class LaunchctlServiceController: HubServiceControlling, @unchecked Sendable {
    private let agent: HubLaunchAgentManaging
    private let launchctl: HubLaunchctlRunning
    private let preflight: @Sendable (@escaping @Sendable (Result<String, Error>) -> Void) -> Void
    private let dataRemover: HubDataRemoving?
    private let clock: @Sendable () -> TimeInterval
    private let schedule: @Sendable (TimeInterval, @escaping @Sendable () -> Void) -> Void
    private let execute: @Sendable (@escaping @Sendable () -> Void) -> Void
    private let domain: String
    private let service: String
    private let plistPath: String

    private let stateLock = NSLock()
    /// The restart record: nil none; true the job was loaded before the first stop.
    private var heldRecord: Bool?
    /// The owner that made the held record. Only that owner may consume or clear it.
    private var heldOwner: HubLifecycleToken?
    private var actionsOwingRestart = 0
    private var settledCallbacks: [@Sendable () -> Void] = []
    /// Complete lifecycle operations run one at a time, in submission order: no
    /// operation's callbacks interleave with another's.
    private var queuedOperations: [@Sendable (@escaping @Sendable () -> Void) -> Void] = []
    private var operationActive = false
    /// Delete Hub and Data owns the lifecycle from its start until it is refused; after
    /// it completes the lifecycle stays its own.
    private var deletionOwned = false

    init(agent: HubLaunchAgentManaging,
         launchctl: HubLaunchctlRunning = HubLaunchctlRunner(),
         preflight: @escaping @Sendable (@escaping @Sendable (Result<String, Error>) -> Void) -> Void = { completion in
             completion(.failure(HubActionError.commandFailed("The Hub checks are not configured.")))
         },
         dataRemover: HubDataRemoving? = nil,
         uid: uid_t = getuid(),
         plist: URL = URL(fileURLWithPath: NSHomeDirectory())
             .appendingPathComponent("Library/LaunchAgents/\(HubLaunchAgentContract.plistName)"),
         clock: @escaping @Sendable () -> TimeInterval = { ProcessInfo.processInfo.systemUptime },
         schedule: @escaping @Sendable (TimeInterval, @escaping @Sendable () -> Void) -> Void = { delay, action in
             DispatchQueue.global(qos: .userInitiated).asyncAfter(deadline: .now() + delay, execute: action)
         },
         queue: DispatchQueue = DispatchQueue(label: "eu.tesatlas.hub.service-lifecycle"),
         executor: (@Sendable (@escaping @Sendable () -> Void) -> Void)? = nil) {
        self.agent = agent
        self.launchctl = launchctl
        self.preflight = preflight
        self.dataRemover = dataRemover
        self.clock = clock
        self.schedule = schedule
        self.execute = executor ?? { queue.async(execute: $0) }
        domain = "gui/\(uid)"
        service = "gui/\(uid)/\(HubLaunchAgentContract.label)"
        plistPath = plist.path
    }

    // MARK: Plan table

    /// The launchctl commands of one row of the plan (the writer call and the unload poll
    /// are the controller's own steps and are not listed).
    static func commandPlan(action: HubServiceAction,
                            loaded: Bool,
                            plistChanged: Bool,
                            domain: String,
                            service: String,
                            plist: String) -> [[String]] {
        switch action {
        case .start:
            if !loaded { return [["enable", service], ["bootstrap", domain, plist]] }
            return plistChanged
                ? [["enable", service], ["bootout", service], ["bootstrap", domain, plist]]
                // RunAtLoad + KeepAlive starts an unloaded job during bootstrap; a loaded,
                // unchanged job is only kicked.
                : [["enable", service], ["kickstart", service]]
        case .restart:
            return loaded
                ? [["enable", service], ["bootout", service], ["bootstrap", domain, plist]]
                : [["enable", service], ["bootstrap", domain, plist]]
        case .stop:
            return loaded ? [["disable", service], ["bootout", service]] : [["disable", service]]
        case .pause:
            return loaded ? [["bootout", service]] : []
        case .remove:
            return loaded ? [["bootout", service], ["enable", service]] : [["enable", service]]
        case .delete:
            return loaded
                ? [["disable", service], ["bootout", service], ["enable", service]]
                : [["disable", service], ["enable", service]]
        }
    }

    static func isKnownUnloadedPrintFailure(status: Int32, output: String, service: String) -> Bool {
        guard status == 113, let label = service.split(separator: "/").last else { return false }
        let expected = "Could not find service \"\(label)\" in domain for user gui: \(getuid())"
        return output.split(whereSeparator: \Character.isNewline).contains {
            $0.trimmingCharacters(in: .whitespacesAndNewlines) == expected
        }
    }

    // MARK: HubCommandRunning

    func run(arguments: [String], owner: HubLifecycleToken,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        let action: HubServiceAction
        switch arguments.last {
        case "start": action = .start
        case "stop": action = .stop
        case "pause": action = .pause
        case "restart": action = .restart
        case "remove": action = .remove
        default:
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.DevelopmentHubRuntime.472.142", fallback: "Unknown service action."))))
            return
        }
        let once = HubCompletionOnce(completion)
        serialized { [self] finished in
            let done: @Sendable (Result<String, Error>) -> Void = { once.complete($0); finished() }
            // Another owner's restart record is never touched: nothing is issued.
            guard recordAllows(owner) else { done(.failure(Self.recordHeldElsewhere)); return }
            switch action {
            case .start, .restart: runReplace(action, owner: owner, completion: done)
            case .stop: runStop(owner: owner, completion: done)
            case .pause: runPause(owner: owner, completion: done)
            case .remove: runRemove(owner: owner, completion: done)
            case .delete: finished()
            }
        }
    }

    private static var recordHeldElsewhere: Error {
        HubActionError.commandFailed(
            HubL10n.text("hub.lifecycle.record_held_elsewhere",
                         fallback: "Another Hub operation is holding the service. Nothing was changed."))
    }

    /// A record held by another owner stays that owner's.
    private func recordAllows(_ owner: HubLifecycleToken) -> Bool {
        stateLock.lock(); defer { stateLock.unlock() }
        return heldRecord == nil || heldOwner == owner
    }

    func restartRecordHeld(by owner: HubLifecycleToken) -> Bool {
        stateLock.lock(); defer { stateLock.unlock() }
        return heldRecord != nil && heldOwner == owner
    }

    // MARK: Operation gate

    /// Queues one complete lifecycle operation. It starts, on the lifecycle queue, only
    /// when every earlier operation has called `finished`; `finished` runs after the
    /// operation's own completion has been delivered.
    private func serialized(_ operation: @escaping @Sendable (_ finished: @escaping @Sendable () -> Void) -> Void) {
        stateLock.lock()
        queuedOperations.append(operation)
        let startNow = !operationActive
        if startNow { operationActive = true }
        stateLock.unlock()
        if startNow { advanceOperations() }
    }

    private func advanceOperations() {
        stateLock.lock()
        guard !queuedOperations.isEmpty else {
            operationActive = false
            stateLock.unlock()
            return
        }
        let next = queuedOperations.removeFirst()
        stateLock.unlock()
        let gate = HubCompletionOnce<Void> { [self] _ in advanceOperations() }
        execute { next { gate.complete(()) } }
    }

    private var isDeletionOwned: Bool {
        stateLock.lock(); defer { stateLock.unlock() }
        return deletionOwned
    }

    private func setDeletionOwned(_ owned: Bool) {
        stateLock.lock(); deletionOwned = owned; stateLock.unlock()
    }

    func reconcile(owner: HubLifecycleToken,
                   ensure: @escaping @Sendable () throws -> HubLaunchAgentChange,
                   completion: @escaping @Sendable (HubReconcileOutcome) -> Void) {
        let once = HubCompletionOnce(completion)
        serialized { [self] finished in
            let done: @Sendable (HubReconcileOutcome) -> Void = { once.complete($0); finished() }
            guard !isDeletionOwned, recordAllows(owner) else { done(.completed); return }
            let change: HubLaunchAgentChange
            do { change = try ensure() } catch { done(.writerFailed(error)); return }
            guard change != .unchanged else { done(.completed); return }
            queryLoaded(HubServiceShare(deadline: clock() + HubLaunchAgentContract.launchctlRunLimit)) { [self] queried in
                switch queried {
                case let .failure(error):
                    // An unknown state changes nothing, and the job may still run the older file.
                    done(.stateCheckFailed(error))
                case .success(false):
                    // An unloaded job is never started here; it reads the new file when it is.
                    done(.completed)
                case .success(true):
                    runReplace(.restart, owner: owner) { result in
                        if case let .failure(error) = result { done(.restartFailed(error)); return }
                        done(.completed)
                    }
                }
            }
        }
    }

    func loadedState(completion: @escaping @Sendable (HubServiceLoadState) -> Void) {
        execute { [self] in
            queryLoaded(HubServiceShare(deadline: clock() + HubLaunchAgentContract.launchctlRunLimit)) { result in
                switch result {
                case .success(true): completion(.loaded)
                case .success(false): completion(.unloaded)
                case let .failure(error): completion(.unknown(error))
                }
            }
        }
    }

    // MARK: Restart duty bookkeeping

    var restartDutyOutstanding: Bool {
        stateLock.lock(); defer { stateLock.unlock() }
        return heldRecord == true || actionsOwingRestart > 0
    }

    func whenRestartDutySettled(_ callback: @escaping @Sendable () -> Void) {
        stateLock.lock()
        let outstanding = heldRecord == true || actionsOwingRestart > 0
        if outstanding { settledCallbacks.append(callback) }
        stateLock.unlock()
        if !outstanding { callback() }
    }

    func releaseRestartRecord(owner: HubLifecycleToken) {
        stateLock.lock()
        let mine = heldRecord == nil || heldOwner == owner
        stateLock.unlock()
        guard mine else { return }
        setHeldRecord(nil, owner: nil)
    }

    private func setHeldRecord(_ record: Bool?, owner: HubLifecycleToken?) {
        stateLock.lock()
        heldRecord = record
        heldOwner = record == nil ? nil : owner
        stateLock.unlock()
        notifyIfSettled()
    }

    private var currentRecord: Bool? {
        stateLock.lock(); defer { stateLock.unlock() }
        return heldRecord
    }

    private func beginOwingRestart() {
        stateLock.lock(); actionsOwingRestart += 1; stateLock.unlock()
    }

    private func endOwingRestart() {
        stateLock.lock(); actionsOwingRestart -= 1; stateLock.unlock()
        notifyIfSettled()
    }

    private func notifyIfSettled() {
        stateLock.lock()
        let outstanding = heldRecord == true || actionsOwingRestart > 0
        let callbacks = outstanding ? [] : settledCallbacks
        if !outstanding { settledCallbacks.removeAll() }
        stateLock.unlock()
        callbacks.forEach { $0() }
    }

    // MARK: launchctl steps

    private func command(_ arguments: [String], share: HubServiceShare,
                         completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        let remaining = share.deadline - clock()
        guard remaining > 0 else {
            completion(.failure(HubActionError.commandTimedOut))
            return
        }
        launchctl.run(arguments: arguments,
                      timeout: min(HubLaunchAgentContract.launchctlRunLimit, remaining)) { [execute] result in
            execute { completion(result) }
        }
    }

    private func queryLoaded(_ share: HubServiceShare,
                             completion: @escaping @Sendable (Result<Bool, Error>) -> Void) {
        command(["print", service], share: share) { [service] result in
            switch result {
            case .success: completion(.success(true))
            case let .failure(error):
                if case let HubActionError.commandExited(status, output) = error,
                   Self.isKnownUnloadedPrintFailure(status: status, output: output, service: service) {
                    completion(.success(false))
                } else {
                    completion(.failure(error))
                }
            }
        }
    }

    private func stopMessage(persistent: Bool) -> Error {
        var text = HubL10n.text("hub.HubController.1151.476", fallback: "Hub service did not finish stopping.")
        if persistent {
            text += " " + HubL10n.text("hub.service.stop_disabled",
                                       fallback: "The Hub will not start at login.")
        }
        return HubServiceStopDeadline(message: text)
    }

    /// Polls `print` until the service is unloaded: every 0.1 s for the first 10 s, then
    /// every 1 s, ending at `unloadPollDeadline` and never beyond the stop share.
    private func pollUntilUnloaded(share: HubServiceShare,
                                   persistent: Bool,
                                   completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        let started = clock()
        let deadline = min(started + HubLaunchAgentContract.unloadPollDeadline, share.deadline)
        @Sendable func tick() {
            let now = clock()
            guard now < deadline else {
                completion(.failure(stopMessage(persistent: persistent)))
                return
            }
            queryLoaded(HubServiceShare(deadline: min(deadline, share.deadline))) { result in
                switch result {
                case .success(false): completion(.success(()))
                case .success(true):
                    let elapsed = self.clock() - started
                    let spacing = elapsed < 10 ? 0.1 : 1.0
                    self.schedule(min(spacing, max(0.001, deadline - self.clock()))) {
                        self.execute { tick() }
                    }
                case let .failure(error): completion(.failure(error))
                }
            }
        }
        tick()
    }

    // MARK: Stop, pause, remove

    private func runStop(owner: HubLifecycleToken, completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        setHeldRecord(nil, owner: nil)
        let share = HubServiceShare(deadline: clock() + HubLaunchAgentContract.replaceStopShare)
        queryLoaded(share) { [self] result in
            switch result {
            case let .failure(error): completion(.failure(error))
            case let .success(loaded):
                command(["disable", service], share: share) { [self] disabled in
                    if case let .failure(error) = disabled { completion(.failure(error)); return }
                    guard loaded else { completion(.success("")); return }
                    command(["bootout", service], share: share) { [self] result in
                        if case let .failure(error) = result { completion(.failure(error)); return }
                        pollUntilUnloaded(share: share, persistent: true) { polled in
                            completion(polled.map { "" })
                        }
                    }
                }
            }
        }
    }

    private func runPause(owner: HubLifecycleToken, completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        let share = HubServiceShare(deadline: clock() + HubLaunchAgentContract.replaceStopShare)
        queryLoaded(share) { [self] result in
            switch result {
            case let .failure(error): completion(.failure(error))
            case let .success(loaded):
                if currentRecord == nil { setHeldRecord(loaded, owner: owner) }
                guard loaded else { completion(.success("")); return }
                command(["bootout", service], share: share) { [self] result in
                    if case let .failure(error) = result { completion(.failure(error)); return }
                    pollUntilUnloaded(share: share, persistent: false) { polled in
                        completion(polled.map { "" })
                    }
                }
            }
        }
    }

    private func runRemove(owner: HubLifecycleToken, completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        setHeldRecord(nil, owner: nil)
        let share = HubServiceShare(deadline: clock() + HubLaunchAgentContract.replaceStopShare)
        let finish: @Sendable () -> Void = { [self] in
            command(["enable", service], share: share) { [self] result in
                if case let .failure(error) = result { completion(.failure(error)); return }
                do {
                    try agent.removeInstalled()
                    completion(.success(""))
                } catch {
                    completion(.failure(error))
                }
            }
        }
        queryLoaded(share) { [self] result in
            switch result {
            case let .failure(error): completion(.failure(error))
            case let .success(loaded):
                guard loaded else { finish(); return }
                command(["bootout", service], share: share) { [self] result in
                    if case let .failure(error) = result { completion(.failure(error)); return }
                    pollUntilUnloaded(share: share, persistent: false) { polled in
                        switch polled {
                        case .success: finish()
                        case let .failure(error): completion(.failure(error))
                        }
                    }
                }
            }
        }
    }

    // MARK: Start and restart (RD1)

    private func runReplace(_ action: HubServiceAction,
                            owner: HubLifecycleToken,
                            completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        let heldAtStart = currentRecord
        // Own duty: this action found the job loaded and plans to stop it.
        let duty = HubServiceOwnDuty()
        let finish: @Sendable (Result<String, Error>) -> Void = { [self] result in
            let record = heldAtStart ?? (duty.owing ? true : nil)
            let settle: @Sendable (Result<String, Error>) -> Void = { [self] final in
                setHeldRecord(nil, owner: nil)
                if duty.owing { endOwingRestart(); duty.owing = false }
                completion(final)
            }
            guard case let .failure(original) = result, record == true else {
                settle(result)
                return
            }
            // Every return path of a recorded-loaded action runs one recovery first.
            runRecovery(original: original) { settle(.failure($0)) }
        }

        let change: HubLaunchAgentChange
        do {
            change = try agent.ensureInstalled(requireConfig: true)
        } catch {
            finish(.failure(error))
            return
        }
        preflight { [self] preflightResult in
            execute { [self] in
                if case let .failure(error) = preflightResult {
                    finish(.failure(Self.preflightFailure(error)))
                    return
                }
                let stopShare = HubServiceShare(deadline: clock() + HubLaunchAgentContract.replaceStopShare)
                queryLoaded(stopShare) { [self] queried in
                    switch queried {
                    case let .failure(error): finish(.failure(error))
                    case let .success(loaded):
                        // A held pause record already stopped the job: never a second bootout.
                        let plan = Self.commandPlan(action: action, loaded: loaded,
                                                    plistChanged: change != .unchanged && heldAtStart == nil,
                                                    domain: domain, service: service, plist: plistPath)
                        if loaded, heldAtStart == nil, plan.contains(where: { $0.first == "bootout" }) {
                            duty.owing = true
                            beginOwingRestart()
                        }
                        let startShare = HubServiceStartShare()
                        executeReplacePlan(plan, index: 0, stopShare: stopShare, startShare: startShare) { [self] result in
                            switch result {
                            case .success:
                                finalPrint(startShare.current(clock: clock)) { finish($0.map { "" }) }
                            case let .failure(error): finish(.failure(error))
                            }
                        }
                    }
                }
            }
        }
    }

    private func finalPrint(_ share: HubServiceShare, completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        queryLoaded(share) { result in
            switch result {
            case .success(true): completion(.success(()))
            case .success(false):
                completion(.failure(HubActionError.commandFailed(
                    HubL10n.text("hub.service.not_loaded_after_start",
                                 fallback: "The Hub service did not load."))))
            case let .failure(error): completion(.failure(error))
            }
        }
    }

    /// `bootstrap` and `kickstart` belong to the action-start share; everything before them
    /// (including the unload poll) to the stop share. `prepareLogsForBootstrap` runs
    /// immediately before each `bootstrap`.
    private func executeReplacePlan(_ plan: [[String]], index: Int,
                                    stopShare: HubServiceShare, startShare: HubServiceStartShare,
                                    completion: @escaping @Sendable (Result<Void, Error>) -> Void) {
        guard index < plan.count else { completion(.success(())); return }
        let step = plan[index]
        let isStartPhase = step.first == "bootstrap" || step.first == "kickstart"
        if step.first == "bootstrap" {
            // Synchronous log work comes before the start share begins.
            do { try agent.prepareLogsForBootstrap() } catch {
                completion(.failure(error))
                return
            }
        }
        let share = isStartPhase ? startShare.current(clock: clock) : stopShare
        command(step, share: share) { [self] result in
            if case let .failure(error) = result { completion(.failure(error)); return }
            let next: @Sendable () -> Void = { [self] in
                executeReplacePlan(plan, index: index + 1, stopShare: stopShare,
                                   startShare: startShare, completion: completion)
            }
            guard step.first == "bootout" else { next(); return }
            pollUntilUnloaded(share: stopShare, persistent: false) { polled in
                switch polled {
                case .success: next()
                case let .failure(error): completion(.failure(error))
                }
            }
        }
    }

    private static func preflightFailure(_ error: Error) -> Error {
        // F7-2: the preflight is a Hub CLI child; the message must not hide that it may still run.
        HubActionError.keepingQuiescence(of: error, in: HubActionError.commandFailed(
            HubL10n.format("hub.service.preflight_failed",
                           fallback: "The Hub did not start because its checks failed: %1$@",
                           arguments: [String(describing: HubActionError.settingQuiescenceAside(error).localizedDescription)])
        ))
    }

    // MARK: Recovery (section 2.3.11.1 step 3)

    /// One recovery attempt in its own share: never `ensureInstalled`, never the preflight.
    /// `print`; loaded: `kickstart -k`; unloaded: `enable`, logs, `bootstrap`; then one `print`.
    private func runRecovery(original: Error, completion: @escaping @Sendable (Error) -> Void) {
        let share = HubServiceShare(deadline: clock() + HubLaunchAgentContract.replaceRecoveryShare)
        let settle: @Sendable (Result<Bool, Error>) -> Void = { result in
            switch result {
            case let .success(usedKickstart):
                completion(HubServiceRestartReport(original: original,
                                                   outcome: .restarted(appliesNewDefinition: usedKickstart)))
            case let .failure(error):
                completion(HubServiceRestartReport(original: original, outcome: .unconfirmed, recoveryFailure: error))
            }
        }
        queryLoaded(share) { [self] queried in
            switch queried {
            case let .failure(error): settle(.failure(error))
            case .success(true):
                command(["kickstart", "-k", service], share: share) { [self] result in
                    if case let .failure(error) = result { settle(.failure(error)); return }
                    finalPrint(share) { settle($0.map { true }) }
                }
            case .success(false):
                command(["enable", service], share: share) { [self] result in
                    if case let .failure(error) = result { settle(.failure(error)); return }
                    do {
                        try share.excludeSynchronousWork(clock: clock) { try agent.prepareLogsForBootstrap() }
                    } catch { settle(.failure(error)); return }
                    command(["bootstrap", domain, plistPath], share: share) { [self] result in
                        if case let .failure(error) = result { settle(.failure(error)); return }
                        finalPrint(share) { settle($0.map { false }) }
                    }
                }
            }
        }
    }

    func recoverAfterPause(owner: HubLifecycleToken,
                           completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        let once = HubCompletionOnce(completion)
        serialized { [self] finished in
            let done: @Sendable (Result<String, Error>) -> Void = { once.complete($0); finished() }
            // Another owner's record is neither consumed nor cleared.
            guard recordAllows(owner) else { done(.success("")); return }
            guard currentRecord == true else {
                setHeldRecord(nil, owner: nil)
                done(.success(""))
                return
            }
            beginOwingRestart()
            runRecovery(original: HubActionError.commandFailed("")) { [self] outcome in
                setHeldRecord(nil, owner: nil)
                endOwingRestart()
                guard let report = outcome as? HubServiceRestartReport else {
                    done(.failure(outcome))
                    return
                }
                switch report.outcome {
                case .restarted:
                    done(.success(HubL10n.text("hub.service.restarted_after_failure",
                                               fallback: "The Hub was started again.")))
                case .unconfirmed:
                    done(.failure(report))
                }
            }
        }
    }

    // MARK: Delete Hub and Data (section 2.3.10.4)

    func deleteHubAndData(owner: HubLifecycleToken,
                          completion: @escaping @Sendable (Result<HubDataRemovalReport, Error>) -> Void) {
        let once = HubCompletionOnce(completion)
        serialized { [self] finished in
            // From here no reconciliation adds work and no restart duty is held.
            setDeletionOwned(true)
            runDelete { [self] result in
                if case .failure = result { setDeletionOwned(false) }
                once.complete(result)
                finished()
            }
        }
    }

    private func runDelete(completion: @escaping @Sendable (Result<HubDataRemovalReport, Error>) -> Void) {
        guard let dataRemover else {
            completion(.failure(HubActionError.preview))
            return
        }
        setHeldRecord(nil, owner: nil)
        // 1. Read-only checks: no launchctl command, no file change.
        do {
            _ = try dataRemover.check()
            try agent.validateRemovable()
        } catch {
            completion(.failure(error))
            return
        }
        let share = HubServiceShare(deadline: clock() + HubLaunchAgentContract.replaceStopShare)
        let stopFailed: @Sendable (Error) -> Error = { error in
            HubActionError.keepingQuiescence(of: error, in: HubActionError.commandFailed(
                HubL10n.format("hub.dataRemoval.stop_failed",
                               fallback: "The background service could not be stopped (%1$@). Nothing was deleted.",
                               arguments: [String(describing: HubActionError.settingQuiescenceAside(error).localizedDescription)])))
        }
        let staysOff: @Sendable (Error) -> Error = { error in
            HubActionError.keepingQuiescence(of: error, in: HubActionError.commandFailed(
                HubActionError.settingQuiescenceAside(stopFailed(error)).localizedDescription + " "
                    + HubL10n.text("hub.service.stop_disabled", fallback: "The Hub will not start at login.")))
        }
        // The job was loaded and nothing was deleted, so it is made to start at login again.
        let refuseLoadedJob: @Sendable (Error) -> Void = { [self] error in
            command(["enable", service],
                    share: HubServiceShare(deadline: clock() + HubLaunchAgentContract.launchctlRunLimit)) { enabled in
                guard case let .failure(enableError) = enabled else { completion(.failure(stopFailed(error))); return }
                completion(.failure(HubActionError.keepingQuiescence(of: enableError, in: staysOff(error))))
            }
        }
        // 2. Persistent stop: disable, print, conditional bootout, bounded poll.
        command(["disable", service], share: share) { [self] disabled in
            if case let .failure(error) = disabled { completion(.failure(stopFailed(error))); return }
            queryLoaded(share) { [self] queried in
                switch queried {
                case let .failure(error): completion(.failure(staysOff(error)))
                case let .success(loaded):
                    let afterStop: @Sendable () -> Void = { [self] in removePlistThenData(share: share, completion: completion) }
                    guard loaded else { afterStop(); return }
                    command(["bootout", service], share: share) { [self] result in
                        if case let .failure(error) = result { refuseLoadedJob(error); return }
                        pollUntilUnloaded(share: share, persistent: false) { polled in
                            switch polled {
                            case .success: afterStop()
                            case let .failure(error) where error is HubServiceStopDeadline:
                                completion(.failure(HubActionError.commandFailed(
                                    error.localizedDescription + " " + HubL10n.text(
                                        "hub.dataRemoval.deadline_nothing_deleted",
                                        fallback: "Nothing was deleted. The Hub will not start at login. Try again in a few minutes."))))
                            case let .failure(error):
                                refuseLoadedJob(error)
                            }
                        }
                    }
                }
            }
        }
    }

    private func removePlistThenData(share: HubServiceShare,
                                     completion: @escaping @Sendable (Result<HubDataRemovalReport, Error>) -> Void) {
        guard let dataRemover else { completion(.failure(HubActionError.preview)); return }
        // 3. The plist goes before any data.
        do { try agent.removeInstalled() } catch {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.format("hub.dataRemoval.plist_failed",
                               fallback: "The Hub is stopped and will not start at login, but its background service file could not be removed (%1$@). Nothing was deleted.",
                               arguments: [String(describing: error.localizedDescription)]))))
            return
        }
        // 4. Second check, now that nothing writes into the folders.
        let plan: HubDataRemovalPlan
        do { plan = try dataRemover.check() } catch {
            let reason = (error as? HubDataRemovalRefusal)?.clause ?? error.localizedDescription
            completion(.failure(HubActionError.commandFailed(
                HubL10n.format("hub.dataRemoval.second_check",
                               fallback: "The background service was removed, but no data was deleted, because %1$@. Start Hub sets the service up again.",
                               arguments: [String(describing: reason)]))))
            return
        }
        // 5. The data step.
        let removed = dataRemover.delete(plan)
        // 6. Final enable, after plist removal; failure is a warning.
        command(["enable", service], share: HubServiceShare(deadline: clock() + HubLaunchAgentContract.launchctlRunLimit)) { result in
            var report = removed
            if case .failure = result {
                report.warnings.append(HubDataRemovalReport.finalEnableFailedWarning)
            }
            completion(.success(report))
        }
    }
}
