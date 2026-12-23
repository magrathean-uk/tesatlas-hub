// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// Runs `work` on the main thread: at once when already there, otherwise on the main queue.
func onMainThread(_ work: @escaping @MainActor @Sendable () -> Void) {
    if Thread.isMainThread { MainActor.assumeIsolated(work) } else { DispatchQueue.main.async(execute: work) }
}

// MARK: - Lifecycle ownership (R-E1F6-1)

/// The independent owners of the Hub's lifecycle (the inventory's S, T, R, U, D, L, A, G,
/// O, I, V, H and C). At most one is held at a time; every pair, including two of the
/// same family, is forbidden to overlap.
enum HubLifecycleFamily: String, CaseIterable, Equatable {
    case start, stop, restart, remove, delete, reconcile, account, diagnostics, signOut
    case migration, verification, handover, vehicleControl

    var letter: String {
        switch self {
        case .start: return "S"
        case .stop: return "T"
        case .restart: return "R"
        case .remove: return "U"
        case .delete: return "D"
        case .reconcile: return "L"
        case .account: return "A"
        case .diagnostics: return "G"
        case .signOut: return "O"
        case .migration: return "I"
        case .verification: return "V"
        case .handover: return "H"
        case .vehicleControl: return "C"
        }
    }

    /// Launch reconciliation is the only background owner: Quit waits for it.
    var isBackground: Bool { self == .reconcile }

    /// Admitting one of these records an intentional change of the service that a
    /// deferred launch-time reconciliation must not undo (R-E1F6-12).
    var recordsIntentionalChange: Bool { self == .stop || self == .remove || self == .delete }

    var activityName: String {
        switch self {
        case .start: return "starting the Hub"
        case .stop: return "stopping the Hub"
        case .restart: return "restarting the Hub"
        case .remove: return "removing the background service"
        case .delete: return "deleting the Hub and its data"
        case .reconcile: return "checking the background service"
        case .account: return "setting up the Tesla account"
        case .diagnostics: return "running diagnostics"
        case .signOut: return "disconnecting Tesla"
        case .migration: return "preparing or importing history"
        case .verification: return "checking the Hub"
        case .handover: return "starting the Hub after migration"
        case .vehicleControl: return "sending a vehicle command"
        }
    }
}

enum HubLifecycleState: Equatable {
    case open, deleting, deleted, closing, closed
}

/// Why an operation was not admitted. Nothing ran.
enum HubLifecycleRefusal: Error, Equatable {
    case busy(HubLifecycleFamily)
    case deleting
    case deleted
    case closing
    case closed
}

extension HubLifecycleRefusal {
    var userMessage: String {
        switch self {
        case let .busy(family):
            return HubL10n.format("hub.lifecycle.busy",
                                  fallback: "The Hub is busy with another operation (%1$@). Nothing was changed. Try again when it has finished.",
                                  arguments: [family.activityName])
        case .deleting, .deleted:
            return HubL10n.text("hub.dataRemoval.already_started",
                                fallback: "Delete Hub and Data has already started. Nothing was changed.")
        case .closing, .closed:
            return HubL10n.text("hub.lifecycle.closing",
                                fallback: "Tesatlas Hub is quitting. Nothing was changed.")
        }
    }
}

/// The identity of one admitted operation. It can only be made by the authority.
struct HubLifecycleToken: Equatable, Hashable {
    let id: UUID
    /// Monotonically advancing across the authority's acquisitions.
    let generation: UInt64
    let family: HubLifecycleFamily

    fileprivate init(id: UUID, generation: UInt64, family: HubLifecycleFamily) {
        self.id = id
        self.generation = generation
        self.family = family
    }
}

/// An immutable view of the lifecycle that the interface and the termination decision read.
struct HubLifecycleCapabilities: Equatable {
    /// Advances with every change; a consumer ignores a view older than one it has seen.
    let publication: UInt64
    let state: HubLifecycleState
    let owner: HubLifecycleFamily?
    let phase: String?
    /// A child of the owner failed but cannot be shown gone: the owner stays held until it is reaped.
    var childHeld = false

    static let idle = HubLifecycleCapabilities(publication: 0, state: .open, owner: nil, phase: nil)

