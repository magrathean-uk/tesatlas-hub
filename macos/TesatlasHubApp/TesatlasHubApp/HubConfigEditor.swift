// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// Every change the app makes to the text of `config.toml`. Table headers and keys are read
/// as TOML key paths, so `[ geocoder ]` and `["geocoder"]` are the table `[geocoder]`. A
/// setting written in a form this cannot change without defining it twice (dotted keys, an
/// inline table, an array of tables, a multi-line string) is refused, and the text stays as
/// it is. Other tables, other keys and comments are kept.
struct HubConfigEditor {
    enum Refusal: LocalizedError, Equatable {
        case unsupportedForm
        case refusedByHub

        var errorDescription: String? {
            switch self {
            case .unsupportedForm:
                return HubL10n.text("hub.config.unsupportedForm", fallback: "Hub's configuration writes this setting in a form the app cannot change safely. Nothing was changed. Write the setting in its own table in config.toml, then try again.")
            case .refusedByHub:
                return HubL10n.text("hub.config.refusedByHub", fallback: "Hub did not accept its configuration with this change, so nothing was changed.")
            }
        }
    }

    private var lines: [String]
    private let endsWithNewline: Bool

    init(_ content: String) throws {
        lines = content.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        endsWithNewline = content.hasSuffix("\n")
        _ = try Self.statements(in: lines)
    }

    var content: String {
        lines.joined(separator: "\n") + (endsWithNewline && lines.last != "" ? "\n" : "")
    }

    // MARK: Edits

    /// Writes `key = value` in `table`: in place of the present value, else after `earlierKey`
    /// or the table's header, else in a new table at the end.
    mutating func set(_ key: String, to value: String, in table: [String], after earlierKey: String? = nil) throws {
        let place = try self.place(of: table)
        let entry = "\(key) = \(value)"
        let present = place.keys.filter { $0.path.first == key }
        guard present.count <= 1 else { throw Refusal.unsupportedForm }
        if let present = present.first {
            guard present.path.count == 1, present.lastLine == present.line else { throw Refusal.unsupportedForm }
            lines[present.line] = String(lines[present.line].prefix { $0 == " " || $0 == "\t" }) + entry
        } else if let header = place.header {
            let earlier = place.keys.first { $0.path == [earlierKey ?? key] }?.lastLine
            lines.insert(entry, at: (earlier ?? header) + 1)
        } else {
            if !lines.isEmpty && lines.last != "" { lines.append("") }
            lines.append("[\(table.joined(separator: "."))]")
            lines.append(entry)
        }
    }

    func contains(_ key: String, in table: [String]) throws -> Bool {
        try place(of: table).keys.contains { $0.path.first == key }
    }

    /// Removes `table` and every table below it.
    private mutating func remove(_ table: [String]) throws {
        _ = try place(of: table)
        var kept: [String] = []
        var next = 0
        var dropping = false
        for (line, statement) in try Self.statements(in: lines) {
            guard case let .header(path, _) = statement else { continue }
            if !dropping { kept += lines[next..<line] }
            next = line
            dropping = path.starts(with: table)
        }
        if !dropping { kept += lines[next...] }
        lines = kept
    }

    static func settingCollectorProvider(_ provider: String, in content: String) throws -> String {
        precondition(provider == "legacy" || provider == "fleet")
        var editor = try HubConfigEditor(content)
        try editor.set("provider", to: "\"\(provider)\"", in: collector)
        return editor.content
    }

    static func settingCollectorInterval(_ seconds: Int, in content: String) throws -> String {
        precondition(seconds >= 0)
        var editor = try HubConfigEditor(content)
        try editor.set("interval_seconds", to: String(seconds), in: collector)
        return editor.content
    }

    static func enablingLegacyAuth(in content: String) throws -> String {
        var editor = try HubConfigEditor(content)
        try editor.set("enabled", to: "true", in: legacyAuth)
        return editor.content
    }

