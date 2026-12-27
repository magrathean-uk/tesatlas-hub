// SPDX-License-Identifier: AGPL-3.0-only

import os

/// A value that a test's callbacks change, such as a call counter, a result or a flag.
///
/// A `@Sendable` closure cannot capture a local `var`, so the test keeps the value here.
/// Every read and change happens under one lock. The lock is not recursive: a
/// `withValue` body must not read `value` or call back into the same instance, and a
/// stored closure must be taken out before it is run.
final class LockedValue<Value: Sendable>: Sendable {
    private let storage: OSAllocatedUnfairLock<Value>

    init(_ value: Value) {
        storage = OSAllocatedUnfairLock(initialState: value)
    }

    /// The current value.
    var value: Value { storage.withLock { $0 } }

    /// Changes the value under the lock.
    ///
    /// The body runs on the caller's thread before this returns, so it needs no `@Sendable`
    /// and may use whatever its caller may use.
    @discardableResult
    func withValue<Outcome>(_ body: (inout Value) throws -> Outcome) rethrows -> Outcome {
        try storage.withLockUnchecked(body)
    }
}
