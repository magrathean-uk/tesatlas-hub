// SPDX-License-Identifier: AGPL-3.0-only

import AppKit

/// What the schedule controls can claim about the running Hub. The app reads the saved
/// configuration only; it is never told which schedule the service is using now.
enum HubBackupScheduleState: Equatable {
    /// Read from the configuration; whether the running Hub uses it is not reported.
    case savedEffectUnknown
    /// Saved in this window; the running Hub keeps its earlier schedule until it restarts.
    case awaitingRestart

    var text: String {
        switch self {
        case .savedEffectUnknown:
            return HubL10n.text("hub.backup.state.unknown", fallback: "These are the saved settings. Whether the running Hub already uses them is not reported.")
        case .awaitingRestart:
            return HubL10n.text("hub.backup.state.awaitingRestart", fallback: "Saved. The running Hub keeps its earlier schedule until it restarts.")
        }
    }
}

/// Backups in Service details (M06-T04): the last good generation and the next run as
/// the service reports them (`backup-status`), Back up now with its progress, and the
/// schedule settings bound to the `[backup]` configuration. A typed recovery password
/// is saved through the Hub service; it is never kept in preferences or logged.
/// While refused credentials block backups the service's message is shown; the app
/// offers no purge action. English only.
final class BackupSettingsView: NSView {
    typealias FolderChooser = (NSOpenPanel, NSWindow?, @escaping (URL?) -> Void) -> Void
    typealias Scheduler = (TimeInterval, @escaping @MainActor @Sendable () -> Void) -> Void
    typealias PasswordPresenter = (NSAlert, NSWindow?, @escaping (NSApplication.ModalResponse) -> Void) -> Void

    private let backend: HubMaintenanceBackend
    private let mutationAllowed: () -> Bool
    private let chooseFolder: FolderChooser
    private let presentPassword: PasswordPresenter
    private let pasteboard: NSPasteboard
    private let schedule: Scheduler
    private let pollInterval: TimeInterval
    private let date: (Date) -> String

    let rowsStack = NSStackView()
    let blockedLabel = NSTextField(wrappingLabelWithString: "")
    let progressIndicator = NSProgressIndicator()
    let progressLabel = NSTextField(wrappingLabelWithString: "")
    let backUpNowButton = HubActionButton(title: HubL10n.text("hub.backup.backUpNow", fallback: "Back up now"), target: nil, action: nil)
    let enabledCheckbox = NSButton(checkboxWithTitle: HubL10n.text("hub.backup.onSchedule", fallback: "Back up on a schedule"), target: nil, action: nil)
    let intervalPopup = NSPopUpButton()
    let keepField = NSTextField(string: "")
    let keepStepper = NSStepper()
    let destinationLabel = NSTextField(labelWithString: "")
    let chooseFolderButton = HubActionButton(title: HubL10n.text("hub.ImportSheetController.110.1702", fallback: "Choose…"), target: nil, action: nil)
    let passwordField = NSSecureTextField(string: "")
    let generatePasswordButton = HubActionButton(title: HubL10n.text("hub.backup.generatePassword", fallback: "Generate…"), target: nil, action: nil)
    let saveButton = HubActionButton(title: HubL10n.text("hub.backup.saveSchedule", fallback: "Save schedule"), target: nil, action: nil)
    let noteLabel = NSTextField(wrappingLabelWithString: "")
    /// Saved versus effective schedule; unlike `noteLabel` it survives edits and refreshes.
    let scheduleStateLabel = NSTextField(wrappingLabelWithString: "")
    /// The three space needs of a backup and the scratch budget (M06-T21).
    let spaceLabel = NSTextField(wrappingLabelWithString: "")
    /// Where Keep has no effect.
    let keepNoteLabel = NSTextField(wrappingLabelWithString: "")

    private(set) var runState: HubBackupRunState = .idle
    private(set) var status: HubBackupStatus?
    private(set) var settings = HubBackupSchedule()
    private var mutationsEnabled = true
    private var pollGeneration = 0
    private var settingsRequest = 0
    private var settingsWorkPending = false
    private var savePending = false
    private var hasUnsavedEdits = false
    /// A generated password while its sheet is open, and never longer.
    private var generatedPassword: String?
    private(set) var scheduleState: HubBackupScheduleState = .savedEffectUnknown {
        didSet { scheduleStateLabel.stringValue = scheduleState.text }
    }

