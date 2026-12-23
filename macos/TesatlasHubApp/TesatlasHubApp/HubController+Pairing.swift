// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin
import Foundation

// Pairing a phone: the LAN TLS set-up and the invitation.
extension HubController {
    /// `<name>.local` for a Bonjour name the Hub accepts: one label of lowercase
    /// letters, digits and hyphens. Anything else is nil.
    static func lanHostName(from localHostName: String?) -> String? {
        guard let name = localHostName?.lowercased(), !name.isEmpty, name.count <= 63,
              !name.hasPrefix("-"), !name.hasSuffix("-"),
              name.unicodeScalars.allSatisfy({ ("a"..."z").contains($0) || ("0"..."9").contains($0) || $0 == "-" })
        else { return nil }
        return name + ".local"
    }

    /// The `lan-tls` options for this Hub. A Hub that collects listens on every address under
    /// this Mac's local name. A history-only Hub may open one private address only: the one
    /// it already serves while this Mac still has it, else the best one now, which needs a
    /// new identity when another address had one.
    @MainActor func lanTLSOptions() throws -> [String] {
        guard let content = try readConfigIfPresent(), HubConfigEditor.isHistoryOnly(content) else {
            guard let host = Self.lanHostName(from: localHostNameProvider()) else {
                throw HubPairingRefusal(message:
                    HubL10n.text("hub.pairing.noLocalName", fallback: "This Mac has no usable local network name. Set one in System Settings, General, Sharing, Local hostname."))
            }
            return ["--host", host]
        }
        let addresses = privateIPv4AddressesProvider()
        let served = HubConfigEditor.string(at: ["tls", "public_url"], in: content)
            .flatMap(URLComponents.init(string:))
        let port = served.map { ["--port", String($0.port ?? 443)] } ?? []
        if let address = served?.host, addresses.contains(address) {
            return ["--listen-ip", address] + port
        }
        guard let address = addresses.first else {
            throw HubPairingRefusal(message:
                HubL10n.text("hub.pairing.noPrivateAddress", fallback: "This Mac has no private IPv4 address that a phone could reach. Connect it to your home network, then try again."))
        }
        return ["--listen-ip", address] + port + (served == nil ? [] : ["--renew"])
    }

    /// The `status` of a `lan-tls` report: `created`, `renewed` or `existing`.
    static func lanTLSStatus(from output: String) -> String? {
        for line in output.split(whereSeparator: { $0.isNewline }).reversed() {
            guard let data = String(line).data(using: .utf8),
                  let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let status = root["status"] as? String,
                  ["created", "renewed", "existing"].contains(status) else { continue }
            return status
        }
        return nil
    }

    /// Pair a phone: sets up the LAN TLS identity when none is configured (`lan-tls`,
    /// then a restart so the Hub listens on it), then asks the running Hub for one
    /// single-use pairing link. The link is handed to the caller only: it is never
    /// logged, written or kept by the controller.
    @MainActor func pairPhone(completion: @escaping @MainActor @Sendable (Result<HubPairingInvitation, Error>) -> Void) {
        guard !previewMode else { completion(.failure(HubActionError.preview)); return }
        guard snapshot.health == .running else {
            completion(.failure(HubActionError.commandFailed(
                HubL10n.text("hub.pairing.notRunning", fallback: "Start Hub before pairing a phone.")
            )))
            return
        }
        let lanTLS: [String]
        do { lanTLS = try lanTLSOptions() } catch {
            completion(.failure(error))
            return
        }
        guard let op = admit(.restart, phase: "tls", completion: completion) else { return }
        HubAppLog.shared.record("pairing.requested", category: "pairing")
        let finish: @Sendable (Result<HubPairingInvitation, Error>) -> Void = { result in
            DispatchQueue.main.async {
                switch result {
                case .success:
                    HubAppLog.shared.record("pairing.link_ready", category: "pairing")
                case let .failure(error):
                    HubAppLog.shared.record("pairing.failed", category: "pairing", level: "ERROR",
                                            fields: ["error_code": HubAppLog.errorCode(error)])
                }
                op.finish(result, completion: completion)
            }
        }
        let requestLink: @Sendable () -> Void = { [self] in
            op.phase("pair")
            op.run(["--config", configPath.path, "control", "pair", "--json"]) { result in
                switch result {
                case let .success(output):
                    guard let invitation = HubPairingInvitation.parse(output) else {
                        finish(.failure(HubActionError.commandFailed(
                            HubL10n.text("hub.pairing.unreadable", fallback: "Hub did not return a pairing link. Try again.")
                        )))
                        return
                    }
                    finish(.success(invitation))
                case let .failure(error):
                    finish(.failure(error))
                }
            }
        }
        // The link is requested only from a Hub confirmed serving the configuration on
        // disk, so its TLS listener is the one the link names. A Hub still serving an
        // older configuration (an earlier restart failed or was interrupted) is
        // restarted first, whether this run created the identity or found it.
        let restartThenLink: @Sendable () -> Void = { [self] in
            op.phase("restart")
            op.service(["service", "restart"]) { [self] restart in
                if case let .failure(error) = restart {
                    finish(.failure(HubActionError.commandFailed(
                        HubL10n.format("hub.pairing.restartFailed", fallback: "The local network identity is set up, but Hub did not restart: %1$@", arguments: [String(describing: HubActionError.settingQuiescenceAside(error).localizedDescription)])
                    )))
                    return
                }
                confirmServing(op) { error in
                    if let error {
                        finish(.failure(HubActionError.commandFailed(
                            HubL10n.format("hub.pairing.notServing", fallback: "Hub restarted but did not confirm it is serving the local network identity: %1$@", arguments: [String(describing: HubActionError.settingQuiescenceAside(error).localizedDescription)])
                        )))
                        return
                    }
                    requestLink()
                }
            }
        }
        op.run(["--config", configPath.path, "lan-tls"] + lanTLS) { [self] result in
            switch result {
            case let .success(output):
                switch Self.lanTLSStatus(from: output) {
                case "existing":
                    op.phase("confirm")
                    op.run(Self.servingCheckArguments(configPath: configPath, waitSeconds: 5)) { check in
                        if case let .success(answer) = check, Self.isServingReport(answer) {
                            requestLink()
                        } else {
                            HubAppLog.shared.record("pairing.listener_stale", category: "pairing")
                            restartThenLink()
                        }
                    }
                case "created", "renewed":
                    HubAppLog.shared.record("pairing.lan_tls_created", category: "pairing")
                    restartThenLink()
                default:
                    finish(.failure(HubActionError.commandFailed(
                        HubL10n.text("hub.pairing.tlsUnreadable", fallback: "Hub could not report its local network identity.")
                    )))
                }
            case let .failure(error):
                finish(.failure(error))
            }
        }
    }
}
