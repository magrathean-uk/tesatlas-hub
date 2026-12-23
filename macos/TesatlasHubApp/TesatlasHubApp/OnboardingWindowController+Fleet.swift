// SPDX-License-Identifier: AGPL-3.0-only

import AppKit

// MARK: - Fleet route (M09-T12)

extension OnboardingWindowController {
    // The cadence, price and cap the consent page states: exactly the figures the service
    // states (`setup-fleet figures`, `HubController.readFleetFigures`), never fixed text.

    /// "every 30 seconds", "every 2 minutes", "every hour".
    static func fleetEvery(_ seconds: Int) -> String {
        if seconds % 3_600 == 0 {
            return HubL10n.plural("hub.fleetSetup.every.hours", count: seconds / 3_600, one: "every hour", other: "every %d hours")
        }
        if seconds % 60 == 0 {
            return HubL10n.plural("hub.fleetSetup.every.minutes", count: seconds / 60, one: "every minute", other: "every %d minutes")
        }
        return HubL10n.plural("hub.fleetSetup.every.seconds", count: seconds, one: "every second", other: "every %d seconds")
    }

    /// "$10.00" for 1,000 cents.
    static func fleetDollars(cents: Int) -> String {
        String(format: "$%d.%02d", cents / 100, cents % 100)
    }

    static func fleetCadenceText(_ figures: HubFleetConsentFigures) -> String {
        HubL10n.format("hub.fleetSetup.consent.cadence",
            fallback: "Hub reads a driving car %1$@, a charging car %2$@, an awake car %3$@ and a car that is updating %4$@. It checks a sleeping car %5$@ and lists your cars %6$@. It polls only while a collection window is open.",
            arguments: [fleetEvery(figures.drivingSeconds), fleetEvery(figures.chargingSeconds),
                        fleetEvery(figures.onlineSeconds), fleetEvery(figures.updatingSeconds),
                        fleetEvery(figures.stateCheckSeconds), fleetEvery(figures.inventorySeconds)])
    }

    static func fleetPriceText(_ figures: HubFleetConsentFigures) -> String {
        let each = String(format: "$%.3f", 1 / Double(max(1, figures.dataRequestsPerDollar)))
        var text = HubL10n.format("hub.fleetSetup.consent.price",
            fallback: "Tesla bills your developer account $1 for every %1$@ vehicle-data requests (%2$@ each).",
            arguments: [String(figures.dataRequestsPerDollar), each])
        if let state = figures.stateRequestsPerDollar, state == figures.dataRequestsPerDollar {
            text += " " + HubL10n.text("hub.fleetSetup.consent.priceState",
                fallback: "A state check or a list of your cars is billed at the same price.")
        } else if let state = figures.stateRequestsPerDollar {
            text += " " + HubL10n.format("hub.fleetSetup.consent.priceStateOther",
                fallback: "A state check or a list of your cars is billed at $1 for every %1$@ requests (%2$@ each).",
                arguments: [String(state), String(format: "$%.3f", 1 / Double(max(1, state)))])
        } else {
            text += " " + HubL10n.text("hub.fleetSetup.consent.priceStateFree",
                fallback: "Tesla does not bill a state check or a list of your cars.")
        }
        return text
    }

    static func fleetCapText(_ figures: HubFleetConsentFigures) -> String {
        var text = HubL10n.format("hub.fleetSetup.consent.cap",
            fallback: "Hub stops polling for the month when its requests reach %1$@.",
            arguments: [fleetDollars(cents: figures.monthlyCapCents)])
        if figures.isCovered(by: .serviceDefaults) {
            text += " " + HubL10n.text("hub.fleetSetup.consent.capDefault",
                fallback: "That is Tesla's $10.00 monthly discount; with these settings it is reached around day 14 of a month.")
        }
        return text
    }

    /// Whether collection is on now, as the service states it.
    static func fleetCollectionText(_ figures: HubFleetConsentFigures) -> String {
        guard figures.collectionIntervalSeconds > 0 else {
            return HubL10n.text("hub.fleetSetup.consent.collectionOff",
                fallback: "Collection is off: Hub polls nothing until you choose Start Collecting.")
        }
        return HubL10n.format("hub.fleetSetup.consent.collectionOn",
            fallback: "Collection is on: Hub's collector runs %1$@.",
            arguments: [fleetEvery(figures.collectionIntervalSeconds)])
    }

    /// The service stated a figure this page has no line for, or none it can use (R2).
    static func fleetUnreadableText(field: String) -> String {
        HubL10n.format("hub.fleetSetup.consent.unreadable",
            fallback: "Hub states a figure this page cannot show (%1$@), so this page cannot state what polling would cost, and nothing can be accepted. Update the app, then open this page again.",
            arguments: [field])
    }

    /// `setup-fleet figures` failed (R2): its own text, and nothing can be accepted.
    static func fleetFiguresFailedText(_ message: String) -> String {
        HubL10n.format("hub.fleetSetup.consent.figuresFailed",
            fallback: "Hub could not state its figures, so this page cannot state what polling would cost, and nothing can be accepted. Hub's answer: %1$@",
            arguments: [message])
    }

    /// The figures in effect changed while the consent page was open (R3): nothing was recorded.
    static var fleetFiguresChangedText: String {
        HubL10n.text("hub.fleetSetup.consent.figuresChanged",
            fallback: "Hub's figures changed while this page was open, so nothing was accepted. Read the figures below and accept them again.")
    }

    /// Set-up itself lists the cars (the redeem and `discover`): Tesla bills those as state checks.
    static var fleetSetUpRequestsText: String {
        HubL10n.text("hub.fleetSetup.consent.setUp",
            fallback: "Setting up makes a few list requests, which Tesla bills at the same price as a state check: signing in lists your cars once, and so does each Find My Car.")
    }