    /// Whether any service, account, migration or control operation could be admitted now.
    var isIdle: Bool { state == .open && owner == nil }
    var diagnosticsHeld: Bool { owner == .diagnostics }
    /// A foreground owner, or a Delete before its data step, refuses Quit.
    var foregroundOwner: HubLifecycleFamily? { owner.flatMap { $0.isBackground ? nil : $0 } }
    /// F8-2: so does any owner holding a child that cannot be shown gone, background owners included.
    var preventsQuit: Bool { foregroundOwner != nil || state == .deleting || childHeld }
    var observersAdmitted: Bool { state == .open || state == .deleting }
}

/// The one synchronisation domain for admission, phase changes, child registration,
/// terminal transition and release. Held by the application's one `HubController`.
/// `lock` guards every stored variable.
final class HubLifecycleAuthority: @unchecked Sendable {
    enum Terminal: Equatable { case open, deleted }

    enum Event: Equatable {
        case acquired(HubLifecycleFamily, generation: UInt64)
        case refused(HubLifecycleFamily, HubLifecycleRefusal)
        case released(HubLifecycleFamily, generation: UInt64, Terminal)
        case staleIgnored(HubLifecycleFamily, generation: UInt64)
    }

    private final class Entry {
        let token: HubLifecycleToken
        var phase: String
        var children = 0
        /// Children that failed but cannot be shown gone (F6-3); counted in `children` too.
        var held = 0
        var childWaiters: [(atMost: Int, block: () -> Void)] = []
        var settling = false
        var terminal = Terminal.open
        var deliver: (@Sendable () -> Void)?
        init(token: HubLifecycleToken, phase: String) { self.token = token; self.phase = phase }
    }

    private let lock = NSLock()
    private var state = HubLifecycleState.open
    private var entry: Entry?
    private var lastGeneration: UInt64 = 0
    private var publicationCounter: UInt64 = 0
    private var intent: UInt64 = 0
    private var deletionRan = false
    private var observers: [UUID: @MainActor @Sendable (HubLifecycleCapabilities) -> Void] = [:]
    private var idleWaiters: [@Sendable () -> Void] = []
    private var journalStorage: [Event] = []
    /// Called, outside the lock, after every release (the controller drains deferred work).
    var onIdle: (@Sendable () -> Void)? {
        get { lock.lock(); defer { lock.unlock() }; return idleHandler }
        set { lock.lock(); idleHandler = newValue; lock.unlock() }
    }
    private var idleHandler: (@Sendable () -> Void)?

    // MARK: Reading

    var capabilities: HubLifecycleCapabilities {
        lock.lock(); defer { lock.unlock() }
        return capturedLocked()
    }

    var journal: [Event] {
        lock.lock(); defer { lock.unlock() }
        return journalStorage
    }

    /// Advances with every admitted Stop, Remove, Delete and with termination.
    var intentGeneration: UInt64 {
        lock.lock(); defer { lock.unlock() }
        return intent
    }

    /// True once a Delete has run its data step; stays true through closing.
    var deletionCompleted: Bool {
        lock.lock(); defer { lock.unlock() }
        return deletionRan
    }

    func isCurrent(_ token: HubLifecycleToken) -> Bool {
        lock.lock(); defer { lock.unlock() }
        return entry?.token == token && entry?.settling == false
    }

    private func capturedLocked() -> HubLifecycleCapabilities {
        HubLifecycleCapabilities(publication: publicationCounter, state: state,
                                 owner: entry?.token.family, phase: entry?.phase,
                                 childHeld: (entry?.held ?? 0) > 0)
    }

    private func record(_ event: Event) {
        journalStorage.append(event)
        if journalStorage.count > 512 { journalStorage.removeFirst(journalStorage.count - 512) }
    }

    // MARK: Admission

    /// Atomic: the answer and the state change happen under one lock. `barrier` runs under
    /// the lock for a Delete, so a preference write that asks next sees the closed state.
    func acquire(_ family: HubLifecycleFamily,
                 phase: String = "admitted",
                 installingBarrier barrier: (@Sendable () -> Void)? = nil) -> Result<HubLifecycleToken, HubLifecycleRefusal> {
        lock.lock()
        let refusal: HubLifecycleRefusal?
        switch state {
        case .closed: refusal = .closed
        case .closing: refusal = .closing
        case .deleted: refusal = .deleted
        case .deleting: refusal = .deleting
        case .open: refusal = entry.map { .busy($0.token.family) }
        }
        if let refusal {
            record(.refused(family, refusal))
            lock.unlock()
            return .failure(refusal)
        }
        lastGeneration += 1
        let token = HubLifecycleToken(id: UUID(), generation: lastGeneration, family: family)
        entry = Entry(token: token, phase: phase)
        if family == .delete {
            state = .deleting
            barrier?()
        }
        if family.recordsIntentionalChange { intent += 1 }
        record(.acquired(family, generation: token.generation))
        publicationCounter += 1
        let snapshot = capturedLocked()
        lock.unlock()
        publish(snapshot)
        return .success(token)
    }

