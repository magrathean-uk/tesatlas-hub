// SPDX-License-Identifier: AGPL-3.0-only

import AppKit

// The pages and steps that bring an existing history in.
extension OnboardingWindowController {
    func migrationBody() -> NSView {
        if busyOperation == .importing {
            return migrationProgressBody()
        }
        if importedAwaitingTakeover {
            return takeoverBody()
        }
        if isPreviewConnectedMigration {
            return connectedMigrationPreviewBody()
        }
        if migrationUseLocalHistory.state == .on {
            return localHistoryBody()
        }
        if let migrationSession {
            return connectedMigrationBody(migrationSession)
        }
        return migrationConnectionBody()
    }

    func migrationConnectionBody() -> NSView {
        migrationPort.widthAnchor.constraint(equalToConstant: 72).isActive = true
        let portLabel = NSTextField(labelWithString: HubL10n.text("hub.OnboardingWindowController.822.1978", fallback: "Port"))
        portLabel.font = HubTypography.label
        portLabel.textColor = HubPalette.mutedForeground
        let serverPort = NSStackView(views: [migrationServer, portLabel, migrationPort])
        serverPort.spacing = 10
        serverPort.alignment = .centerY
        serverPort.distribution = .fill
        migrationServer.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)

        var fields: [(String, NSView)] = [(HubL10n.text("hub.OnboardingWindowController.server_label", fallback: "Server"), serverPort),
                                         (HubL10n.text("hub.OnboardingWindowController.832.1980", fallback: "SSH user"), migrationUser),
                                         (HubL10n.text("hub.OnboardingWindowController.authentication_label", fallback: "Authentication"), migrationAuthentication)]
        migrationKeyViews = [migrationServer, migrationUser, migrationPort, migrationAuthentication]
        if migrationAuthentication.indexOfSelectedItem == 0 {
            let choose = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.836.1982", fallback: "Choose Key…"), target: self, action: #selector(chooseMigrationIdentity))
            choose.identifier = NSUserInterfaceItemIdentifier("onboarding.choose-ssh-key")
            choose.hubFont = HubTypography.action
            choose.setContentCompressionResistancePriority(.required, for: .horizontal)
            let keyRow = NSStackView(views: [migrationIdentityFile, choose])
            keyRow.alignment = .centerY
            keyRow.spacing = 8
            migrationIdentityFile.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
            fields.append((HubL10n.text("hub.OnboardingWindowController.441.1895", fallback: "SSH key"), keyRow))
            migrationKeyViews.append(contentsOf: [migrationIdentityFile, choose])
        } else {
            fields.append((HubL10n.text("hub.OnboardingWindowController.password_label", fallback: "Password"), migrationSSHPassword))
            migrationKeyViews.append(migrationSSHPassword)
        }
        var views: [NSView] = importedAwaitingTakeover
            ? [NSTextField(wrappingLabelWithString: HubL10n.text("hub.sourceTakeover.reconnect",
                fallback: "History is already imported. Reconnect to the source server to finish taking over the login; history will not be imported again.")), onboardingForm(fields)]
            : [sourceImportIntroduction(), migrationUseLocalHistory, onboardingForm(fields)]
        views.append(wrappingCheckbox(
            migrationUseSudo,
            title: HubL10n.text("hub.OnboardingWindowController.446.1897", fallback: "This user needs sudo to read the source database")
        ))
        migrationKeyViews.append(migrationUseSudo)
        if !importedAwaitingTakeover { migrationKeyViews.append(migrationUseLocalHistory) }

        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 7
        for view in views {
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        if let compatibility {
            let status = sourceStatusRow(compatibility)
            stack.addArrangedSubview(status)
            addSourceGuidance(compatibility, to: stack)
            status.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        if let migrationDiagnostic {
            let diagnostic = migrationDiagnosticView(migrationDiagnostic)
            diagnosticView = diagnostic
            stack.addArrangedSubview(diagnostic)
            diagnostic.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return withError(stack)
    }

    func sourceRecognitionTitle(_ report: HubSourceCheckResult) -> String { report.recognitionTitle }

    func addSourceGuidance(_ report: HubSourceCheckResult, to stack: NSStackView) {
        guard !report.compatible, report.recognitionKey != nil, report.message != report.recognitionTitle else { return }
        let guidance = NSTextField(wrappingLabelWithString: report.message)
        guidance.maximumNumberOfLines = 0
        stack.addArrangedSubview(guidance)
        guidance.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
    }

    func localHistoryBody() -> NSView {
        let choosePassword = HubActionButton(title: HubL10n.text("hub.ImportSheetController.110.1702", fallback: "Choose…"), target: self,
                                             action: #selector(chooseMigrationPassword))
        configureFlatButton(choosePassword)
        let passwordRow = NSStackView(views: [migrationPasswordFile, choosePassword])
        passwordRow.spacing = 8
        passwordRow.alignment = .centerY
        let note = NSTextField(wrappingLabelWithString:
            HubL10n.text("hub.OnboardingWindowController.888.1990", fallback: "History only. Hub will not inspect or import Tesla credentials. Collection remains off. The database schema can be checked; the source application version remains unknown."))
        note.maximumNumberOfLines = 0
        let introduction: [NSView] = historyOpensDirectly ? [] : [sourceImportIntroduction(), migrationUseLocalHistory]
        let sourceLabel = historyFirstRun
            ? HubL10n.text("hub.historySetup.sourceLabel", fallback: "PostgreSQL URL")
            : HubL10n.text("hub.OnboardingWindowController.891.1991", fallback: "Local PostgreSQL source")
        var content: [NSView] = introduction + [
            onboardingForm([(sourceLabel, migrationSource),
                            (HubL10n.text("hub.ImportSheetController.65.1695", fallback: "Car ID"), migrationCarID),
                            (HubL10n.text("hub.ImportSheetController.69.1697", fallback: "Password file"), passwordRow)]),
            note
        ]
        if historyFirstRun {
            let guide = HubActionButton(
                title: HubL10n.text("hub.historySetup.openGuide", fallback: "Open the setup guide"),
                target: self,
                action: #selector(openHistorySetupGuide)
            )
            guide.identifier = NSUserInterfaceItemIdentifier("onboarding.history-setup-guide")
            guide.setAccessibilityHelp("Open instructions for creating the read-only database role and connecting to its private-network address.")
            configureFlatButton(guide)
            content.append(guide)
        }
        migrationVersionAcknowledgement.setAccessibilityLabel(localHistoryAcknowledgement)
        content.append(wrappingCheckbox(migrationVersionAcknowledgement, title: localHistoryAcknowledgement))
        let stack = NSStackView(views: content)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        for view in stack.arrangedSubviews { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        if let compatibility {
            stack.addArrangedSubview(sourceStatusRow(compatibility))
            addSourceGuidance(compatibility, to: stack)
        }
        migrationKeyViews = (historyOpensDirectly ? [] : [migrationUseLocalHistory])
            + [migrationSource, migrationCarID, migrationPasswordFile, choosePassword, migrationVersionAcknowledgement]
        return withError(stack)
    }

    func connectedMigrationBody(_ session: SourceServerImportSession) -> NSView {
        migrationConnectButton = nil
        let host = migrationServer.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        var views: [NSView] = [sourceImportIntroduction(),
                               migrationSuccessCard(host: host, readyToImport: compatibility?.mayImport == true)]
        if let version = session.sourceVersion {
            views.append(featureRow(HubL10n.format("hub.OnboardingWindowController.915.1997", fallback: "Source application %1$@", arguments: [String(describing: version)]), "info.circle", color: HubPalette.mutedForeground))
        }
        let acknowledgement = HubL10n.text("hub.import.ackRelease", fallback: "I confirm that the source application is at release 4.5.0 or later and will not be updated during the import.")
        migrationVersionAcknowledgement.setAccessibilityLabel(acknowledgement)
        views.append(wrappingCheckbox(migrationVersionAcknowledgement, title: acknowledgement))
        migrationKeyViews = [migrationVersionAcknowledgement]

        if busyOperation == .checkingCompatibility {
            spinner.style = .spinning
            spinner.controlSize = .small
            spinner.startAnimation(nil)
            let checking = NSStackView(views: [spinner, NSTextField(labelWithString: HubL10n.text("hub.OnboardingWindowController.927.2001", fallback: "Checking…"))])
            checking.spacing = 8
            checking.alignment = .centerY
            views.append(checking)
        } else if compatibility?.mayImport == true {
            views.append(featureRow(HubL10n.text("hub.OnboardingWindowController.292.1862", fallback: "Ready to import."), "checkmark.circle", color: HubPalette.success))
        } else if let compatibility {
            let refusal = NSStackView(views: [sourceStatusRow(compatibility)])
            refusal.orientation = .vertical
            refusal.alignment = .leading
            refusal.spacing = 8
            for view in refusal.arrangedSubviews { view.widthAnchor.constraint(equalTo: refusal.widthAnchor).isActive = true }
            addSourceGuidance(compatibility, to: refusal)
            views.append(refusal)
        }
        if compatibility?.mayImport == true {
            views.append(sourceStopRow())
            views.append(sourceKeyField())
            migrationKeyViews.append(sourceEncryptionKey)
        }

        let change = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.935.2004", fallback: "Change Server"), target: self,
                                     action: #selector(changeMigrationServer))
        configureFlatButton(change)
        if compatibility?.mayImport == true {
            let checkAgain = HubActionButton(title: HubL10n.text("hub.sourceTakeover.checkAgain", fallback: "Check Again"),
                                             target: self, action: #selector(checkSourceStoppedPressed))
            checkAgain.identifier = NSUserInterfaceItemIdentifier("onboarding.source-check-again")
            configureFlatButton(checkAgain)
            let actions = NSStackView(views: [change, checkAgain])
            actions.spacing = 8
            views.append(actions)
            migrationKeyViews.append(contentsOf: [change, checkAgain])
        } else {
            views.append(change)
            migrationKeyViews.append(change)
        }

        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        for view in views.dropLast() {
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return withError(stack)
    }

    /// The stop gate: the source application must be stopped before the import, and Hub
    /// will take over its Tesla login afterwards.
    func sourceStopRow() -> NSView {
        let row: NSView
        if busyOperation == .checkingSourceStopped {
            spinner.style = .spinning
            spinner.controlSize = .small
            spinner.startAnimation(nil)
            let checking = NSStackView(views: [spinner, NSTextField(labelWithString: BusyOperation.checkingSourceStopped.message)])
            checking.spacing = 8
            checking.alignment = .centerY
            row = checking
        } else if let sourceStopCheckError {
            row = featureRow(sourceStopCheckError, "exclamationmark.triangle.fill", color: .systemOrange)
        } else if sourceRunState == .stopped {
            row = featureRow(HubL10n.text("hub.sourceTakeover.stopped", fallback: "The source application is stopped. Hub will take over its Tesla login after the import."),
                             "checkmark.circle", color: HubPalette.success)
        } else if sourceRunState == .running {
            row = featureRow(HubL10n.text("hub.sourceTakeover.running", fallback: "The source application is still running. Stop it and its dashboards, then choose Check Again."),
                             "exclamationmark.triangle.fill", color: .systemOrange)
        } else {
            row = featureRow(HubL10n.text("hub.sourceTakeover.stopFirst", fallback: "Stop the source application and its dashboards. Hub will take over its Tesla login."),
                             "pause.circle", color: HubPalette.mutedForeground)
        }
        row.identifier = NSUserInterfaceItemIdentifier("onboarding.source-stop-state")
        return row
    }

    func sourceKeyField() -> NSView {
        let field = verticalField(HubL10n.text("hub.sourceTakeover.keyLabel", fallback: "Encryption key"), sourceEncryptionKey)
        let note = NSTextField(wrappingLabelWithString: HubL10n.text(
            "hub.sourceTakeover.keyNote",
            fallback: "The source application's encryption key. Hub passes it once to the takeover and never stores it."))
        note.font = HubTypography.body
        note.textColor = HubPalette.mutedForeground
        note.maximumNumberOfLines = 0
        let stack = NSStackView(views: [field, note])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 4
        for view in stack.arrangedSubviews { view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true }
        return stack
    }

    /// After the import: the takeover is running, or it failed and the page offers Retry
    /// (with the key entered again) and Sign in with Tesla instead. History stays imported.
    func takeoverBody() -> NSView {
        migrationConnectButton = nil
        migrationKeyViews = []
        var views: [NSView] = []
        if let busyOperation, busyOperation == .takingOver || busyOperation == .checkingSourceStopped {
            spinner.style = .spinning
            spinner.controlSize = .small
            spinner.startAnimation(nil)
            let running = NSStackView(views: [spinner, NSTextField(labelWithString: busyOperation.message)])
            running.spacing = 8
            running.alignment = .centerY
            views.append(running)
            migrationKeyViews = []
        } else {
            if let sourceStopCheckError {
                views.append(NSTextField(wrappingLabelWithString: sourceStopCheckError))
            } else if sourceRunState == .running {
                views.append(NSTextField(wrappingLabelWithString: HubL10n.text("hub.sourceTakeover.retrySourceRunning",
                    fallback: "The source application is still running. Stop it before trying the take-over again.")))
            }
            let failure = takeoverFailure ?? HubSourceTakeoverRefusal(
                code: "takeover_failed", message: HubSourceTakeoverRefusal.message(code: "takeover_failed"))
            let title = controller.sourceTakeoverStatus == .absent
                ? HubL10n.text("hub.sourceTakeover.failedTitle", fallback: "History imported; Tesla login not taken over")
                : HubL10n.text("hub.sourceTakeover.pendingTitle", fallback: "History imported; confirm the Tesla login take-over")
            views.append(noticeView(symbol: "exclamationmark.triangle.fill", tone: .warning,
                                    title: title,
                                    message: failure.message,
                                    identifier: "onboarding.takeover-failure"))
            if migrationSession == nil {
                views.append(migrationConnectionBody())
            } else {
                views.append(sourceKeyField())
                let reconnect = HubActionButton(title: HubL10n.text("hub.sourceTakeover.reconnectButton", fallback: "Reconnect to Server"),
                    target: self, action: #selector(reconnectTakeover))
                reconnect.identifier = NSUserInterfaceItemIdentifier("onboarding.takeover-reconnect")
                configureFlatButton(reconnect)
                views.append(reconnect)
                migrationKeyViews.append(reconnect)
            }
            let signIn = HubActionButton(title: HubL10n.text("hub.sourceTakeover.signInInstead", fallback: "Sign in with Tesla Instead"),
                                         target: self, action: #selector(declineTakeover))
            signIn.identifier = NSUserInterfaceItemIdentifier("onboarding.takeover-sign-in")
            configureFlatButton(signIn)
            views.append(signIn)
            migrationKeyViews.append(signIn)
            if migrationSession != nil { migrationKeyViews.append(sourceEncryptionKey) }
        }
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        for view in views where !(view is NSButton) {
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return withError(stack)
    }

    func connectedMigrationPreviewBody() -> NSView {
        migrationConnectButton = nil
        migrationKeyViews = [migrationVersionAcknowledgement]
        let stack = NSStackView(views: [
            migrationSuccessCard(host: migrationServer.stringValue, readyToImport: true),
            wrappingCheckbox(
                migrationVersionAcknowledgement,
                title: HubL10n.text("hub.import.ackRelease", fallback: "I confirm that the source application is at release 4.5.0 or later and will not be updated during the import.")
            )
        ])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 16
        for view in stack.arrangedSubviews {
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        return stack
    }

    func migrationSuccessCard(host: String, readyToImport: Bool) -> NSView {
        let icon = NSImageView(image: symbolImage("checkmark.circle", description: nil))
        icon.setAccessibilityElement(false)
        icon.image = icon.image?.withSymbolConfiguration(
            NSImage.SymbolConfiguration(pointSize: 16, weight: .medium)
        )
        icon.contentTintColor = HubPalette.success
        icon.widthAnchor.constraint(equalToConstant: 16).isActive = true
        icon.heightAnchor.constraint(equalToConstant: 16).isActive = true
        let title = NSTextField(labelWithString: HubL10n.format("hub.OnboardingWindowController.983.2008", fallback: "Connected to %1$@", arguments: [String(describing: host)]))
        title.font = HubTypography.emphasis
        let detail = NSTextField(labelWithString: HubL10n.text("hub.OnboardingWindowController.985.2009", fallback: "Found a source database ready to import."))
        detail.font = HubTypography.body
        detail.textColor = HubPalette.mutedForeground
        let copy = NSStackView(views: readyToImport ? [title, detail] : [title])
        copy.orientation = .vertical
        copy.alignment = .leading
        copy.spacing = 2
        let row = NSStackView(views: [icon, copy])
        row.spacing = 11
        row.alignment = .centerY
        row.translatesAutoresizingMaskIntoConstraints = false
        let card = HubCardView()
        card.addSubview(row)
        NSLayoutConstraint.activate([
            card.heightAnchor.constraint(equalToConstant: 58),
            row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 14),
            row.trailingAnchor.constraint(lessThanOrEqualTo: card.trailingAnchor, constant: -14),
            row.centerYAnchor.constraint(equalTo: card.centerYAnchor)
        ])
        return card
    }

    func migrationProgressBody() -> NSView {
        migrationProgress.identifier = NSUserInterfaceItemIdentifier("onboarding.migration-progress")
        migrationProgress.style = .bar
        migrationProgress.isIndeterminate = false
        migrationProgress.controlSize = .regular

        let title = NSTextField(labelWithString: HubL10n.text("hub.OnboardingWindowController.304.1870", fallback: "Importing data…"))
        title.font = HubTypography.heading
        title.textColor = HubPalette.foreground
        let subtitle = migrationProgressCaption
        subtitle.stringValue = migrationProgressCaptionText
        subtitle.font = HubTypography.body
        subtitle.textColor = HubPalette.mutedForeground

        let stack = NSStackView(views: [title, subtitle, migrationProgress])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 0
        stack.setCustomSpacing(4, after: title)
        stack.setCustomSpacing(14, after: subtitle)
        return stack
    }

    func startMigrationProgress() {
        migrationProgressPhase = nil
        migrationProgressCaption.stringValue = migrationProgressCaptionText
        migrationProgress.minValue = 0
        migrationProgress.maxValue = 1
        migrationProgress.doubleValue = 0
    }

    func updateMigrationProgress(_ progress: HubMigrationProgress) {
        guard focusedOperation == .importing else { return }
        if let phase = progress.phase {
            migrationProgressPhase = phase
        }
        migrationProgressCaption.stringValue = migrationProgressCaptionText
        let total = max(1, Double(progress.totalRows))
        let completed = min(Double(progress.completedRows), total)
        let previousTotal = migrationProgress.maxValue
        let previousCompleted = migrationProgress.doubleValue
        migrationProgress.maxValue = total
        migrationProgress.doubleValue = previousTotal == total
            ? min(max(previousCompleted, completed), total)
            : completed
        migrationProgress.setAccessibilityLabel("Import progress")
        migrationProgress.setAccessibilityValue("\(Int(completed)) of \(Int(total)) rows")
    }

    func resetMigrationProgress() {
        migrationProgressPhase = nil
        migrationProgressCaption.stringValue = migrationProgressCaptionText
        migrationProgress.stopAnimation(nil)
        migrationProgress.minValue = 0
        migrationProgress.maxValue = 1
        migrationProgress.doubleValue = 0
    }

    func migrationDiagnosticView(_ diagnostic: SourceSSHDiagnostic) -> NSView {
        let title = NSTextField(wrappingLabelWithString: diagnostic.title)
        title.font = HubTypography.emphasis
        title.textColor = HubPalette.foreground

        let summary = NSTextField(wrappingLabelWithString: diagnostic.summary)
        summary.font = HubTypography.body
        summary.maximumNumberOfLines = 0

        let stack = NSStackView(views: [title, summary])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 6
        for suggestion in diagnostic.suggestions {
            let label = NSTextField(wrappingLabelWithString: HubL10n.format("hub.OnboardingWindowController.1070.2015", fallback: "• %1$@", arguments: [String(describing: suggestion)]))
            label.font = HubTypography.body
            label.textColor = .secondaryLabelColor
            label.maximumNumberOfLines = 0
            stack.addArrangedSubview(label)
        }

        var buttons: [NSButton] = []
        for action in diagnostic.recoveryActions {
            let button: NSButton
            switch action {
            case .chooseKey:
                button = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.1082.2016", fallback: "Choose Another Key…"), target: self,
                                  action: #selector(chooseMigrationIdentity))
            case .usePassword:
                button = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.1085.2017", fallback: "Use Password"), target: self,
                                  action: #selector(useMigrationPassword))
            case .useKey:
                button = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.1088.2018", fallback: "Use SSH Key"), target: self,
                                  action: #selector(useMigrationKey))
            case .openLogs:
                button = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.1091.2019", fallback: "Open Logs"), target: self, action: #selector(openLogs))
            }
            configureFlatButton(button)
            buttons.append(button)
        }
        let copy = HubActionButton(title: HubL10n.text("hub.OnboardingWindowController.1096.2020", fallback: "Copy Details"), target: self,
                            action: #selector(copyMigrationDiagnostic))
        configureFlatButton(copy)
        buttons.append(copy)
        for index in stride(from: 0, to: buttons.count, by: 2) {
            let buttonRow = NSStackView(views: Array(buttons[index..<min(index + 2, buttons.count)]))
            buttonRow.spacing = 12
            buttonRow.alignment = .centerY
            stack.addArrangedSubview(buttonRow)
        }
        for view in stack.arrangedSubviews {
            view.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
        }
        let card = HubCardView()
        card.identifier = NSUserInterfaceItemIdentifier("onboarding.connection-error")
        stack.translatesAutoresizingMaskIntoConstraints = false
        card.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 12),
            stack.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -12),
            stack.topAnchor.constraint(equalTo: card.topAnchor, constant: 12),
            stack.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -12)
        ])
        return card
    }

    @objc func localHistorySelectionChanged() {
        if migrationUseLocalHistory.state == .off, !discardUnusedHistoryProfile() {
            migrationUseLocalHistory.state = .on
            return
        }
        errorMessage = nil
        closeMigrationSession()
        compatibility = nil
        connectedMigrationIdentity = nil
        migrationVersionAcknowledgement.state = .off
        render()
    }

    func checkLocalHistory() {
        guard localHistoryInputsValid else { return }
        // The refusal of an earlier check says nothing about this one.
        errorMessage = nil
        setBusy(true, operation: .checkingCompatibility)
        controller.checkSourceCompatibility(source: migrationSource.stringValue,
            carID: migrationCarID.stringValue, passwordFile: migrationPasswordFile.stringValue,
            acceptSchemaEvidence: true, historyOnly: true, prepareHistoryProfile: historyFirstRun) { [weak self] result in
            guard let self else { return }
            self.setBusy(false)
            switch result {
            case let .success(report):
                self.compatibility = report
            case let .failure(error):
                self.showInlineError(error.localizedDescription)
            }
            self.render()
        }
    }

    func importLocalHistory() {
        guard localHistoryInputsValid, compatibility?.mayImport == true else { return }
        startMigrationProgress()
        setBusy(true, operation: .importing)
        controller.importSourceHistoryOnlyOnline(source: migrationSource.stringValue,
            carID: migrationCarID.stringValue, passwordFile: migrationPasswordFile.stringValue,
            acceptSchemaEvidence: true,
            progress: { [weak self] update in self?.updateMigrationProgress(update) }) {
                [weak self] result in self?.setupFinished(result)
            }
    }

    @objc func checkMigrationCompatibility() {
        let host = migrationServer.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        let user = migrationUser.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let port = Int(migrationPort.stringValue), (1...65535).contains(port),
              !host.isEmpty, !user.isEmpty else {
            // Nothing has left the window: the typed password stays, and focus goes to the
            // first field that needs correcting.
            HubAppLog.shared.record("compatibility.rejected", category: "history_import",
                                    level: "WARN", fields: ["reason": "missing_server_input"])
            showInlineError(HubL10n.text("hub.OnboardingWindowController.1631.2105", fallback: "Enter the source application server, SSH user, and port."),
                            focus: firstInvalidMigrationConnectionField)
            return
        }
        let passwordAuthentication = migrationAuthentication.indexOfSelectedItem != 0
        guard !passwordAuthentication || !migrationSSHPassword.stringValue.isEmpty else {
            showInlineError(HubL10n.text("hub.sourceTakeover.sshPasswordRequired",
                fallback: "Enter the SSH password again to connect to the source server."),
                            focus: migrationSSHPassword)
            return
        }
        let authentication: SourceSSHAuthentication
        if passwordAuthentication { authentication = .password(migrationSSHPassword.stringValue) }
        else {
            let path = migrationIdentityFile.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
            authentication = .key(identityFile: path.isEmpty ? nil : URL(fileURLWithPath: path))
        }
        migrationSSHPassword.stringValue = ""
        HubAppLog.shared.record("compatibility.started", category: "history_import")
        setBusy(true, operation: .connecting)
        let requestedMigrationIdentity = currentMigrationIdentity
        compatibility = nil
        migrationDiagnostic = nil
        errorMessage = nil
        migrationVersionAcknowledgement.state = .off
        closeMigrationSession()
        connectedMigrationIdentity = nil
        migrationPreparation = controller.connectMigrationServer(
            host: host,
            user: user,
            port: port,
            authentication: authentication,
            usePasswordlessSudo: migrationUseSudo.state == .on) { [weak self, controller] result in
            guard let self else {
                // No window is left to use the connection: the controller closes it.
                if case let .success(session) = result { controller.closeMigrationSession(session) }
                return
            }
            self.migrationPreparation = nil
            switch result {
            case let .success(session):
                self.migrationDiagnostic = nil
                self.migrationSSHPassword.stringValue = ""
                self.migrationSession = session
                self.connectedMigrationIdentity = requestedMigrationIdentity
                self.migrationSource.stringValue = session.source
                self.migrationCarID.stringValue = session.carID
                self.migrationPasswordFile.stringValue = session.passwordFile.path
                if self.importedAwaitingTakeover {
                    self.setBusy(false)
                    self.runSourceStopCheck(session)
                } else { self.checkConnectedMigrationSession(session) }
            case let .failure(error):
                HubAppLog.shared.record("connection.failed", category: "history_import",
                                        level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(error)])
                self.setBusy(false)
                if case HubActionError.lifecycleRefused = error {
                    // Not a connection problem: the Hub was busy and nothing was started.
                    self.showInlineError(error.localizedDescription)
                    return
                }
                self.compatibility = nil
                self.errorMessage = nil
                self.migrationDiagnostic = SourceServerImporter.connectionDiagnostic(
                    for: error,
                    authentication: passwordAuthentication ? .password("") : .key(identityFile: nil)
                )
                self.render()
            }
        }
    }

    func checkConnectedMigrationSession(_ session: SourceServerImportSession) {
        guard session === migrationSession else { return }
        let versionAccepted = migrationVersionAcknowledgement.state == .on
        guard versionAccepted else {
            setBusy(false)
            compatibility = HubSourceCheckResult(
                compatible: false,
                message: HubL10n.text("hub.OnboardingWindowController.1691.2113", fallback: "A schema check cannot establish the source application release. Confirm that the running server is at release 4.5.0 or later, then continue."),
                reasonCode: "v4_5_version_unconfirmed",
                requiredVersion: HubSourceCheckResult.requiredSourceRelease
            )
            render()
            return
        }
        controller.checkSourceCompatibility(
            source: session.source,
            carID: session.carID,
            passwordFile: session.passwordFile.path,
            acceptSchemaEvidence: versionAccepted
        ) { [weak self] check in
            guard let self else { return }
            self.setBusy(false)
            switch check {
            case let .success(report):
                HubAppLog.shared.record("compatibility.completed",
                                        category: "history_import",
                                        fields: [
                                            "compatible": report.compatible ? "true" : "false",
                                            "reason": report.reasonCode
                                        ])
                self.compatibility = report
                self.errorMessage = nil
                if report.mayImport {
                    self.render()
                    self.runSourceStopCheck(session)
                    return
                }
            case let .failure(error):
                HubAppLog.shared.record("compatibility.failed", category: "history_import",
                                        level: "ERROR",
                                        fields: ["error_code": HubAppLog.errorCode(error)])
                self.closeMigrationSession()
                self.connectedMigrationIdentity = nil
                self.compatibility = HubSourceCheckResult(compatible: false,
                                                               message: error.localizedDescription,
                                                               reasonCode: "unavailable",
                                                               requiredVersion: HubSourceCheckResult.requiredSourceRelease)
            }
            self.render()
        }
    }

    func importMigration() {
        let versionAccepted = migrationVersionAcknowledgement.state == .on
        guard let session = migrationSession,
              migrationInputsComplete,
              versionAccepted,
              compatibility?.mayImport == true else {
            HubAppLog.shared.record("import.rejected", category: "history_import",
                                    level: "WARN", fields: ["reason": "connection_not_ready"])
            showInlineError(HubL10n.text("hub.OnboardingWindowController.1740.2131", fallback: "Connect to the source application server before importing."))
            return
        }
        guard connectedMigrationIdentity == currentMigrationIdentity else {
            HubAppLog.shared.record("import.rejected", category: "history_import",
                                    level: "WARN", fields: ["reason": "settings_changed"])
            closeMigrationSession()
            connectedMigrationIdentity = nil
            compatibility = nil
            showInlineError(HubL10n.text("hub.OnboardingWindowController.1750.2137", fallback: "Server settings changed. Connect to the source application server again before importing."))
            return
        }
        guard !sourceEncryptionKey.stringValue.isEmpty else {
            showInlineError(HubL10n.text("hub.sourceTakeover.keyRequired", fallback: "Enter the source application's encryption key."))
            return
        }
        // The stop gate runs again right before the import: the import starts only once the
        // source application is seen stopped.
        runSourceStopCheck(session) { [weak self] stopped in
            guard let self, stopped, session === self.migrationSession else { return }
            self.startImport(session, versionAccepted: versionAccepted)
        }
    }

    func startImport(_ session: SourceServerImportSession, versionAccepted: Bool) {
        startMigrationProgress()
        setBusy(true, operation: .importing)
        controller.importSourceOnline(source: session.source,
                                         carID: session.carID,
                                         passwordFile: session.passwordFile.path,
                                         acceptSchemaEvidence: versionAccepted,
                                         awaitingTakeover: true,
                                         progress: { [weak self] update in
                                             self?.updateMigrationProgress(update)
                                         }) { [weak self, controller] result in
            guard let self, self.migrationSession === session else {
                // No window is left to run the takeover: the controller closes the session.
                controller.closeMigrationSession(session)
                return
            }
            switch result {
            case .success:
                // The session stays open for the takeover and its Retry.
                self.resetMigrationProgress()
                self.importedAwaitingTakeover = true
                self.runTakeover(session)
            case .failure:
                controller.closeMigrationSession(session)
                self.migrationSession = nil
                self.connectedMigrationIdentity = nil
                self.sourceEncryptionKey.stringValue = ""
                self.setupFinished(result)
            }
        }
    }

    /// Runs the stop check of the connected session and shows its answer; `completion`
    /// hears true only when the source application was seen stopped.
    func runSourceStopCheck(_ session: SourceServerImportSession,
                                    completion: @escaping (Bool) -> Void = { _ in }) {
        let host = migrationServer.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        let user = migrationUser.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        let port = Int(migrationPort.stringValue) ?? 0
        sourceRunState = nil
        sourceStopCheckError = nil
        errorMessage = nil
        setBusy(true, operation: .checkingSourceStopped)
        render()
        controller.checkSourceStopped(session: session, host: host, user: user, port: port,
                                      usePasswordlessSudo: migrationUseSudo.state == .on) { [weak self] result in
            guard let self else { return }
            guard session === self.migrationSession else { completion(false); return }
            self.setBusy(false)
            switch result {
            case let .success(state):
                self.sourceRunState = state
            case let .failure(error):
                if case HubActionError.lifecycleRefused = error {
                    self.showInlineError(error.localizedDescription)
                    completion(false)
                    return
                }
                self.closeMigrationSession()
                self.connectedMigrationIdentity = nil
                self.sourceStopCheckError = HubActionError.settingQuiescenceAside(error).localizedDescription
                self.errorMessage = self.sourceStopCheckError
            }
            self.render()
            completion(self.sourceRunState == .stopped)
        }
    }

    @objc func checkSourceStoppedPressed() {
        guard !interactionBlocked, let session = migrationSession else { return }
        runSourceStopCheck(session)
    }

    /// Recheck immediately before every send, including after the history import.
    func runTakeover(_ session: SourceServerImportSession) {
        runSourceStopCheck(session) { [weak self] stopped in
            guard let self else { return }
            guard stopped, session === self.migrationSession else {
                self.sourceEncryptionKey.stringValue = ""
                self.render()
                return
            }
            self.sendTakeover(session)
        }
    }

    func sendTakeover(_ session: SourceServerImportSession) {
        // Read only for the synchronous serialisation. Framework strings cannot be wiped.
        defer { sourceEncryptionKey.stringValue = "" }
        takeoverFailure = nil
        errorMessage = nil
        setBusy(true, operation: .takingOver)
        controller.takeOverSourceToken(session: session, encryptionKey: sourceEncryptionKey.stringValue) { [weak self, controller] result in
            guard let self, self.migrationSession === session else {
                controller.closeMigrationSession(session)
                return
            }
            self.sourceEncryptionKey.stringValue = ""
            switch result {
            case .success:
                self.importedAwaitingTakeover = false
                self.closeMigrationSession()
                self.connectedMigrationIdentity = nil
                self.setupFinished(.success(()))
            case let .failure(error):
                self.setBusy(false)
                let shown = HubActionError.settingQuiescenceAside(error)
                self.takeoverFailure = shown as? HubSourceTakeoverRefusal
                    ?? HubSourceTakeoverRefusal(code: "takeover_failed", message: shown.localizedDescription)
                self.render()
            }
        }
        render()
    }

    @objc func reconnectTakeover() {
        guard importedAwaitingTakeover, !interactionBlocked else { return }
        closeMigrationSession()
        connectedMigrationIdentity = nil
        render()
    }

    func retryTakeover() {
        guard importedAwaitingTakeover else { return }
        if let session = migrationSession {
            guard !sourceEncryptionKey.stringValue.isEmpty else { return }
            runTakeover(session)
        } else { checkMigrationCompatibility() }
    }

    /// Reconcile before declining: a lost reply must never offer a second login over a
    /// committed takeover. Persist only the missing step; the imported history stays put.
    @objc func declineTakeover() {
        guard importedAwaitingTakeover, !interactionBlocked else { return }
        sourceEncryptionKey.stringValue = ""
        setBusy(true, operation: .takingOver)
        controller.reconcileSourceTakeover { [weak self] result in
            guard let self else { return }
            self.setBusy(false)
            guard case .success = result else {
                if case let .failure(error) = result { self.showInlineError(error.localizedDescription) }
                return
            }
            do {
                if self.controller.sourceTakeoverStatus.hasLogin {
                    try self.controller.advanceTakeoverPhase(to: .awaitingVerification)
                    self.importedAwaitingTakeover = false
                    self.closeMigrationSession()
                    self.setupFinished(.success(()))
                } else if self.controller.sourceTakeoverStatus == .absent {
                    try self.controller.advanceTakeoverPhase(to: .awaitingSignIn)
                    self.importedAwaitingTakeover = false
                    self.takeoverFailure = nil
                    self.takeoverDeclined = true
                    self.closeMigrationSession()
                    self.connectedMigrationIdentity = nil
                    self.state.route = .legacy
                    self.render()
                    self.refreshCollectionWindowState()
                } else {
                    self.showInlineError(HubSourceTakeoverRefusal.message(code: "slot_occupied"))
                }
            } catch { self.showInlineError(error.localizedDescription) }
        }
    }
}
