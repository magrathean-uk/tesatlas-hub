// SPDX-License-Identifier: AGPL-3.0-only

import Darwin
import Foundation
import os

/// What the Backups and Paired devices sections of Service details need (M06-T04).
/// The app's own is `HubControllerMaintenance`; tests supply fakes. Every completion
/// runs on the main queue.
protocol HubMaintenanceBackend: AnyObject {
    /// The Hub data folder (a backup folder inside it is refused).
    @MainActor var dataDirectory: URL? { get }
    /// Car names by Hub vehicle id, for the device grants.
    @MainActor var vehicleNames: [UUID: String] { get }
    @MainActor func loadBackupSchedule() -> Result<HubBackupSchedule, Error>
    @MainActor func loadBackupSchedule(completion: @escaping @MainActor @Sendable (Result<HubBackupSchedule, Error>) -> Void)
    /// Writes the `[backup]` section. With a password, first creates a new Keychain item
    /// and then commits its account, keeping the previous password source available; without one,
    /// a configured keychain or file source and the path stay as they are, but a configuration
    /// with no `password_source` is read as the Keychain: an earlier password file moves in and
    /// `password_source = "keychain"` is written. The service applies the schedule
    /// when it restarts and reads the password at each run.
    @MainActor func saveBackupSchedule(_ schedule: HubBackupSchedule, password: String?) -> Result<HubBackupSchedule, Error>
    @MainActor func saveBackupSchedule(_ schedule: HubBackupSchedule, password: String?,
                            completion: @escaping @MainActor @Sendable (Result<HubBackupSchedule, Error>) -> Void)
    @MainActor func readBackupStatus(completion: @escaping @MainActor @Sendable (Result<HubBackupStatus, Error>) -> Void)
    @MainActor func backUpNow(completion: @escaping @MainActor @Sendable (HubBackupRunState) -> Void)
    /// A new random recovery password from the Hub program. It is never logged or written.
    @MainActor func generateBackupPassword(completion: @escaping @MainActor @Sendable (Result<String, Error>) -> Void)
    @MainActor func listPairedDevices(completion: @escaping @MainActor @Sendable (Result<[HubPairedDevice], Error>) -> Void)
    @MainActor func revokeDevice(_ id: UUID, completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void)
    /// Pair a phone (DEC-152): sets up the LAN TLS identity when missing, then one
    /// single-use pairing link. The link is never logged or written.
    @MainActor func pairPhone(completion: @escaping @MainActor @Sendable (Result<HubPairingInvitation, Error>) -> Void)
}

extension HubMaintenanceBackend {
    @MainActor func loadBackupSchedule(completion: @escaping @MainActor @Sendable (Result<HubBackupSchedule, Error>) -> Void) {
        completion(loadBackupSchedule())
    }

    @MainActor func saveBackupSchedule(_ schedule: HubBackupSchedule, password: String?,
                            completion: @escaping @MainActor @Sendable (Result<HubBackupSchedule, Error>) -> Void) {
        completion(saveBackupSchedule(schedule, password: password))
    }

    @MainActor func generateBackupPassword(completion: @escaping @MainActor @Sendable (Result<String, Error>) -> Void) {
        completion(.failure(HubMaintenanceError.unreadableReport))
    }

    @MainActor func pairPhone(completion: @escaping @MainActor @Sendable (Result<HubPairingInvitation, Error>) -> Void) {
        completion(.failure(HubMaintenanceError.unreadableReport))
    }
}

enum HubMaintenanceError: LocalizedError, Equatable {
    case unreadableReport
    case passwordTooShort
    /// A new password whose last character is a line break (REV2-CX-M06-T17 CR-8).
    case passwordEndsInLineBreak
    case passwordFileUnwritable
    case configurationMissing
    case backupConfigEditRefused
    /// The service did not save or confirm the password; its own words follow.
    case passwordNotSaved(String)
    case passwordSourceUnknown(String)
    case passwordFileRefused
    case passwordFileConflict
    case passwordFileChanged
    case passwordFileNotRemoved
    /// An earlier password file stays under this other name after a move stopped part way.
    case passwordFileLeftAside(String)

