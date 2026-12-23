// SPDX-License-Identifier: AGPL-3.0-only

import Darwin
import Foundation
import os

/// Whether a child process can still write (F6-3). A child can write until its process has been
/// reaped. The executor feeds this from the termination handler; an owner of the lifecycle reads it
/// to decide when it may release admission protection. (Only the child the app started is covered:
/// a descendant that outlives it is not observable from here.)
/// Unchecked: every variable is read and written under `lock`.
final class HubChildQuiescence: @unchecked Sendable {
    private let lock = NSLock()
    private var childOutstanding = false
    private var waiters: [@Sendable () -> Void] = []

    init() {}

    /// The process is about to be launched: it may write until it is reaped.
    func childMayRun() { lock.lock(); childOutstanding = true; lock.unlock() }

    /// The process was reaped, or it never started.
    func childReaped() {
        lock.lock()
        childOutstanding = false
        let due = waiters
        waiters = []
        lock.unlock()
        due.forEach { $0() }
    }

    var isQuiescent: Bool {
        lock.lock(); defer { lock.unlock() }
        return !childOutstanding
    }

    /// F8-4: one quiescence that is reached when every one of `parts` that is still pending has been reached.
    /// Nil when none is pending; the single pending part itself when only one is.
    static func allOf(_ parts: [HubChildQuiescence]) -> HubChildQuiescence? {
        let pending = parts.filter { !$0.isQuiescent }
        guard pending.count > 1 else { return pending.first }
        let combined = HubChildQuiescence()
        combined.childMayRun()
        let remaining = OSAllocatedUnfairLock(initialState: pending.count)
        for part in pending {
            part.whenQuiescent {
                let last = remaining.withLock { count in
                    count -= 1
                    return count == 0
                }
                if last { combined.childReaped() }
            }
        }
        return combined
    }

    /// Calls back once, immediately when already quiescent.
    func whenQuiescent(_ block: @escaping @Sendable () -> Void) {
        lock.lock()
        if !childOutstanding { lock.unlock(); block(); return }
        waiters.append(block)
        lock.unlock()
    }
}

/// A result that says its child may still be running (`pendingQuiescence`), so that the lifecycle
/// owner keeps its place until the child has gone.
protocol HubQuiescenceReporting {
    var pendingQuiescence: HubChildQuiescence? { get }
}

extension HubActionError {
    /// The quiescence of a child that cannot yet be shown gone, carried by `error` directly or by the
    /// restart report that wraps it. Nil for every other error and for a child that is already reaped.
    static func pendingQuiescence(of error: Error) -> HubChildQuiescence? {
        if case let HubActionError.commandNotQuiescent(_, quiescence) = error {
            return quiescence.isQuiescent ? nil : quiescence
        }
        if let report = error as? HubServiceRestartReport {
            // F8-4: the original failure and the recovery step can each have a child that may still run; the
            // owner is held until both are gone.
            return HubChildQuiescence.allOf([pendingQuiescence(of: report.original),
                                            report.recoveryFailure.flatMap { pendingQuiescence(of: $0) }].compactMap { $0 })
        }
        return nil
    }

    /// F7-2: a layer that turns a failure into another error (a preflight message, a stop failure, an
    /// SSH diagnostic) must not drop the fact that the child behind it may still run. When `source`
    /// reports a child that is not yet quiescent, `replacement` is returned as
    /// `commandNotQuiescent(replacement, q)` with the same quiescence; otherwise it is returned as is.
    static func keepingQuiescence(of source: Error, in replacement: Error) -> Error {
        if case HubActionError.commandNotQuiescent = replacement { return replacement }
        guard let quiescence = pendingQuiescence(of: source) else { return replacement }
        return HubActionError.commandNotQuiescent(replacement, quiescence)
    }

    /// The error a caller shows or classifies: a not-quiescent wrapper is transparent to it.
    static func settingQuiescenceAside(_ error: Error) -> Error {
        if case let HubActionError.commandNotQuiescent(inner, _) = error { return settingQuiescenceAside(inner) }
        return error
    }
}

extension Result: HubQuiescenceReporting where Failure == Error {
    var pendingQuiescence: HubChildQuiescence? {
        guard case let .failure(error) = self else { return nil }
        return HubActionError.pendingQuiescence(of: error)
    }
}