    /// Moves the current owner to a named phase. False for a stale or settled token.
    @discardableResult
    func advance(_ token: HubLifecycleToken, to phase: String) -> Bool {
        lock.lock()
        guard let entry, entry.token == token, !entry.settling else {
            record(.staleIgnored(token.family, generation: token.generation))
            lock.unlock()
            return false
        }
        entry.phase = phase
        publicationCounter += 1
        let snapshot = capturedLocked()
        lock.unlock()
        publish(snapshot)
        return true
    }

    // MARK: Children

    /// Registers an owned child before it is launched. False (nothing may be launched)
    /// for a stale or settled token.
    func beginChild(_ token: HubLifecycleToken) -> Bool {
        lock.lock(); defer { lock.unlock() }
        guard let entry, entry.token == token, !entry.settling else {
            record(.staleIgnored(token.family, generation: token.generation))
            return false
        }
        entry.children += 1
        return true
    }

    /// The child has finished and can no longer write or schedule another phase.
    func endChild(_ token: HubLifecycleToken) {
        endChild(token, wasHeld: false)
    }

    /// F7-4: a child failed but cannot be shown gone. It stays registered (see `endHeldChild`); the
    /// interface learns of the state so that Quit can say why it is refused.
    func holdChild(_ token: HubLifecycleToken) {
        lock.lock()
        guard let entry, entry.token == token, entry.children > 0 else { lock.unlock(); return }
        entry.held += 1
        publicationCounter += 1
        let snapshot = capturedLocked()
        lock.unlock()
        publish(snapshot)
    }

    /// The held child has been reaped.
    func endHeldChild(_ token: HubLifecycleToken) {
        endChild(token, wasHeld: true)
    }

    private func endChild(_ token: HubLifecycleToken, wasHeld: Bool) {
        lock.lock()
        guard let entry, entry.token == token, entry.children > 0 else { lock.unlock(); return }
        entry.children -= 1
        if wasHeld, entry.held > 0 { entry.held -= 1 }
        let due = entry.childWaiters.filter { $0.atMost >= entry.children }
        entry.childWaiters.removeAll { $0.atMost >= entry.children }
        guard entry.settling, entry.children == 0 else {
            var snapshot: HubLifecycleCapabilities?
            if wasHeld { publicationCounter += 1; snapshot = capturedLocked() }
            lock.unlock()
            if let snapshot { publish(snapshot) }
            due.forEach { $0.block() }
            return
        }
        let release = releaseLocked()
        lock.unlock()
        due.forEach { $0.block() }
        finish(release)
    }

    /// F7-3: calls back once the owner has no registered child beyond the `own` that the caller itself
    /// registered (immediately when that is so, or when the token is no longer the owner's). A caller that
    /// starts the Hub again (the owed recovery, the doctor's resume Start) waits through this, so the Hub is
    /// not started while a child that may still write is outstanding. Other phases of the owner still run.
    func whenChildrenQuiescent(_ token: HubLifecycleToken, besides own: Int = 0, _ block: @escaping @Sendable () -> Void) {
        lock.lock()
        guard let entry, entry.token == token, entry.children > own else { lock.unlock(); block(); return }
        entry.childWaiters.append((atMost: own, block: block))
        lock.unlock()
    }

    func childCount(_ token: HubLifecycleToken) -> Int {
        lock.lock(); defer { lock.unlock() }
        return entry?.token == token ? entry?.children ?? 0 : 0
    }

    // MARK: Settlement

    /// The one terminal transition. The first call for the current token is accepted; the
    /// release waits for every child, then `deliver` runs once after the release. A
    /// stale or duplicate call returns false and runs nothing.
    @discardableResult
    func settle(_ token: HubLifecycleToken,
                terminal: Terminal = .open,
                then deliver: @escaping @Sendable () -> Void) -> Bool {
        lock.lock()
        guard let entry, entry.token == token, !entry.settling else {
            record(.staleIgnored(token.family, generation: token.generation))
            lock.unlock()
            return false
        }
        entry.settling = true
        entry.terminal = terminal
        entry.deliver = deliver
        guard entry.children == 0 else { lock.unlock(); return true }
        let release = releaseLocked()
        lock.unlock()
        finish(release)
        return true
    }