    static var fleetConsentText: String {
        HubL10n.text("hub.fleetSetup.consent.accept",
            fallback: "I accept that Hub polls my car through my Tesla developer application and that Tesla bills these requests to my developer account.")
    }

    var fleetPageTitle: String {
        switch fleetStep {
        case .prerequisites: return HubL10n.text("hub.fleetSetup.title.prerequisites", fallback: "Before you set up the Fleet API")
        case .details: return HubL10n.text("hub.fleetSetup.title.details", fallback: "Your Tesla developer application")
        case .publicKey: return HubL10n.text("hub.fleetSetup.title.publicKey", fallback: "Publish Hub's public key")
        case .consent: return HubL10n.text("hub.fleetSetup.title.consent", fallback: "What polling costs")
        case .signIn: return HubL10n.text("hub.fleetSetup.title.signIn", fallback: "Sign in with Tesla")
        case .vehicles: return HubL10n.text("hub.fleetSetup.title.vehicles", fallback: "Find your car")
        case .start: return HubL10n.text("hub.fleetSetup.title.start", fallback: "Start collecting")
        }
    }

    var fleetPageSubtitle: String {
        switch fleetStep {
        case .prerequisites: return HubL10n.text("hub.fleetSetup.subtitle.prerequisites", fallback: "The Fleet API needs your own Tesla developer application and a domain you control.")
        case .details: return HubL10n.text("hub.fleetSetup.subtitle.details", fallback: "Enter the details exactly as they are in your Tesla developer application.")
        case .publicKey: return HubL10n.text("hub.fleetSetup.subtitle.publicKey", fallback: "Tesla checks this key on your domain before it registers the domain for your application.")
        case .consent: return HubL10n.text("hub.fleetSetup.subtitle.consent", fallback: "Hub sends nothing that Tesla bills until you accept.")
        case .signIn: return HubL10n.text("hub.fleetSetup.subtitle.signIn", fallback: "Sign in while a collection window is open, and allow vehicle information and location.")
        case .vehicles: return HubL10n.text("hub.fleetSetup.subtitle.vehicles", fallback: "Hub lists the cars on your Tesla account with the stored sign-in.")
        case .start: return HubL10n.text("hub.fleetSetup.subtitle.start", fallback: "Hub polls nothing until you start it.")
        }
    }

    var fleetContinueTitle: String {
        if fleetPreparationFailed != nil { return HubL10n.text("hub.fleetSetup.tryAgain", fallback: "Try Again") }
        switch fleetStep {
        case .prerequisites, .details:
            return HubL10n.text("hub.OnboardingWindowController.168.1852", fallback: "Continue")
        case .publicKey:
            return controller.savedFleetApplication?.registered == true
                ? HubL10n.text("hub.OnboardingWindowController.168.1852", fallback: "Continue")
                : HubL10n.text("hub.fleetSetup.register", fallback: "Register Domain")
        case .consent: return HubL10n.text("hub.fleetSetup.acceptCost", fallback: "Accept and Continue")
        case .signIn: return HubL10n.text("hub.OnboardingWindowController.592.1921", fallback: "Sign in with Tesla")
        case .vehicles: return HubL10n.text("hub.fleetSetup.findCar", fallback: "Find My Car")
        case .start: return HubL10n.text("hub.fleetSetup.startCollecting", fallback: "Start Collecting")
        }
    }

    var fleetContinueEnabled: Bool {
        if fleetPreparationFailed != nil { return true }
        guard fleetStateUnknown == nil else { return false }
        switch fleetStep {
        case .prerequisites: return fleetChecklist.allSatisfy { $0.state == .on }
        case .details:
            return !fleetClientID.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                && !fleetRedirectURI.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                && !fleetDomain.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        case .publicKey:
            return controller.savedFleetApplication?.registered == true || !fleetClientSecret.stringValue.isEmpty
        case .consent: return fleetConsent.state == .on && fleetConsentShown != nil && !fleetFiguresReading
        case .signIn: return controller.fleetConsentInEffect && !fleetClientSecret.stringValue.isEmpty
        case .vehicles, .start: return controller.fleetConsentInEffect
        }
    }

    var fleetKeyViews: [NSView] {
        if fleetPreparationFailed != nil { return [] }
        switch fleetStep {
        case .prerequisites: return fleetChecklist
        case .details: return [fleetRegion, fleetClientID, fleetRedirectURI, fleetDomain]
        case .publicKey:
            return controller.savedFleetApplication?.registered == true ? [] : [fleetClientSecret]
        case .consent: return fleetConsentShown == nil ? [] : [fleetConsent]
        case .signIn: return [fleetClientSecret]
        case .vehicles, .start: return []
        }
    }

    static let fleetRegions: [HubFleetRegion] = [.eu, .na, .cn]

    var selectedFleetRegion: HubFleetRegion {
        Self.fleetRegions[max(0, min(Self.fleetRegions.count - 1, fleetRegion.indexOfSelectedItem))]
    }

    // MARK: Pages