/// Owns only the transport bytes. Framework-managed strings and JSON objects are outside
/// this buffer's erasure guarantee. Every consumer must wipe on success and failure.
/// Unchecked: the buffer and `wiped` are touched under `lock` only.
final class HubSensitiveInput: @unchecked Sendable {
    private let storage: UnsafeMutableRawPointer
    let count: Int
    private let lock = NSLock()
    private var wiped = false
    var isWiped: Bool { lock.lock(); defer { lock.unlock() }; return wiped }

    init(_ data: inout Data) {
        count = data.count
        storage = .allocate(byteCount: max(1, count), alignment: 1)
        data.withUnsafeBytes { bytes in
            if count > 0 { storage.copyMemory(from: bytes.baseAddress!, byteCount: count) }
        }
        data.resetBytes(in: 0..<data.count)
        data.removeAll(keepingCapacity: false)
    }

    func withBytes<T>(_ body: (UnsafeRawBufferPointer) throws -> T) rethrows -> T {
        lock.lock(); defer { lock.unlock() }
        return try body(UnsafeRawBufferPointer(start: storage, count: count))
    }

    func wipe() {
        lock.lock(); defer { lock.unlock() }
        _ = memset_s(storage, max(1, count), 0, count)
        wiped = true
    }

    deinit { wipe(); storage.deallocate() }
}

protocol HubCommandRunning: Sendable {
    func run(arguments: [String], sensitiveInput: HubSensitiveInput,
             completion: @escaping @Sendable (Result<String, Error>) -> Void)
    func run(arguments: [String], completion: @escaping @Sendable (Result<String, Error>) -> Void)
    func run(arguments: [String], stdin: String, completion: @escaping @Sendable (Result<String, Error>) -> Void)
    func run(arguments: [String],
             onOutputLine: @escaping @Sendable (String) -> Void,
             completion: @escaping @Sendable (Result<String, Error>) -> Void)
    /// One command bounded by `timeout` as well as its usual limit (M02-T21 readiness).
    func run(arguments: [String], timeout: TimeInterval,
             completion: @escaping @Sendable (Result<String, Error>) -> Void)
}

extension HubCommandRunning {
    // A runner without secret transport support must fail closed.
    func run(arguments: [String], sensitiveInput: HubSensitiveInput,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        sensitiveInput.wipe()
        completion(.failure(HubActionError.commandFailed("Secret input transport is unavailable.")))
    }

    func run(arguments: [String], stdin: String, completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        run(arguments: arguments, completion: completion)
    }

    func run(arguments: [String], timeout: TimeInterval,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        run(arguments: arguments, completion: completion)
    }

    func run(arguments: [String],
             onOutputLine: @escaping @Sendable (String) -> Void,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        run(arguments: arguments, completion: completion)
    }
}

/// Unchecked: `retained` is touched under `lock` only.
final class BoundedProcessOutput: @unchecked Sendable {
    private let maximumBytes: Int
    private var retained = Data()
    private let lock = NSLock()

    init(maximumBytes: Int) {
        self.maximumBytes = maximumBytes
    }

    func append(_ chunk: Data) {
        guard maximumBytes > 0, !chunk.isEmpty else { return }
        lock.lock()
        defer { lock.unlock() }
        if chunk.count >= maximumBytes {
            retained = Data(chunk.suffix(maximumBytes))
            return
        }
        let overflow = retained.count + chunk.count - maximumBytes
        if overflow > 0 {
            retained.removeFirst(overflow)
        }
        retained.append(chunk)
    }

    func snapshot() -> Data {
        lock.lock()
        defer { lock.unlock() }
        return retained
    }
}

/// Unchecked: `callback` is touched under `lock` only.
private final class ProcessOutputLineCallbackGate: @unchecked Sendable {
    private let lock = NSLock()
    private var callback: (@Sendable (String) -> Void)?

    init(callback: (@Sendable (String) -> Void)?) {
        self.callback = callback
    }

    var isActive: Bool {
        lock.lock()
        defer { lock.unlock() }
        return callback != nil
    }

    func emit(_ line: String) {
        lock.lock()
        let callback = callback
        lock.unlock()
        callback?(line)
    }

    func cancel() {
        lock.lock()
        callback = nil
        lock.unlock()
    }
}