    var errorDescription: String? {
        switch self {
        case .unreadableReport: return HubL10n.text("hub.backup.maint.unreadable", fallback: "The Hub's answer could not be read.")
        case .passwordTooShort:
            return HubL10n.format("hub.backup.problem.passwordShort", fallback: "The recovery password needs at least %1$@ characters.", arguments: [String(describing: HubBackupSchedule.minimumPasswordLength)])
        case .passwordEndsInLineBreak:
            return HubL10n.text("hub.backup.problem.passwordLineBreak", fallback: "The recovery password must not end in a line break. Remove it and save again.")
        case .passwordFileUnwritable: return HubL10n.text("hub.backup.maint.unwritable", fallback: "The recovery password could not be saved.")
        case .configurationMissing: return HubL10n.text("hub.backup.maint.configMissing", fallback: "Set up the Hub before changing backups.")
        case .backupConfigEditRefused:
            return HubL10n.text("hub.backup.maint.editRefused", fallback: "The backup settings could not be edited safely. The Hub configuration was left in place.")
        case let .passwordNotSaved(reason):
            return HubL10n.format("hub.backup.maint.notSaved", fallback: "The recovery password could not be saved in the Keychain: %1$@", arguments: [reason])
        case let .passwordSourceUnknown(value):
            return HubL10n.format("hub.backup.maint.sourceUnknown", fallback: "The Hub configuration names a password source the app does not know (%1$@). Set backup.password_source to \"keychain\" or \"file\"; nothing was changed.", arguments: [value])
        case .passwordFileRefused:
            return HubL10n.text("hub.backup.maint.fileRefused", fallback: "An earlier backup password file (backup-password beside the Hub configuration) was left in place: only a file you alone can open (mode 0600, no access list allowing others), holding at most 1 KiB of text, is moved into the Keychain.")
        case .passwordFileConflict:
            return HubL10n.text("hub.backup.maint.fileConflict", fallback: "An earlier backup password file (backup-password beside the Hub configuration) differs from the password in the Keychain. The Keychain password is used; delete the file once you no longer need it.")
        case .passwordFileChanged:
            return HubL10n.text("hub.backup.maint.fileChanged", fallback: "The earlier backup password file changed while it was being moved, so it was left in place. Open Backups again to try once more.")
        case .passwordFileNotRemoved:
            return HubL10n.text("hub.backup.maint.fileNotRemoved", fallback: "The password is in the Keychain, but the earlier backup password file could not be removed. Delete backup-password beside the Hub configuration yourself.")
        case let .passwordFileLeftAside(path):
            return HubL10n.format("hub.backup.maint.fileLeftAside", fallback: "An earlier backup password file was left at %1$@ when moving it into the Keychain stopped part way. Check that Backups shows the recovery password as saved, then delete that file.", arguments: [path])
        }
    }
}

/// What the Keychain item holds compared with a password the app offers.
enum HubBackupPasswordComparison: Equatable {
    case missing
    case equal
    case different
}

/// Where the unattended backup password is kept (M06-T12, M06-T17). The app's own is
/// `HubServiceBackupPasswordStore`; tests supply a fake and never touch a keychain.
protocol HubBackupPasswordStore: AnyObject, Sendable {
    /// Saves `password` as the item for `account` and reads it back through the service's
    /// own access; throws unless the service can read exactly these bytes.
    func store(_ password: [UInt8], account: String) throws
    /// Creates the item only if the account is vacant and reads it back.
    func create(_ password: [UInt8], account: String) throws
    /// Compares `password` with the item for `account` through the service's access.
    func compare(_ password: [UInt8], account: String) throws -> HubBackupPasswordComparison
    /// Whether the item for `account` holds a password the service can use.
    func hasPassword(account: String) throws -> Bool
    /// A new random password, which is saved nowhere.
    func generate() throws -> String
}

/// The bundled service binary keeps the item (DEC-123, option A): the app runs
/// `tesatlas-hub backup-password create|store|compare|status --account <account>` and writes the
/// password as one line on that process's standard input, never an argument, environment
/// variable or file. The item is created by the service binary, so the LaunchAgent (the
/// same binary) reads it without a prompt and the app itself cannot read it. The item is a
/// generic password, service `uk.magrathean.tesatlas.hub.backup`, account the configured
/// path or `unattended-backup`. The password is never logged.
final class HubServiceBackupPasswordStore: HubBackupPasswordStore {
    typealias Runner = @Sendable (_ arguments: [String], _ standardInput: String?) -> Result<String, Error>

    private let run: Runner

    init(run: @escaping Runner = HubServiceBackupPasswordStore.embedded) {
        self.run = run
    }

    func store(_ password: [UInt8], account: String) throws {
        guard try outcome("store", account: account, password: password) == "stored" else {
            throw HubMaintenanceError.unreadableReport
        }
    }

    func create(_ password: [UInt8], account: String) throws {
        guard try outcome("create", account: account, password: password) == "stored" else {
            throw HubMaintenanceError.unreadableReport
        }
    }

    func compare(_ password: [UInt8], account: String) throws -> HubBackupPasswordComparison {
        switch try outcome("compare", account: account, password: password) {
        case "missing": return .missing
        case "equal": return .equal
        case "different": return .different
        default: throw HubMaintenanceError.unreadableReport
        }
    }

    func hasPassword(account: String) throws -> Bool {
        switch try outcome("status", account: account, password: nil) {
        case "present": return true
        case "missing": return false
        default: throw HubMaintenanceError.unreadableReport
        }
    }

    /// The one line `generate-backup-password` prints: eight groups of four characters.
    func generate() throws -> String {
        let password = try run(["generate-backup-password"], nil).get().trimmingCharacters(in: .whitespacesAndNewlines)
        guard password.range(of: "^[A-Z2-7]{4}(-[A-Z2-7]{4}){7}$", options: .regularExpression) != nil else {
            throw HubMaintenanceError.unreadableReport
        }
        return password
    }

