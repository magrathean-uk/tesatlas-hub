// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Darwin

/// Why an invitation is no longer on screen, so each ending can say something different.
/// Hub cannot tell which device used an invitation (the device list carries no invitation
/// id), so a new device is only ever described as a change to the list, never as a claim.
enum HubPairingOutcome: Equatable {
    case expired
    case dismissed
    case deviceListChanged

    var notice: String {
        switch self {
        case .expired:
            return HubL10n.text("hub.pairing.outcome.expired", fallback: "The pairing link expired and was cleared. Create a new link to pair a phone.")
        case .dismissed:
            return HubL10n.text("hub.pairing.outcome.dismissed", fallback: "The pairing link was cleared from this window. Create a new link if you still need to pair a phone.")
        case .deviceListChanged:
            return HubL10n.text("hub.pairing.outcome.listChanged", fallback: "A new device appeared in the list, so the pairing link was cleared. Hub cannot tell whether that device used this link. Check the list, and create a new link if you still need one.")
        }
    }

    /// What the invitation panel tells the owner to do; never asks for a scan without a code.
    static func instructions(hasQRCode: Bool, expires: String) -> String {
        hasQRCode
            ? HubL10n.format("hub.pairing.expiry", fallback: "Scan the code with the Tesatlas App or the iPhone Camera, or paste the link in Tesatlas. It works once and expires %1$@.", arguments: [expires])
            : HubL10n.format("hub.pairing.expiryNoCode", fallback: "The code could not be drawn. Copy the link and paste it in Tesatlas. It works once and expires %1$@.", arguments: [expires])
    }
}

/// Everything a device row shows, so an unchanged four-second poll can skip rebuilding them.
struct DeviceRowsSignature: Equatable {
    let devices: [HubPairedDevice]
    let vehicleNames: [UUID: String]
    /// Expiry moves a device from active to inactive without the list changing.
    let active: [Bool]

    init(devices: [HubPairedDevice], vehicleNames: [UUID: String]) {
        self.devices = devices
        self.vehicleNames = vehicleNames
        active = devices.map(\.isActive)
    }
}

/// Paired devices in Service details (M06-T04): each device with the cars it may read
/// (`control paired-devices`) and Revoke through the existing route
/// (`control revoke-device`), after a confirmation whose default is Cancel. The
/// listing holds no bearer material. English only.
final class DeviceListView: NSView {
    typealias ConfirmationPresenter = (NSAlert, NSApplication.ModalResponse) -> NSApplication.ModalResponse

    private let backend: HubMaintenanceBackend
    private let mutationAllowed: () -> Bool
    private let confirmationPresenter: ConfirmationPresenter
    private let date: (Date) -> String
    private let now: () -> Date
    private let claimPollInterval: TimeInterval

    let rowsStack = NSStackView()
    let messageLabel = NSTextField(wrappingLabelWithString: "")
    /// Pair a phone with an explicitly copied, temporary one-use invitation.
    let pairButton = HubActionButton(title: HubL10n.text("hub.pairing.button", fallback: "Pair a phone…"), target: nil, action: nil)
    let pairingPanel = NSStackView()
    let pairingLinkField = NSTextField(labelWithString: "")
    /// The invitation as a QR for the Tesatlas App or the iPhone Camera; empty whenever
    /// the link is hidden.
    let pairingQRView = NSImageView()
    let pairingHostField = NSTextField(wrappingLabelWithString: "")
    let pairingFingerprintField = NSTextField(wrappingLabelWithString: "")
    let pairingExpiryLabel = NSTextField(wrappingLabelWithString: "")
    /// Why the last invitation went away; it outlives device list reloads.
    let pairingNoticeLabel = NSTextField(wrappingLabelWithString: "")
    let newLinkButton = HubActionButton(title: HubL10n.text("hub.pairing.newLink", fallback: "Create a new link"), target: nil, action: nil)
    let pairingNotice = NSStackView()
    let copyLinkButton = HubActionButton(title: HubL10n.text("hub.pairing.copy", fallback: "Copy"), target: nil, action: nil)
    let pairingDoneButton = HubActionButton(title: HubL10n.text("hub.pairing.done", fallback: "Done"), target: nil, action: nil)
    private let pasteboard: NSPasteboard
    private var pairingInvitation: HubPairingInvitation?
    private(set) var pairing = false
    private(set) var devices: [HubPairedDevice] = []
    private var mutationsEnabled = true
    private var revoking: Set<UUID> = []
    private var devicesWhenPairingShown: Set<UUID> = []
    private var pairingExpiresAt: Date?
    // Changed on the main thread only; `deinit` reads them when nothing else refers to this view.
    nonisolated(unsafe) private var pairingExpiryTimer: Timer?
    nonisolated(unsafe) private var pairingClaimTimer: Timer?
    nonisolated(unsafe) private var windowCloseObserver: NSObjectProtocol?
    /// What the rows on screen were built from; an identical poll keeps those views.
    private var renderedRows: DeviceRowsSignature?
    private(set) var rowRebuildCount = 0