/// Unchecked: one reader block owns it; it appends every chunk and then finishes, in that order.
private final class ProcessOutputLineDecoder: @unchecked Sendable {
    private static let maximumLineBytes = 64 * 1024

    private var bytes: [UInt8] = []
    private var discardingOversizedLine = false
    private let callbackGate: ProcessOutputLineCallbackGate

    init(callbackGate: ProcessOutputLineCallbackGate) {
        self.callbackGate = callbackGate
        bytes.reserveCapacity(1_024)
    }

    func append(_ chunk: Data) {
        guard callbackGate.isActive else { return }
        for byte in chunk {
            if discardingOversizedLine {
                if byte == 0x0A { discardingOversizedLine = false }
                continue
            }
            if byte == 0x0A {
                emitBufferedLine()
            } else if bytes.count < Self.maximumLineBytes {
                bytes.append(byte)
            } else {
                bytes.removeAll(keepingCapacity: true)
                discardingOversizedLine = true
            }
        }
    }

    func finish() {
        guard !discardingOversizedLine, !bytes.isEmpty else { return }
        emitBufferedLine()
    }

    private func emitBufferedLine() {
        if bytes.last == 0x0D { bytes.removeLast() }
        callbackGate.emit(String(decoding: bytes, as: UTF8.self))
        bytes.removeAll(keepingCapacity: true)
    }
}

/// Unchecked: the request and the outcome are touched under `lock` only, the rest is constant.
final class ProcessOutputPipeReader: @unchecked Sendable {
    enum Outcome: Equatable {
        case pending
        case endOfFile
        case cancelled
        case failed(Int32)
    }

    private static let pollIntervalMilliseconds: Int32 = 20
    private static let chunkSize = 16 * 1024

    private let fileHandle: FileHandle
    private let onChunk: @Sendable (Data) -> Void
    private let lock = NSLock()
    private var cancellationRequested = false
    private var storedOutcome = Outcome.pending

    init(fileHandle: FileHandle, onChunk: @escaping @Sendable (Data) -> Void) {
        self.fileHandle = fileHandle
        self.onChunk = onChunk
    }

    var outcome: Outcome {
        lock.lock()
        defer { lock.unlock() }
        return storedOutcome
    }

    func cancel() {
        lock.lock()
        cancellationRequested = true
        lock.unlock()
    }

    func run() {
        let fileDescriptor = fileHandle.fileDescriptor
        var pollDescriptor = pollfd(
            fd: fileDescriptor,
            events: Int16(POLLIN | POLLHUP | POLLERR),
            revents: 0
        )
        var buffer = [UInt8](repeating: 0, count: Self.chunkSize)
        defer { try? fileHandle.close() }

        while true {
            if isCancellationRequested {
                finish(with: .cancelled)
                return
            }
            pollDescriptor.revents = 0
            let pollResult = Darwin.poll(
                &pollDescriptor,
                1,
                Self.pollIntervalMilliseconds
            )
            if pollResult == 0 { continue }
            if pollResult < 0 {
                let pollError = errno
                if pollError == EINTR { continue }
                finish(with: .failed(pollError))
                return
            }
            if pollDescriptor.revents & Int16(POLLNVAL) != 0 {
                finish(with: .failed(EBADF))
                return
            }
            guard pollDescriptor.revents & Int16(POLLIN | POLLHUP | POLLERR) != 0 else {
                continue
            }
            let byteCount = buffer.withUnsafeMutableBytes { storage in
                Darwin.read(fileDescriptor, storage.baseAddress, storage.count)
            }
            if byteCount > 0 {
                onChunk(Data(buffer.prefix(byteCount)))
                continue
            }
            if byteCount == 0 {
                finish(with: .endOfFile)
                return
            }
            let readError = errno
            if readError == EINTR || readError == EAGAIN || readError == EWOULDBLOCK {
                continue
            }
            finish(with: .failed(readError))
            return
        }
    }

    private var isCancellationRequested: Bool {
        lock.lock()
        defer { lock.unlock() }
        return cancellationRequested
    }

    private func finish(with outcome: Outcome) {
        lock.lock()
        storedOutcome = outcome
        lock.unlock()
    }
}