    /// Sets `enabled` in the `[geocoder]` table, adding the table when it is missing.
    /// Turning lookup on also writes the named provider's endpoint when the table has
    /// none, so the Hub never falls back to a provider the owner did not see; an
    /// endpoint the owner set by hand is kept. Turning it off leaves the endpoint.
    static func settingAddressLookup(_ enabled: Bool, in content: String) throws -> String {
        var editor = try HubConfigEditor(content)
        try editor.set("enabled", to: enabled ? "true" : "false", in: geocoder)
        if enabled, try !editor.contains("endpoint", in: geocoder) {
            try editor.set("endpoint", to: basicString(HubController.addressLookupEndpoint), in: geocoder, after: "enabled")
        }
        return editor.content
    }

    /// Address and terrain lookups contact other servers, so a configuration that does not
    /// mention them gets them written as off.
    static func addingOfflineDefaults(to content: String) throws -> String {
        var editor = try HubConfigEditor(content)
        for table in [geocoder, ["terrain"]] {
            if try !editor.contains("enabled", in: table) { try editor.set("enabled", to: "false", in: table) }
        }
        return editor.content
    }

    /// The history-only copy of `content` the importer runs against: collection interval 0,
    /// `[collector.legacy_auth] enabled = false`, and no `[collector.fleet_telemetry]` tables.
    static func historyOnlyImport(_ content: String) throws -> String {
        var editor = try HubConfigEditor(content)
        try editor.remove(["collector", "fleet_telemetry"])
        while editor.lines.last == "" { editor.lines.removeLast() }
        try editor.set("interval_seconds", to: "0", in: collector)
        try editor.set("enabled", to: "false", in: legacyAuth)
        return editor.lines.joined(separator: "\n") + "\n"
    }

    /// Refuses a table that is not written as one `[table]` of its own.
    static func requireOwnTable(_ table: [String], in content: String) throws {
        let lines = content.split(whereSeparator: \.isNewline).map(String.init)
        for (_, statement) in try statements(in: lines, skippingUnreadable: true) {
            switch statement {
            case let .header(path, isArray):
                if isArray, table.starts(with: path) { throw Refusal.unsupportedForm }
            case let .assignment(owner, key, _, _):
                if definesElsewhere(table, owner: owner, key: key) { throw Refusal.unsupportedForm }
            }
        }
    }

    // MARK: Reading

    static func collectorProvider(in content: String) -> String? {
        string(at: collector + ["provider"], in: content).flatMap { ["legacy", "fleet"].contains($0) ? $0 : nil }
    }

    static func collectorIntervalSeconds(in content: String) -> Int? {
        value(at: collector + ["interval_seconds"], in: content)
            .flatMap { Int($0.replacingOccurrences(of: "_", with: "")) }
    }

    /// A missing file or table, or a value other than `true`, reads as off.
    static func addressLookupEnabled(in content: String?) -> Bool {
        content.flatMap { value(at: geocoder + ["enabled"], in: $0) } == "true"
    }

    /// Whether the configuration is the history-only one (`[import_source] mode`).
    static func isHistoryOnly(_ content: String) -> Bool {
        string(at: ["import_source", "mode"], in: content) == "history-only"
    }

    /// A string value; nil when it is absent or not a plain one-line string.
    static func string(at path: [String], in content: String) -> String? {
        value(at: path, in: content).flatMap { HubDataRemover.decodeString(Substring($0)) }
    }

    /// The text of one value without its comment. A line this cannot read is passed over, so
    /// an unusual setting elsewhere hides nothing.
    private static func value(at path: [String], in content: String) -> String? {
        let lines = content.split(whereSeparator: \.isNewline).map(String.init)
        for (_, statement) in (try? statements(in: lines, skippingUnreadable: true)) ?? [] {
            if case let .assignment(owner, key, value, _) = statement, owner + key == path {
                return uncommented(value)
            }
        }
        return nil
    }

    // MARK: Lines

    private static let collector = ["collector"]
    private static let legacyAuth = ["collector", "legacy_auth"]
    private static let geocoder = ["geocoder"]

    private enum Statement {
        case header(path: [String], isArray: Bool)
        /// A key in `owner`, the table it stands in; a multi-line array ends at `lastLine`.
        case assignment(owner: [String], key: [String], value: String, lastLine: Int)
    }