    init(backend: HubMaintenanceBackend,
         mutationAllowed: @escaping () -> Bool = { true },
         confirmationPresenter: @escaping ConfirmationPresenter = { alert, silentResponse in
             HubUIPresentation.response(to: alert, silentResponse: silentResponse)
         },
         date: @escaping (Date) -> String = HubCollectionStatus.defaultDateText,
         now: @escaping () -> Date = Date.init,
         claimPollInterval: TimeInterval = 4,
         pasteboard: NSPasteboard = .general) {
        self.backend = backend
        self.mutationAllowed = mutationAllowed
        self.confirmationPresenter = confirmationPresenter
        self.date = date
        self.now = now
        self.claimPollInterval = claimPollInterval
        self.pasteboard = pasteboard
        super.init(frame: .zero)
        identifier = NSUserInterfaceItemIdentifier("hub.devices")
        translatesAutoresizingMaskIntoConstraints = false
        build()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if window != nil && newWindow == nil { hidePairingLink() }
        super.viewWillMove(toWindow: newWindow)
    }

    func reload(completion: (() -> Void)? = nil) {
        backend.listPairedDevices { [weak self] result in
            guard let self else { return }
            switch result {
            case let .success(devices):
                self.show(devices: devices)
            case let .failure(error):
                self.show(devices: [])
                self.showMessage(HubServiceRefusal.parse(error.localizedDescription)?.message
                                 ?? error.localizedDescription, isError: true)
            }
            completion?()
        }
    }

    func setMutationsEnabled(_ enabled: Bool) {
        mutationsEnabled = enabled
        pairButton.isEnabled = enabled && !pairing
        revokeButtons().forEach { button in
            button.isEnabled = enabled && !revoking.contains(where: { Self.revokeIdentifier($0) == button.identifier?.rawValue })
        }
    }

    static func revokeIdentifier(_ id: UUID) -> String {
        "hub.devices.revoke.\(id.uuidString.lowercased())"
    }

    /// Revoke: Cancel first and answering Return.
    static func revokeConfirmation(for device: HubPairedDevice) -> NSAlert {
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = HubL10n.format("hub.devices.revokeTitle", fallback: "Revoke %1$@?", arguments: [device.name])
        alert.informativeText = HubL10n.text("hub.devices.revokeInfo", fallback: "This device stops reading from the Hub at once. To use it again, pair it again.")
        alert.addButton(withTitle: HubL10n.text("hub.ImportSheetController.112.1706", fallback: "Cancel"))
        alert.addButton(withTitle: HubL10n.text("hub.devices.revoke", fallback: "Revoke"))
        alert.buttons[0].keyEquivalent = "\r"
        alert.buttons[1].keyEquivalent = ""
        return alert
    }

