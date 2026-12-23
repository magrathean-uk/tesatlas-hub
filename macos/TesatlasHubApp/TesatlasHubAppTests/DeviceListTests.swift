// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import XCTest
@testable import Tesatlas_Hub

/// M06-T04: paired devices with their car grants, and Revoke through the existing
/// `control revoke-device` route after a confirmation. No window is shown.
@MainActor
final class DeviceListTests: XCTestCase {
    func testPairingTextUsesNativeMagraAppearanceRoles() throws {
        defer { HubPalette.increaseContrastOverride = nil }
        let light = try XCTUnwrap(NSAppearance(named: .aqua))
        let dark = try XCTUnwrap(NSAppearance(named: .darkAqua))

        func resolved(_ color: NSColor, in appearance: NSAppearance) throws -> NSColor {
            var result: NSColor?
            appearance.performAsCurrentDrawingAppearance {
                result = color.usingColorSpace(.sRGB)
            }
            return try XCTUnwrap(result)
        }

        HubPalette.increaseContrastOverride = false
        let lightText = try resolved(HubPalette.magraSecondary, in: light)
        let darkText = try resolved(HubPalette.magraSecondary, in: dark)
        XCTAssertEqual(lightText.redComponent, CGFloat(0x59) / 255, accuracy: 0.001)
        XCTAssertEqual(darkText.redComponent, CGFloat(0xB5) / 255, accuracy: 0.001)

        HubPalette.increaseContrastOverride = true
        let contrastText = try resolved(HubPalette.magraSecondary, in: light)
        let nativeText = try resolved(.labelColor, in: light)
        XCTAssertEqual(contrastText.redComponent, nativeText.redComponent, accuracy: 0.001)
        XCTAssertEqual(contrastText.greenComponent, nativeText.greenComponent, accuracy: 0.001)
        XCTAssertEqual(contrastText.blueComponent, nativeText.blueComponent, accuracy: 0.001)
    }

    func testPairingStatesRenderWithoutInvitationData() throws {
        let backend = PairingSnapshotBackend()
        let view = DeviceListView(backend: backend)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 520, height: 450),
                              styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = view
        defer { window.close() }

        func capture(_ name: String) throws {
            window.layoutIfNeeded()
            view.layoutSubtreeIfNeeded()
            // The one-time link itself stays selectable beside its QR; nothing else on screen repeats the secret.
            XCTAssertFalse(labels(view).filter { $0 != view.pairingLinkField.stringValue }.contains { $0.contains("synthetic-once") })
            let bitmap = try XCTUnwrap(view.bitmapImageRepForCachingDisplay(in: view.bounds))
            view.cacheDisplay(in: view.bounds, to: bitmap)
            let png = try XCTUnwrap(bitmap.representation(using: .png, properties: [:]))
            XCTAssertGreaterThan(png.count, 1_000)
            let attachment = XCTAttachment(data: png, uniformTypeIdentifier: "public.png")
            attachment.name = name + ".png"
            attachment.lifetime = .keepAlways
            add(attachment)
        }

        view.reload()
        XCTAssertEqual(view.messageLabel.stringValue, "No paired devices.")
        try capture("pairing-disconnected")

        backend.result = .failure(HubActionError.commandFailed("fixture failure"))
        view.pairPressed(nil)
        XCTAssertFalse(view.messageLabel.isHidden)
        try capture("pairing-failed")

