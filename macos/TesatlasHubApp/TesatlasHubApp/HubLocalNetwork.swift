// SPDX-License-Identifier: AGPL-3.0-only

import Darwin
import Foundation
import SystemConfiguration

/// The addresses a phone on the home network can reach this Mac at.
enum HubLocalNetwork {
    struct Interface: Equatable {
        let name: String
        let address: String
    }

    /// The Mac's private IPv4 addresses, best first: the interface macOS routes through, then
    /// the other Ethernet and Wi-Fi interfaces. Bridges of virtual machines are left out.
    static func privateIPv4Addresses() -> [String] {
        candidates(from: interfaces(), primary: primaryInterface())
    }

    static func candidates(from interfaces: [Interface], primary: String?) -> [String] {
        let usable = interfaces
            .filter { isPrivate($0.address) && ($0.name == primary || $0.name.hasPrefix("en")) }
            .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
        return usable.filter { $0.name == primary }.map(\.address)
            + usable.filter { $0.name != primary }.map(\.address)
    }

    /// 10.0.0.0/8, 172.16.0.0/12 or 192.168.0.0/16: the ranges the Hub accepts.
    static func isPrivate(_ address: String) -> Bool {
        let parts = address.split(separator: ".", omittingEmptySubsequences: false).compactMap { UInt8($0) }
        guard parts.count == 4 else { return false }
        return parts[0] == 10
            || (parts[0] == 172 && (16...31).contains(parts[1]))
            || (parts[0] == 192 && parts[1] == 168)
    }

    /// The IPv4 addresses of the interfaces that are up, without loopback and VPN tunnels.
    private static func interfaces() -> [Interface] {
        var first: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&first) == 0 else { return [] }
        defer { freeifaddrs(first) }
        var found: [Interface] = []
        var next = first
        while let entry = next?.pointee {
            next = entry.ifa_next
            let flags = Int32(truncatingIfNeeded: entry.ifa_flags)
            guard let address = entry.ifa_addr, let name = entry.ifa_name,
                  address.pointee.sa_family == sa_family_t(AF_INET),
                  flags & (IFF_UP | IFF_RUNNING) == IFF_UP | IFF_RUNNING,
                  flags & (IFF_LOOPBACK | IFF_POINTOPOINT) == 0 else { continue }
            var text = [CChar](repeating: 0, count: Int(NI_MAXHOST))
            guard getnameinfo(address, socklen_t(address.pointee.sa_len), &text, socklen_t(text.count),
                              nil, 0, NI_NUMERICHOST) == 0 else { continue }
            let host = String(decoding: text.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
            found.append(Interface(name: String(cString: name), address: host))
        }
        return found
    }

    private static func primaryInterface() -> String? {
        let state = SCDynamicStoreCopyValue(nil, "State:/Network/Global/IPv4" as CFString) as? [String: Any]
        return state?["PrimaryInterface"] as? String
    }
}