    private struct Release {
        let snapshot: HubLifecycleCapabilities
        let deliver: (@Sendable () -> Void)?
        let waiters: [@Sendable () -> Void]
    }

    private func releaseLocked() -> Release {
        let released = entry!
        entry = nil
        switch (state, released.terminal) {
        case (.deleting, .deleted): state = .deleted; deletionRan = true
        case (.deleting, .open): state = .open
        default: break
        }
        record(.released(released.token.family, generation: released.token.generation, released.terminal))
        publicationCounter += 1
        let waiters = idleWaiters
        idleWaiters = []
        return Release(snapshot: capturedLocked(), deliver: released.deliver, waiters: waiters)
    }

    private func finish(_ release: Release) {
        publish(release.snapshot)
        release.deliver?()
        release.waiters.forEach { $0() }
        onIdle?()
    }

    /// Calls back once, immediately when nothing is owned.
    func whenIdle(_ callback: @escaping @Sendable () -> Void) {
        lock.lock()
        if entry == nil { lock.unlock(); callback(); return }
        idleWaiters.append(callback)
        lock.unlock()
    }

    // MARK: Closing

    /// What `beginClosing` decided, under the one lock that also made the transition.
    enum ClosingEntry: Equatable {
        /// This call closed the lifecycle: nothing is admitted after it. `ownerHeld` says whether a
        /// (background) owner still holds it, which Quit must wait for.
        case entered(ownerHeld: Bool)
        /// Already closing or closed (a second Quit while the first waits): nothing changed.
        case alreadyClosing
        /// A foreground owner holds the lifecycle, a Delete is before its data step, or an owner holds a child that
        /// cannot be shown gone: it stays open.
        case refused
    }

    /// Accepted termination: no later admission, and queued reconciliation is invalidated.
    @discardableResult
    func beginClosing() -> ClosingEntry {
        lock.lock()
        switch state {
        case .closing, .closed: lock.unlock(); return .alreadyClosing
        case .deleting: lock.unlock(); return .refused
        case .open, .deleted:
            // The decision and the transition share this lock: a foreground owner admitted a moment
            // ago refuses the Quit here, whatever an earlier snapshot of the lifecycle said.
            // F8-2: so does an owner of any family that holds a child which cannot be shown gone.
            if let entry, !entry.token.family.isBackground || entry.held > 0 { lock.unlock(); return .refused }
        }
        state = .closing
        intent += 1
        publicationCounter += 1
        let snapshot = capturedLocked()
        let ownerHeld = entry != nil
        lock.unlock()
        publish(snapshot)
        return .entered(ownerHeld: ownerHeld)
    }

    func markClosed() {
        lock.lock()
        guard state == .closing else { lock.unlock(); return }
        state = .closed
        publicationCounter += 1
        let snapshot = capturedLocked()
        lock.unlock()
        publish(snapshot)
    }

    // MARK: Preference writes

    /// Runs `body` only while the lifecycle is open, serialised with the Delete barrier.
    func performPreferenceWrite(_ body: () -> Void) -> Bool {
        lock.lock(); defer { lock.unlock() }
        guard state == .open else { return false }
        body()
        return true
    }

    // MARK: Publication

    final class Observation: Sendable {
        private weak let authority: HubLifecycleAuthority?
        private let identifier: UUID
        fileprivate init(authority: HubLifecycleAuthority, identifier: UUID) {
            self.authority = authority
            self.identifier = identifier
        }
        func invalidate() { authority?.removeObserver(identifier) }
        deinit { invalidate() }
    }

    func observe(_ block: @escaping @MainActor @Sendable (HubLifecycleCapabilities) -> Void) -> Observation {
        let identifier = UUID()
        lock.lock(); observers[identifier] = block; lock.unlock()
        return Observation(authority: self, identifier: identifier)
    }

    fileprivate func removeObserver(_ identifier: UUID) {
        lock.lock(); observers.removeValue(forKey: identifier); lock.unlock()
    }