/// Only foreground catalogue status readers belong to this lifecycle. Launchd
/// services and mutation commands retain their existing ownership and quit guards.
/// Unchecked: every variable is read and written under `lock`.
final class HubStatusProcessLifecycle: @unchecked Sendable {
    static let shared = HubStatusProcessLifecycle()
    private let lock = NSLock()
    private var stopping = false
    private var paused = false
    private var processes: [ObjectIdentifier: Process] = [:]

    static func isStatusRead(_ arguments: [String]) -> Bool {
        arguments.count == 3 && arguments[0] == "--config" && arguments[2] == "status"
    }

    func launch(_ process: Process) throws {
        lock.lock(); defer { lock.unlock() }
        guard !stopping else { throw HubActionError.commandFailed("Hub status read cancelled during application shutdown.") }
        guard !paused else { throw HubActionError.commandFailed("Hub status reads are paused.") }
        let identity = ObjectIdentifier(process)
        processes[identity] = process
        do { try process.run() }
        catch { processes.removeValue(forKey: identity); throw error }
    }

    func finished(_ process: Process) {
        lock.lock(); processes.removeValue(forKey: ObjectIdentifier(process)); lock.unlock()
    }

    func shutdown() {
        lock.lock()
        stopping = true
        let owned = Array(processes.values)
        processes.removeAll()
        lock.unlock()
        for process in owned where process.isRunning { process.terminate() }
    }

    /// Refuses new status reads, terminates the running ones and returns true only once
    /// each has exited, within `waitingUpTo` seconds. Distinct from `shutdown()`: a pause
    /// can be undone with `resume()`.
    func pause(waitingUpTo seconds: TimeInterval) -> Bool {
        lock.lock()
        paused = true
        let owned = Array(processes.values)
        lock.unlock()
        for process in owned where process.isRunning { process.terminate() }
        let deadline = DispatchTime.now() + max(0, seconds)
        while true {
            lock.lock()
            let remaining = processes.values.filter { $0.isRunning }.count
            lock.unlock()
            if remaining == 0 { return true }
            guard DispatchTime.now() < deadline else { return false }
            Thread.sleep(forTimeInterval: 0.01)
        }
    }

    func resume() {
        lock.lock(); paused = false; lock.unlock()
    }

    var isPaused: Bool {
        lock.lock(); defer { lock.unlock() }; return paused
    }

    var activeCount: Int {
        lock.lock(); defer { lock.unlock() }; return processes.count
    }
}

/// The clock and signal primitives of `HubProcessExecutor`. Production uses the system
/// uptime clock, real semaphore waits and real signals; a test injects a manual clock so
/// the run limit is enforced on injected time and the TERM, KILL and reap steps are
/// observed as events instead of being timed on a loaded host.
struct HubProcessPrimitives: Sendable {
    /// System-uptime nanoseconds.
    var now: @Sendable () -> UInt64
    /// Waits for the semaphore until the clock reaches the absolute deadline.
    var wait: @Sendable (DispatchSemaphore, UInt64) -> DispatchTimeoutResult
    var terminate: @Sendable (Process) -> Void
    var kill: @Sendable (pid_t) -> Void

    static let live = HubProcessPrimitives(
        now: { DispatchTime.now().uptimeNanoseconds },
        wait: { $0.wait(timeout: DispatchTime(uptimeNanoseconds: $1)) },
        terminate: { $0.terminate() },
        kill: { _ = Darwin.kill($0, SIGKILL) }
    )
}

enum HubProcessExecutor {
    static let defaultMaximumOutputBytes = 256 * 1024
    static let maximumStandardInputBytes = 8 * 1024 * 1024
    static let defaultTimeout: TimeInterval = 5 * 60
    static let defaultTerminationGrace: TimeInterval = 2
    static let defaultOutputDrainTimeout: TimeInterval = 2