    private struct Place {
        var header: Int?
        var keys: [(path: [String], line: Int, lastLine: Int)] = []
    }

    private func place(of table: [String]) throws -> Place {
        var place = Place()
        for (line, statement) in try Self.statements(in: lines) {
            switch statement {
            case let .header(path, isArray):
                if isArray, table.starts(with: path) { throw Refusal.unsupportedForm }
                guard path == table else { continue }
                guard place.header == nil else { throw Refusal.unsupportedForm }
                place.header = line
            case let .assignment(owner, key, _, lastLine):
                if Self.definesElsewhere(table, owner: owner, key: key) { throw Refusal.unsupportedForm }
                if owner == table { place.keys.append((path: key, line: line, lastLine: lastLine)) }
            }
        }
        return place
    }

    /// Whether `key` in `owner` defines `table`, or a part of it, without the table's header.
    private static func definesElsewhere(_ table: [String], owner: [String], key: [String]) -> Bool {
        let full = owner + key
        return !owner.starts(with: table) && (table.starts(with: full) || full.starts(with: table))
    }

    private static func statements(in lines: [String],
                                   skippingUnreadable: Bool = false) throws -> [(line: Int, statement: Statement)] {
        let multiLineString = [String(repeating: "\"", count: 3), String(repeating: "'", count: 3)]
        // Only LF ends a line here, so CR LF text would be read as one line.
        guard skippingUnreadable || !lines.contains(where: { line in
            line.unicodeScalars.contains("\r") || multiLineString.contains { line.contains($0) }
        }) else { throw Refusal.unsupportedForm }
        var found: [(line: Int, statement: Statement)] = []
        var table: [String] = []
        var index = 0
        while index < lines.count {
            let line = index
            index += 1
            do {
                if let read = try Self.header(lines[line]) {
                    table = read.path
                    found.append((line: line, statement: Statement.header(path: read.path, isArray: read.isArray)))
                } else if let read = try Self.assignment(lines[line]) {
                    var open = bracketBalance(read.value)
                    while open > 0, index < lines.count {
                        open += bracketBalance(lines[index])
                        index += 1
                    }
                    found.append((line: line, statement: Statement.assignment(
                        owner: table, key: read.key, value: read.value, lastLine: index - 1)))
                }
            } catch {
                guard skippingUnreadable else { throw error }
            }
        }
        return found
    }

    /// A TOML table header's key path and whether it is an array of tables; nil for any
    /// other line. Throws for a header it cannot read.
    static func header(_ line: String) throws -> (path: [String], isArray: Bool)? {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        guard trimmed.hasPrefix("[") else { return nil }
        let isArray = trimmed.hasPrefix("[[")
        var rest = Substring(trimmed.dropFirst(isArray ? 2 : 1))
        let path = try keyPath(&rest, terminator: "]")
        rest = rest.dropFirst()
        if isArray {
            guard rest.hasPrefix("]") else { throw Refusal.unsupportedForm }
            rest = rest.dropFirst()
        }
        let tail = rest.trimmingCharacters(in: .whitespaces)
        guard tail.isEmpty || tail.hasPrefix("#") else { throw Refusal.unsupportedForm }
        return (path, isArray)
    }

    /// The key path and the value text of a `key = value` line; nil for a blank or
    /// comment line. Throws for a line whose key it cannot read.
    static func assignment(_ line: String) throws -> (key: [String], value: String)? {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty, !trimmed.hasPrefix("#") else { return nil }
        var rest = Substring(trimmed)
        let key = try keyPath(&rest, terminator: "=")
        return (key, String(rest.dropFirst()))
    }