    /// On the main queue: immediately when already there, so the interface follows an
    /// acquisition made by a user action without a refresh.
    private func publish(_ snapshot: HubLifecycleCapabilities) {
        lock.lock()
        let blocks = Array(observers.values)
        lock.unlock()
        guard !blocks.isEmpty else { return }
        onMainThread { blocks.forEach { $0(snapshot) } }
    }
}

/// One admitted operation's context. It outlives the window that started it; every
/// child it launches is registered before launch, and its settlement waits for them.
/// `settlementLock` guards the one stored variable; the rest is constant.
final class HubLifecycleOperation: @unchecked Sendable {
    let token: HubLifecycleToken
    private let authority: HubLifecycleAuthority
    private let commandRunner: HubCommandRunning
    private let serviceRunner: HubServiceControlling
    private let owedRestart: HubOwedRestart?

    init(token: HubLifecycleToken,
         authority: HubLifecycleAuthority,
         commandRunner: HubCommandRunning,
         serviceRunner: HubServiceControlling,
         owedRestart: HubOwedRestart? = nil) {
        self.token = token
        self.authority = authority
        self.commandRunner = commandRunner
        self.serviceRunner = serviceRunner
        self.owedRestart = owedRestart
    }

    private let settlementLock = NSLock()
    private var settlementClaimed = false

    var isLive: Bool { authority.isCurrent(token) }

    /// The first caller wins; a duplicate or late settlement is ignored.
    private func claimSettlement() -> Bool {
        settlementLock.lock(); defer { settlementLock.unlock() }
        guard !settlementClaimed else { return false }
        settlementClaimed = true
        return true
    }

    @discardableResult
    func phase(_ name: String) -> Bool { authority.advance(token, to: name) }

    private func child<Value: Sendable>(_ launch: (@escaping @Sendable (Value) -> Void) -> Void,
                              stale: Value,
                              completion: @escaping @Sendable (Value) -> Void) {
        guard authority.beginChild(token) else { completion(stale); return }
        let once = HubCompletionOnce<Value> { [authority, token] value in
            // F6-3: a child that cannot be shown to be gone may still write. The failure is reported,
            // but the child stays registered, so the owner is not released and nothing else is admitted,
            // until the executor's quiescence says it can no longer write.
            if let pending = (value as? HubQuiescenceReporting)?.pendingQuiescence {
                authority.holdChild(token)
                completion(value)
                pending.whenQuiescent {
                    // F7-1: the termination handler that reaps the child runs on a Foundation queue. The
                    // release, and every window completion it delivers, belongs on the main queue.
                    onMainThread { authority.endHeldChild(token) }
                }
                return
            }
            authority.endChild(token)
            completion(value)
        }
        launch { once.complete($0) }
    }