    static func run(executable: URL,
                    arguments: [String],
                    stdin: String? = nil,
                    sensitiveInput: HubSensitiveInput? = nil,
                    environment: [String: String]? = nil,
                    maximumOutputBytes: Int = defaultMaximumOutputBytes,
                    timeout: TimeInterval = defaultTimeout,
                    waitDeadline: DispatchTime? = nil,
                    finalDeadline: DispatchTime? = nil,
                    terminationGrace: TimeInterval = defaultTerminationGrace,
                    outputDrainTimeout: TimeInterval = defaultOutputDrainTimeout,
                    statusLifecycle: HubStatusProcessLifecycle = .shared,
                    processFactory: @escaping @Sendable () -> Process = Process.init,
                    primitives: HubProcessPrimitives = .live,
                    onOutputLine: (@Sendable (String) -> Void)? = nil,
                    completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let deliver = completion
            let complete: @Sendable (Result<String, Error>) -> Void = { result in
                sensitiveInput?.wipe()
                deliver(result)
            }
            defer { sensitiveInput?.wipe() }
            guard (sensitiveInput?.count ?? stdin?.utf8.prefix(maximumStandardInputBytes + 1).count ?? 0)
                    <= maximumStandardInputBytes else {
                complete(.failure(HubActionError.commandFailed("Hub command input exceeds its size limit.")))
                return
            }
            let standardInput = stdin.map { Data($0.utf8) }
            let process = processFactory()
            let output = Pipe()
            let retained = BoundedProcessOutput(maximumBytes: maximumOutputBytes)
            let callbackGate = ProcessOutputLineCallbackGate(callback: onOutputLine)
            let lineDecoder = ProcessOutputLineDecoder(callbackGate: callbackGate)
            let pipeReader = ProcessOutputPipeReader(
                fileHandle: output.fileHandleForReading
            ) { chunk in
                retained.append(chunk)
                lineDecoder.append(chunk)
            }
            // Signalled once when the output reader has finished; `readerStarted` says whether
            // there is a reader to wait for at all (a spawn refused early has none).
            let readerDone = DispatchSemaphore(value: 0)
            var readerStarted = false
            let terminated = DispatchSemaphore(value: 0)
            // F6-3: whether the child can still write. Fed by the termination handler (reaped); a failure
            // is only final once the child is gone.
            let quiescence = HubChildQuiescence()
            var launchAttempted = false
            var launched = false
            process.executableURL = executable
            process.arguments = arguments
            if let environment {
                process.environment = ProcessInfo.processInfo.environment.merging(environment) { _, new in new }
            }
            process.standardOutput = output
            process.standardError = output
            if stdin != nil || sensitiveInput != nil { process.standardInput = Pipe() }
            process.terminationHandler = { [weak process] _ in
                if let process { statusLifecycle.finished(process) }
                quiescence.childReaped()
                terminated.signal()
            }
            defer {
                if let input = process.standardInput as? Pipe {
                    try? input.fileHandleForWriting.close()
                }
            }
            // Cleanup waits end at the wanted interval from now, cut to what remains of the
            // caller's whole budget, so a late start or a slow kill never renews it.
            func cleanupDeadline(_ interval: TimeInterval) -> UInt64 {
                let now = primitives.now()
                let wanted = UInt64(max(0.001, interval) * 1_000_000_000)
                guard let finalDeadline = finalDeadline?.uptimeNanoseconds else { return now &+ wanted }
                guard finalDeadline > now else { return now &+ 1_000_000 }
                return now &+ max(1_000_000, min(wanted, finalDeadline - now))
            }
            do {
                let deadline = waitDeadline?.uptimeNanoseconds
                    ?? primitives.now() &+ UInt64(max(0.001, timeout) * 1_000_000_000)
                // Queue delay or preparation may already have spent the caller's budget:
                // a child is never started after its deadline.
                if waitDeadline != nil, primitives.now() >= deadline {
                    throw HubActionError.commandTimedOut
                }
                launchAttempted = true
                quiescence.childMayRun()
                if HubStatusProcessLifecycle.isStatusRead(arguments) { try statusLifecycle.launch(process) }
                else { try process.run() }
                launched = true
                readerStarted = true
                DispatchQueue.global(qos: .userInitiated).async {
                    pipeReader.run()
                    lineDecoder.finish()
                    readerDone.signal()
                }
                if let sensitiveInput, let input = process.standardInput as? Pipe {
                    do {
                        try sensitiveInput.withBytes {
                            try writeStandardInput($0, to: input.fileHandleForWriting,
                                                   deadline: deadline, now: primitives.now)
                        }
                        sensitiveInput.wipe()
                        try input.fileHandleForWriting.close()
                    } catch {
                        sensitiveInput.wipe()
                        throw error
                    }
                }
                if let standardInput, let input = process.standardInput as? Pipe {
                    try writeStandardInput(standardInput, to: input.fileHandleForWriting,
                                           deadline: deadline, now: primitives.now)
                    try input.fileHandleForWriting.close()
                }
                if primitives.wait(terminated, deadline) == .timedOut {
                    throw HubActionError.commandTimedOut
                }
                guard primitives.wait(readerDone, cleanupDeadline(outputDrainTimeout)) == .success else {
                    callbackGate.cancel()
                    pipeReader.cancel()
                    _ = primitives.wait(readerDone, cleanupDeadline(outputDrainTimeout))
                    let unclosed = HubActionError.outputDidNotClose
                    complete(.failure(quiescence.isQuiescent ? unclosed : HubActionError.commandNotQuiescent(unclosed, quiescence)))
                    return
                }
                callbackGate.cancel()
                guard pipeReader.outcome == .endOfFile else {
                    complete(.failure(HubActionError.commandFailed(
                        HubL10n.text("hub.HubController.781.380", fallback: "Hub command output could not be read.")
                    )))
                    return
                }
                let text = String(decoding: retained.snapshot(), as: UTF8.self)
                if process.terminationStatus == 0 {
                    complete(.success(text))
                } else {
                    complete(.failure(HubActionError.commandExited(
                        process.terminationStatus,
                        text.isEmpty ? HubL10n.text("hub.HubController.791.381", fallback: "Hub command failed.") : text
                    )))
                }
            } catch {
                sensitiveInput?.wipe()
                callbackGate.cancel()
                if let input = process.standardInput as? Pipe {
                    try? input.fileHandleForWriting.close()
                }
                if process.isRunning {
                    let pid = process.processIdentifier
                    primitives.terminate(process)
                    if primitives.wait(terminated, cleanupDeadline(terminationGrace)) == .timedOut {
                        if process.isRunning { primitives.kill(pid) }
                        _ = primitives.wait(terminated, cleanupDeadline(terminationGrace))
                    }
                }
                if readerStarted,
                   primitives.wait(readerDone, cleanupDeadline(outputDrainTimeout)) == .timedOut {
                    pipeReader.cancel()
                    _ = primitives.wait(readerDone, cleanupDeadline(outputDrainTimeout))
                }
                pipeReader.cancel()
                try? output.fileHandleForReading.close()
                // A spawn that never started has no child. Otherwise the failure is only final once the
                // child has been reaped; until then it is reported as "not quiescent" and the owner of
                // the work keeps its place.
                if launchAttempted && !launched { quiescence.childReaped() }
                complete(.failure(quiescence.isQuiescent ? error : HubActionError.commandNotQuiescent(error, quiescence)))
            }
        }
    }

    private static func writeStandardInput(_ data: Data, to handle: FileHandle,
                                           deadline: UInt64, now clock: () -> UInt64) throws {
        try data.withUnsafeBytes { try writeStandardInput($0, to: handle, deadline: deadline, now: clock) }
    }

    private static func writeStandardInput(_ storage: UnsafeRawBufferPointer, to handle: FileHandle,
                                           deadline: UInt64, now clock: () -> UInt64) throws {
        let descriptor = handle.fileDescriptor
        let flags = fcntl(descriptor, F_GETFL)
        guard flags >= 0, fcntl(descriptor, F_SETFL, flags | O_NONBLOCK) == 0,
              fcntl(descriptor, F_SETNOSIGPIPE, 1) == 0 else {
            throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
        }
        do {
            var offset = 0
            while offset < storage.count {
                guard clock() < deadline else { throw HubActionError.commandTimedOut }
                let written = Darwin.write(descriptor, storage.baseAddress!.advanced(by: offset),
                                           min(16 * 1024, storage.count - offset))
                if written > 0 { offset += written; continue }
                let writeError = errno
                if written < 0 && writeError == EINTR { continue }
                guard written < 0 && (writeError == EAGAIN || writeError == EWOULDBLOCK) else {
                    throw NSError(domain: NSPOSIXErrorDomain, code: Int(written == 0 ? EIO : writeError))
                }
                var readiness = pollfd(fd: descriptor, events: Int16(POLLOUT), revents: 0)
                let now = clock()
                guard now < deadline else { throw HubActionError.commandTimedOut }
                let remaining = deadline - now
                let milliseconds = Int32(min(20, max(1, remaining / 1_000_000)))
                if Darwin.poll(&readiness, 1, milliseconds) < 0 && errno != EINTR {
                    throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
                }
            }
        }
    }
}