    /// Edits the owner has made and not saved; a refresh must not overwrite them.
    var hasPendingEdits: Bool { hasUnsavedEdits || !passwordField.stringValue.isEmpty }

    init(backend: HubMaintenanceBackend,
         mutationAllowed: @escaping () -> Bool = { true },
         pollInterval: TimeInterval = 5,
         chooseFolder: @escaping FolderChooser = { panel, window, completion in
             guard let window else { completion(nil); return }
             panel.beginSheetModal(for: window) { response in
                 completion(response == .OK ? panel.url : nil)
             }
         },
         presentPassword: @escaping PasswordPresenter = { alert, window, completion in
             guard let window else { completion(.cancel); return }
             alert.beginSheetModal(for: window, completionHandler: completion)
         },
         pasteboard: NSPasteboard = .general,
         schedule: @escaping Scheduler = { delay, work in
             DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
         },
         date: @escaping (Date) -> String = HubCollectionStatus.defaultDateText) {
        self.backend = backend
        self.mutationAllowed = mutationAllowed
        self.pollInterval = pollInterval
        self.chooseFolder = chooseFolder
        self.presentPassword = presentPassword
        self.pasteboard = pasteboard
        self.schedule = schedule
        self.date = date
        super.init(frame: .zero)
        identifier = NSUserInterfaceItemIdentifier("hub.backup")
        translatesAutoresizingMaskIntoConstraints = false
        build()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    // MARK: Loading

    /// Hub started again, so a saved schedule no longer waits for a restart.
    func serviceDidStart() {
        scheduleState = .savedEffectUnknown
    }

    /// Reads the configuration and asks the service for its backup state.
    func reload() {
        // A save under way shows its own result; reading the settings now would discard it,
        // a failure included, and unlock the controls before the save has ended.
        guard !savePending else { refreshStatus(); return }
        let request = beginSettingsWork()
        backend.loadBackupSchedule { [weak self] result in
            guard let self, self.finishSettingsWork(request) else { return }
            switch result {
            case let .success(loaded):
                guard !self.hasPendingEdits else { return }
                self.show(settings: loaded)
                self.noteLabel.stringValue = loaded.passwordNotice ?? ""
                self.noteLabel.textColor = loaded.passwordNotice == nil ? HubPalette.mutedForeground : HubPalette.danger
            case let .failure(error):
                self.noteLabel.stringValue = error.localizedDescription
                self.noteLabel.textColor = HubPalette.danger
            }
        }
        refreshStatus()
    }

    func refreshStatus(completion: (() -> Void)? = nil) {
        backend.readBackupStatus { [weak self] result in
            guard let self else { return }
            switch result {
            case let .success(status):
                self.show(status: status)
                // A scheduled run, or one this window no longer waits for, is shown as running.
                if status.running, !self.runState.isBusy {
                    var watch = HubBackupRunWatch()
                    watch.observe(status)
                    self.setRunState(.stillRunning)
                    self.pollUntilFinished(watch)
                }
            case let .failure(error):
                self.status = nil
                self.showRows([(HubL10n.text("hub.backup.title", fallback: "Backups"), HubServiceRefusal.parse(error.localizedDescription)?.message
                                    ?? error.localizedDescription)])
                self.blockedLabel.isHidden = true
            }
            completion?()
        }
    }

    // MARK: Back up now

    @objc func backUpNowPressed() {
        guard mutationsEnabled, mutationAllowed(), !runState.isBusy else { HubUIPresentation.playRefusalSound(); return }
        let started = Date()
        setRunState(.running)
        backend.backUpNow { [weak self] outcome in
            guard let self else { return }
            if outcome == .stillRunning {
                self.setRunState(.stillRunning)
                self.pollUntilFinished(HubBackupRunWatch(requestedAt: started))
            } else {
                self.setRunState(outcome)
                self.refreshStatus()
            }
        }
    }

    /// Asks `backup-status` until the service's run has ended, then shows how it ended:
    /// finished only with that run's own recorded success.
    /// Consecutive failed polls tolerated for a restarting service before the outcome is called unconfirmed.
    static let pollFailureLimit = 3

    private func pollUntilFinished(_ watch: HubBackupRunWatch, failures: Int = 0) {
        pollGeneration += 1
        let generation = pollGeneration
        schedule(pollInterval) { [weak self] in
            guard let self, generation == self.pollGeneration else { return }
            self.backend.readBackupStatus { [weak self] result in
                guard let self, generation == self.pollGeneration else { return }
                switch result {
                case let .success(status) where status.running:
                    var watch = watch
                    watch.observe(status)
                    self.show(status: status)
                    self.pollUntilFinished(watch)
                case let .success(status):
                    self.show(status: status)
                    self.setRunState(watch.endState(of: status))
                case .failure:
                    // The service may be restarting: ask again, but a stopped Hub never answers, so
                    // repeated failures end the watch with the outcome unconfirmed.
                    guard failures + 1 < Self.pollFailureLimit else {
                        self.setRunState(.unconfirmed)
                        return
                    }
                    self.pollUntilFinished(watch, failures: failures + 1)
                }
            }
        }
    }

    private func setRunState(_ state: HubBackupRunState) {
        runState = state
        progressLabel.stringValue = state.text ?? ""
        progressLabel.isHidden = state.text == nil
        if state.isBusy {
            progressIndicator.isHidden = false
            progressIndicator.startAnimation(nil)
        } else {
            progressIndicator.stopAnimation(nil)
            progressIndicator.isHidden = true
        }
        progressLabel.textColor = {
            switch state {
            case .failed, .blocked, .unconfirmed: return HubPalette.danger
            default: return HubPalette.mutedForeground
            }
        }()
        progressLabel.setAccessibilityLabel(state.text)
        updateButtons()
    }

    // MARK: Schedule

    @objc func chooseFolderPressed() {
        guard mutationsEnabled, !settingsWorkPending, mutationAllowed() else { HubUIPresentation.playRefusalSound(); return }
        let request = settingsRequest
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false
        panel.prompt = HubL10n.text("hub.backup.panelPrompt", fallback: "Choose")
        panel.message = HubL10n.text("hub.backup.panelMessage", fallback: "Choose a folder for encrypted Hub backups, outside the Hub data folder.")
        chooseFolder(panel, window) { [weak self] url in
            guard let self, self.settingsRequest == request, let url else { return }
            self.settings.destination = url.path
            self.hasUnsavedEdits = true
            self.destinationLabel.stringValue = (url.path as NSString).abbreviatingWithTildeInPath
            self.noteLabel.stringValue = ""
        }
    }

    @objc func controlsChanged() {
        hasUnsavedEdits = true
        keepField.integerValue = keepStepper.integerValue
        noteLabel.stringValue = ""
    }

    @objc func keepFieldChanged() {
        hasUnsavedEdits = true
        keepStepper.integerValue = keepField.integerValue
        noteLabel.stringValue = ""
    }

    /// The settings as the controls show them (the password is not part of them).
    func editedSettings() -> HubBackupSchedule {
        var edited = settings
        edited.enabled = enabledCheckbox.state == .on
        edited.intervalHours = intervalPopup.selectedItem?.tag ?? settings.intervalHours
        edited.keep = keepField.integerValue
        return edited
    }

    @objc func savePressed() {
        guard mutationsEnabled, !settingsWorkPending, mutationAllowed() else { HubUIPresentation.playRefusalSound(); return }
        let edited = editedSettings()
        let password = passwordField.stringValue.isEmpty ? nil : passwordField.stringValue
        if let problem = edited.problem(dataDirectory: backend.dataDirectory, newPassword: password) {
            noteLabel.stringValue = problem
            noteLabel.textColor = HubPalette.danger
            return
        }
        let passwordChanged = password != nil && settings.hasPassword
        let request = beginSettingsWork()
        savePending = true
        passwordField.stringValue = ""
        backend.saveBackupSchedule(edited, password: password) { [weak self] result in
            guard let self else { return }
            self.savePending = false
            guard self.finishSettingsWork(request) else { return }
            switch result {
            case let .success(saved):
                self.hasUnsavedEdits = false
                self.scheduleState = .awaitingRestart
                self.show(settings: saved)
                let confirmation = passwordChanged
                    ? HubL10n.text("hub.backup.changedPasswordNote", fallback: "Saved. The schedule applies when the Hub restarts. Use the previous password for older backups.")
                    : HubL10n.text("hub.backup.savedNote", fallback: "Saved. The schedule applies when the Hub restarts.")
                self.noteLabel.stringValue = saved.passwordNotice ?? confirmation
                self.noteLabel.textColor = saved.passwordNotice == nil ? HubPalette.mutedForeground : HubPalette.danger
            case let .failure(error):
                self.noteLabel.stringValue = error.localizedDescription
                self.noteLabel.textColor = HubPalette.danger
            }
        }
    }

    // MARK: Recovery password

    /// Asks the Hub program for a new password and shows it once. It goes into the password
    /// field only when the owner takes it, and is saved only with the schedule.
    @objc func generatePasswordPressed() {
        guard mutationsEnabled, !settingsWorkPending, mutationAllowed() else { HubUIPresentation.playRefusalSound(); return }
        let request = beginSettingsWork()
        backend.generateBackupPassword { [weak self] result in
            guard let self, self.finishSettingsWork(request) else { return }
            switch result {
            case let .success(password):
                self.offer(password)
            case let .failure(error):
                self.noteLabel.stringValue = error.localizedDescription
                self.noteLabel.textColor = HubPalette.danger
            }
        }
    }

    private func offer(_ password: String) {
        generatedPassword = password
        presentPassword(passwordSheet(password), window) { [weak self] response in
            guard let self else { return }
            self.generatedPassword = nil
            guard response == .alertFirstButtonReturn else { return }
            self.passwordField.stringValue = password
            self.noteLabel.stringValue = ""
        }
    }

    private func passwordSheet(_ password: String) -> NSAlert {
        let alert = NSAlert()
        alert.messageText = HubL10n.text("hub.backup.passwordLabel", fallback: "Recovery password")
        alert.informativeText = HubL10n.text("hub.backup.generatedPassword", fallback: "Keep this password outside this Mac. Without it no backup opens.")
        alert.addButton(withTitle: HubL10n.text("hub.backup.usePassword", fallback: "Use Password"))
        alert.addButton(withTitle: HubL10n.text("hub.ImportSheetController.112.1706", fallback: "Cancel"))
        alert.buttons[1].keyEquivalent = "\u{1b}"
        let field = NSTextField(labelWithString: password)
        field.identifier = NSUserInterfaceItemIdentifier("hub.backup.generated-password")
        field.font = .monospacedSystemFont(ofSize: 13, weight: .regular)
        field.isSelectable = true
        let copyButton = HubActionButton(title: HubL10n.text("hub.AppDelegate.87.24", fallback: "Copy"), target: nil, action: nil)
        configure(copyButton, id: "hub.backup.copy-password", symbol: "doc.on.doc",
                  style: .neutral, action: #selector(copyGeneratedPasswordPressed))
        let contents = NSStackView(views: [field, copyButton])
        contents.orientation = .vertical
        contents.alignment = .leading
        contents.spacing = 8
        // An alert places its accessory view by the frame.
        contents.frame = NSRect(origin: .zero, size: contents.fittingSize)
        contents.translatesAutoresizingMaskIntoConstraints = true
        alert.accessoryView = contents
        return alert
    }

    @objc private func copyGeneratedPasswordPressed() {
        guard let generatedPassword else { return }
        pasteboard.clearContents()
        pasteboard.setString(generatedPassword, forType: .string)
    }

    private func beginSettingsWork() -> Int {
        settingsRequest += 1
        settingsWorkPending = true
        updateButtons()
        return settingsRequest
    }

    private func finishSettingsWork(_ request: Int) -> Bool {
        guard request == settingsRequest else { return false }
        settingsWorkPending = false
        updateButtons()
        return true
    }

    func setMutationsEnabled(_ enabled: Bool) {
        mutationsEnabled = enabled
        updateButtons()
    }

    private func updateButtons() {
        backUpNowButton.isEnabled = mutationsEnabled && !runState.isBusy
        let canEditSchedule = mutationsEnabled && !settingsWorkPending
        saveButton.isEnabled = canEditSchedule
        chooseFolderButton.isEnabled = canEditSchedule
        enabledCheckbox.isEnabled = canEditSchedule
        intervalPopup.isEnabled = canEditSchedule
        keepField.isEnabled = canEditSchedule
        keepStepper.isEnabled = canEditSchedule
        passwordField.isEnabled = canEditSchedule
        generatePasswordButton.isEnabled = canEditSchedule
    }

    // MARK: Showing

    private func show(settings loaded: HubBackupSchedule) {
        settings = loaded
        enabledCheckbox.state = loaded.enabled ? .on : .off
        intervalPopup.removeAllItems()
        var choices = HubBackupSchedule.intervalChoices
        if !choices.contains(loaded.intervalHours) { choices.append(loaded.intervalHours); choices.sort() }
        for hours in choices {
            intervalPopup.addItem(withTitle: Self.intervalTitle(hours))
            intervalPopup.lastItem?.tag = hours
        }
        intervalPopup.selectItem(withTag: loaded.intervalHours)
        keepStepper.integerValue = loaded.keep
        keepField.integerValue = loaded.keep
        destinationLabel.stringValue = loaded.destination.map { ($0 as NSString).abbreviatingWithTildeInPath }
            ?? HubL10n.text("hub.backup.noFolder", fallback: "No folder chosen")
        passwordField.placeholderString = !loaded.hasPassword
            ? Self.passwordPlaceholder
            : HubL10n.text("hub.backup.passwordSaved", fallback: "Saved. Type a new one to replace it")
    }

    static var passwordPlaceholder: String {
        HubL10n.format("hub.backup.passwordPlaceholder", fallback: "Recovery password (at least %1$@ characters)", arguments: [String(describing: HubBackupSchedule.minimumPasswordLength)])
    }

    static func intervalTitle(_ hours: Int) -> String {
        switch hours {
        case 1: return HubL10n.text("hub.backup.intervalHour", fallback: "Every hour")
        case 24: return HubL10n.text("hub.backup.intervalDay", fallback: "Every day")
        case 48: return HubL10n.text("hub.backup.intervalTwoDays", fallback: "Every 2 days")
        case 168: return HubL10n.text("hub.backup.intervalWeek", fallback: "Every week")
        default: return HubL10n.format("hub.backup.intervalHours", fallback: "Every %1$@ hours", arguments: [String(describing: hours)])
        }
    }

    private func show(status: HubBackupStatus) {
        self.status = status
        showRows(status.rows(date: date))
        if let blocked = status.blockedText {
            blockedLabel.stringValue = blocked
            blockedLabel.isHidden = false
        } else {
            blockedLabel.isHidden = true
        }
    }

    private func showRows(_ rows: [(label: String, value: String)]) {
        rowsStack.arrangedSubviews.forEach {
            rowsStack.removeArrangedSubview($0)
            $0.removeFromSuperview()
        }
        for row in rows {
            let label = NSTextField(labelWithString: row.label)
            label.font = HubTypography.label
            label.textColor = HubPalette.foreground
            let value = NSTextField(labelWithString: row.value)
            value.font = HubTypography.caption
            value.textColor = HubPalette.mutedForeground
            value.lineBreakMode = .byTruncatingMiddle
            value.toolTip = row.value
            let line = NSStackView(views: [label, value])
            line.spacing = 8
            label.widthAnchor.constraint(equalToConstant: 120).isActive = true
            rowsStack.addArrangedSubview(line)
        }
    }

    // MARK: Layout

    private func build() {
        let title = NSTextField(labelWithString: HubL10n.text("hub.backup.title", fallback: "Backups"))
        title.font = HubTypography.emphasis
        title.textColor = HubPalette.foreground
        let detail = NSTextField(wrappingLabelWithString:
            HubL10n.text("hub.backup.detail", fallback: "Encrypted copies of the Hub's history. The recovery password stays in an owner-only file on this Mac."))
        detail.font = HubTypography.caption
        detail.textColor = HubPalette.mutedForeground
        spaceLabel.stringValue = HubL10n.text("hub.backup.spaceNeeds", fallback: "Each backup needs room in three places, checked separately before it starts: the catalogue; scratch for its encrypted copy, about 2.6 times the catalogue plus 277 MiB, in the temporary folder or backup.scratch_directory; and this folder, which holds every pack. A backup whose scratch need is above backup.scratch_budget_bytes stops before it copies anything, and the last good backup stays.")
        spaceLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.space")
        spaceLabel.font = HubTypography.caption
        spaceLabel.textColor = HubPalette.mutedForeground

        rowsStack.orientation = .vertical
        rowsStack.alignment = .leading
        rowsStack.spacing = 4
        rowsStack.identifier = NSUserInterfaceItemIdentifier("hub.backup.status")

        blockedLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.blocked")
        blockedLabel.font = HubTypography.caption
        blockedLabel.textColor = HubPalette.danger
        blockedLabel.isSelectable = true
        blockedLabel.isHidden = true

        configure(backUpNowButton, id: "hub.backup.now", symbol: "externaldrive.badge.timemachine",
                  style: .primary, action: #selector(backUpNowPressed))
        progressIndicator.style = .spinning
        progressIndicator.controlSize = .small
        progressIndicator.isDisplayedWhenStopped = false
        progressIndicator.isHidden = true
        progressIndicator.identifier = NSUserInterfaceItemIdentifier("hub.backup.progress-indicator")
        progressLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.progress")
        progressLabel.font = HubTypography.caption
        progressLabel.textColor = HubPalette.mutedForeground
        progressLabel.isHidden = true
        let runRow = NSStackView(views: [backUpNowButton, progressIndicator, progressLabel])
        runRow.alignment = .centerY
        runRow.spacing = 8

        let scheduleTitle = NSTextField(labelWithString: HubL10n.text("hub.backup.schedule", fallback: "Schedule"))
        scheduleTitle.font = HubTypography.label
        scheduleTitle.textColor = HubPalette.foreground
        enabledCheckbox.identifier = NSUserInterfaceItemIdentifier("hub.backup.enabled")
        enabledCheckbox.target = self
        enabledCheckbox.action = #selector(controlsChanged)
        intervalPopup.identifier = NSUserInterfaceItemIdentifier("hub.backup.interval")
        intervalPopup.target = self
        intervalPopup.action = #selector(controlsChanged)
        keepStepper.identifier = NSUserInterfaceItemIdentifier("hub.backup.keep-stepper")
        keepStepper.minValue = Double(HubBackupSchedule.keepRange.lowerBound)
        keepStepper.maxValue = Double(HubBackupSchedule.keepRange.upperBound)
        keepStepper.increment = 1
        keepStepper.valueWraps = false
        keepStepper.target = self
        keepStepper.action = #selector(controlsChanged)
        keepField.identifier = NSUserInterfaceItemIdentifier("hub.backup.keep")
        keepField.alignment = .right
        keepField.target = self
        keepField.action = #selector(keepFieldChanged)
        keepField.widthAnchor.constraint(equalToConstant: 52).isActive = true
        let keepLabel = NSTextField(labelWithString: HubL10n.text("hub.backup.keep", fallback: "Keep"))
        keepLabel.font = HubTypography.caption
        let keepSuffix = NSTextField(labelWithString: HubL10n.text("hub.backup.keepSuffix", fallback: "backups"))
        keepSuffix.font = HubTypography.caption
        let cadenceRow = NSStackView(views: [intervalPopup, keepLabel, keepField, keepStepper, keepSuffix])
        cadenceRow.alignment = .centerY
        cadenceRow.spacing = 6
        keepNoteLabel.stringValue = HubL10n.text("hub.backup.keepNote", fallback: "On a network share or a disk that ignores ownership, the Hub removes no old backups, whatever Keep says.")
        keepNoteLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.keep-note")
        keepNoteLabel.font = HubTypography.caption
        keepNoteLabel.textColor = HubPalette.mutedForeground
        let keepRoomLabel = NSTextField(wrappingLabelWithString:
            HubL10n.text("hub.backup.keepRoom", fallback: "The folder needs room for one backup more than it keeps."))
        keepRoomLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.keep-room")
        keepRoomLabel.font = HubTypography.caption
        keepRoomLabel.textColor = HubPalette.mutedForeground

        destinationLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.destination")
        destinationLabel.font = HubTypography.caption
        destinationLabel.textColor = HubPalette.mutedForeground
        destinationLabel.lineBreakMode = .byTruncatingMiddle
        configure(chooseFolderButton, id: "hub.backup.choose-folder", symbol: "folder",
                  style: .neutral, action: #selector(chooseFolderPressed))
        let folderLabel = NSTextField(labelWithString: HubL10n.text("hub.backup.folder", fallback: "Folder"))
        folderLabel.font = HubTypography.caption
        let folderRow = NSStackView(views: [folderLabel, destinationLabel, chooseFolderButton])
        folderRow.alignment = .centerY
        folderRow.spacing = 6
        destinationLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)

        passwordField.identifier = NSUserInterfaceItemIdentifier("hub.backup.password")
        passwordField.placeholderString = Self.passwordPlaceholder
        passwordField.setAccessibilityLabel(HubL10n.text("hub.backup.passwordLabel", fallback: "Recovery password"))
        // The field gives way where a narrow window has no room for the row's two buttons.
        let passwordWidth = passwordField.widthAnchor.constraint(equalToConstant: 280)
        passwordWidth.priority = .defaultHigh
        passwordWidth.isActive = true
        passwordField.widthAnchor.constraint(greaterThanOrEqualToConstant: 120).isActive = true
        configure(generatePasswordButton, id: "hub.backup.generate-password", symbol: nil,
                  style: .neutral, action: #selector(generatePasswordPressed))
        configure(saveButton, id: "hub.backup.save", symbol: nil, style: .neutral, action: #selector(savePressed))
        let passwordRow = NSStackView(views: [passwordField, generatePasswordButton, saveButton])
        passwordRow.alignment = .centerY
        passwordRow.spacing = 8

        scheduleStateLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.schedule-state")
        scheduleStateLabel.font = HubTypography.caption
        scheduleStateLabel.textColor = HubPalette.mutedForeground
        scheduleStateLabel.stringValue = scheduleState.text
        noteLabel.identifier = NSUserInterfaceItemIdentifier("hub.backup.note")
        noteLabel.font = HubTypography.caption
        noteLabel.textColor = HubPalette.mutedForeground

        let divider = HubModalChrome.divider()
        let contents = NSStackView(views: [title, detail, spaceLabel, rowsStack, blockedLabel, runRow, divider,
                                           scheduleTitle, enabledCheckbox, cadenceRow, keepNoteLabel, keepRoomLabel,
                                           folderRow, passwordRow, scheduleStateLabel, noteLabel])
        contents.orientation = .vertical
        contents.alignment = .leading
        contents.spacing = 8
        contents.setCustomSpacing(4, after: title)
        contents.setCustomSpacing(12, after: runRow)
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
            divider.widthAnchor.constraint(equalTo: contents.widthAnchor)
        ])
        for view in [detail, spaceLabel, blockedLabel, keepNoteLabel, keepRoomLabel, scheduleStateLabel, noteLabel, folderRow, passwordRow, rowsStack] {
            view.widthAnchor.constraint(lessThanOrEqualTo: contents.widthAnchor).isActive = true
        }
        show(settings: settings)
        setRunState(.idle)
    }

    private func configure(_ button: HubActionButton, id: String, symbol: String?,
                           style: HubButtonStyle, action: Selector) {
        button.identifier = NSUserInterfaceItemIdentifier(id)
        button.target = self
        button.action = action
        button.hubStyle = style
        button.hubFont = HubTypography.action
        button.image = symbol.flatMap { NSImage(systemSymbolName: $0, accessibilityDescription: button.title) }
        button.imagePosition = symbol == nil ? .noImage : .imageLeading
        button.heightAnchor.constraint(equalToConstant: HubMetrics.compactControlHeight).isActive = true
    }
}