    private static var staleFailure: Result<String, Error> {
        .failure(HubActionError.commandFailed(
            HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed.")))
    }

    func run(_ arguments: [String],
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        child({ done in commandRunner.run(arguments: arguments, completion: done) },
              stale: Self.staleFailure, completion: completion)
    }

    func run(_ arguments: [String], sensitiveInput: HubSensitiveInput,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        child({ done in commandRunner.run(arguments: arguments, sensitiveInput: sensitiveInput, completion: done) },
              stale: Self.staleFailure, completion: completion)
    }

    func run(_ arguments: [String], stdin: String,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        child({ done in commandRunner.run(arguments: arguments, stdin: stdin, completion: done) },
              stale: Self.staleFailure, completion: completion)
    }

    func run(_ arguments: [String], timeout: TimeInterval,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        child({ done in commandRunner.run(arguments: arguments, timeout: timeout, completion: done) },
              stale: Self.staleFailure, completion: completion)
    }

    func run(_ arguments: [String],
             onOutputLine: @escaping @Sendable (String) -> Void,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        child({ done in commandRunner.run(arguments: arguments, onOutputLine: onOutputLine, completion: done) },
              stale: Self.staleFailure, completion: completion)
    }

    func service(_ arguments: [String],
                 completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        child({ [token] done in serviceRunner.run(arguments: arguments, owner: token, completion: done) },
              stale: Self.staleFailure, completion: settlingOwedRestart(arguments, completion))
    }

    /// Every service command passes here, so the durable record of an owed restart follows
    /// what really happened to the job, whichever surface asked for it.
    private func settlingOwedRestart(_ arguments: [String], _ completion: @escaping @Sendable (Result<String, Error>) -> Void)
        -> @Sendable (Result<String, Error>) -> Void {
        { [owedRestart] result in
            switch result {
            case .success:
                if ["start", "restart", "stop", "remove"].contains(arguments.last ?? "") { owedRestart?.settleAll() }
            case let .failure(error):
                // The action failed, but its own recovery started the job again.
                if case .restarted? = (error as? HubServiceRestartReport)?.outcome { owedRestart?.settleResume() }
            }
            completion(result)
        }
    }

    /// F8-3: a service command that waits until the owner's other children are gone, as the owed start does:
    /// the doctor's resume Start does not run while the doctor child may still write.
    func serviceAfterOtherChildren(_ arguments: [String],
                                   completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        child({ [token, authority, serviceRunner] done in
            authority.whenChildrenQuiescent(token, besides: 1) {
                serviceRunner.run(arguments: arguments, owner: token, completion: done)
            }
        }, stale: Self.staleFailure, completion: settlingOwedRestart(arguments, completion))
    }

    func recoverAfterPause(completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        // F7-3: the owed start waits until the owner's other children are gone: while one of them may
        // still write, the Hub is not started again.
        child({ [token, authority, serviceRunner] done in
            authority.whenChildrenQuiescent(token, besides: 1) {
                serviceRunner.recoverAfterPause(owner: token, completion: done)
            }
        }, stale: Self.staleFailure, completion: { [owedRestart] result in
            // An empty answer means that nothing was started here.
            if case let .success(note) = result, !note.isEmpty { owedRestart?.settleResume() }
            completion(result)
        })
    }

    func releaseRestartRecord() {
        guard isLive else { return }
        serviceRunner.releaseRestartRecord(owner: token)
        owedRestart?.settleResume()
    }

    func deleteHubAndData(completion: @escaping @Sendable (Result<HubDataRemovalReport, Error>) -> Void) {
        child({ [token] done in serviceRunner.deleteHubAndData(owner: token, completion: done) },
              stale: .failure(HubActionError.commandFailed(
                HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))),
              completion: completion)
    }

    /// Registers asynchronous work that is not a runner command (the SSH connection).
    func track<Value: Sendable>(_ launch: (@escaping @Sendable (Value) -> Void) -> Void,
                      stale: Value,
                      completion: @escaping @Sendable (Value) -> Void) {
        child(launch, stale: stale, completion: completion)
    }

    func loadedState(completion: @escaping @Sendable (HubServiceLoadState) -> Void) {
        child({ done in serviceRunner.loadedState(completion: done) },
              stale: .unknown(HubActionError.commandFailed("That Hub operation had already finished.")),
              completion: completion)
    }

    /// Releases the owner exactly once, after its children have gone, then delivers.
    /// A restart still owed to this owner is settled first: cancelling never abandons it.
    func settle(_ terminal: HubLifecycleAuthority.Terminal = .open, then deliver: @escaping @Sendable () -> Void) {
        guard isLive, claimSettlement() else { return }
        if serviceRunner.restartRecordHeld(by: token) {
            recoverAfterPause { [authority, token] _ in
                authority.settle(token, terminal: terminal, then: deliver)
            }
            return
        }
        authority.settle(token, terminal: terminal, then: deliver)
    }

    func finish<Value: Sendable>(_ result: Result<Value, Error>,
                       terminal: HubLifecycleAuthority.Terminal = .open,
                       completion: @escaping @MainActor @Sendable (Result<Value, Error>) -> Void) {
        settle(terminal) { onMainThread { completion(result) } }
    }
}


/// The deletion barrier the controller installs itself (R-E1F6-13): restoration and
/// preference writes stop when a Delete is admitted, whichever surface asked for it.
protocol HubRestorationBarrier: Sendable {
    /// Flips the barrier. Cheap and lock-free of AppKit: it runs inside the admission.
    func install()
    /// Makes current windows non-restorable. Main queue.
    @MainActor func applyToExistingWindows()
    /// A Delete that was refused before its data step lifts the barrier again.
    func remove()
}

struct HubWindowRestorationBarrier: HubRestorationBarrier {
    func install() { HubWindowRestoration.setSuppressed(true) }
    @MainActor func applyToExistingWindows() { HubWindowRestoration.applyToCurrentWindows() }
    func remove() { HubWindowRestoration.endSuppressing() }
}