final class EmbeddedHubCommandRunner: HubCommandRunning {
    func run(arguments: [String], sensitiveInput: HubSensitiveInput,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        guard let executable = Bundle.main.url(forResource: "tesatlas-hub", withExtension: nil) else {
            sensitiveInput.wipe()
            completion(.failure(HubActionError.missingResource("tesatlas-hub")))
            return
        }
        HubProcessExecutor.run(executable: executable, arguments: arguments, sensitiveInput: sensitiveInput,
                               maximumOutputBytes: Self.maximumOutputBytes(for: arguments),
                               timeout: Self.timeout(for: arguments), completion: completion)
    }

    func run(arguments: [String], completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        runProcess(arguments: arguments, stdin: nil, onOutputLine: nil, completion: completion)
    }

    func run(arguments: [String], stdin: String, completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        runProcess(arguments: arguments, stdin: stdin, onOutputLine: nil, completion: completion)
    }

    func run(arguments: [String],
             onOutputLine: @escaping @Sendable (String) -> Void,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        runProcess(arguments: arguments, stdin: nil, onOutputLine: onOutputLine, completion: completion)
    }

    func run(arguments: [String], timeout: TimeInterval,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        runProcess(arguments: arguments, stdin: nil, onOutputLine: nil,
                   timeout: min(max(0.001, timeout), Self.timeout(for: arguments)), completion: completion)
    }

