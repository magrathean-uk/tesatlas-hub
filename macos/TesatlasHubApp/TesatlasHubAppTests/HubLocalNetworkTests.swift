// SPDX-License-Identifier: AGPL-3.0-only

import XCTest
@testable import Tesatlas_Hub

@MainActor
final class HubLocalNetworkTests: XCTestCase {
    func testThePrimaryInterfaceComesFirstAndUnreachableAddressesAreLeftOut() {
        let interfaces = [
            HubLocalNetwork.Interface(name: "en10", address: "10.0.0.4"),
            HubLocalNetwork.Interface(name: "en5", address: "192.168.1.20"),
            HubLocalNetwork.Interface(name: "en1", address: "169.254.10.1"),
            HubLocalNetwork.Interface(name: "en2", address: "203.0.113.9"),
            HubLocalNetwork.Interface(name: "bridge100", address: "192.168.64.1"),
            HubLocalNetwork.Interface(name: "en0", address: "172.31.0.8")
        ]
        XCTAssertEqual(HubLocalNetwork.candidates(from: interfaces, primary: "en5"),
                       ["192.168.1.20", "172.31.0.8", "10.0.0.4"])
        XCTAssertEqual(HubLocalNetwork.candidates(from: interfaces, primary: "utun3"),
                       ["172.31.0.8", "192.168.1.20", "10.0.0.4"])
        XCTAssertEqual(HubLocalNetwork.candidates(from: [], primary: nil), [])
        for address in ["172.15.0.1", "172.32.0.1", "192.169.0.1", "100.64.0.1", "10.0.0", "host"] {
            XCTAssertFalse(HubLocalNetwork.isPrivate(address), address)
        }
    }
}