    private func outcome(_ action: String, account: String, password: [UInt8]?) throws -> String {
        var input: String?
        if let password {
            guard let text = Self.standardInput(for: password) else { throw HubMaintenanceError.passwordFileRefused }
            input = text
        }
        switch run(["backup-password", action, "--account", account], input) {
        case let .success(output):
            let line = output.split(separator: "\n").last.map(String.init) ?? ""
            guard let object = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any],
                  let value = object["backupPassword"] as? String else {
                throw HubMaintenanceError.unreadableReport
            }
            return value
        case let .failure(error):
            let text = error.localizedDescription
            throw HubMaintenanceError.passwordNotSaved(HubServiceRefusal.parse(text)?.message ?? text)
        }
    }

    /// The password as `backup-password` reads it back exactly (REV-CX-M06-T17 CR-7): the
    /// service drops one final LF or CR LF, so a final LF is added unless the password
    /// itself ends in CR. Every CR, LF and NUL inside is the password's own.
    static func standardInput(for password: [UInt8]) -> String? {
        guard let text = String(bytes: password, encoding: .utf8) else { return nil }
        return password.last == UInt8(ascii: "\r") ? text : text + "\n"
    }

    /// The bundled `tesatlas-hub`, the same file the LaunchAgent runs.
    static func embedded(arguments: [String], standardInput: String?) -> Result<String, Error> {
        guard let executable = Bundle.main.url(forResource: "tesatlas-hub", withExtension: nil) else {
            return .failure(HubActionError.missingResource("tesatlas-hub"))
        }
        return HubProcessExecutor.runAndWait(executable: executable, arguments: arguments,
                                             stdin: standardInput, timeout: 30)
    }

    static func validateConfigEdit(_ original: String, _ updated: String) throws {
        let payload = try JSONEncoder().encode([original, updated])
        let result = embedded(arguments: ["backup-config-check"], standardInput: String(decoding: payload, as: UTF8.self))
        guard case .success = result else { throw HubMaintenanceError.backupConfigEditRefused }
    }
}

/// An earlier plaintext password file, held open from its checks to its removal (M06-T17).
/// The directory and the file stay open, so the bytes moved are the bytes checked and only
/// that same file is removed: a file grown, rewritten or replaced meanwhile is refused.
final class HubHeldPasswordFile {
    private let directory: Int32
    private let descriptor: Int32
    private let name: String
    private let asideBase: String
    private let checked: stat
    /// The file's bytes as read and checked, before the final line end is dropped.
    private var raw: [UInt8]
    private(set) var bytes: [UInt8]

    /// The prefix of the name a file has while it is being removed (see
    /// `removeIfUnchanged`): `.backup-password.removing-` for the app's own file.
    static func asidePrefix(for base: String) -> String { ".\(base).removing-" }

    /// Tests: runs right after the file is renamed aside, with the aside path.
    static var afterRenameAside: (@Sendable (String) -> Void)? {
        get { renameAsideHook.withLock { $0 } }
        set { renameAsideHook.withLock { $0 = newValue } }
    }
    private static let renameAsideHook = OSAllocatedUnfairLock<(@Sendable (String) -> Void)?>(initialState: nil)

    /// Opens `url`; nil when there is no such file. Refuses a link, a non-regular file, a
    /// file of another owner, any group or other mode bit, an ACL `allow` entry (the
    /// service's own rule), an empty file, one over 1 KiB, text that is not UTF-8, and a
    /// file that changes while it is read. One trailing line end is dropped.
    static func open(_ url: URL, asideBase: String? = nil) throws -> HubHeldPasswordFile? {
        let directory = Darwin.open(url.deletingLastPathComponent().path, O_RDONLY | O_DIRECTORY | O_CLOEXEC)
        guard directory >= 0 else { throw HubMaintenanceError.passwordFileRefused }
        let name = url.lastPathComponent
        let descriptor = openat(directory, name, O_RDONLY | O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK)
        guard descriptor >= 0 else {
            let missing = errno == ENOENT
            close(directory)
            if missing { return nil }
            throw HubMaintenanceError.passwordFileRefused
        }
        do {
            var info = stat()
            guard fstat(descriptor, &info) == 0, (info.st_mode & S_IFMT) == S_IFREG,
                  info.st_uid == getuid(), (info.st_mode & 0o077) == 0,
                  info.st_size > 0, info.st_size <= 1024,
                  try !aclGrantsAccess(descriptor) else {
                throw HubMaintenanceError.passwordFileRefused
            }
            var bytes = [UInt8](repeating: 0, count: 1025)
            var filled = 0
            while filled < bytes.count {
                let count = bytes.withUnsafeMutableBytes { read(descriptor, $0.baseAddress! + filled, $0.count - filled) }
                if count < 0 && errno == EINTR { continue }
                guard count >= 0 else { throw HubMaintenanceError.passwordFileRefused }
                if count == 0 { break }
                filled += count
            }
            bytes.removeSubrange(filled...)
            var raw = bytes
            var after = stat()
            guard fstat(descriptor, &after) == 0, Self.same(info, after), filled == Int(info.st_size) else {
                for index in bytes.indices { bytes[index] = 0 }
                for index in raw.indices { raw[index] = 0 }
                throw HubMaintenanceError.passwordFileChanged
            }
            if bytes.last == UInt8(ascii: "\n") {
                bytes.removeLast()
                if bytes.last == UInt8(ascii: "\r") { bytes.removeLast() }
            }
            guard !bytes.isEmpty, String(bytes: bytes, encoding: .utf8) != nil else {
                for index in bytes.indices { bytes[index] = 0 }
                for index in raw.indices { raw[index] = 0 }
                throw HubMaintenanceError.passwordFileRefused
            }
            return HubHeldPasswordFile(directory: directory, descriptor: descriptor, name: name,
                                       asideBase: asideBase ?? name, checked: info, raw: raw, bytes: bytes)
        } catch {
            close(descriptor)
            close(directory)
            throw error
        }
    }

    private init(directory: Int32, descriptor: Int32, name: String, asideBase: String, checked: stat,
                 raw: [UInt8], bytes: [UInt8]) {
        self.directory = directory
        self.descriptor = descriptor
        self.name = name
        self.asideBase = asideBase
        self.checked = checked
        self.raw = raw
        self.bytes = bytes
    }