    private func runProcess(arguments: [String],
                            stdin: String?,
                            onOutputLine: (@Sendable (String) -> Void)?,
                            timeout: TimeInterval? = nil,
                            completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        guard let executable = Bundle.main.url(forResource: "tesatlas-hub", withExtension: nil) else {
            completion(.failure(HubActionError.missingResource("tesatlas-hub")))
            return
        }
        HubProcessExecutor.run(executable: executable,
                               arguments: arguments,
                               stdin: stdin,
                               maximumOutputBytes: Self.maximumOutputBytes(for: arguments),
                               timeout: timeout ?? Self.timeout(for: arguments),
                               onOutputLine: onOutputLine,
                               completion: completion)
    }

    static func timeout(for arguments: [String]) -> TimeInterval {
        if arguments.contains("migrate") { return 24 * 60 * 60 }
        if arguments.contains("doctor") { return 15 * 60 }
        if arguments.contains("source-check") { return 5 * 60 }
        if arguments.contains("setup") { return 5 * 60 }
        if arguments.contains("control") { return 45 }
        if arguments.contains("serving-check") { return HubController.servingCheckTimeout(for: arguments) }
        if arguments.contains("status") || arguments.contains("preflight") { return 30 }
        return HubProcessExecutor.defaultTimeout
    }

    private static func maximumOutputBytes(for arguments: [String]) -> Int {
        if arguments.contains("doctor") { return 1024 * 1024 }
        return HubProcessExecutor.defaultMaximumOutputBytes
    }
}

// MARK: - launchctl runner

/// The one child of the lifecycle controller: `/bin/launchctl` with unchanged argv.
protocol HubLaunchctlRunning: Sendable {
    func run(arguments: [String], timeout: TimeInterval,
             completion: @escaping @Sendable (Result<String, Error>) -> Void)
}

/// Everything the spawn seam needs. The monotonic deadline is absolute, so queue delay
/// and preparation are charged to the caller's budget and never renew it.
struct HubLaunchctlInvocation: Equatable {
    let executable: URL
    let arguments: [String]
    /// Ordinary wait, already net of the cleanup reserve.
    let waitLimit: TimeInterval
    let terminationGrace: TimeInterval
    let outputDrainTimeout: TimeInterval
    /// System-uptime nanoseconds at which the ordinary wait ends.
    let waitDeadlineUptimeNanoseconds: UInt64
    /// System-uptime nanoseconds at which the caller's whole budget (wait plus cleanup) ends.
    let finalDeadlineUptimeNanoseconds: UInt64
}

/// Gives the version the service behind a configuration file answers with, or nil.
typealias HubServiceVersionReader = @Sendable (URL, @escaping @Sendable (String?) -> Void) -> Void

