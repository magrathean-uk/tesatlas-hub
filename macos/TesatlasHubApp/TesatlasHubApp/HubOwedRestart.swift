// SPDX-License-Identifier: AGPL-3.0-only

import Darwin
import Foundation

/// The restart this app owes the Hub, kept beside the configuration so that a crash, a forced
/// quit or a power loss cannot lose it. Two things can be owed: a loaded job has not been
/// restarted since its service file changed (`definition`), or the app paused a loaded job
/// and has not started it again (`resume`). A successful Start or Restart settles both, a
/// Stop cancels them, and the next launch of the app does what is still owed.
final class HubOwedRestart: Sendable {
    private struct Record: Codable, Equatable {
        static let currentSchema = 1
        var schema = Record.currentSchema
        /// The configuration of the Hub that is owed the restart.
        var config: String
        var definition = false
        var resume = false
    }

    let url: URL
    /// Earlier versions kept only an interrupted address lookup restart, in this empty file.
    let earlierURL: URL
    private let config: URL
    private let lock = NSLock()

    init(config: URL) {
        self.config = config
        url = config.deletingLastPathComponent().appendingPathComponent(".service-restart-owed")
        earlierURL = config.appendingPathExtension("address-lookup-restart-pending")
    }

    var definitionOwed: Bool { lock.withLock { read().definition } }
    var resumeOwed: Bool { lock.withLock { read().resume } }

    /// Whether a record exists, trusted or not.
    var isRecorded: Bool {
        [url, earlierURL].contains { file in
            var information = stat()
            return lstat(file.path, &information) == 0
        }
    }

    /// Called before the service file is replaced.
    func oweDefinition() throws { try owe { $0.definition = true } }

    /// Called before a loaded job is paused.
    func oweResume() throws { try owe { $0.resume = true } }

    func settleDefinition() { settle { $0.definition = false } }
    func settleResume() { settle { $0.resume = false } }
    func settleAll() { settle { $0.definition = false; $0.resume = false } }

    /// Removes the record, for a Stop: one that stays would start the Hub again later.
    func cancel() throws { try lock.withLock { try remove() } }

    private func owe(_ change: (inout Record) -> Void) throws {
        lock.lock(); defer { lock.unlock() }
        var record = read()
        change(&record)
        try HubController.writeDurablePrivateFile(try JSONEncoder().encode(record), to: url)
    }

    /// A record that cannot be updated costs one restart too many at the next launch, never a
    /// missing one, so it does not fail the action that settled it.
    private func settle(_ change: (inout Record) -> Void) {
        lock.lock(); defer { lock.unlock() }
        guard isRecorded else { return }
        var record = read()
        change(&record)
        do {
            guard record.definition || record.resume else { try remove(); return }
            try HubController.writeDurablePrivateFile(try JSONEncoder().encode(record), to: url)
            try HubController.removeDurably(earlierURL)
        } catch {
            HubAppLog.shared.record("restart_record.kept", category: "service", level: "WARN",
                                    fields: ["error_code": HubAppLog.errorCode(error)])
        }
    }

    private func remove() throws {
        try HubController.removeDurably(url)
        try HubController.removeDurably(earlierURL)
    }

    /// A record that is unreadable, of another schema or of another configuration, or not an
    /// owner-only file of this user owes nothing.
    private func read() -> Record {
        var record = Record(config: config.path)
        if let data = HubController.ownerPrivateFileData(of: url, maximumBytes: 4_096),
           let found = try? JSONDecoder().decode(Record.self, from: data),
           found.schema == Record.currentSchema, found.config == config.path {
            record = found
        }
        if HubController.ownerPrivateFileData(of: earlierURL, maximumBytes: 0) != nil { record.resume = true }
        return record
    }
}