    deinit {
        for index in bytes.indices { bytes[index] = 0 }
        for index in raw.indices { raw[index] = 0 }
        close(descriptor)
        close(directory)
    }

    /// Removes the name only while it still refers to the held, unchanged file. macOS has
    /// no unlink-by-descriptor, so the name is first renamed aside in the same folder and
    /// removed only when the entry moved is the held file and still holds exactly the
    /// checked bytes (REV-CX-M06-T17 CR-3: a writer with the file open may change it up to
    /// the rename); anything else is put back and refused. An aside name that cannot be put
    /// back is reported by its path (CR-4), and the app finds such names on its next open.
    func removeIfUnchanged() throws {
        var now = stat()
        guard fstat(descriptor, &now) == 0, Self.same(checked, now) else {
            throw HubMaintenanceError.passwordFileChanged
        }
        let aside = Self.asidePrefix(for: asideBase) + UUID().uuidString
        guard renameatx_np(directory, name, directory, aside, UInt32(RENAME_EXCL)) == 0 else {
            throw errno == ENOENT ? HubMaintenanceError.passwordFileChanged : HubMaintenanceError.passwordFileNotRemoved
        }
        Self.afterRenameAside?(asidePath(aside))
        var moved = stat()
        var held = stat()
        guard fstatat(directory, aside, &moved, AT_SYMLINK_NOFOLLOW) == 0,
              moved.st_dev == now.st_dev, moved.st_ino == now.st_ino,
              fstat(descriptor, &held) == 0, Self.same(checked, held), heldBytesUnchanged() else {
            try putBack(aside)
            throw HubMaintenanceError.passwordFileChanged
        }
        guard unlinkat(directory, aside, 0) == 0 else {
            try putBack(aside)
            throw HubMaintenanceError.passwordFileNotRemoved
        }
    }

    /// Renames `aside` back to the file's name; a refusal names where the file is.
    private func putBack(_ aside: String) throws {
        guard renameatx_np(directory, aside, directory, name, UInt32(RENAME_EXCL)) == 0 else {
            throw HubMaintenanceError.passwordFileLeftAside(asidePath(aside))
        }
    }

    private func asidePath(_ aside: String) -> String {
        var buffer = [CChar](repeating: 0, count: Int(MAXPATHLEN))
        guard fcntl(directory, F_GETPATH, &buffer) == 0 else { return aside }
        let path = String(decoding: buffer.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
        return URL(fileURLWithPath: path).appendingPathComponent(aside).path
    }

    /// Whether the held file still holds exactly the checked bytes, read again from the start.
    private func heldBytesUnchanged() -> Bool {
        var again = [UInt8](repeating: 0, count: raw.count + 1)
        defer { for index in again.indices { again[index] = 0 } }
        var filled = 0
        while filled < again.count {
            let count = again.withUnsafeMutableBytes { pread(descriptor, $0.baseAddress! + filled, $0.count - filled, off_t(filled)) }
            if count < 0 && errno == EINTR { continue }
            guard count >= 0 else { return false }
            if count == 0 { break }
            filled += count
        }
        return filled == raw.count && again[..<filled].elementsEqual(raw)
    }

    private static func same(_ first: stat, _ second: stat) -> Bool {
        first.st_dev == second.st_dev && first.st_ino == second.st_ino && first.st_size == second.st_size
            && first.st_mtimespec.tv_sec == second.st_mtimespec.tv_sec
            && first.st_mtimespec.tv_nsec == second.st_mtimespec.tv_nsec
            && first.st_nlink == second.st_nlink
    }

    /// Whether the open file's extended ACL holds an `allow` entry (the service's rule:
    /// a deny-only list grants nothing). Fails closed.
    static func aclGrantsAccess(_ descriptor: Int32) throws -> Bool {
        guard let acl = acl_get_fd_np(descriptor, ACL_TYPE_EXTENDED) else {
            if errno == ENOENT { return false }
            throw HubMaintenanceError.passwordFileRefused
        }
        defer { acl_free(UnsafeMutableRawPointer(acl)) }
        var entry: acl_entry_t?
        var which = ACL_FIRST_ENTRY.rawValue
        while acl_get_entry(acl, which, &entry) == 0, let current = entry {
            var tag = ACL_UNDEFINED_TAG
            guard acl_get_tag_type(current, &tag) == 0 else { return true }
            if tag == ACL_EXTENDED_ALLOW { return true }
            which = ACL_NEXT_ENTRY.rawValue
        }
        return false
    }
}

/// The app's backend: the Hub's configuration file and its commands.
/// Constant once made. The file manager is never changed and has no delegate, so any queue may use it.
final class HubControllerMaintenance: HubMaintenanceBackend, @unchecked Sendable {
    /// The name the configuration gives the password, next to `config.toml`. On the Mac
    /// it names the Keychain item; a file of that name is an earlier plaintext copy,
    /// moved into the Keychain and removed (M06-T12, M06-T17).
    static let passwordFileName = "backup-password"

    private let controller: HubController
    private let fileManager: FileManager
    private let passwordStore: HubBackupPasswordStore
    private let validateEdit: @Sendable (String, String) throws -> Void
    private let writeConfig: @Sendable (Data, URL) throws -> Void
    private static let backupSettingsQueue = DispatchQueue(label: "uk.magrathean.tesatlas.hub.backup-settings",
                                                           qos: .userInitiated)