    func fleetBody() -> NSView {
        var views: [NSView] = []
        if let fleetPreparationFailed {
            // Only the failure and its Try Again are offered until the preparation succeeds.
            views.append(noticeView(symbol: "exclamationmark.triangle.fill", tone: .warning, title: nil,
                                    message: fleetPreparationFailed, identifier: "onboarding.fleet.prepare-failed"))
            let stack = NSStackView(views: views)
            stack.orientation = .vertical
            stack.alignment = .leading
            stack.spacing = 14
            stack.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet")
            for view in views { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
            return stack
        }
        if let fleetStateUnknown {
            views.append(noticeView(symbol: "exclamationmark.triangle.fill", tone: .warning, title: nil,
                                    message: fleetStateUnknown, identifier: "onboarding.fleet.state-unknown"))
        }
        if let fleetNotice {
            views.append(noticeView(symbol: "info.circle.fill", tone: .neutral, title: nil, message: fleetNotice,
                                    identifier: "onboarding.fleet.notice"))
        }
        switch fleetStep {
        case .prerequisites: views.append(fleetPrerequisitesBody())
        case .details: views.append(fleetDetailsBody())
        case .publicKey: views.append(fleetPublicKeyBody())
        case .consent: views.append(fleetConsentBody())
        case .signIn: views.append(fleetSignInBody())
        case .vehicles: views.append(fleetVehiclesBody())
        case .start: views.append(fleetStartBody())
        }
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        stack.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.\(fleetStepName)")
        for view in views { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return withError(stack)
    }

    var fleetStepName: String {
        switch fleetStep {
        case .prerequisites: return "prerequisites"
        case .details: return "details"
        case .publicKey: return "public-key"
        case .consent: return "consent"
        case .signIn: return "sign-in"
        case .vehicles: return "vehicles"
        case .start: return "start"
        }
    }

    func fleetPrerequisitesBody() -> NSView {
        let items = [
            HubL10n.text("hub.fleetSetup.prerequisite.application", fallback: "A Tesla developer application with the authorization-code grant, the vehicle information and vehicle location scopes, a client ID and secret, and a registered redirect URI."),
            HubL10n.text("hub.fleetSetup.prerequisite.domain", fallback: "A domain you control, where you can publish one file at /.well-known/appspecific/com.tesla.3p.public-key.pem."),
            HubL10n.text("hub.fleetSetup.prerequisite.billing", fallback: "A payment method and a billing limit on your Tesla developer account: Tesla bills the polling.")
        ]
        var rows: [NSView] = []
        for (box, text) in zip(fleetChecklist, items) {
            box.setAccessibilityLabel(text)
            rows.append(wrappingCheckbox(box, title: text))
        }
        let guide = HubActionButton(title: HubL10n.text("hub.fleetSetup.openDeveloper", fallback: "Open Tesla Developer"),
                                    target: self, action: #selector(openFleetGuide))
        configureFlatButton(guide, symbol: "book")
        pageKeyViews.append(guide)
        let stack = NSStackView(views: rows + [guide])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        for row in rows { row.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return stack
    }

    func fleetDetailsBody() -> NSView {
        let form = onboardingForm([
            (HubL10n.text("hub.OnboardingWindowController.region_label", fallback: "Region"), fleetRegion),
            (HubL10n.text("hub.OnboardingWindowController.771.1964", fallback: "Client ID"), fleetClientID),
            (HubL10n.text("hub.fleetSetup.redirectLabel", fallback: "Redirect URI"), fleetRedirectURI),
            (HubL10n.text("hub.fleetSetup.domainLabel", fallback: "Domain"), fleetDomain)
        ])
        let note = featureRow(HubL10n.text("hub.fleetSetup.secretNote", fallback: "Hub asks for the client secret only when it talks to Tesla, and never stores it."), "lock.fill")
        let stack = NSStackView(views: [form, note])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        for view in stack.arrangedSubviews { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return stack
    }

    func fleetSecretField() -> NSView {
        verticalField(HubL10n.text("hub.fleetSetup.secretLabel", fallback: "Client secret"), fleetClientSecret)
    }

    func fleetPublicKeyBody() -> NSView {
        let application = controller.savedFleetApplication
        var views: [NSView] = []
        let save = HubActionButton(title: HubL10n.text("hub.fleetSetup.saveKey", fallback: "Save Public Key…"),
                                   target: self, action: #selector(saveFleetPublicKeyPressed))
        save.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.save-key")
        configureFlatButton(save, symbol: "square.and.arrow.down")
        pageKeyViews.append(save)
        views.append(save)
        let address = application?.publicKeyAddress ?? "/.well-known/appspecific/com.tesla.3p.public-key.pem"
        if let fleetPublicKey {
            views.append(featureRow(HubL10n.format("hub.fleetSetup.keySaved",
                fallback: "Saved to %1$@. Publish this file at %2$@.",
                arguments: [fleetPublicKey.path, address]), "checkmark.circle.fill", color: .systemGreen))
        } else {
            views.append(featureRow(HubL10n.format("hub.fleetSetup.keyPublish",
                fallback: "Save the key, then publish the file at %1$@.", arguments: [address]), "globe"))
        }
        if application?.registered == true {
            views.append(featureRow(HubL10n.format("hub.fleetSetup.registered",
                fallback: "%1$@ is registered with Tesla for this application.",
                arguments: [application?.domain ?? ""]), "checkmark.seal.fill", color: .systemGreen))
        } else {
            views.append(fleetSecretField())
            views.append(featureRow(HubL10n.text("hub.fleetSetup.registerNote", fallback: "Hub sends the client secret to Tesla for this registration only and does not keep it."), "lock.fill"))
        }
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        for view in views.dropFirst() { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return stack
    }

    func fleetSignInBody() -> NSView {
        let views: [NSView] = [
            fleetSecretField(),
            featureRow(HubL10n.text("hub.fleetSetup.signInNote", fallback: "Hub sends the client secret to Tesla for this sign-in only and does not keep it. Your Tesla password goes only to Tesla."), "lock.fill")
        ]
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        for view in views { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return stack
    }

    func fleetVehiclesBody() -> NSView {
        featureRow(HubL10n.text("hub.fleetSetup.vehiclesNote", fallback: "Finding your car needs an open collection window. It reads the list of cars only: nothing is sent to a car."), "car.side")
    }

    /// The last page: the car Hub found, the figures the owner accepted, and the one button that
    /// runs `setup-fleet activate`.
    func fleetStartBody() -> NSView {
        var views: [NSView] = []
        let names = controller.snapshot.controlVehicles.map(\.displayName).filter { !$0.isEmpty }
        let car: String
        if !names.isEmpty {
            car = HubL10n.format("hub.fleetSetup.start.cars", fallback: "Hub found %1$@ on your Tesla account.",
                                 arguments: [ListFormatter.localizedString(byJoining: names)])
        } else if let count = controller.lastVehiclesConfigured, count > 0 {
            car = HubL10n.plural("hub.fleetSetup.start.count", count: count,
                                 one: "Hub found 1 car on your Tesla account.", other: "Hub found %d cars on your Tesla account.")
        } else {
            car = HubL10n.text("hub.fleetSetup.start.found", fallback: "Hub found your car on your Tesla account.")
        }
        views.append(featureRow(car, "car.side", color: .systemGreen))
        if let record = controller.fleetConsentRecord {
            let accepted = DateFormatter.localizedString(from: record.acceptedAt, dateStyle: .medium, timeStyle: .short)
            views.append(featureRow(HubL10n.format("hub.fleetSetup.start.accepted",
                fallback: "You accepted these figures on %1$@.", arguments: [accepted]), "checkmark.seal.fill"))
            views += fleetFigureRows(record.figures)
        }
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        stack.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.start-page")
        for view in views { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return stack
    }

    /// Asks the service for the figures the consent page shows; once per visit of the page.
    func loadFleetConsentFigures() {
        guard !fleetFiguresReading else { return }
        fleetFiguresReading = true
        controller.readFleetFigures { [weak self] reading in
            guard let self else { return }
            self.fleetFiguresReading = false
            guard self.state.route == .fleet, self.fleetStep == .consent else { return }
            self.fleetConsentAnswer = reading
            self.render()
        }
    }

    func fleetFigureRows(_ figures: HubFleetConsentFigures) -> [NSView] {
        let rows: [(String, String, String)] = [
            ("clock", HubL10n.text("hub.fleetSetup.consent.cadenceTitle", fallback: "How often"), Self.fleetCadenceText(figures)),
            ("dollarsign.circle", HubL10n.text("hub.fleetSetup.consent.priceTitle", fallback: "Price"), Self.fleetPriceText(figures)),
            ("gauge", HubL10n.text("hub.fleetSetup.consent.capTitle", fallback: "Monthly cap"), Self.fleetCapText(figures)),
            ("power", HubL10n.text("hub.fleetSetup.consent.collectionTitle", fallback: "Collection"), Self.fleetCollectionText(figures))
        ]
        return rows.map { symbol, title, text in
            let heading = NSTextField(labelWithString: title)
            heading.font = HubTypography.emphasis
            let detail = NSTextField(wrappingLabelWithString: text)
            detail.font = HubTypography.body
            detail.maximumNumberOfLines = 0
            let copy = NSStackView(views: [heading, detail])
            copy.orientation = .vertical
            copy.alignment = .leading
            copy.spacing = 2
            let icon = HubIconTileView(symbol: symbol, accessibilityDescription: nil)
            let row = NSStackView(views: [icon, copy])
            row.alignment = .top
            row.spacing = 12
            detail.widthAnchor.constraint(equalTo: copy.widthAnchor).isActive = true
            return row
        }
    }

    func fleetConsentBody() -> NSView {
        var views: [NSView] = []
        switch fleetConsentAnswer {
        case nil:
            fleetConsent.state = .off
            fleetConsentShown = nil
            views.append(featureRow(HubL10n.text("hub.fleetSetup.consent.reading",
                fallback: "Hub is stating the figures in effect…"), "hourglass"))
            loadFleetConsentFigures()
        case let .figures(figures)?:
            // A tick given to other figures is not a tick for these.
            if fleetConsentShown != figures { fleetConsent.state = .off }
            fleetConsentShown = figures
            views += fleetFigureRows(figures)
            if figures.stateRequestsPerDollar != nil {
                views.append(featureRow(Self.fleetSetUpRequestsText, "list.bullet"))
            }
            views.append(wrappingCheckbox(fleetConsent, title: Self.fleetConsentText))
        case let .unreadable(field)?:
            // A figure the page cannot show is not stated, and nothing can be accepted.
            fleetConsent.state = .off
            fleetConsentShown = nil
            views.append(noticeView(symbol: "exclamationmark.triangle.fill", tone: .warning, title: nil,
                                    message: Self.fleetUnreadableText(field: field),
                                    identifier: "onboarding.fleet.consent-unreadable"))
        case let .failed(message)?:
            fleetConsent.state = .off
            fleetConsentShown = nil
            views.append(noticeView(symbol: "exclamationmark.triangle.fill", tone: .warning, title: nil,
                                    message: Self.fleetFiguresFailedText(message),
                                    identifier: "onboarding.fleet.consent-failed"))
        }
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        stack.identifier = NSUserInterfaceItemIdentifier("onboarding.fleet.consent")
        for view in views { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return stack
    }

    // MARK: Actions

    @objc func fleetChecklistChanged() { updateFooter() }

    func fleetContinue() {
        // A step whose Continue is off offers nothing: no command starts from it.
        guard fleetContinueEnabled else { return }
        if fleetPreparationFailed != nil {
            fleetPreparationFailed = nil
            errorMessage = nil
            render()
            refreshFleetSetupState()
            return
        }
        switch fleetStep {
        case .prerequisites:
            errorMessage = nil
            fleetStep = .details
            fillFleetDetails(from: controller.savedFleetApplication)
            render()
        case .details: fleetSaveDetails()
        case .publicKey:
            if let application = controller.savedFleetApplication, application.registered {
                errorMessage = nil
                fleetStep = fleetStepAfterRegistration()
                render()
            } else {
                fleetRegister()
            }
        case .consent: fleetAcceptConsent()
        case .signIn: fleetSignIn()
        case .vehicles: fleetDiscover()
        case .start: fleetActivate()
        }
    }

    /// After the registration: the consent page, unless the owner's consent is on record.
    func fleetStepAfterRegistration() -> HubFleetStep {
        fleetStepBehindConsent(.signIn)
    }

    /// `step`, or the consent page first when the owner's consent is not on record: no billed
    /// request (the redeem, `discover`) and no `activate` is offered before it.
    func fleetStepBehindConsent(_ step: HubFleetStep) -> HubFleetStep {
        fleetResumeAfterConsent = step
        return controller.fleetConsentInEffect ? step : .consent
    }

    /// Accepting the consent page records the time and exactly the answer the page showed;
    /// nothing is sent. The service is asked again first: when the figures in effect differ
    /// from the shown ones, nothing is recorded, and the page shows the new figures, clears the
    /// tick and asks again (R3).
    func fleetAcceptConsent() {
        guard fleetConsent.state == .on, let shown = fleetConsentShown, !fleetFiguresReading else { return }
        fleetFiguresReading = true
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.figures", fallback: "Checking Hub's figures…"),
                operation: .fleet)
        controller.readFleetFigures { [weak self] reading in
            guard let self else { return }
            self.fleetFiguresReading = false
            self.setBusy(false)
            guard self.state.route == .fleet, self.fleetStep == .consent else { return }
            self.fleetConsentAnswer = reading
            guard case let .figures(current) = reading, current == shown else {
                HubAppLog.shared.record("fleet_setup.consent_figures_changed", category: "account")
                self.fleetConsent.state = .off
                self.errorMessage = nil
                if case .figures = reading { self.fleetNotice = Self.fleetFiguresChangedText } else { self.fleetNotice = nil }
                self.render()
                return
            }
            self.recordFleetConsent(shown)
        }
    }

    func recordFleetConsent(_ shown: HubFleetConsentFigures) {
        do { try controller.recordFleetConsent(shown) } catch {
            showInlineError(error.localizedDescription)
            return
        }
        HubAppLog.shared.record("fleet_setup.consent_accepted", category: "account")
        fleetConsent.state = .off
        fleetConsentShown = nil
        errorMessage = nil
        fleetNotice = nil
        fleetStep = fleetResumeAfterConsent
        render()
    }

    func fillFleetDetails(from application: HubFleetApplication?) {
        guard let application else { return }
        if fleetClientID.stringValue.isEmpty { fleetClientID.stringValue = application.clientID }
        if fleetRedirectURI.stringValue.isEmpty { fleetRedirectURI.stringValue = application.redirectURI }
        if fleetDomain.stringValue.isEmpty { fleetDomain.stringValue = application.domain }
        if let index = Self.fleetRegions.firstIndex(of: application.region) { fleetRegion.selectItem(at: index) }
    }

    /// Section 10, steps 1 and 2: the details are kept (never the secret), then the Hub becomes a
    /// Fleet Hub with collection off and runs.
    func fleetSaveDetails() {
        var application: HubFleetApplication
        do {
            application = try HubFleetApplication.validated(clientID: fleetClientID.stringValue,
                                                            region: selectedFleetRegion,
                                                            redirectURI: fleetRedirectURI.stringValue,
                                                            domain: fleetDomain.stringValue)
        } catch {
            showInlineError(error.localizedDescription)
            return
        }
        if let saved = controller.savedFleetApplication, saved.sameRegistration(as: application) {
            application.registered = saved.registered
        }
        fleetClientSecret.stringValue = ""
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.prepare", fallback: "Preparing Hub for the Fleet API…"),
                operation: .fleet)
        controller.prepareFleetHub { [weak self] result in
            guard let self else { return }
            self.setBusy(false)
            switch result {
            case let .success(preparation):
                do { try self.controller.saveFleetApplication(application) } catch {
                    self.showInlineError(error.localizedDescription)
                    return
                }
                let next = { [weak self] in
                    guard let self else { return }
                    self.errorMessage = nil
                    self.fleetNotice = nil
                    self.fleetStep = application.registered ? self.fleetStepAfterRegistration() : .publicKey
                    self.render()
                }
                if preparation == .serviceStopped { self.fleetStartService(then: next) } else { next() }
            case let .failure(error):
                self.fleetFailed(error)
            }
        }
    }

    @objc func saveFleetPublicKeyPressed() {
        guard let window, !interactionBlocked, !filePanelOpen else { return }
        let panel = NSSavePanel()
        panel.title = HubL10n.text("hub.fleetSetup.saveKeyTitle", fallback: "Save Public Key")
        panel.nameFieldStringValue = "com.tesla.3p.public-key.pem"
        panel.canCreateDirectories = true
        filePanelOpen = true
        presentFleetKeySavePanel(panel, window) { [weak self] url in
            guard let self else { return }
            self.filePanelOpen = false
            guard let url else { return }
            self.fleetSavePublicKey(to: url, afterStart: false)
        }
    }

    func fleetSavePublicKey(to url: URL, afterStart: Bool) {
        fleetClientSecret.stringValue = ""
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.key", fallback: "Saving the public key…"),
                operation: .fleet)
        controller.saveFleetPublicKey(to: url) { [weak self] result in
            guard let self else { return }
            self.setBusy(false)
            switch result {
            case let .success(key):
                self.fleetPublicKey = key
                self.errorMessage = nil
                self.render()
            case let .failure(error):
                self.fleetFailed(error, retry: afterStart ? nil : { [weak self] in
                    self?.fleetSavePublicKey(to: url, afterStart: true)
                })
            }
        }
    }

    func fleetRegister() {
        // The registration owns the secret for its own call: taken from the field, which is
        // cleared as the command starts, into a buffer the call wipes.
        guard let secret = takeFleetSecret() else { return }
        guard let application = controller.savedFleetApplication else { secret.wipe(); return fleetDetailsMissing() }
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.register", fallback: "Registering your domain with Tesla…"),
                operation: .fleet)
        controller.registerFleetDomain(application, clientSecret: secret) { [weak self] result in
            secret.wipe()
            guard let self else { return }
            self.setBusy(false)
            switch result {
            case .success:
                self.errorMessage = nil
                self.fleetStep = self.fleetStepAfterRegistration()
                self.render()
            case let .failure(error):
                self.fleetFailed(error)
            }
        }
    }

    /// Takes the typed client secret into a wiping buffer and clears the field, as every command
    /// of the route starts. A secret that cannot be passed is wiped and refused: the owner types
    /// it again.
    func takeFleetSecret() -> HubFleetSecret? {
        let secret = HubFleetSecret(fleetClientSecret.stringValue)
        fleetClientSecret.stringValue = ""
        #if DEBUG
        fleetSecretsForTests.append(secret)
        #endif
        guard secret.isPassable else {
            secret.wipe()
            showInlineError(HubL10n.text("hub.fleetSetup.secretUnpassable",
                fallback: "Enter the client secret of your Tesla developer application. A secret with a quote, a backslash or a control character cannot be used."))
            return nil
        }
        return secret
    }

    /// Ends the sign-in attempt waiting for the Tesla window, if any: its secret is wiped and
    /// its window closed, and a late callback of that attempt is ignored. Every path that ends
    /// an attempt comes here: success, a refused or invalid begin, a window that could not be
    /// built, a wrong `state`, access denied, a navigation failure, cancel, a closed window,
    /// Back, a newer attempt and quit.
    func endFleetSignIn() {
        fleetClientSecret.stringValue = ""
        guard let secret = fleetSignInSecret else { return }
        fleetSignInSecret = nil
        secret.wipe()
        if let auth = authWindow {
            authWindow = nil
            auth.close()
            updateWindowCloseAvailability()
            updateFooter()
        }
    }

    /// Section 10, step 4: begin, the browser leg on the registered redirect URI with its `state`
    /// checked, then the redeem with the attempt's binding. The attempt owns the secret from
    /// `begin` to the end of its redeem.
    func fleetSignIn() {
        guard authWindow == nil else {
            authWindow?.window?.makeKeyAndOrderFront(nil)
            return
        }
        // The typed secret is taken first (the field is cleared), then a newer attempt ends the
        // one before it.
        let taken = takeFleetSecret()
        endFleetSignIn()
        guard let secret = taken else { return }
        guard let application = controller.savedFleetApplication else { secret.wipe(); return fleetDetailsMissing() }
        fleetSignInSecret = secret
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.begin", fallback: "Preparing the Tesla sign-in…"),
                operation: .fleet)
        controller.beginFleetSignIn(application) { [weak self] result in
            guard let self else { secret.wipe(); return }
            self.setBusy(false)
            guard self.fleetSignInSecret === secret else { secret.wipe(); return }
            switch result {
            case let .success(attempt):
                self.openFleetLogin(attempt, secret: secret)
            case let .failure(error):
                self.endFleetSignIn()
                self.fleetFailed(error)
            }
        }
    }

    func openFleetLogin(_ attempt: HubFleetSignInAttempt, secret: HubFleetSecret) {
        HubAppLog.shared.record("authentication.started", category: "account", fields: ["provider": "fleet"])
        let finished: (Result<TeslaAuthCodeGrant, Error>) -> Void = { [weak self] result in
            guard let self else { secret.wipe(); return }
            // A callback of an attempt that has ended (Back, close, quit, a newer attempt) is ignored.
            guard self.fleetSignInSecret === secret else { secret.wipe(); return }
            self.authWindow = nil
            self.updateWindowCloseAvailability()
            self.updateFooter()
            switch result {
            case let .success(grant):
                HubAppLog.shared.record("authentication.completed", category: "account", fields: ["provider": "fleet"])
                self.fleetRedeem(attempt, code: grant.code, secret: secret)
            case let .failure(error):
                self.endFleetSignIn()
                if error as? TeslaAuthError == .cancelled {
                    HubAppLog.shared.record("authentication.cancelled", category: "account", fields: ["provider": "fleet"])
                    return
                }
                HubAppLog.shared.record("authentication.failed", category: "account", level: "WARN",
                                        fields: ["provider": "fleet", "error_code": HubAppLog.errorCode(error)])
                self.fleetFailed(error)
            }
        }
        do {
            if let presentFleetSignIn {
                try presentFleetSignIn(attempt.flow, finished)
                return
            }
            let auth = try TeslaAuthWindowController(flow: attempt.flow, completion: finished)
            authWindow = auth
            updateWindowCloseAvailability()
            updateFooter()
            auth.showWindow(nil)
            auth.window?.makeKeyAndOrderFront(nil)
        } catch {
            endFleetSignIn()
            fleetFailed(error)
        }
    }

    func fleetRedeem(_ attempt: HubFleetSignInAttempt, code: String, secret: HubFleetSecret) {
        fleetClientSecret.stringValue = ""
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.redeem", fallback: "Signing in with Tesla…"),
                operation: .fleet)
        controller.redeemFleetSignIn(attempt, code: code, clientSecret: secret) { [weak self] result in
            secret.wipe()
            guard let self else { return }
            self.setBusy(false)
            if self.fleetSignInSecret === secret { self.endFleetSignIn() }
            switch result {
            case let .success(.vehiclesConfigured(count)) where count > 0:
                self.errorMessage = nil
                self.fleetNotice = nil
                self.fleetStep = .start
                self.refreshFleetCars()
            case .success(.vehiclesConfigured):
                self.errorMessage = nil
                self.fleetNotice = HubFleetRefusal.message(code: "discovery_no_vehicles")
                self.fleetStep = .vehicles
                self.render()
            case let .success(.discoveryFailed(_, message)):
                // Signed in: the next step is finding the car, not a new sign-in.
                self.errorMessage = nil
                self.fleetNotice = message
                self.fleetStep = .vehicles
                self.render()
            case let .failure(error):
                self.fleetFailed(error)
            }
        }
    }

    func fleetDiscover(afterStart: Bool = false) {
        fleetClientSecret.stringValue = ""
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.discover", fallback: "Finding your car…"), operation: .fleet)
        controller.discoverFleetVehicles { [weak self] result in
            guard let self else { return }
            self.setBusy(false)
            switch result {
            case let .success(count) where count > 0:
                self.errorMessage = nil
                self.fleetNotice = nil
                self.fleetStep = .start
                self.refreshFleetCars()
            case .success:
                self.showInlineError(HubFleetRefusal.message(code: "discovery_no_vehicles") ?? "")
            case let .failure(error):
                self.fleetFailed(error, retry: afterStart ? nil : { [weak self] in self?.fleetDiscover(afterStart: true) })
            }
        }
    }

    /// Shows the last page, then reads the Hub's status (local, nothing sent to Tesla) so the
    /// page names the car it found.
    func refreshFleetCars() {
        render()
        controller.refresh { [weak self] _ in
            DispatchQueue.main.async {
                guard let self, self.state.route == .fleet, self.fleetStep == .start, !self.busy else { return }
                self.render()
            }
        }
    }

    /// Section 10, step 6: the last page runs `setup-fleet activate`, only with the owner's
    /// consent on record.
    func fleetActivate(afterStart: Bool = false) {
        fleetClientSecret.stringValue = ""
        guard controller.fleetConsentInEffect else {
            fleetStep = fleetStepBehindConsent(.start)
            render()
            return
        }
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.activate", fallback: "Starting collection…"), operation: .fleet)
        controller.activateFleetCollection { [weak self] result in
            guard let self else { return }
            switch result {
            case .success:
                self.fleetNotice = nil
                self.setupFinished(.success(()))
            case let .failure(error):
                self.setBusy(false)
                self.fleetFailed(error, retry: afterStart ? nil : { [weak self] in self?.fleetActivate(afterStart: true) })
            }
        }
    }

    func fleetDetailsMissing() {
        fleetStep = .details
        showInlineError(HubL10n.text("hub.fleetSetup.detailsMissing",
            fallback: "Enter your Tesla developer application's details again to continue."))
    }

    /// Shows a refusal. When the outcome is unknown (the answer was lost), the state is read
    /// again and the page moves to the step it names.
    /// `retry` repeats a step that carries no secret once Hub is running again; a step that
    /// carried the client secret asks for it again instead.
    func fleetFailed(_ error: Error, readsState: Bool = true, retry: (() -> Void)? = nil) {
        let underlying = HubActionError.settingQuiescenceAside(error)
        if (underlying as? HubFleetRefusal)?.code == "service_not_running" {
            fleetStartService { [weak self] in
                guard let self else { return }
                if let retry { return retry() }
                self.errorMessage = nil
                self.fleetNotice = HubL10n.text("hub.fleetSetup.serviceStarted",
                    fallback: "Hub was not running, so Hub started it. Continue from this step.")
                self.render()
            }
            return
        }
        showInlineError(error.localizedDescription)
        if readsState, (underlying as? HubFleetRefusal)?.outcomeUnknown == true { refreshFleetSetupState() }
    }

    /// Hub's service is not running (a step refused with `service_not_running`, or the
    /// preparation found the installed service stopped): the route starts it through the app's
    /// start action and continues with `next`. A failed start is shown with the service's text.
    func fleetStartService(then next: @escaping () -> Void) {
        HubAppLog.shared.record("fleet_setup.service_start_requested", category: "account")
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.start", fallback: "Starting Hub…"), operation: .fleet)
        controller.startHub { [weak self] result in
            let deliver = {
                guard let self else { return }
                self.setBusy(false)
                switch result {
                case .success: next()
                case let .failure(error): self.showInlineError(error.localizedDescription)
                }
            }
            if Thread.isMainThread { deliver() } else { DispatchQueue.main.async(execute: deliver) }
        }
    }

    // MARK: Waiting states

    /// On every entry to the Fleet route and every return: first makes sure a Fleet Hub without
    /// the owner's consent on record cannot start collecting (`prepareFleetHub` sets the interval
    /// to 0 unless the record matches the figures in effect), then reads which Fleet state the
    /// Hub is in (`preflight`) and shows that step with its next action, the consent page first
    /// where consent is missing. So a set-up continues from where it stopped, also after a quit.
    func refreshFleetSetupState() {
        guard state.route == .fleet, !controller.previewMode, controller.hubConfiguredForFleet else {
            fillFleetDetails(from: controller.savedFleetApplication)
            return
        }
        fleetStateReading &+= 1
        let reading = fleetStateReading
        setBusy(true, message: HubL10n.text("hub.fleetSetup.busy.prepare", fallback: "Preparing Hub for the Fleet API…"),
                operation: .fleet)
        controller.prepareFleetHub { [weak self] prepared in
            guard let self, reading == self.fleetStateReading, self.state.route == .fleet else { return }
            self.setBusy(false)
            switch prepared {
            case let .failure(error):
                guard HubActionError.settingQuiescenceAside(error) is HubFleetPreparationLeftStopped else {
                    self.fleetFailed(error, readsState: false)
                    return
                }
                // R1: Hub was left stopped; nothing of the route is offered but trying again.
                self.errorMessage = nil
                self.fleetPreparationFailed = error.localizedDescription
                self.render()
                HubAccessibility.announce("Setup failed: \(error.localizedDescription)",
                                          from: self.onboardingContainer.map { $0 as Any } ?? self)
            case .success(.serviceStopped):
                self.fleetStartService { [weak self] in self?.readFleetSetupState(reading) }
            case .success(.ready):
                self.readFleetSetupState(reading)
            }
        }
    }

    func readFleetSetupState(_ reading: UInt64) {
        controller.readFleetSetupState { [weak self] result in
            guard let self, reading == self.fleetStateReading, self.state.route == .fleet,
                  !self.busy, self.authWindow == nil else { return }
            switch result {
            case let .success(setupState): self.applyFleetSetupState(setupState)
            case let .failure(error): self.showInlineError(error.localizedDescription)
            }
        }
    }

    func applyFleetSetupState(_ setupState: HubFleetSetupState) {
        let saved = controller.savedFleetApplication
        fillFleetDetails(from: saved)
        fleetStateUnknown = nil
        switch setupState {
        case .awaitingSignIn:
            fleetNotice = HubL10n.text("hub.fleetSetup.state.awaitingSignIn",
                fallback: "Hub is waiting for your Tesla sign-in. Sign in with Tesla to continue.")
            // An application saved but not yet registered continues at the public key and the
            // registration, not at the sign-in.
            if let saved {
                fleetStep = saved.registered ? fleetStepBehindConsent(.signIn) : .publicKey
            } else {
                fleetStep = .details
            }
        case .awaitingVehicles:
            fleetNotice = HubL10n.text("hub.fleetSetup.state.awaitingVehicles",
                fallback: "You are signed in, and Hub has not found your car yet. Find your car to continue.")
            fleetStep = fleetStepBehindConsent(.vehicles)
        case .awaitingActivation:
            fleetNotice = HubL10n.text("hub.fleetSetup.state.awaitingActivation",
                fallback: "You are signed in and your car is found. Hub polls nothing until you start collecting.")
            fleetStep = fleetStepBehindConsent(.start)
        case .collecting:
            fleetNotice = HubL10n.text("hub.fleetSetup.state.collecting",
                fallback: "Hub is collecting through the Fleet API. Sign in again only to change the Tesla account.")
            fleetStep = saved == nil ? .details : fleetStepBehindConsent(.signIn)
        case .idle:
            fleetNotice = nil
            if let saved { fleetStep = saved.registered ? fleetStepBehindConsent(.signIn) : .publicKey }
        case let .unknown(state, serviceText):
            // Shown as it is: no next step is chosen from a state this app does not know.
            fleetNotice = nil
            fleetStateUnknown = HubL10n.format("hub.fleetSetup.state.unknown",
                fallback: "Hub reports a set-up state this version of the app does not know (%1$@), so it offers no next step. Hub's answer: %2$@",
                arguments: [state, serviceText])
        case .notFleet:
            return
        }
        render()
    }

    #if DEBUG
    var fleetStepForTests: HubFleetStep { fleetStep }
    var fleetNoticeForTests: String? { fleetNotice }
    var fleetStateUnknownForTests: String? { fleetStateUnknown }
    var fleetPreparationFailedForTests: String? { fleetPreparationFailed }
    var fleetConsentAnswerForTests: HubFleetConsentReading? { fleetConsentAnswer }
    var errorMessageForTests: String? { errorMessage }
    var fleetSecretForTests: String { fleetClientSecret.stringValue }
    var fleetSignInPendingForTests: Bool { fleetSignInSecret != nil }
    var fleetPublicKeyForTests: HubFleetPublicKey? { fleetPublicKey }
    func enterFleetSecretForTests(_ secret: String) {
        fleetClientSecret.stringValue = secret
        controlTextDidChange(Notification(name: NSControl.textDidChangeNotification, object: fleetClientSecret))
    }
    func enterFleetDetailsForTests(clientID: String, region: HubFleetRegion, redirectURI: String, domain: String) {
        fleetClientID.stringValue = clientID
        fleetRedirectURI.stringValue = redirectURI
        fleetDomain.stringValue = domain
        if let index = Self.fleetRegions.firstIndex(of: region) { fleetRegion.selectItem(at: index) }
        updateFooter()
    }
    func tickFleetPrerequisitesForTests() {
        fleetChecklist.forEach { $0.state = .on }
        updateFooter()
    }
    func acceptFleetConsentForTests() { fleetConsent.state = .on; updateFooter() }
    func saveFleetPublicKeyForTests() { saveFleetPublicKeyPressed() }
    func backForTests() { backPressed() }
    #endif
}