        let pin = String(repeating: "a", count: 64)
        let link = "teslatlas-hub://pair?endpoint=https%3A%2F%2Fhub.test%2F&pairing_id=cccccccc-cccc-4ccc-8ccc-cccccccccccc&secret=synthetic-once&tls_pin=" + pin
        backend.result = .success(HubPairingInvitation(link: link, expiresAt: .distantFuture))
        view.pairPressed(nil)
        XCTAssertEqual(view.pairingHostField.stringValue, "https://hub.test")
        XCTAssertEqual(view.pairingFingerprintField.stringValue, pin)
        try capture("pairing-ready")
    }

    func testPairingIdentityControlsWrapAndUseReadableTargets() throws {
        let view = makeView(FakeMaintenanceBackend())
        XCTAssertTrue(view.pairingHostField.isSelectable)
        XCTAssertTrue(view.pairingFingerprintField.isSelectable)
        XCTAssertEqual(view.pairingFingerprintField.lineBreakMode, .byCharWrapping)
        XCTAssertGreaterThanOrEqual(
            try XCTUnwrap(view.pairingFingerprintField.font).pointSize,
            CGFloat(MagraNativeTokens.authoredTextFloor)
        )
        for button in [view.pairButton, view.copyLinkButton, view.pairingDoneButton] {
            XCTAssertTrue(button.constraints.contains {
                $0.firstAttribute == .height && $0.relation == .greaterThanOrEqual
                    && $0.constant >= CGFloat(MagraNativeTokens.minimumTapTarget)
            }, button.title)
        }
        XCTAssertTrue(labels(view).contains("Hub host"))
        XCTAssertTrue(labels(view).contains("Certificate fingerprint (SHA-256)"))
    }

    func testPairingIdentityMatchesPhoneInvitationAndRejectsMalformedInputs() throws {
        let pin = String(repeating: "a", count: 64)
        let link = "teslatlas-hub://pair?endpoint=https%3A%2F%2Fhub.test%2F&pairing_id=cccccccc-cccc-4ccc-8ccc-cccccccccccc&secret=synthetic-once&tls_pin=" + pin
        let identity = try XCTUnwrap(DeviceListView.pairingIdentity(link))
        XCTAssertEqual(identity.origin, "https://hub.test")
        XCTAssertEqual(identity.fingerprint, pin)
        for invalid in [
            link + "&endpoint=https%3A%2F%2Fevil.test",
            link.replacingOccurrences(of: pin, with: String(repeating: "0", count: 64)),
            link.replacingOccurrences(of: pin, with: String(repeating: "A", count: 64)),
            link.replacingOccurrences(of: "https%3A", with: "http%3A"),
            link.replacingOccurrences(of: "hub.test", with: "Hub.test"),
            link.replacingOccurrences(of: "secret=synthetic-once", with: "secret="),
            link.replacingOccurrences(of: "cccccccc-cccc-4ccc-8ccc-cccccccccccc", with: "00000000-0000-0000-0000-000000000000")
        ] {
            XCTAssertNil(DeviceListView.pairingIdentity(invalid))
        }
    }

    private let phone = UUID(uuidString: "11111111-2222-4333-8444-555555555555")!
    private let tablet = UUID(uuidString: "66666666-7777-4888-8999-aaaaaaaaaaaa")!
    private let revokedDevice = UUID(uuidString: "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff")!
    private let modelY = UUID(uuidString: "0a0a0a0a-0b0b-4c0c-8d0d-0e0e0e0e0e0e")!
    private let model3 = UUID(uuidString: "1a1a1a1a-1b1b-4c1c-8d1d-1e1e1e1e1e1e")!

    private func labels(_ view: NSView) -> [String] {
        ((view as? NSTextField).map { [$0.stringValue] } ?? []) + view.subviews.flatMap(labels)
    }

    private func buttons(_ view: NSView) -> [NSButton] {
        ((view as? NSButton).map { [$0] } ?? []) + view.subviews.flatMap(buttons)
    }

    private func listing() -> String {
        let future = Int64(Date().addingTimeInterval(86_400 * 30).timeIntervalSince1970 * 1000)
        return """
        [{"device_id":"\(phone.uuidString.lowercased())","display_name":"Owner iPhone","created_at_ms":1700000000000,\
        "expires_at_ms":\(future),"revoked_at_ms":null,"last_authenticated_at_ms":1700000500000,\
        "vehicles":["\(modelY.uuidString.lowercased())","\(model3.uuidString.lowercased())"]},\
        {"device_id":"\(tablet.uuidString.lowercased())","display_name":"Kitchen tablet","created_at_ms":1700000100000,\
        "expires_at_ms":\(future),"revoked_at_ms":null,"last_authenticated_at_ms":null,\
        "vehicles":["\(model3.uuidString.lowercased())"]},\
        {"device_id":"\(revokedDevice.uuidString.lowercased())","display_name":"Old phone","created_at_ms":1600000000000,\
        "expires_at_ms":\(future),"revoked_at_ms":1650000000000,"last_authenticated_at_ms":null,"vehicles":[]}]
        """
    }

    private func makeView(_ backend: FakeMaintenanceBackend,
                          mutationAllowed: @escaping @Sendable () -> Bool = { true },
                          answer: NSApplication.ModalResponse = .alertSecondButtonReturn,
                          alerts: ((NSAlert) -> Void)? = nil) -> DeviceListView {
        DeviceListView(backend: backend, mutationAllowed: mutationAllowed,
                       confirmationPresenter: { alert, _ in alerts?(alert); return answer },
                       date: { "T\(Int($0.timeIntervalSince1970))" })
    }

    func testTheListingIsReadWithItsCarGrants() throws {
        let devices = try XCTUnwrap(HubPairedDevice.list(from: listing()))
        XCTAssertEqual(devices.map(\.name), ["Owner iPhone", "Kitchen tablet", "Old phone"])
        XCTAssertEqual(devices[0].vehicles, [modelY, model3])
        XCTAssertTrue(devices[0].isActive)
        XCTAssertFalse(devices[2].isActive)
        let names = [modelY: "Model Y", model3: "Model 3"]
        XCTAssertEqual(devices[0].grantText(vehicleNames: names), "Model Y, Model 3")
        XCTAssertEqual(devices[1].grantText(vehicleNames: [:]), "Car 1a1a1a1a")
        XCTAssertEqual(devices[2].grantText(vehicleNames: names), "No cars")
        XCTAssertEqual(devices[0].stateText(date: { "T\(Int($0.timeIntervalSince1970))" }), "Last seen T1700000500")
        XCTAssertEqual(devices[1].stateText(), "Not seen yet")
        XCTAssertEqual(devices[2].stateText(date: { "T\(Int($0.timeIntervalSince1970))" }), "Revoked T1650000000")
        XCTAssertNil(HubPairedDevice.list(from: "not json"))
        XCTAssertEqual(HubPairedDevice.list(from: "[]"), [])
        // Observed, not assumed: a bearer the service should never send is not carried into what the app holds.
        var objects = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(listing().utf8)) as? [[String: Any]])
        for index in objects.indices { objects[index]["token"] = "synthetic-bearer-value" }
        let tainted = String(decoding: try JSONSerialization.data(withJSONObject: objects), as: UTF8.self)
        let held = try XCTUnwrap(HubPairedDevice.list(from: tainted))
        XCTAssertEqual(held.count, 3)
        XCTAssertFalse(String(reflecting: held).contains("synthetic-bearer-value"),
                       "the app keeps no bearer from a listing")
    }

    func testDevicesAreShownWithTheirCarsAndOnlyActiveOnesOfferRevoke() throws {
        let backend = FakeMaintenanceBackend()
        backend.vehicleNames = [modelY: "Model Y", model3: "Model 3"]
        backend.devicesAnswer = .success(try XCTUnwrap(HubPairedDevice.list(from: listing())))
        let view = makeView(backend)
        view.reload()
        let shown = labels(view.rowsStack)
        XCTAssertTrue(shown.contains("Owner iPhone"))
        XCTAssertTrue(shown.contains("Cars: Model Y, Model 3"))
        XCTAssertTrue(shown.contains("Cars: Model 3"))
        XCTAssertTrue(shown.contains("Old phone"))
        XCTAssertTrue(shown.contains("Revoked T1650000000"))
        let revokes = buttons(view).filter { $0.identifier?.rawValue.hasPrefix("hub.devices.revoke.") == true }
        XCTAssertEqual(Set(revokes.compactMap { $0.identifier?.rawValue }),
                       [DeviceListView.revokeIdentifier(phone), DeviceListView.revokeIdentifier(tablet)])
        XCTAssertTrue(view.messageLabel.isHidden)
    }

    func testRevokeAsksFirstAndUsesTheExistingRoute() throws {
        let backend = FakeMaintenanceBackend()
        backend.devicesAnswer = .success(try XCTUnwrap(HubPairedDevice.list(from: listing())))
        var shownAlerts: [NSAlert] = []
        var answer = NSApplication.ModalResponse.alertFirstButtonReturn
        let view = DeviceListView(backend: backend,
                                  confirmationPresenter: { alert, _ in shownAlerts.append(alert); return answer },
                                  date: { _ in "T" })
        view.reload()
        func revokeButton() throws -> NSButton {
            try XCTUnwrap(buttons(view).first { $0.identifier?.rawValue == DeviceListView.revokeIdentifier(phone) })
        }
        // Cancel (the default) revokes nothing.
        try revokeButton().performClick(nil)
        XCTAssertEqual(shownAlerts.count, 1)
        XCTAssertEqual(shownAlerts[0].messageText, "Revoke Owner iPhone?")
        XCTAssertEqual(shownAlerts[0].buttons.map(\.title), ["Cancel", "Revoke"])
        XCTAssertEqual(shownAlerts[0].buttons[0].keyEquivalent, "\r", "Cancel answers Return")
        XCTAssertEqual(backend.revoked, [])

        answer = .alertSecondButtonReturn
        try revokeButton().performClick(nil)
        XCTAssertEqual(backend.revoked, [phone])
        XCTAssertFalse(try revokeButton().isEnabled, "no second revoke while one runs")
        let listCalls = backend.deviceListCalls
        var afterRevoke = try XCTUnwrap(HubPairedDevice.list(from: listing()))
        afterRevoke.removeFirst()
        backend.devicesAnswer = .success(afterRevoke)
        try XCTUnwrap(backend.revokeCompletion)(.success(()))
        XCTAssertEqual(backend.deviceListCalls, listCalls + 1, "the list is read again")
        XCTAssertFalse(labels(view.rowsStack).contains("Owner iPhone"))
        XCTAssertEqual(view.messageLabel.stringValue, "Owner iPhone was revoked.")
    }

    func testTheControllerRevokesThroughControlRevokeDevice() throws {
        let home = HubTestScratch.fixtureRoot("DeviceList")
        defer { try? FileManager.default.removeItem(at: home) }
        let runner = RecordingMaintenanceRunner()
        let devicesListing = listing()
        runner.answer = { arguments in
            arguments.contains("paired-devices")
                ? .success(devicesListing)
                : .success(#"{"status":"revoked","deviceId":"x"}"#)
        }
        let controller = HubController(environment: [:], commandRunner: runner, launchAgent: nil,
                                       dataRemover: nil, homeDirectory: home, serviceInstalledOverride: true)
        let backend = HubControllerMaintenance(controller: controller)
        let listed = expectation(description: "listed")
        backend.listPairedDevices { result in
            XCTAssertEqual((try? result.get())?.count, 3)
            listed.fulfill()
        }
        let revoked = expectation(description: "revoked")
        backend.revokeDevice(phone) { result in
            if case let .failure(error) = result { XCTFail("revoke failed: \(error)") }
            revoked.fulfill()
        }
        wait(for: [listed, revoked], timeout: 2)
        XCTAssertEqual(runner.arguments.map { Array($0.dropFirst(2)) },
                       [["control", "paired-devices"], ["control", "revoke-device", phone.uuidString.lowercased()]])
    }

    func testFailuresAndAClosedOwnerGateAreHandled() throws {
        let backend = FakeMaintenanceBackend()
        backend.devicesAnswer = .success(try XCTUnwrap(HubPairedDevice.list(from: listing())))
        var asked = 0
        let gated = makeView(backend, mutationAllowed: { false }, alerts: { _ in asked += 1 })
        gated.reload()
        try XCTUnwrap(buttons(gated).first { $0.identifier?.rawValue == DeviceListView.revokeIdentifier(phone) })
            .performClick(nil)
        XCTAssertEqual(asked, 0)
        XCTAssertEqual(backend.revoked, [])
        gated.setMutationsEnabled(false)
        XCTAssertTrue(buttons(gated).filter { $0.identifier?.rawValue.hasPrefix("hub.devices.revoke.") == true }
            .allSatisfy { !$0.isEnabled })

        let view = makeView(backend)
        view.reload()
        try XCTUnwrap(buttons(view).first { $0.identifier?.rawValue == DeviceListView.revokeIdentifier(tablet) })
            .performClick(nil)
        try XCTUnwrap(backend.revokeCompletion)(.failure(HubActionError.commandExited(1, "Error: device not found")))
        XCTAssertFalse(view.messageLabel.isHidden)
        XCTAssertEqual(view.messageLabel.stringValue, "Error: device not found")
        XCTAssertTrue(try XCTUnwrap(buttons(view).first {
            $0.identifier?.rawValue == DeviceListView.revokeIdentifier(tablet)
        }).isEnabled)

        backend.devicesAnswer = .success([])
        view.reload()
        XCTAssertEqual(view.messageLabel.stringValue, "No paired devices.")
        backend.devicesAnswer = .failure(HubActionError.commandExited(1, "Error: service_not_running: the Hub is not running"))
        view.reload()
        XCTAssertEqual(view.messageLabel.stringValue, "the Hub is not running")
    }

    func testAnUnchangedPollKeepsTheDeviceRowViewsAndAChangedOneRebuildsThem() throws {
        let backend = FakeMaintenanceBackend()
        backend.devicesAnswer = .success(try XCTUnwrap(HubPairedDevice.list(from: listing())))
        let view = makeView(backend)
        view.reload()
        let rows = view.rowsStack.arrangedSubviews
        XCTAssertFalse(rows.isEmpty)
        XCTAssertEqual(view.rowRebuildCount, 1)
        view.reload()
        view.reload()
        XCTAssertEqual(view.rowRebuildCount, 1, "identical polls do not rebuild")
        XCTAssertTrue(zip(rows, view.rowsStack.arrangedSubviews).allSatisfy { $0 === $1 }, "row identity is kept")
        XCTAssertTrue(view.messageLabel.isHidden)

        var changed = try XCTUnwrap(HubPairedDevice.list(from: listing()))
        changed.removeLast()
        backend.devicesAnswer = .success(changed)
        view.reload()
        XCTAssertEqual(view.rowRebuildCount, 2)
        XCTAssertLessThan(view.rowsStack.arrangedSubviews.count, rows.count)
    }

    func testServiceDetailsKeepItsRowsWhenAStatusPollReportsTheSameFacts() throws {
        let controller = HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"])
        let details = ServiceDetailsWindowController(snapshot: .previewRunning, controller: controller,
                                                     lifecycleActions: .init(start: {}, stop: {}, restart: {}))
        defer { details.window?.close() }
        let first = details.detailRebuildCount
        details.update(snapshot: .previewRunning)
        details.update(snapshot: .previewRunning)
        XCTAssertEqual(details.detailRebuildCount, first, "the same status does not rebuild the rows")
        var changed = HubSnapshot.previewRunning
        changed.database = "Changed database line"
        details.update(snapshot: changed)
        XCTAssertEqual(details.detailRebuildCount, first + 1)
        XCTAssertTrue(details.renderedDetails?.contains { $0.value == "Changed database line" } == true)
    }

    func testServiceDetailsShowBackupsAndDevicesOnlyWithABackendAndOnceStatusIsKnown() throws {
        let backend = FakeMaintenanceBackend()
        backend.devicesAnswer = .success(try XCTUnwrap(HubPairedDevice.list(from: listing())))
        let controller = HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"])
        var checking = HubSnapshot.previewRunning
        checking.checkingStatus = true
        let details = ServiceDetailsWindowController(snapshot: checking, controller: controller,
                                                     lifecycleActions: .init(start: {}, stop: {}, restart: {}),
                                                     maintenance: backend)
        defer { details.window?.close() }
        XCTAssertNotNil(details.backupSettings)
        XCTAssertNotNil(details.deviceList)
        details.reloadMaintenance()
        XCTAssertEqual(backend.deviceListCalls, 0, "nothing runs beside a pending status read")
        XCTAssertEqual(backend.statusCalls, 0)
        details.update(snapshot: .previewRunning)
        XCTAssertEqual(backend.deviceListCalls, 1)
        XCTAssertEqual(backend.statusCalls, 1)
        details.update(snapshot: .previewRunning)
        XCTAssertEqual(backend.deviceListCalls, 1, "a later status refresh does not reload")
        let root = try XCTUnwrap(details.window?.contentView)
        XCTAssertTrue(labels(root).contains("Backups"))
        XCTAssertTrue(labels(root).contains("Paired devices"))
        details.setMutationsEnabled(false)
        XCTAssertFalse(try XCTUnwrap(details.backupSettings).backUpNowButton.isEnabled)

        let plain = ServiceDetailsWindowController(snapshot: .previewRunning, controller: controller)
        defer { plain.window?.close() }
        XCTAssertNil(plain.backupSettings)
        XCTAssertNil(plain.deviceList)
        XCTAssertFalse(labels(try XCTUnwrap(plain.window?.contentView)).contains("Paired devices"))
    }

    func testAStartedServiceReadsBackupsAndDevicesAgainAndEndsThePendingRestart() throws {
        let backend = FakeMaintenanceBackend()
        backend.schedule = HubBackupSchedule(intervalHours: 24, keep: 7)
        let details = ServiceDetailsWindowController(snapshot: .previewRunning,
                                                     controller: HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"]),
                                                     lifecycleActions: .init(start: {}, stop: {}, restart: {}),
                                                     maintenance: backend)
        defer { details.window?.close() }
        details.reloadMaintenance()
        let backups = try XCTUnwrap(details.backupSettings)
        backups.keepStepper.integerValue = 9
        backups.controlsChanged()
        backups.saveButton.performClick(nil)
        XCTAssertEqual(backups.scheduleState, .awaitingRestart)
        let statusCalls = backend.statusCalls
        let deviceListCalls = backend.deviceListCalls

        details.serviceDidStart()
        XCTAssertEqual(backups.scheduleState, .savedEffectUnknown, "the restart has happened")
        XCTAssertEqual(backend.statusCalls, statusCalls + 1)
        XCTAssertEqual(backend.deviceListCalls, deviceListCalls + 1)
    }

    func testAServiceStartDuringAScheduleSaveKeepsTheResultOfTheSave() {
        let failure = HubActionError.commandFailed("fixture failure")
        for saveFailure in [nil, failure] {
            let backend = PairingSnapshotBackend()
            backend.saveFailure = saveFailure
            let view = BackupSettingsView(backend: backend)
            view.reload()
            var enabledDuringSave: Bool?
            backend.duringSave = { [weak view] in
                view?.serviceDidStart()
                view?.reload()
                enabledDuringSave = view?.saveButton.isEnabled
            }
            view.keepStepper.integerValue = 9
            view.controlsChanged()
            view.savePressed()

            XCTAssertEqual(enabledDuringSave, false, "no second save while one runs")
            XCTAssertTrue(view.saveButton.isEnabled)
            if let saveFailure {
                XCTAssertEqual(view.noteLabel.stringValue, saveFailure.localizedDescription)
                XCTAssertTrue(view.hasPendingEdits, "a failed save keeps the edits")
            } else {
                XCTAssertEqual(view.scheduleState, .awaitingRestart)
                XCTAssertEqual(view.settings.keep, 9)
                XCTAssertFalse(view.hasPendingEdits)
            }
        }
    }
}