    convenience init(controller: HubController, fileManager: FileManager = .default) {
        self.init(controller: controller, fileManager: fileManager,
                  passwordStore: HubServiceBackupPasswordStore(),
                  validateEdit: HubServiceBackupPasswordStore.validateConfigEdit)
    }

    init(controller: HubController, fileManager: FileManager = .default,
         passwordStore: HubBackupPasswordStore, validateEdit: @escaping @Sendable (String, String) throws -> Void = { _, _ in },
         writeConfig: @escaping @Sendable (Data, URL) throws -> Void = HubController.writeDurablePrivateFile) {
        self.controller = controller
        self.fileManager = fileManager
        self.passwordStore = passwordStore
        self.validateEdit = validateEdit
        self.writeConfig = writeConfig
    }

    nonisolated var dataDirectory: URL? { controller.maintenanceDataDirectory }

    @MainActor var vehicleNames: [UUID: String] {
        Dictionary(controller.snapshot.controlVehicles.map { ($0.id, $0.displayName) },
                   uniquingKeysWith: { first, _ in first })
    }

    private var configPath: URL { controller.maintenanceConfigPath }

    /// The app's own password name beside `config.toml`.
    private var passwordName: URL {
        configPath.deletingLastPathComponent().appendingPathComponent(Self.passwordFileName)
    }

    /// The account `backup-password` uses when the configuration names no path (the
    /// service's `DEFAULT_ACCOUNT`).
    static let defaultKeychainAccount = "unattended-backup"

    /// Where the configuration says the password comes from (M06-T13), as the service reads
    /// it on the Mac: no source with a path means the Keychain, no source and no path means
    /// nothing is configured.
    enum PasswordSource: Equatable {
        case keychain(account: String)
        case file
        case unset
        case unknown(String)
    }

    static func passwordSource(of schedule: HubBackupSchedule) -> PasswordSource {
        switch schedule.passwordSource {
        case nil: return schedule.passwordFile.map { .keychain(account: $0) } ?? .unset
        case "keychain"?: return .keychain(account: schedule.passwordFile ?? defaultKeychainAccount)
        case "file"?: return .file
        case let other?: return .unknown(other)
        }
    }

    @MainActor func loadBackupSchedule(completion: @escaping @MainActor @Sendable (Result<HubBackupSchedule, Error>) -> Void) {
        performBackupSettingsWork(loadBackupSchedule, completion: completion)
    }

    @MainActor func saveBackupSchedule(_ schedule: HubBackupSchedule, password: String?,
                            completion: @escaping @MainActor @Sendable (Result<HubBackupSchedule, Error>) -> Void) {
        performBackupSettingsWork({ self.saveBackupSchedule(schedule, password: password) }, completion: completion)
    }

    @MainActor func generateBackupPassword(completion: @escaping @MainActor @Sendable (Result<String, Error>) -> Void) {
        performBackupSettingsWork({ Result { try self.passwordStore.generate() } }, completion: completion)
    }

    @MainActor private func performBackupSettingsWork<Value>(_ work: @escaping @Sendable () -> Result<Value, Error>,
                                                  completion: @escaping @MainActor @Sendable (Result<Value, Error>) -> Void) {
        Self.backupSettingsQueue.async {
            let result = work()
            DispatchQueue.main.async { completion(result) }
        }
    }

    /// Reads the schedule. Only a Keychain source ever moves an earlier password file; a
    /// configured file source is left exactly as it is; an unknown source changes nothing
    /// and is shown. A move that fails or stops half way is shown, never hidden.
    nonisolated func loadBackupSchedule() -> Result<HubBackupSchedule, Error> {
        guard fileManager.fileExists(atPath: configPath.path) else { return .success(HubBackupSchedule()) }
        do {
            var schedule = HubBackupSchedule(config: try String(contentsOf: configPath, encoding: .utf8))
            var keychainAccount: String?
            switch Self.passwordSource(of: schedule) {
            case let .unknown(value):
                schedule.passwordNotice = HubMaintenanceError.passwordSourceUnknown(value).localizedDescription
            case .file:
                schedule.passwordStored = schedule.passwordFile != nil
            case .unset:
                schedule.passwordStored = false
            case let .keychain(account):
                keychainAccount = account
                do {
                    try migratePasswordFile(account: account)
                } catch {
                    schedule.passwordNotice = error.localizedDescription
                }
            }
            if let notice = finishAsideMoves(account: keychainAccount), schedule.passwordNotice == nil {
                schedule.passwordNotice = notice
            }
            if let keychainAccount {
                schedule.passwordStored = storedPassword(account: keychainAccount, notice: &schedule.passwordNotice)
            }
            return .success(schedule)
        } catch {
            return .failure(error)
        }
    }

    /// Whether the item holds a usable password; a Keychain that cannot answer is shown and
    /// counts as holding one, so an ordinary edit never demands the password again.
    private func storedPassword(account: String, notice: inout String?) -> Bool {
        do {
            return try passwordStore.hasPassword(account: account)
        } catch {
            if notice == nil { notice = error.localizedDescription }
            return true
        }
    }

