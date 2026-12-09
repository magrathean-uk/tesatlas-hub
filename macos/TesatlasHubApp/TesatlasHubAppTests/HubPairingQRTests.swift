// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import CoreImage
import XCTest
@testable import Tesatlas_Hub

/// The pairing QR in Service details: it decodes to the exact link, and it is dropped
/// when the invitation is claimed, expires, is dismissed or its window closes.
final class HubPairingQRTests: XCTestCase {
    private static let fixtureLink = "teslatlas-hub://pair?endpoint=https%3A%2F%2Ffixture.local%3A8443%2F&pairing_id=00000000-0000-4000-8000-000000000000&secret=fixture-one-time-value&tls_pin=0000000000000000000000000000000000000000000000000000000000000000"

    private func decoded(_ image: NSImage) -> [String] {
        var rect = CGRect(origin: .zero, size: image.size)
        guard let picture = image.cgImage(forProposedRect: &rect, context: nil, hints: nil),
              let detector = CIDetector(ofType: CIDetectorTypeQRCode, context: nil,
                                        options: [CIDetectorAccuracy: CIDetectorAccuracyHigh]) else { return [] }
        return detector.features(in: CIImage(cgImage: picture)).compactMap { ($0 as? CIQRCodeFeature)?.messageString }
    }

    func testTheImageDecodesToTheExactLink() throws {
        let image = try XCTUnwrap(HubPairingQRCode.image(for: Self.fixtureLink))
        XCTAssertEqual(decoded(image), [Self.fixtureLink])
        XCTAssertEqual(image.size.width, image.size.height)
        XCTAssertGreaterThanOrEqual(image.size.width, 150, "big enough to scan from a phone at arm's length")
        XCTAssertLessThanOrEqual(image.size.width, 192)
        XCTAssertNil(HubPairingQRCode.image(for: ""))
    }

    func testTheImageHasAWhiteQuietZoneAndHardEdges() throws {
        let image = try XCTUnwrap(HubPairingQRCode.image(for: Self.fixtureLink))
        var rect = CGRect(origin: .zero, size: image.size)
        let picture = try XCTUnwrap(image.cgImage(forProposedRect: &rect, context: nil, hints: nil))
        let bitmap = NSBitmapImageRep(cgImage: picture)
        var shades = Set<Int>()
        for y in stride(from: 0, to: bitmap.pixelsHigh, by: 3) {
            for x in stride(from: 0, to: bitmap.pixelsWide, by: 3) {
                shades.insert(Int((bitmap.colorAt(x: x, y: y)?.whiteComponent ?? -1) * 255))
            }
        }
        XCTAssertEqual(shades, [0, 255], "black and white only: no smoothing")
        for edge in [0, bitmap.pixelsWide - 1] {
            for step in 0..<bitmap.pixelsHigh {
                XCTAssertEqual(bitmap.colorAt(x: edge, y: step)?.whiteComponent, 1)
                XCTAssertEqual(bitmap.colorAt(x: step, y: edge)?.whiteComponent, 1)
            }
        }
    }

    func testTheQRIsShownBesideTheLinkAndDroppedOnDone() throws {
        let backend = QRBackend()
        let view = DeviceListView(backend: backend, confirmationPresenter: { _, _ in .alertFirstButtonReturn })
        backend.pairResult = .success(HubPairingInvitation(link: Self.fixtureLink, expiresAt: Date().addingTimeInterval(900)))
        view.pairButton.performClick(nil)
        let image = try XCTUnwrap(view.pairingQRView.image)
        XCTAssertEqual(decoded(image), [view.pairingLinkField.stringValue])
        XCTAssertEqual(view.pairingLinkField.stringValue, Self.fixtureLink)
        XCTAssertFalse(view.pairingQRView.isHidden)
        view.pairingDoneButton.performClick(nil)
        XCTAssertNil(view.pairingQRView.image)
        XCTAssertTrue(view.pairingQRView.isHidden)
        XCTAssertEqual(view.pairingLinkField.stringValue, "")
    }