typealias HubLaunchctlSpawn = @Sendable (_ invocation: HubLaunchctlInvocation,
                               _ completion: @escaping @Sendable (Result<String, Error>) -> Void) -> Void

final class HubLaunchctlRunner: HubLaunchctlRunning {
    static let executable = URL(fileURLWithPath: "/bin/launchctl")
    static let defaultTerminationGrace: TimeInterval = 0.25
    static let defaultOutputDrainTimeout: TimeInterval = 0.25

    private let spawn: HubLaunchctlSpawn
    private let terminationGrace: TimeInterval
    private let outputDrainTimeout: TimeInterval
    private let environment: [String: String]
    private let uptime: @Sendable () -> UInt64

    init(spawn: @escaping HubLaunchctlSpawn = HubLaunchctlRunner.processSpawn(),
         terminationGrace: TimeInterval = HubLaunchctlRunner.defaultTerminationGrace,
         outputDrainTimeout: TimeInterval = HubLaunchctlRunner.defaultOutputDrainTimeout,
         environment: [String: String] = ProcessInfo.processInfo.environment,
         uptime: @escaping @Sendable () -> UInt64 = { DispatchTime.now().uptimeNanoseconds }) {
        self.spawn = spawn
        self.terminationGrace = terminationGrace
        self.outputDrainTimeout = outputDrainTimeout
        self.environment = environment
        self.uptime = uptime
    }

    /// Termination takes SIGTERM, a grace, SIGKILL, a grace, then the output drain
    /// twice: this much of the caller's deadline is spent after the ordinary wait.
    var cleanupReserve: TimeInterval { 2 * terminationGrace + 2 * outputDrainTimeout }

    static let refusal = HubActionError.commandFailed(
        "Hub service commands are not run by a test host."
    )

    func run(arguments: [String], timeout: TimeInterval,
             completion: @escaping @Sendable (Result<String, Error>) -> Void) {
        let entry = uptime()
        guard !HubTestHost.isXCTest(environment: environment) else {
            completion(.failure(Self.refusal))
            return
        }
        guard timeout > cleanupReserve else {
            completion(.failure(HubActionError.commandTimedOut))
            return
        }
        let wait = timeout - cleanupReserve
        let invocation = HubLaunchctlInvocation(
            executable: Self.executable,
            arguments: arguments,
            waitLimit: wait,
            terminationGrace: terminationGrace,
            outputDrainTimeout: outputDrainTimeout,
            waitDeadlineUptimeNanoseconds: entry &+ UInt64(wait * 1_000_000_000),
            finalDeadlineUptimeNanoseconds: entry &+ UInt64(timeout * 1_000_000_000)
        )
        let once = HubCompletionOnce(completion)
        spawn(invocation) { once.complete($0) }
    }

    /// Production spawn: `HubProcessExecutor`, with the absolute wait deadline.
    /// `executable` and `processFactory` exist for harmless process tests only.
    static func processSpawn(executable: URL? = nil,
                             processFactory: @escaping @Sendable () -> Process = Process.init,
                             primitives: HubProcessPrimitives = .live) -> HubLaunchctlSpawn {
        { invocation, completion in
            HubProcessExecutor.run(
                executable: executable ?? invocation.executable,
                arguments: invocation.arguments,
                timeout: invocation.waitLimit,
                waitDeadline: DispatchTime(uptimeNanoseconds: invocation.waitDeadlineUptimeNanoseconds),
                finalDeadline: DispatchTime(uptimeNanoseconds: invocation.finalDeadlineUptimeNanoseconds),
                terminationGrace: invocation.terminationGrace,
                outputDrainTimeout: invocation.outputDrainTimeout,
                processFactory: processFactory,
                primitives: primitives,
                completion: completion
            )
        }
    }
}

/// Delivers a completion at most once.
/// Unchecked: `handler` is touched under `lock` only.
final class HubCompletionOnce<Value>: @unchecked Sendable {
    private let lock = NSLock()
    private var handler: (@Sendable (Value) -> Void)?

    init(_ handler: @escaping @Sendable (Value) -> Void) { self.handler = handler }

    func complete(_ value: Value) {
        lock.lock()
        let pending = handler
        handler = nil
        lock.unlock()
        pending?(value)
    }
}