    /// Moves an earlier plaintext password file into the Keychain and removes it (M06-T12,
    /// order of M06-T17 notes section 3). Only the app's own `backup-password` beside the
    /// configuration, only when the configuration names it as the Keychain account. The
    /// file is held open throughout. An item that already holds the same password finishes
    /// an interrupted move; an item that holds another password wins and the file stays
    /// (conflict). Otherwise the service saves and reads back the password, and only then
    /// is the same unchanged file removed. With no file there is nothing to do.
    func migratePasswordFile(account: String) throws {
        guard account == passwordName.path else { return }
        try migrate(passwordName, account: account)
    }

    private func migrate(_ file: URL, account: String) throws {
        guard let held = try HubHeldPasswordFile.open(file, asideBase: Self.passwordFileName) else { return }
        switch try passwordStore.compare(held.bytes, account: account) {
        case .equal: break
        case .different: throw HubMaintenanceError.passwordFileConflict
        case .missing: try passwordStore.create(held.bytes, account: account)
        }
        try held.removeIfUnchanged()
    }

    /// Earlier password files a move left under the aside name (`removeIfUnchanged`) when the
    /// app stopped between the rename and the removal (REV-CX-M06-T17 CR-4).
    private func asideFiles() -> [URL] {
        let folder = passwordName.deletingLastPathComponent()
        let prefix = HubHeldPasswordFile.asidePrefix(for: Self.passwordFileName)
        let names = (try? fileManager.contentsOfDirectory(atPath: folder.path)) ?? []
        return names.filter { $0.hasPrefix(prefix) }.sorted().map { folder.appendingPathComponent($0) }
    }

    /// Finishes a move that stopped after the rename aside, with the same checks as any
    /// move, when the configuration names the app's own Keychain account; otherwise, or
    /// when finishing is refused, the notice names the file left aside. Nil when none is.
    func finishAsideMoves(account: String?) -> String? {
        for aside in asideFiles() {
            do {
                guard account == passwordName.path else { throw HubMaintenanceError.passwordFileLeftAside(aside.path) }
                try migrate(aside, account: passwordName.path)
            } catch let HubMaintenanceError.passwordFileLeftAside(path) {
                return HubMaintenanceError.passwordFileLeftAside(path).localizedDescription
            } catch {
                return HubMaintenanceError.passwordFileLeftAside(aside.path).localizedDescription
            }
        }
        return nil
    }

    nonisolated func saveBackupSchedule(_ schedule: HubBackupSchedule, password: String?) -> Result<HubBackupSchedule, Error> {
        guard fileManager.fileExists(atPath: configPath.path) else { return .failure(HubMaintenanceError.configurationMissing) }
        do {
            let original = try String(contentsOf: configPath, encoding: .utf8)
            // The schedule is edited as one `[backup]` table; the Hub checks the result below.
            do { try HubConfigEditor.requireOwnTable(["backup"], in: original) }
            catch { throw HubMaintenanceError.backupConfigEditRefused }
            let current = HubBackupSchedule(config: original)
            var saved = schedule
            saved.passwordNotice = nil
            var namedSource: String?
            var newAccount: String?
            let source = Self.passwordSource(of: current)
            if case let .unknown(value) = source { throw HubMaintenanceError.passwordSourceUnknown(value) }
            if let password {
                guard password.count >= HubBackupSchedule.minimumPasswordLength else {
                    throw HubMaintenanceError.passwordTooShort
                }
                // Match the app's one-line password entry.
                if let last = password.utf8.last, last == UInt8(ascii: "\n") || last == UInt8(ascii: "\r") {
                    throw HubMaintenanceError.passwordEndsInLineBreak
                }
                // A separate account lets a running Hub keep using its previous
                // schedule and protects the passwords for older generations.
                let account = passwordName.path + "-" + UUID().uuidString.lowercased()
                newAccount = account
                saved.passwordFile = account
                saved.passwordStored = true
                namedSource = Self.keychainPasswordSource
            } else {
                // The configured source and path stay; only the edited keys change.
                saved.passwordFile = current.passwordFile
                saved.passwordSource = current.passwordSource
                if case .keychain = source, current.passwordSource == nil {
                    namedSource = Self.keychainPasswordSource
                }
            }
            if let namedSource { saved.passwordSource = namedSource }
            var updated = saved.applied(to: original)
            if let namedSource { updated = Self.naming(passwordSource: namedSource, in: updated) }
            try validateEdit(original, updated)
            if let password, let account = newAccount {
                var bytes = Array(password.utf8)
                defer { for index in bytes.indices { bytes[index] = 0 } }
                try passwordStore.create(bytes, account: account)
            }
            if updated != original {
                guard try Data(contentsOf: configPath) == Data(original.utf8) else {
                    throw HubMaintenanceError.backupConfigEditRefused
                }
                try writeConfig(Data(updated.utf8), configPath)
            }
            if password == nil, case let .keychain(account) = source {
                do {
                    try migratePasswordFile(account: account)
                } catch {
                    saved.passwordNotice = error.localizedDescription
                }
            }
            return .success(saved)
        } catch {
            return .failure(error)
        }
    }

    /// The source the app's configuration names for the unattended password (M06-T13).
    static let keychainPasswordSource = "keychain"

    /// `config` with `password_source = "keychain"` in its `[backup]` table.
    static func namingKeychainSource(in config: String) -> String {
        naming(passwordSource: keychainPasswordSource, in: config)
    }