@MainActor
private final class PairingSnapshotBackend: HubMaintenanceBackend {
    var dataDirectory: URL? { nil }
    var vehicleNames: [UUID: String] { [:] }
    var result: Result<HubPairingInvitation, Error> = .failure(HubMaintenanceError.unreadableReport)
    /// Runs while a schedule save is under way, before its result is reported.
    var duringSave: () -> Void = {}
    var saveFailure: Error?

    func loadBackupSchedule() -> Result<HubBackupSchedule, Error> { .success(HubBackupSchedule()) }
    func saveBackupSchedule(_ schedule: HubBackupSchedule, password: String?) -> Result<HubBackupSchedule, Error> {
        duringSave()
        if let saveFailure { return .failure(saveFailure) }
        return .success(schedule)
    }
    func readBackupStatus(completion: @escaping @MainActor @Sendable (Result<HubBackupStatus, Error>) -> Void) { completion(.success(HubBackupStatus())) }
    func backUpNow(completion: @escaping @MainActor @Sendable (HubBackupRunState) -> Void) {}
    func listPairedDevices(completion: @escaping @MainActor @Sendable (Result<[HubPairedDevice], Error>) -> Void) { completion(.success([])) }
    func revokeDevice(_ id: UUID, completion: @escaping @MainActor @Sendable (Result<Void, Error>) -> Void) { completion(.success(())) }
    func pairPhone(completion: @escaping @MainActor @Sendable (Result<HubPairingInvitation, Error>) -> Void) { completion(result) }
}