    @objc private func revokePressed(_ sender: NSButton) {
        guard mutationsEnabled, mutationAllowed(),
              let device = devices.first(where: { Self.revokeIdentifier($0.id) == sender.identifier?.rawValue }),
              !revoking.contains(device.id) else {
            HubUIPresentation.playRefusalSound()
            return
        }
        guard confirmationPresenter(Self.revokeConfirmation(for: device), .alertFirstButtonReturn)
            == .alertSecondButtonReturn else { return }
        revoking.insert(device.id)
        sender.isEnabled = false
        backend.revokeDevice(device.id) { [weak self] result in
            guard let self else { return }
            self.revoking.remove(device.id)
            switch result {
            case .success:
                self.reload { self.showMessage(HubL10n.format("hub.devices.revokedDone", fallback: "%1$@ was revoked.", arguments: [device.name]), isError: false) }
            case let .failure(error):
                sender.isEnabled = self.mutationsEnabled
                self.showMessage(HubServiceRefusal.parse(error.localizedDescription)?.message
                                 ?? error.localizedDescription, isError: true)
            }
        }
    }

    // MARK: Pair a phone

    @objc func pairPressed(_ sender: Any?) {
        guard mutationsEnabled, mutationAllowed(), !pairing else {
            HubUIPresentation.playRefusalSound()
            return
        }
        pairing = true
        pairButton.isEnabled = false
        hidePairingLink()
        showMessage(HubL10n.text("hub.pairing.preparing", fallback: "Preparing a pairing link. The first time, Hub sets up its local network identity and restarts."), isError: false)
        backend.pairPhone { [weak self] result in
            guard let self else { return }
            self.pairing = false
            self.pairButton.isEnabled = self.mutationsEnabled
            switch result {
            case let .success(invitation):
                self.showPairingLink(invitation)
            case let .failure(error):
                // A reason the owner can put right on this Mac is shown as it is.
                self.showMessage((error as? HubPairingRefusal)?.message ?? HubL10n.text("hub.pairing.failed", fallback: "Could not prepare a pairing link. Check that Hub is running and try again."), isError: true)
            }
        }
    }

    @objc func copyLinkPressed(_ sender: Any?) {
        guard !pairingPanel.isHidden, let invitation = pairingInvitation else { return }
        guard invitation.expiresAt > Date() else {
            hidePairingLink(outcome: .expired)
            showMessage(HubL10n.text("hub.pairing.invalid", fallback: "This pairing link is invalid or expired. Create a new link and try again."), isError: true)
            return
        }
        pasteboard.clearContents()
        pasteboard.setString(invitation.link, forType: .string)
        pairingExpiryLabel.stringValue = pairingExpiryText + " " + HubL10n.text("hub.pairing.copied", fallback: "Copied.")
    }

    @objc func pairingDonePressed(_ sender: Any?) {
        hidePairingLink(outcome: .dismissed)
        reload()
    }

    private var pairingExpiryText = ""