    /// `config` with exactly one `password_source` entry, `source`, in its `[backup]` table,
    /// whatever quoting the existing key used (`password_source`, `"password_source"` and
    /// `'password_source'` are one TOML key): the first is replaced and any repeat removed.
    /// Other lines, other tables and comments stay as they are.
    static func naming(passwordSource source: String, in config: String) -> String {
        var lines = config.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        guard let table = lines.firstIndex(where: HubBackupSchedule.isBackupHeader) else { return config }
        let entry = "password_source = \(HubController.tomlBasicString(source))"
        var end = lines[(table + 1)...].firstIndex(where: HubBackupSchedule.isTableHeaderLine) ?? lines.endIndex
        var found = false
        var index = table + 1
        while index < end {
            guard HubBackupSchedule.keyName(of: lines[index]) == "password_source" else { index += 1; continue }
            if found {
                lines.remove(at: index)
                end -= 1
                continue
            }
            found = true
            let indentation = String(lines[index].prefix { $0 == " " || $0 == "\t" })
            lines[index] = indentation + entry
            index += 1
        }
        if !found { lines.insert(entry, at: table + 1) }
        return lines.joined(separator: "\n")
    }

    @MainActor func readBackupStatus(completion: @escaping @MainActor @Sendable (Result<HubBackupStatus, Error>) -> Void) {
        controller.runMaintenanceCommand(["backup-status"]) { result in
            completion(result.flatMap { output -> Result<HubBackupStatus, Error> in
                guard let status = HubBackupStatus(report: output) else {
                    return .failure(HubMaintenanceError.unreadableReport)
                }
                return .success(status)
            })
        }
    }

    @MainActor func backUpNow(completion: @escaping @MainActor @Sendable (HubBackupRunState) -> Void) {
        controller.runMaintenanceCommand(["backup-now"]) { result in
            completion(HubBackupRunState.outcome(of: result))
        }
    }

    @MainActor func listPairedDevices(completion: @escaping @MainActor @Sendable (Result<[HubPairedDevice], Error>) -> Void) {
        controller.runMaintenanceCommand(["control", "paired-devices"]) { result in
            completion(result.flatMap { output -> Result<[HubPairedDevice], Error> in
                guard let devices = HubPairedDevice.list(from: output) else {
                    return .failure(HubMaintenanceError.unreadableReport)
                }
                return .success(devices)
            })
        }
    }

    @MainActor func revokeDevice(_ id: UUID, completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        controller.runMaintenanceCommand(["control", "revoke-device", id.uuidString.lowercased()]) { result in
            completion(result.map { _ in () })
        }
    }

    @MainActor func pairPhone(completion: @escaping @MainActor @Sendable (Result<HubPairingInvitation, Error>) -> Void) {
        controller.pairPhone(completion: completion)
    }
}

// MARK: History repairs (M03-T28c)

/// What `tesatlas-hub repairs summary` reports for one car: counts, the schedule and
/// the job that is running. Read-only.
struct HubRepairSummary: Equatable {
    var indexed = false
    var planned = 0
    var active = 0
    var undone = 0
    var superseded = 0
    var suppressed = 0
    var protectedCount = 0
    var attested = 0
    var automatic = false
    var lastRunMs: Int64?
    var nextRunMs: Int64?
    var lastOutcome: String?
    var lastFailure: String?
    var running = false

    init() {}

    /// The last JSON line of the command's output.
    init?(report: String) {
        guard let object = HubRepairJSON.object(in: report) else { return nil }
        func count(_ key: String) -> Int { (object[key] as? NSNumber)?.intValue ?? 0 }
        indexed = object["indexed"] as? Bool ?? false
        planned = count("planned")
        active = count("active")
        undone = count("undone")
        superseded = count("superseded")
        suppressed = count("suppressed")
        protectedCount = count("protected")
        attested = count("attested")
        running = object["runningJob"] is [String: Any]
        guard let schedule = object["schedule"] as? [String: Any] else { return }
        automatic = schedule["automatic"] as? Bool ?? false
        lastRunMs = (schedule["lastRunMs"] as? NSNumber)?.int64Value
        nextRunMs = (schedule["nextRunMs"] as? NSNumber)?.int64Value
        lastOutcome = schedule["lastOutcome"] as? String
        lastFailure = schedule["lastFailure"] as? String
    }
}

enum HubRepairJSON {
    static func object(in output: String) -> [String: Any]? {
        guard let line = output.split(whereSeparator: \.isNewline).last,
              let value = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else {
            return nil
        }
        return value
    }
}

enum HubRepairEntity: String, Equatable {
    case drive
    case position
}

enum HubRepairTarget: Equatable {
    case batch(Int64)
    case component(String)
}

/// One owner-channel repair verb (`tesatlas-hub repairs <verb> --vehicle <id>`).
enum HubRepairAction: Equatable {
    case checkNow
    /// The owner's own record that a real phone showed the repaired history goes with On.
    case automatic(on: Bool, phoneWitness: Bool)
    case protect(entity: HubRepairEntity, id: Int64)
    case attest([Int64])
    case undo(HubRepairTarget)
    case retry(componentKey: String)

