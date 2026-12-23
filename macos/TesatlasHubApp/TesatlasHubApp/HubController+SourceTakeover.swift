// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// Taking the recorder's Tesla login over: the source stop check and the token.
extension HubController {
    /// SSH preparation (R-E1F6-9): admitted before any tunnel or temporary directory
    /// exists. The connection is a registered child; whatever it produces is accounted
    /// for here even if the window that asked has gone. The prepared session is then an
    /// idle, registered session with its own directory lease, not an active owner.
    @MainActor func connectMigrationServer(host: String,
                                user: String,
                                port: Int,
                                authentication: SourceSSHAuthentication,
                                usePasswordlessSudo: Bool,
                                completion: @escaping @MainActor @Sendable (Result<SourceServerImportSession, Error>) -> Void)
        -> HubMigrationPreparation? {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return nil }
        guard let op = admit(.migration, phase: "ssh-preparation", completion: completion) else { return nil }
        let preparation = HubMigrationPreparation()
        let connector = migrationConnector
        op.track({ (done: @escaping @Sendable (Result<SourceServerImportSession, Error>) -> Void) in
            connector(host, user, port, authentication, usePasswordlessSudo, done)
        }, stale: .failure(HubActionError.commandFailed(
            HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))),
        completion: { [self] result in
            switch result {
            case let .success(session):
                guard !preparation.isCancelled else {
                    // The window that asked is gone: nothing is left running or on disk.
                    session.close()
                    op.settle {}
                    return
                }
                registerMigrationSession(session)
                op.finish(.success(session), completion: completion)
            case let .failure(error):
                op.finish(.failure(error)) { (outcome: Result<SourceServerImportSession, Error>) in
                    if !preparation.isCancelled { completion(outcome) }
                }
            }
        })
        return preparation
    }

    // MARK: Source stop check and token takeover (M09-T05)

    /// Runs the stop check over the import tunnel's own SSH connection (its control socket):
    /// no prompt. If multiplexing fails, OpenSSH may try ordinary batch authentication.
    /// Only an explicit stopped answer is accepted; a socket alone does not prove liveness.
    static let sshSourceStopChecker: HubSourceStopChecker = { request, completion in
        guard let socket = SourceStopCheck.controlSocket(inSessionDirectory: request.sessionDirectory) else {
            completion(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.sourceTakeover.stopCheckNoConnection",
                fallback: "The connection to the source server has closed. Connect to the server again."))))
            return
        }
        let arguments = SourceStopCheck.arguments(controlSocket: socket,
                                                  destination: request.destination,
                                                  port: request.port,
                                                  usePasswordlessSudo: request.usePasswordlessSudo)
        SourceServerImporter.sshDiscoveryRunner(arguments, SourceStopCheck.script, [:]) { result in
            completion(result.flatMap { output in Result { try SourceStopCheck.parse(output) } })
        }
    }

    /// Checks that the source application's container is stopped, over the existing SSH and
    /// Docker route of the prepared session. Reads container state and variable names only.
    /// The completion runs on the main queue.
    @MainActor func checkSourceStopped(session: SourceServerImportSession,
                            host: String,
                            user: String,
                            port: Int,
                            usePasswordlessSudo: Bool,
                            completion: @escaping @MainActor @Sendable (Result<SourceRunState, Error>) -> Void) {
        let deliver: @Sendable (Result<SourceRunState, Error>) -> Void = { result in
            onMainThread { completion(result) }
        }
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        guard host.range(of: #"^[A-Za-z0-9._:%-]+$"#, options: .regularExpression) != nil,
              !host.hasPrefix("-"),
              user.isEmpty || user.range(of: #"^[A-Za-z_][A-Za-z0-9_-]*$"#, options: .regularExpression) != nil,
              (1...65535).contains(port) else {
            deliver(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.OnboardingWindowController.1631.2105",
                fallback: "Enter the source application server, SSH user, and port."))))
            return
        }
        guard let op = admit(.migration, phase: "source-stop-check", completion: deliver) else { return }
        let request = HubSourceStopCheckRequest(
            sessionDirectory: session.passwordFile.deletingLastPathComponent(),
            destination: user.isEmpty ? host : "\(user)@\(host)",
            port: port,
            usePasswordlessSudo: usePasswordlessSudo)
        let checker = sourceStopChecker
        op.track({ (done: @escaping @Sendable (Result<SourceRunState, Error>) -> Void) in
            checker(request, done)
        }, stale: .failure(HubActionError.commandFailed(
            HubL10n.text("hub.lifecycle.stale", fallback: "That Hub operation had already finished. Nothing was changed."))),
        completion: { result in
            switch result {
            case let .success(state):
                HubAppLog.shared.record("source_stop_check.completed", category: "history_import",
                                        fields: ["source_running": state == .running ? "true" : "false"])
            case let .failure(error):
                HubAppLog.shared.record("source_stop_check.failed", category: "history_import",
                                        level: "WARN", fields: ["error_code": HubAppLog.errorCode(error)])
            }
            op.finish(result, completion: deliver)
        })
    }

    /// Takes over the source application's stored Tesla login after a successful import
    /// (`take-over-source-token`, M09-T04). The encryption key and the database password
    /// travel only on the command's standard input, as one JSON object with exactly
    /// `postgresPassword` and `encryptionKey`; neither is written, logged or kept here. A
    /// failure leaves the imported history as it is. The completion runs on the main queue.
    @MainActor func takeOverSourceToken(session: SourceServerImportSession,
                             encryptionKey: String,
                             completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        let deliver: @Sendable (Result<Void, Error>) -> Void = { result in
            onMainThread { completion(result) }
        }
        guard !previewMode else { deliver(.failure(HubActionError.preview)); return }
        guard !encryptionKey.isEmpty else {
            deliver(.failure(HubActionError.commandFailed(HubL10n.text(
                "hub.sourceTakeover.keyRequired",
                fallback: "Enter the source application's encryption key."))))
            return
        }
        let standardInput: HubSensitiveInput
        do {
            try Self.validateMigrationSource(session.source)
            guard var passwordData = HubAppLog.regularFileData(of: session.passwordFile, maximumBytes: 4_096),
                  !passwordData.isEmpty else {
                throw HubActionError.commandFailed(HubL10n.text("hub.sourceTakeover.connectionClosed",
                    fallback: "The connection to the source server has closed. Connect to the server again."))
            }
            defer { passwordData.resetBytes(in: 0..<passwordData.count) }
            standardInput = try Self.sourceTakeoverInput(
                postgresPassword: String(decoding: passwordData, as: UTF8.self), encryptionKey: encryptionKey)
        } catch { deliver(.failure(error)); return }
        guard let op = admit(.migration, phase: "takeover", completion: deliver) else {
            standardInput.wipe()
            return
        }
        let arguments = ["--config", configPath.path, "take-over-source-token",
                         "--source", session.source, "--accept-source-stopped"]
        op.run(arguments, sensitiveInput: standardInput) { [self] result in
            standardInput.wipe()
            // An unreaped command may still commit. Do not race it with a status read.
            if case let .failure(error) = result, HubActionError.pendingQuiescence(of: error) != nil {
                acceptTakeoverStatus(.unknown, reading: beginTakeoverStatusReading())
                op.finish(.failure(error), completion: deliver)
                return
            }
            let reading = beginTakeoverStatusReading()
            op.run(["--config", configPath.path, "status"]) { [self] statusResult in
                applyTakeoverStatus(statusResult, reading: reading)
                if sourceTakeoverStatus.hasLogin {
                    do {
                        try advanceTakeoverPhase(to: .awaitingVerification)
                        op.finish(.success(()), completion: deliver)
                    } catch { op.finish(.failure(error), completion: deliver) }
                } else {
                    let refusal: Error
                    if case let .failure(error) = result { refusal = HubSourceTakeoverRefusal.from(error) }
                    else { refusal = HubSourceTakeoverRefusal(code: "takeover_failed",
                        message: HubSourceTakeoverRefusal.message(code: "takeover_failed")) }
                    op.finish(.failure(refusal), completion: deliver)
                }
            }
        }
    }

    static func sourceTakeoverInput(postgresPassword: String, encryptionKey: String) throws -> HubSensitiveInput {
        var data = try JSONSerialization.data(
            withJSONObject: ["postgresPassword": postgresPassword, "encryptionKey": encryptionKey], options: [.sortedKeys])
        return HubSensitiveInput(&data)
    }

    var sourceTakeoverStatus: HubSourceTakeoverStatus {
        takeoverStatusLock.lock(); defer { takeoverStatusLock.unlock() }
        return takeoverStatus
    }

    func beginTakeoverStatusReading() -> UInt64 {
        takeoverStatusLock.lock(); defer { takeoverStatusLock.unlock() }
        nextTakeoverReading &+= 1
        return nextTakeoverReading
    }

    func acceptTakeoverStatus(_ status: HubSourceTakeoverStatus, reading: UInt64) {
        takeoverStatusLock.lock(); defer { takeoverStatusLock.unlock() }
        guard reading >= acceptedTakeoverReading else { return }
        acceptedTakeoverReading = reading
        takeoverStatus = status
    }

    func applyTakeoverStatus(_ result: Result<String, Error>, reading: UInt64) {
        guard case let .success(output) = result,
              let root = try? JSONSerialization.jsonObject(with: Data(output.utf8)) as? [String: Any] else {
            acceptTakeoverStatus(.unknown, reading: reading)
            return
        }
        acceptTakeoverStatus(.read(legacy: root["legacyCredentials"] as? [String: Any]), reading: reading)
    }

    @MainActor func reconcileSourceTakeover(completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) {
        guard let op = admit(.migration, phase: "takeover-status", completion: completion) else { return }
        let reading = beginTakeoverStatusReading()
        op.run(["--config", configPath.path, "status"]) { [self] result in
            applyTakeoverStatus(result, reading: reading)
            if sourceTakeoverStatus == .unknown {
                op.finish(.failure(HubActionError.commandFailed(HubL10n.text("hub.sourceTakeover.statusUnavailable",
                    fallback: "Hub could not confirm whether the login was taken over. Keep the source application stopped and check again."))), completion: completion)
            } else {
                op.finish(.success(()), completion: completion)
            }
        }
    }

    func advanceTakeoverPhase(to phase: HubMigrationHandoverPhase) throws {
        guard var handover = migrationHandoverState else { return }
        handover.phase = phase
        try writeMigrationHandoverMarker(handover)
    }

    func sourceTakeoverAccountText(legacy: [String: Any]?, reading: UInt64) -> String? {
        acceptTakeoverStatus(.read(legacy: legacy), reading: reading)
        return sourceTakeoverStatus.accountText
    }
}