    /// Reads dotted bare, "basic" and 'literal' keys up to `terminator`.
    private static func keyPath(_ text: inout Substring, terminator: Character) throws -> [String] {
        var parts: [String] = []
        while true {
            text = text.drop { $0 == " " || $0 == "\t" }
            guard let first = text.first else { throw Refusal.unsupportedForm }
            if first == "\"" || first == "'" {
                text = text.dropFirst()
                guard let close = text.firstIndex(of: first) else { throw Refusal.unsupportedForm }
                let part = text[..<close]
                if first == "\"", part.contains("\\") { throw Refusal.unsupportedForm }
                parts.append(String(part))
                text = text[text.index(after: close)...]
            } else {
                let bare = text.prefix { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "_" || $0 == "-") }
                guard !bare.isEmpty else { throw Refusal.unsupportedForm }
                parts.append(String(bare))
                text = text.dropFirst(bare.count)
            }
            text = text.drop { $0 == " " || $0 == "\t" }
            if text.first == "." { text = text.dropFirst(); continue }
            guard text.first == terminator else { throw Refusal.unsupportedForm }
            return parts
        }
    }

    /// `text` up to its comment, and how many `[` it leaves open, both outside strings.
    private static func scan(_ text: String) -> (body: String, open: Int) {
        var body = ""
        var open = 0
        var quote: Character?
        var escaped = false
        for character in text {
            if let current = quote {
                body.append(character)
                if escaped { escaped = false; continue }
                if current == "\"" && character == "\\" { escaped = true; continue }
                if character == current { quote = nil }
                continue
            }
            switch character {
            case "\"", "'": quote = character
            case "#": return (body, open)
            case "[": open += 1
            case "]": open -= 1
            default: break
            }
            body.append(character)
        }
        return (body, open)
    }

    private static func bracketBalance(_ text: String) -> Int { scan(text).open }

    private static func uncommented(_ text: String) -> String {
        scan(text).body.trimmingCharacters(in: .whitespaces)
    }

    static func basicString(_ value: String) -> String {
        var encoded = "\""
        for scalar in value.unicodeScalars {
            switch scalar.value {
            case 0x08: encoded += "\\b"
            case 0x09: encoded += "\\t"
            case 0x0A: encoded += "\\n"
            case 0x0C: encoded += "\\f"
            case 0x0D: encoded += "\\r"
            case 0x22: encoded += "\\\""
            case 0x5C: encoded += "\\\\"
            case 0x00...0x1F, 0x7F:
                encoded += String(format: "\\u%04X", scalar.value)
            default:
                encoded.unicodeScalars.append(scalar)
            }
        }
        encoded += "\""
        return encoded
    }

    // MARK: The Hub's own reading

    /// Asks a Hub program to load the configuration at a path, exactly as its service would:
    /// it reads the file, and opens and changes nothing else. Waits for the answer.
    static func hubCheck(program: @escaping @Sendable () throws -> URL) -> @Sendable (URL) throws -> Void {
        { candidate in
            let result = HubProcessExecutor.runAndWait(executable: try program(),
                                                       arguments: ["--config", candidate.path, "config-data-directory"],
                                                       timeout: 10)
            guard case let .failure(error) = result else { return }
            HubAppLog.shared.record("edit.refused_by_hub", category: "config", level: "WARN",
                                    fields: ["error_code": HubAppLog.errorCode(error)])
            throw Refusal.refusedByHub
        }
    }
}

extension HubProcessExecutor {
    /// `run`, waited for. The command runs on its own queue, so this may block any thread.
    static func runAndWait(executable: URL, arguments: [String], stdin: String? = nil,
                           timeout: TimeInterval) -> Result<String, Error> {
        final class Outcome: @unchecked Sendable {
            var value: Result<String, Error> = .failure(HubActionError.commandTimedOut)
        }
        let outcome = Outcome()
        let done = DispatchSemaphore(value: 0)
        run(executable: executable, arguments: arguments, stdin: stdin, timeout: timeout) { result in
            outcome.value = result
            done.signal()
        }
        done.wait()
        return outcome.value
    }
}

extension HubController {
    static func tomlHeader(_ line: String) throws -> (path: [String], isArray: Bool)? {
        try HubConfigEditor.header(line)
    }

    static func tomlAssignmentKey(_ line: String) throws -> (key: [String], value: String)? {
        try HubConfigEditor.assignment(line)
    }

    static func tomlBasicString(_ value: String) -> String { HubConfigEditor.basicString(value) }
}