    var arguments: [String] {
        switch self {
        case .checkNow: return ["check-now"]
        case let .automatic(on, witness): return ["automatic", on ? "on" : "off"] + (on && witness ? ["--phone-witness"] : [])
        case let .protect(entity, id): return ["protect", "--entity", entity.rawValue, "--entity-id", String(id), "--reason", "protect"]
        case let .attest(ids): return ["attest", "--drive-ids", ids.map(String.init).joined(separator: ",")]
        case let .undo(.batch(id)): return ["undo", "--batch-id", String(id)]
        case let .undo(.component(key)): return ["undo", "--component-key", key]
        case let .retry(key): return ["retry", "--component-key", key]
        }
    }
}

/// What a finished repair verb reports.
enum HubRepairResult: Equatable {
    case noChange
    /// Gaps were found, and none of them can be repaired.
    case refused
    case repaired(batchId: Int64)
    case deferred
    case automatic(on: Bool)
    case protected
    case attested(requested: Int, attested: Int)
    case undone(restoredRows: Int)
    case retried

    /// `result` is the verb's own answer (a sync verb's inline result, or a finished job's).
    static func parse(_ action: HubRepairAction, result: [String: Any]?) -> HubRepairResult? {
        func number(_ key: String) -> Int? { (result?[key] as? NSNumber)?.intValue }
        switch action {
        case .checkNow:
            switch result?["outcome"] as? String {
            case "no_change": return .noChange
            case "refused": return .refused
            case "repaired":
                guard let batch = (result?["batchId"] as? NSNumber)?.int64Value else { return nil }
                return .repaired(batchId: batch)
            case "deferred", "not_run": return .deferred
            default: return nil
            }
        case let .automatic(on, _): return .automatic(on: on)
        case .protect: return .protected
        case .attest:
            guard let requested = number("requested"), let attested = number("attested") else { return nil }
            return .attested(requested: requested, attested: attested)
        case .undo:
            guard result?["outcome"] as? String == "undone" else { return nil }
            return .undone(restoredRows: number("restoredRows") ?? 0)
        case .retry: return .retried
        }
    }
}

enum HubRepairError: LocalizedError, Equatable {
    /// A job ended with this code.
    case jobFailed(String)
    case stillRunning

    var errorDescription: String? {
        switch self {
        case let .jobFailed(code): return "\(code): the repair job failed"
        case .stillRunning: return "repair_busy: the repair job is still running"
        }
    }
}

/// What Service details > History repairs needs. The app's own is `HubControllerMaintenance`;
/// tests supply a fake. Every completion runs on the main queue.
protocol HubRepairsBackend: AnyObject {
    /// Car names by Hub vehicle id.
    @MainActor var vehicleNames: [UUID: String] { get }
    @MainActor func repairSummary(vehicle: UUID, completion: @escaping @MainActor @Sendable (Result<HubRepairSummary, Error>) -> Void)
    /// Runs one verb; a job (check now, undo) is followed until it ends.
    @MainActor func repairAct(_ action: HubRepairAction, vehicle: UUID,
                   completion: @escaping @MainActor @Sendable (Result<HubRepairResult, Error>) -> Void)
}

extension HubControllerMaintenance: HubRepairsBackend {
    /// How often a running job's receipt is read, and for how many reads.
    static let repairPollSeconds = 1.0
    static let repairPollLimit = 900

    @MainActor func repairSummary(vehicle: UUID, completion: @escaping @MainActor @Sendable (Result<HubRepairSummary, Error>) -> Void) {
        controller.runMaintenanceCommand(["repairs", "summary", "--vehicle", vehicle.uuidString.lowercased()]) { result in
            completion(result.flatMap { output in
                HubRepairSummary(report: output).map { .success($0) } ?? .failure(HubMaintenanceError.unreadableReport)
            })
        }
    }

    @MainActor func repairAct(_ action: HubRepairAction, vehicle: UUID,
                   completion: @escaping @MainActor @Sendable (Result<HubRepairResult, Error>) -> Void) {
        let arguments = ["repairs"] + action.arguments + ["--vehicle", vehicle.uuidString.lowercased()]
        controller.runMaintenanceCommand(arguments) { [weak self] result in
            switch result {
            case let .failure(error): completion(.failure(error))
            case let .success(output): self?.finishRepair(action, receipt: output, polls: 0, completion: completion)
            }
        }
    }

    @MainActor private func finishRepair(_ action: HubRepairAction, receipt output: String, polls: Int,
                              completion: @escaping @MainActor @Sendable (Result<HubRepairResult, Error>) -> Void) {
        guard let receipt = HubRepairJSON.object(in: output), let state = receipt["state"] as? String else {
            completion(.failure(HubMaintenanceError.unreadableReport))
            return
        }
        switch state {
        case "done":
            completion(HubRepairResult.parse(action, result: receipt["result"] as? [String: Any])
                .map { .success($0) } ?? .failure(HubMaintenanceError.unreadableReport))
        case "failed":
            completion(.failure(HubRepairError.jobFailed(receipt["code"] as? String ?? "repair_failed")))
        case "accepted", "running":
            guard let jobId = (receipt["jobId"] as? NSNumber)?.uint64Value else {
                completion(.failure(HubMaintenanceError.unreadableReport))
                return
            }
            guard polls < Self.repairPollLimit else {
                completion(.failure(HubRepairError.stillRunning))
                return
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.repairPollSeconds) { [weak self] in
                guard let self else { return }
                self.controller.runMaintenanceCommand(["repairs", "job", "--job-id", String(jobId)]) { [weak self] result in
                    switch result {
                    case let .failure(error): completion(.failure(error))
                    case let .success(next): self?.finishRepair(action, receipt: next, polls: polls + 1, completion: completion)
                    }
                }
            }
        default:
            completion(.failure(HubMaintenanceError.unreadableReport))
        }
    }
}