    func testTheQRIsDroppedWhenAnotherDeviceClaimsTheInvitation() throws {
        let backend = QRBackend()
        let view = DeviceListView(backend: backend, confirmationPresenter: { _, _ in .alertFirstButtonReturn })
        view.reload()
        backend.pairResult = .success(HubPairingInvitation(link: Self.fixtureLink, expiresAt: Date().addingTimeInterval(900)))
        view.pairButton.performClick(nil)
        XCTAssertNotNil(view.pairingQRView.image)
        view.reload()
        XCTAssertNotNil(view.pairingQRView.image, "nothing claimed yet")
        backend.devices = [HubPairedDevice(id: UUID(), name: "iPhone", created: nil, expires: nil, revoked: nil, lastSeen: nil, vehicles: [])]
        view.reload()
        XCTAssertNil(view.pairingQRView.image)
        XCTAssertTrue(view.pairingPanel.isHidden)
        XCTAssertEqual(view.pairingLinkField.stringValue, "")
    }

    func testTheQRIsDroppedAtExpiry() throws {
        let backend = QRBackend()
        var clock = Date(timeIntervalSince1970: 1_800_000_000)
        let view = DeviceListView(backend: backend, confirmationPresenter: { _, _ in .alertFirstButtonReturn },
                                  now: { clock }, claimPollInterval: 3600)
        backend.pairResult = .success(HubPairingInvitation(link: Self.fixtureLink, expiresAt: clock.addingTimeInterval(900)))
        view.pairButton.performClick(nil)
        clock = clock.addingTimeInterval(899)
        view.expirePairingLinkIfDue()
        XCTAssertNotNil(view.pairingQRView.image, "still valid")
        clock = clock.addingTimeInterval(1)
        view.expirePairingLinkIfDue()
        XCTAssertNil(view.pairingQRView.image)
        XCTAssertTrue(view.pairingPanel.isHidden)
        XCTAssertEqual(view.pairingLinkField.stringValue, "")
    }

    func testTheQRIsDroppedWhenTheViewLeavesItsWindow() throws {
        let backend = QRBackend()
        let view = DeviceListView(backend: backend, confirmationPresenter: { _, _ in .alertFirstButtonReturn })
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 300), styleMask: [.titled],
                              backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.contentView?.addSubview(view)
        backend.pairResult = .success(HubPairingInvitation(link: Self.fixtureLink, expiresAt: Date().addingTimeInterval(900)))
        view.pairButton.performClick(nil)
        XCTAssertNotNil(view.pairingQRView.image)
        view.removeFromSuperview()
        XCTAssertNil(view.pairingQRView.image)
        XCTAssertEqual(view.pairingLinkField.stringValue, "")

        window.contentView?.addSubview(view)
        view.pairButton.performClick(nil)
        XCTAssertNotNil(view.pairingQRView.image)
        NotificationCenter.default.post(name: NSWindow.willCloseNotification, object: window)
        XCTAssertNil(view.pairingQRView.image)
        XCTAssertTrue(view.pairingPanel.isHidden)
    }
}

private final class QRBackend: HubMaintenanceBackend {
    var dataDirectory: URL? = nil
    var vehicleNames: [UUID: String] = [:]
    var pairResult: Result<HubPairingInvitation, Error> = .failure(HubActionError.commandFailed("unset"))
    var devices: [HubPairedDevice] = []

    func loadBackupSchedule() -> Result<HubBackupSchedule, Error> { .success(HubBackupSchedule()) }
    func saveBackupSchedule(_ schedule: HubBackupSchedule, password: String?) -> Result<HubBackupSchedule, Error> {
        .success(schedule)
    }
    func readBackupStatus(completion: @escaping (Result<HubBackupStatus, Error>) -> Void) {
        completion(.success(HubBackupStatus()))
    }
    func backUpNow(completion: @escaping (HubBackupRunState) -> Void) {}
    func listPairedDevices(completion: @escaping (Result<[HubPairedDevice], Error>) -> Void) {
        completion(.success(devices))
    }
    func revokeDevice(_ id: UUID, completion: @escaping (Result<Void, Error>) -> Void) {
        completion(.success(()))
    }
    func pairPhone(completion: @escaping (Result<HubPairingInvitation, Error>) -> Void) {
        completion(pairResult)
    }
}