    /// Mirrors the phone's invitation and endpoint validation, returning only public identity.
    static func pairingIdentity(_ link: String) -> (origin: String, fingerprint: String)? {
        guard let parts = URLComponents(string: link), parts.scheme == "teslatlas-hub", parts.host == "pair",
              parts.user == nil, parts.password == nil, parts.port == nil, parts.fragment == nil,
              parts.path.isEmpty || parts.path == "/" else { return nil }
        let items = parts.queryItems ?? []
        let keys: Set<String> = ["endpoint", "pairing_id", "secret", "tls_pin"]
        guard items.count == 4, Set(items.map(\.name)) == keys,
              let endpoint = items.first(where: { $0.name == "endpoint" })?.value,
              let id = items.first(where: { $0.name == "pairing_id" })?.value,
              let uuid = UUID(uuidString: id), uuid.uuidString != "00000000-0000-0000-0000-000000000000",
              let secret = items.first(where: { $0.name == "secret" })?.value,
              !secret.isEmpty, secret.utf8.count <= 512,
              !secret.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }),
              let pin = items.first(where: { $0.name == "tls_pin" })?.value,
              pin.count == 64,
              pin.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
              pin.contains(where: { $0 != "0" }) else { return nil }
        let origin = endpoint.hasSuffix("/") ? String(endpoint.dropLast()) : endpoint
        guard let address = URLComponents(string: origin), address.scheme == "https",
              let host = address.host, !host.isEmpty,
              address.user == nil, address.password == nil, address.query == nil,
              address.fragment == nil, address.path.isEmpty,
              address.url?.absoluteString == origin, (1...65535).contains(address.port ?? 443)
        else { return nil }
        if host.hasPrefix("["), host.hasSuffix("]") {
            var ipv6 = in6_addr()
            guard String(host.dropFirst().dropLast()).withCString({ inet_pton(AF_INET6, $0, &ipv6) == 1 }) else { return nil }
        } else {
            guard host.utf8.count <= 253, host.split(separator: ".", omittingEmptySubsequences: false).allSatisfy({
                !$0.isEmpty && $0.utf8.count <= 63 && $0.first != "-" && $0.last != "-"
                    && $0.utf8.allSatisfy { (97...122).contains($0) || (48...57).contains($0) || $0 == 45 }
            }) else { return nil }
        }
        return (origin, pin)
    }

    private func showPairingLink(_ invitation: HubPairingInvitation) {
        guard invitation.expiresAt > Date(), let identity = Self.pairingIdentity(invitation.link) else {
            hidePairingLink()
            showMessage(HubL10n.text("hub.pairing.invalid", fallback: "This pairing link is invalid or expired. Create a new link and try again."), isError: true)
            return
        }
        clearPairingNotice()
        pairingInvitation = invitation
        pairingLinkField.stringValue = invitation.link
        pairingHostField.stringValue = identity.origin
        pairingFingerprintField.stringValue = identity.fingerprint
        pairingQRView.image = HubPairingQRCode.image(for: invitation.link)
        pairingQRView.isHidden = pairingQRView.image == nil
        pairingExpiryText = HubPairingOutcome.instructions(hasQRCode: pairingQRView.image != nil,
                                                           expires: date(invitation.expiresAt))
        pairingExpiryLabel.stringValue = pairingExpiryText
        messageLabel.isHidden = true
        pairingPanel.isHidden = false
        devicesWhenPairingShown = Set(devices.map(\.id))
        pairingExpiresAt = invitation.expiresAt
        armPairingTimers(expiresAt: invitation.expiresAt)
    }

    /// Drops the link and its QR: on Done, when the invitation is claimed or expires, and
    /// when the window or view that shows it goes away.
    private func hidePairingLink(outcome: HubPairingOutcome? = nil) {
        if let outcome {
            pairingNoticeLabel.stringValue = outcome.notice
            pairingNotice.isHidden = false
        } else {
            clearPairingNotice()
        }
        pairingExpiryTimer?.invalidate()
        pairingExpiryTimer = nil
        pairingClaimTimer?.invalidate()
        pairingClaimTimer = nil
        pairingExpiresAt = nil
        devicesWhenPairingShown = []
        pairingLinkField.stringValue = ""
        pairingQRView.image = nil
        pairingQRView.isHidden = true
        pairingInvitation = nil
        pairingHostField.stringValue = ""
        pairingFingerprintField.stringValue = ""
        pairingExpiryText = ""
        pairingExpiryLabel.stringValue = ""
        pairingPanel.isHidden = true
    }

    private func clearPairingNotice() {
        pairingNoticeLabel.stringValue = ""
        pairingNotice.isHidden = true
    }

    private func armPairingTimers(expiresAt: Date) {
        pairingExpiryTimer?.invalidate()
        pairingExpiryTimer = Timer.scheduledTimer(withTimeInterval: max(0, expiresAt.timeIntervalSince(now())),
                                                  repeats: false) { [weak self] _ in
            // Scheduled on the main run loop, where this view arms it.
            MainActor.assumeIsolated { self?.expirePairingLinkIfDue() }
        }
        pairingClaimTimer?.invalidate()
        pairingClaimTimer = Timer.scheduledTimer(withTimeInterval: claimPollInterval, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.reload() }
        }
    }

    /// Hides the link and QR once the invitation's expiry has passed.
    func expirePairingLinkIfDue() {
        guard let expiresAt = pairingExpiresAt, now() >= expiresAt else { return }
        hidePairingLink(outcome: .expired)
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let observer = windowCloseObserver {
            NotificationCenter.default.removeObserver(observer)
            windowCloseObserver = nil
        }
        guard let window else {
            hidePairingLink()
            return
        }
        windowCloseObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.willCloseNotification, object: window, queue: nil) { [weak self] _ in
            // AppKit posts this on the main thread, and no queue is named, so it arrives there.
            MainActor.assumeIsolated { self?.hidePairingLink() }
        }
    }

    deinit {
        pairingExpiryTimer?.invalidate()
        pairingClaimTimer?.invalidate()
        if let windowCloseObserver { NotificationCenter.default.removeObserver(windowCloseObserver) }
    }

    // MARK: Showing

    private func show(devices: [HubPairedDevice]) {
        self.devices = devices
        // A device that was not there when the invitation was shown claimed it.
        if !pairingPanel.isHidden, !Set(devices.map(\.id)).subtracting(devicesWhenPairingShown).isEmpty {
            hidePairingLink(outcome: .deviceListChanged)
        }
        messageLabel.isHidden = true
        let names = backend.vehicleNames
        let signature = DeviceRowsSignature(devices: devices, vehicleNames: names)
        let unchanged = signature == renderedRows
        if !unchanged {
            renderedRows = signature
            rowRebuildCount += 1
            rowsStack.arrangedSubviews.forEach {
                rowsStack.removeArrangedSubview($0)
                $0.removeFromSuperview()
            }
        }
        guard !devices.isEmpty else {
            showMessage(HubL10n.text("hub.devices.none", fallback: "No paired devices."), isError: false)
            return
        }
        guard !unchanged else { return }
        for (index, device) in devices.enumerated() {
            if index > 0 {
                let line = HubModalChrome.divider()
                rowsStack.addArrangedSubview(line)
                line.widthAnchor.constraint(equalTo: rowsStack.widthAnchor).isActive = true
            }
            let row = row(for: device, vehicleNames: names)
            rowsStack.addArrangedSubview(row)
            row.widthAnchor.constraint(equalTo: rowsStack.widthAnchor).isActive = true
        }
    }

    private func row(for device: HubPairedDevice, vehicleNames: [UUID: String]) -> NSView {
        let name = NSTextField(wrappingLabelWithString: device.name)
        name.font = HubTypography.emphasis
        name.textColor = device.isActive ? HubPalette.magraForeground : HubPalette.magraSecondary
        let grants = NSTextField(wrappingLabelWithString: HubL10n.format("hub.devices.cars", fallback: "Cars: %1$@", arguments: [device.grantText(vehicleNames: vehicleNames)]))
        grants.font = HubTypography.caption
        grants.textColor = HubPalette.magraSecondary
        grants.identifier = NSUserInterfaceItemIdentifier("hub.devices.grants.\(device.id.uuidString.lowercased())")
        let state = NSTextField(labelWithString: device.stateText(date: date))
        state.font = HubTypography.caption
        state.textColor = HubPalette.magraSecondary
        let copy = NSStackView(views: [name, grants, state])
        copy.orientation = .vertical
        copy.alignment = .leading
        copy.spacing = 2
        copy.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        var views: [NSView] = [copy, NSView()]
        if device.isActive {
            let revoke = HubActionButton(title: HubL10n.text("hub.devices.revokeEllipsis", fallback: "Revoke…"), target: self, action: #selector(revokePressed(_:)))
            revoke.identifier = NSUserInterfaceItemIdentifier(Self.revokeIdentifier(device.id))
            revoke.hubStyle = .flatDanger
            revoke.hubFont = HubTypography.action
            revoke.heightAnchor.constraint(greaterThanOrEqualToConstant: CGFloat(MagraNativeTokens.minimumTapTarget)).isActive = true
            revoke.isEnabled = mutationsEnabled && !revoking.contains(device.id)
            revoke.setAccessibilityLabel(HubL10n.format("hub.devices.revokeAccessibility", fallback: "Revoke %1$@", arguments: [device.name]))
            views.append(revoke)
        }
        let line = NSStackView(views: views)
        line.alignment = .centerY
        line.edgeInsets = NSEdgeInsets(top: 8, left: 0, bottom: 8, right: 0)
        return line
    }

    private func showMessage(_ text: String, isError: Bool) {
        messageLabel.stringValue = text
        messageLabel.textColor = isError ? HubPalette.magraDanger : HubPalette.magraSecondary
        messageLabel.isHidden = false
    }

    private func revokeButtons() -> [NSButton] {
        func walk(_ view: NSView) -> [NSButton] {
            ((view as? NSButton).map { [$0] } ?? []) + view.subviews.flatMap(walk)
        }
        return walk(rowsStack).filter { $0.identifier?.rawValue.hasPrefix("hub.devices.revoke.") == true }
    }

    private func build() {
        let title = NSTextField(labelWithString: HubL10n.text("hub.devices.title", fallback: "Paired devices"))
        title.font = HubTypography.emphasis
        title.textColor = HubPalette.magraForeground
        let detail = NSTextField(wrappingLabelWithString: HubL10n.text("hub.devices.detail", fallback: "Phones and apps that read this Hub, with the cars each may read."))
        detail.font = HubTypography.caption
        detail.textColor = HubPalette.magraSecondary
        rowsStack.orientation = .vertical
        rowsStack.alignment = .leading
        rowsStack.spacing = 0
        rowsStack.identifier = NSUserInterfaceItemIdentifier("hub.devices.list")
        messageLabel.identifier = NSUserInterfaceItemIdentifier("hub.devices.message")
        messageLabel.font = HubTypography.caption
        messageLabel.isHidden = true
        pairButton.target = self
        pairButton.action = #selector(pairPressed(_:))
        pairButton.identifier = NSUserInterfaceItemIdentifier("hub.devices.pair")
        pairButton.hubStyle = .flat
        pairButton.hubFont = HubTypography.action
        pairButton.heightAnchor.constraint(greaterThanOrEqualToConstant: CGFloat(MagraNativeTokens.minimumTapTarget)).isActive = true
        let header = NSStackView(views: [title, NSView(), pairButton])
        header.alignment = .centerY
        let hostLabel = NSTextField(labelWithString: HubL10n.text("hub.pairing.host", fallback: "Hub host"))
        let fingerprintLabel = NSTextField(labelWithString: HubL10n.text("hub.pairing.fingerprint", fallback: "Certificate fingerprint (SHA-256)"))
        pairingHostField.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingHost")
        pairingFingerprintField.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingFingerprint")
        pairingHostField.isSelectable = true
        pairingFingerprintField.isSelectable = true
        pairingHostField.textColor = HubPalette.magraForeground
        pairingFingerprintField.textColor = HubPalette.magraForeground
        pairingFingerprintField.font = .monospacedSystemFont(ofSize: CGFloat(MagraNativeTokens.authoredTextFloor), weight: .regular)
        pairingFingerprintField.lineBreakMode = .byCharWrapping
        pairingLinkField.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingLink")
        pairingLinkField.isSelectable = true
        pairingLinkField.font = .monospacedSystemFont(ofSize: 11, weight: .regular)
        pairingLinkField.lineBreakMode = .byTruncatingMiddle
        pairingLinkField.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        copyLinkButton.target = self
        copyLinkButton.action = #selector(copyLinkPressed(_:))
        copyLinkButton.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingCopy")
        copyLinkButton.hubFont = HubTypography.action
        copyLinkButton.heightAnchor.constraint(greaterThanOrEqualToConstant: CGFloat(MagraNativeTokens.minimumTapTarget)).isActive = true
        pairingDoneButton.target = self
        pairingDoneButton.action = #selector(pairingDonePressed(_:))
        pairingDoneButton.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingDone")
        pairingDoneButton.hubStyle = .flat
        pairingDoneButton.hubFont = HubTypography.action
        pairingDoneButton.heightAnchor.constraint(greaterThanOrEqualToConstant: CGFloat(MagraNativeTokens.minimumTapTarget)).isActive = true
        pairingQRView.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingQR")
        pairingQRView.imageScaling = .scaleNone
        pairingQRView.setAccessibilityLabel(HubL10n.text("hub.pairing.qr.accessibility", fallback: "Pairing code for the Tesatlas App"))
        pairingQRView.isHidden = true
        pairingQRView.setContentHuggingPriority(.required, for: .horizontal)
        pairingQRView.setContentCompressionResistancePriority(.required, for: .horizontal)
        let linkRow = NSStackView(views: [pairingLinkField, copyLinkButton, pairingDoneButton])
        linkRow.alignment = .centerY
        pairingExpiryLabel.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingExpiry")
        pairingExpiryLabel.font = HubTypography.caption
        pairingExpiryLabel.textColor = HubPalette.magraSecondary
        let pairingText = NSStackView(views: [hostLabel, pairingHostField, fingerprintLabel, pairingFingerprintField, linkRow, pairingExpiryLabel])
        pairingText.orientation = .vertical
        pairingText.alignment = .leading
        pairingText.spacing = CGFloat(MagraNativeTokens.spacing4)
        pairingPanel.orientation = .horizontal
        pairingPanel.alignment = .top
        pairingPanel.spacing = 12
        pairingPanel.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingPanel")
        pairingPanel.addArrangedSubview(pairingQRView)
        pairingPanel.addArrangedSubview(pairingText)
        pairingPanel.isHidden = true
        linkRow.widthAnchor.constraint(equalTo: pairingText.widthAnchor).isActive = true
        pairingNoticeLabel.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingNotice")
        pairingNoticeLabel.font = HubTypography.caption
        pairingNoticeLabel.textColor = HubPalette.magraSecondary
        newLinkButton.target = self
        newLinkButton.action = #selector(pairPressed(_:))
        newLinkButton.identifier = NSUserInterfaceItemIdentifier("hub.devices.pairingNewLink")
        newLinkButton.hubStyle = .flat
        newLinkButton.hubFont = HubTypography.action
        pairingNotice.orientation = .vertical
        pairingNotice.alignment = .leading
        pairingNotice.spacing = CGFloat(MagraNativeTokens.spacing4)
        pairingNotice.addArrangedSubview(pairingNoticeLabel)
        pairingNotice.addArrangedSubview(newLinkButton)
        pairingNotice.isHidden = true
        let contents = NSStackView(views: [header, detail, pairingPanel, pairingNotice, rowsStack, messageLabel])
        contents.orientation = .vertical
        contents.alignment = .leading
        contents.spacing = CGFloat(MagraNativeTokens.spacing8)
        contents.setCustomSpacing(CGFloat(MagraNativeTokens.spacing4), after: header)
        contents.translatesAutoresizingMaskIntoConstraints = false
        let card = HubCardView()
        card.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(contents)
        addSubview(card)
        NSLayoutConstraint.activate([
            card.leadingAnchor.constraint(equalTo: leadingAnchor),
            card.trailingAnchor.constraint(equalTo: trailingAnchor),
            card.topAnchor.constraint(equalTo: topAnchor),
            card.bottomAnchor.constraint(equalTo: bottomAnchor),
            contents.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: HubMetrics.rowHorizontalInset),
            contents.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -HubMetrics.rowHorizontalInset),
            contents.topAnchor.constraint(equalTo: card.topAnchor, constant: 14),
            contents.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -14),
            rowsStack.widthAnchor.constraint(equalTo: contents.widthAnchor),
            header.widthAnchor.constraint(equalTo: contents.widthAnchor),
            pairingPanel.widthAnchor.constraint(equalTo: contents.widthAnchor)
        ])
        for view in [detail, messageLabel, pairingNoticeLabel, pairingExpiryLabel, pairingHostField, pairingFingerprintField] {
            view.widthAnchor.constraint(lessThanOrEqualTo: contents.widthAnchor).isActive = true
        }
    }
}
