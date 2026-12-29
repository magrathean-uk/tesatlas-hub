// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import XCTest
@testable import Tesatlas_Hub

@MainActor
final class HubLocalizationTests: XCTestCase {
    func testEveryBundledLanguageContainsTheCompleteGUIAndPluralTables() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        let english = resources.appendingPathComponent("en.lproj")
        func table(_ directory: URL, _ name: String) throws -> [String: Any] {
            let data = try Data(contentsOf: directory.appendingPathComponent(name))
            return try XCTUnwrap(PropertyListSerialization.propertyList(
                from: data, format: nil
            ) as? [String: Any])
        }
        let englishKeys = Set(try table(english, "Localizable.strings").keys)
        let pluralKeys = Set(try table(english, "Localizable.stringsdict").keys)
        let releaseKeys = [
            "hub.import.ackRelease",
            "hub.HubController.1523.569",
            "hub.HubController.1585.586",
            "hub.HubController.1846.655",
            "hub.ImportSheetController.9.1688",
            "hub.OnboardingWindowController.1691.2113",
            "hub.SourceServerImporter.747.2589",
            "hub.SourceServerImporter.838.2672"
        ]
        let version = try NSRegularExpression(pattern: #"[0-9]+(?:\.[0-9]+)+"#)
        // M09-T12 adds the Fleet set-up lines in English only, and M06-T21 the backup space line:
        // every other language falls back to English for them until they are translated.
        let englishOnly = englishKeys.filter { $0.hasPrefix("hub.fleetSetup.") || $0 == "hub.backup.spaceNeeds" }
        XCTAssertEqual(englishOnly.count, 127)
        XCTAssertEqual(pluralKeys.count, 6)
        for language in languages {
            let directory = resources.appendingPathComponent("\(language).lproj")
            let strings = try table(directory, "Localizable.strings")
            let plurals = try table(directory, "Localizable.stringsdict")
            XCTAssertEqual(Set(strings.keys).subtracting(englishOnly), englishKeys.subtracting(englishOnly), language)
            XCTAssertEqual(Set(plurals.keys), pluralKeys, language)
            for key in releaseKeys {
                guard let value = strings[key] as? String else {
                    XCTFail("\(language): missing or invalid \(key)")
                    continue
                }
                let matches = version.matches(in: value, range: NSRange(value.startIndex..., in: value))
                let releases = matches.compactMap { Range($0.range, in: value).map { String(value[$0]) } }
                XCTAssertEqual(Set(releases), Set([HubSourceCheckResult.requiredSourceRelease]),
                               "\(language): \(key)")
            }
            XCTAssertTrue(strings.values.allSatisfy {
                guard let text = $0 as? String else { return false }
                return !text.isEmpty
            }, language)
            for (key, value) in plurals {
                let entry = try XCTUnwrap(value as? [String: Any])
                let rule = try XCTUnwrap(entry["count"] as? [String: String])
                XCTAssertFalse(try XCTUnwrap(rule["other"]).isEmpty, "\(language): \(key)")
            }
        }
    }

    func testNoLanguageShowsARowNumberBeforeItsText() throws {
        // Four languages once shipped values such as "77|Connecta l’historial", with a row number still
        // in front.
        let rowNumber = #"^\s*\d+\s*\|"#
        func leaves(_ value: Any) -> [String] {
            if let text = value as? String { return [text] }
            return (value as? [String: Any])?.values.flatMap(leaves) ?? []
        }
        XCTAssertNotNil("77|Connecta".range(of: rowNumber, options: .regularExpression))
        XCTAssertNil("%1$@ | 77".range(of: rowNumber, options: .regularExpression))

        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let directory = resources.appendingPathComponent("\(language).lproj")
            for name in ["Localizable.strings", "Localizable.stringsdict"] {
                let data = try Data(contentsOf: directory.appendingPathComponent(name))
                let table = try XCTUnwrap(PropertyListSerialization.propertyList(
                    from: data, format: nil
                ) as? [String: Any])
                XCTAssertFalse(table.isEmpty, "\(language): \(name)")
                let numbered = table.filter { entry in
                    leaves(entry.value).contains { $0.range(of: rowNumber, options: .regularExpression) != nil }
                }
                XCTAssertEqual(numbered.keys.sorted(), [], "\(language): \(name)")
            }
        }

        // The first-run page, as the app looks its heading and button up.
        let firstRun = ["bn": ["ইতিহাস সংযুক্ত করুন", "সেটআপ গাইড খুলুন"],
                        "ca": ["Connecta l’historial", "Obre la guia de configuració"],
                        "hi": ["इतिहास कनेक्ट करें", "सेटअप मार्गदर्शिका खोलें"],
                        "hr": ["Povežite povijest", "Otvori upute za postavljanje"]]
        for (language, expected) in firstRun {
            let bundle = try XCTUnwrap(Bundle(url: resources.appendingPathComponent("\(language).lproj")))
            XCTAssertEqual([HubL10n.text("hub.historySetup.heading", fallback: "", bundle: bundle),
                            HubL10n.text("hub.historySetup.openGuide", fallback: "", bundle: bundle)],
                           expected, language)
        }
    }

    func testEveryTextKeyTheSourcesUseIsInTheEnglishTableAndTheTableHoldsNoOther() throws {
        let app = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("TesatlasHubApp")
        let files = try XCTUnwrap(FileManager.default.enumerator(at: app, includingPropertiesForKeys: nil))
            .compactMap { $0 as? URL }
            .filter { $0.pathExtension == "swift" && $0.lastPathComponent != "HubL10n.swift" }
        XCTAssertFalse(files.isEmpty)
        var used = Set<String>()
        var builtCalls: [String] = []
        for file in files {
            let source = try String(contentsOf: file, encoding: .utf8)
            let found = try Self.textKeys(in: source)
            used.formUnion(found.keys)
            builtCalls += Array(repeating: file.lastPathComponent, count: found.builtCalls)
        }
        // A key that is not one whole literal at the call is found by a pattern in textKeys(in:).
        XCTAssertEqual(builtCalls.sorted(), Array(repeating: "HistoryRepairsView.swift", count: 7)
                       + ["HubControllerTypes.swift", "HubLaunchAgent.swift"]
                       + Array(repeating: "HubSourceCheckResult.swift", count: 2),
                       "a call with a built key needs its pattern in textKeys(in:)")

        let english = try XCTUnwrap(Bundle.main.resourceURL).appendingPathComponent("en.lproj")
        var table = Set<String>()
        for name in ["Localizable.strings", "Localizable.stringsdict"] {
            let data = try Data(contentsOf: english.appendingPathComponent(name))
            let plist = try XCTUnwrap(PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any])
            table.formUnion(plist.keys)
        }
        XCTAssertEqual(used.subtracting(table).sorted(), [], "used by the app and absent from en.lproj")
        XCTAssertEqual(table.subtracting(used).sorted(), [], "in en.lproj and used by nothing")
    }

    /// The text keys one source file names, and how many of its calls build their key.
    static func textKeys(in source: String) throws -> (keys: Set<String>, builtCalls: Int) {
        func captures(_ pattern: String, in text: String) throws -> [(groups: [String], end: String.Index)] {
            let expression = try NSRegularExpression(pattern: pattern)
            return expression.matches(in: text, range: NSRange(text.startIndex..., in: text)).compactMap { match in
                guard let whole = Range(match.range, in: text) else { return nil }
                let groups = (1..<match.numberOfRanges).map { index in
                    Range(match.range(at: index), in: text).map { String(text[$0]) } ?? ""
                }
                return (groups, whole.upperBound)
            }
        }
        var keys = Set<String>()
        let calls = try captures(#"HubL10n\s*\.\s*(text|format|plural)\("#, in: source).count
        let whole = try captures(#"HubL10n\s*\.\s*(?:text|format|plural)\(\s*"([^"\\]+)"\s*,"#, in: source)
        keys.formUnion(whole.map { $0.groups[0] })

        // Whole keys handed to a helper.
        for pattern in [#"\bline\("(hub\.[\w.]+)""#, #"return[^"\n]*"(hub\.import\.\w+)""#] {
            keys.formUnion(try captures(pattern, in: source).map { $0.groups[0] })
        }
        keys.formUnion(try captures(#"\bfailure\("(\w+)""#, in: source).map { "hub.launchAgent." + $0.groups[0] })
        for prompt in try captures(#"\bask\("(\w+)""#, in: source) {
            keys.formUnion(["title", "info", "confirm"].map { "hub.repairs.\(prompt.groups[0]).\($0)" })
        }
        // `text("name", …)` takes the prefix its nearest definition above names.
        for helper in try captures(#"HubL10n\.text\("(hub\.[\w.]+\.)" \+ key"#, in: source) {
            let rest = String(source[helper.end...])
            let next = rest.range(of: "func text(_ key: String")?.lowerBound ?? rest.endIndex
            keys.formUnion(try captures(#"\btext\("(\w+)""#, in: String(rest[..<next])).map { helper.groups[0] + $0.groups[0] })
        }
        return (keys, calls - whole.count)
    }

    func testTheHistoryRepairLinesAreTranslatedInEveryLocale() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        func table(_ language: String) throws -> [String: String] {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            return try XCTUnwrap(plist as? [String: String])
        }
        func placeholders(_ text: String) -> [String] {
            let pattern = try? NSRegularExpression(pattern: "%\\d+\\$@")
            let range = NSRange(text.startIndex..., in: text)
            return (pattern?.matches(in: text, range: range) ?? [])
                .compactMap { Range($0.range, in: text).map { String(text[$0]) } }
                .sorted()
        }
        let english = try table("en").filter { $0.key.hasPrefix("hub.repairs.") }
        XCTAssertEqual(english.count, 71)
        XCTAssertEqual(english["hub.repairs.title"], "History repairs")
        XCTAssertEqual(placeholders(try XCTUnwrap(english["hub.repairs.done.attested"])), ["%1$@", "%2$@"])
        let longLines = ["hub.repairs.title", "hub.repairs.intro", "hub.repairs.on.info",
                         "hub.repairs.done.repaired", "hub.repairs.err.failed"]
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let strings = try table(language).filter { $0.key.hasPrefix("hub.repairs.") }
            XCTAssertEqual(Set(strings.keys), Set(english.keys), language)
            for (key, value) in strings {
                XCTAssertFalse(value.isEmpty, "\(language): \(key)")
                XCTAssertEqual(placeholders(value), placeholders(try XCTUnwrap(english[key])), "\(language): \(key)")
            }
            for key in longLines {
                if language.hasPrefix("en") {
                    XCTAssertEqual(strings[key], english[key], "\(language): \(key)")
                } else {
                    XCTAssertNotEqual(strings[key], english[key], "\(language): \(key) is not English copied in")
                }
            }
        }
    }

    func testTheUnconfirmedSignInLineIsTranslatedInEveryLocale() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let key = "hub.signIn.unconfirmed"
        func table(_ language: String) throws -> [String: String] {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            return try XCTUnwrap(plist as? [String: String])
        }
        let english = try XCTUnwrap(try table("en")[key])
        XCTAssertEqual(english, "Hub did not confirm the sign-in in time, but it may have been stored. "
                       + "Check Hub's status before signing in again.")
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let value = try XCTUnwrap(try table(language)[key], language)
            XCTAssertFalse(value.isEmpty, language)
            if language.hasPrefix("en") {
                XCTAssertEqual(value, english, "\(language) follows English in its own spelling")
            } else {
                XCTAssertNotEqual(value, english, "\(language): not English copied in")
            }
        }
    }

    func testTheEnglishServiceAnnouncementsMeanWhatTheBaseOnesMean() throws {
        let resources = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("TesatlasHubApp/Resources")
        func table(_ language: String) throws -> [String: String] {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            return try XCTUnwrap(plist as? [String: String])
        }
        // What HubServiceTransition announces at its start and end. None of these lines
        // is spelt differently in another English, so every English table holds the same text.
        let keys = ["hub.HubDashboardView.12.1336", "hub.HubDashboardView.13.1337",
                    "hub.HubDashboardView.14.1338", "hub.service.removing.title",
                    "hub.service.deleting.title", "hub.HubDashboardView.36.1345",
                    "hub.HubDashboardView.37.1346", "hub.HubDashboardView.38.1347",
                    "hub.service.removing.done", "hub.service.deleting.done"]
        let english = try table("en")
        for language in ["en-AU", "en-GB", "en-IN"] {
            let variant = try table(language)
            for key in keys {
                XCTAssertEqual(variant[key], try XCTUnwrap(english[key], key), "\(language) \(key)")
            }
        }
    }

    func testTheOwnerSignInFirstLinesAreTranslatedInEveryLocale() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let title = "hub.OnboardingWindowController.752.1958"
        let subtitle = "hub.OnboardingWindowController.606.1928"
        let removed = "hub.OnboardingWindowController.895.1994"
        func table(_ language: String) throws -> [String: String] {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            return try XCTUnwrap(plist as? [String: String])
        }
        let english = try table("en")
        XCTAssertEqual(english[title], "Owner sign-in")
        XCTAssertFalse(try XCTUnwrap(english[subtitle]).localizedCaseInsensitiveContains("recommended"))
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let strings = try table(language)
            XCTAssertNil(strings[removed], "\(language): the unused v4.2 line is gone")
            for key in [title, subtitle] {
                let value = try XCTUnwrap(strings[key], "\(language): \(key)")
                XCTAssertFalse(value.isEmpty, "\(language): \(key)")
                if !language.hasPrefix("en") {
                    XCTAssertNotEqual(value, english[key], "\(language): \(key) is not English copied in")
                }
            }
            // Fleet has its own card, shown only where this release offers it.
            XCTAssertFalse(try XCTUnwrap(strings[subtitle]).contains("Fleet"), "\(language): no offer of Fleet")
        }
        XCTAssertFalse(try XCTUnwrap(english["hub.AppDelegate.332.71"]).contains("commands"),
                       "Help promises no vehicle commands")
    }

    func testTheOwnerSignInNameIsTranslatedInEveryLocale() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let name = "hub.HubController.250.318"
        let card = "hub.OnboardingWindowController.752.1958"
        let menu = "hub.MainWindowController.1153.1841"
        let removal = "hub.MainWindowController.1429.1847"
        let pageTitle = "hub.OnboardingWindowController.592.1921"
        let removed = ["hub.OnboardingWindowController.788.1970",
                       "hub.OnboardingWindowController.1500.2071",
                       "hub.TeslaAuthWindowController.36.2241",
                       "hub.TeslaAuthWindowController.37.2242"]
        func table(_ language: String) throws -> [String: String] {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            return try XCTUnwrap(plist as? [String: String])
        }
        let english = try table("en")
        XCTAssertEqual(english[name], "Owner sign-in")
        XCTAssertEqual(english[card], "Owner sign-in")
        XCTAssertEqual(english[menu], "Use owner sign-in")
        XCTAssertEqual(english[removal],
                       "Hub will stop and remove its stored Fleet and owner sign-in credentials. Your collected data stays on this Mac.")
        XCTAssertEqual(english[pageTitle], "Sign in with Tesla")
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let strings = try table(language)
            for key in removed { XCTAssertNil(strings[key], "\(language): \(key) is gone") }
            XCTAssertEqual(strings[name], strings[card], "\(language): one name for the provider")
            for key in [name, menu, removal, pageTitle] {
                let value = try XCTUnwrap(strings[key], "\(language): \(key)")
                XCTAssertFalse(value.isEmpty, "\(language): \(key)")
                if !language.hasPrefix("en") {
                    XCTAssertNotEqual(value, english[key], "\(language): \(key) is not English copied in")
                }
                XCTAssertFalse(value.localizedCaseInsensitiveContains("legacy token"), "\(language): \(key)")
            }
        }
    }

    func testTheFreshMacSignInStartLinesAreTranslatedInEveryLocale() throws {
        // M02-T21: the owner sign-in on a fresh Mac shows the setup page, the open-window line,
        // the startup deadline, the handover refusal and one new line, for a removal of an
        // unfinished start that failed (round 2), in every locale with its placeholder.
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let expected = [
            "hub.OnboardingWindowController.558.1914": "Setting up Hub…",
            "hub.HubController.1591.587": "Sign-in needs an open collection window. Open a window, then sign in again.",
            "hub.HubController.2678.902": "Hub did not become ready before the startup deadline.",
            "hub.HubController.2457.838": "Finish the source application handover before starting Hub.",
            "hub.signIn.startWithdrawFailed": "Hub did not start, and removing its unfinished start failed: %1$@ Press Connect Tesla to finish removing it."
        ]
        func table(_ language: String) throws -> [String: String] {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            return try XCTUnwrap(plist as? [String: String])
        }
        let english = try table("en")
        for (key, text) in expected { XCTAssertEqual(english[key], text, key) }
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let strings = try table(language)
            for key in expected.keys {
                let value = try XCTUnwrap(strings[key], "\(language): \(key)")
                XCTAssertFalse(value.isEmpty, "\(language): \(key)")
                if !language.hasPrefix("en") {
                    XCTAssertNotEqual(value, english[key], "\(language): \(key) is not English copied in")
                }
            }
            let withdrawal = try XCTUnwrap(strings["hub.signIn.startWithdrawFailed"])
            XCTAssertEqual(withdrawal.components(separatedBy: "%1$@").count, 2, "\(language): one placeholder")
            XCTAssertEqual(withdrawal.filter { $0 == "%" }.count, 1, "\(language): no other format")
        }
    }

    func testTheFirstStartSignInPageLinesAreTranslatedInEveryLocale() throws {
        // M02-T22 (DEC-125): the idle notice, the Done action, the jargon-free sign-in page and the
        // Fleet line without vehicle commands, each in every locale; the four lines they replace are gone.
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let expected = [
            "hub.signIn.idle.title": "Hub is set up and running on this Mac",
            "hub.signIn.idle.detail": "Tesla sign-in opens only during a collection window. Closing this window leaves Hub running.",
            "hub.signIn.pageSubtitle": "Sign in with Tesla while a collection window is open.",
            "hub.signIn.privacy": "Your Tesla password goes only to Tesla. Hub keeps its own login, encrypted on this Mac.",
            "hub.signIn.done": "Done",
            // Repair round: a faulted or unreadable window and the close note, each in every locale.
            "hub.signIn.windowFaulted": "Hub's collection window needs a new trust document before it can open, so Tesla sign-in is not available. Nothing was changed.",
            "hub.signIn.windowStatusInvalid": "Hub's answer about its collection window could not be read, so Tesla sign-in is not available. Nothing was changed; try again in a moment.",
            "hub.setup.closeKeepsRunning": "Closing this window leaves Hub running."
        ]
        let replaced = ["hub.OnboardingWindowController.610.1930", "hub.OnboardingWindowController.798.1975",
                        "hub.OnboardingWindowController.749.1957", "hub.OnboardingWindowController.788.1970"]
        func table(_ language: String) throws -> [String: String] {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            return try XCTUnwrap(plist as? [String: String])
        }
        let english = try table("en")
        for (key, text) in expected { XCTAssertEqual(english[key], text, key) }
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let strings = try table(language)
            for key in replaced { XCTAssertNil(strings[key], "\(language): \(key) is replaced") }
            for key in expected.keys {
                let value = try XCTUnwrap(strings[key], "\(language): \(key)")
                XCTAssertFalse(value.isEmpty, "\(language): \(key)")
                XCTAssertFalse(value.contains("%"), "\(language): \(key) has no format")
                if language.hasPrefix("en") {
                    XCTAssertEqual(value, english[key], "\(language) follows English in its own spelling")
                } else {
                    XCTAssertNotEqual(value, english[key], "\(language): \(key) is not English copied in")
                }
            }
        }
    }

    func testTranslatedStatusTextDoesNotChangeConnectionOrImportDecisions() {
        var snapshot = HubSnapshot.previewRunning
        snapshot.account = "Verbunden"
        snapshot.database = "Datenbank bereit"
        XCTAssertEqual(snapshot.accountState, .connected)
        XCTAssertFalse(snapshot.shouldOfferSourceImport)

        snapshot.account = "Nicht eingerichtet"
        snapshot.accountState = .notConfigured
        snapshot.database = "Wartet auf Einrichtung"
        snapshot.databaseState = .awaitingSetup
        snapshot.health = .stopped
        XCTAssertTrue(snapshot.shouldOfferSourceImport)
    }

    func testTranslatedButtonTitleCannotChangeStartAction() throws {
        var starts = 0
        var stops = 0
        let actions = HubDashboardActions(start: { starts += 1 }, stop: { stops += 1 },
                                          restart: {}, setup: {}, diagnostics: {},
                                          vehicle: HubVehicleCardActions(select: { _ in }, command: { _, _ in }),
                                          serviceDetails: {}, dataFolder: {})
        let dashboard = HubDashboardView(actions: actions)
        var snapshot = HubSnapshot.previewRunning
        snapshot.health = .stopped
        dashboard.apply(snapshot: snapshot, transition: nil, activity: [])
        let startTitle = HubL10n.text("hub.HubDashboardView.119.1362", fallback: "Start Hub")
        let start = try XCTUnwrap(allButtons(in: dashboard).first { $0.title == startTitle })
        start.title = "Hub starten"
        start.performClick(nil)
        XCTAssertEqual(starts, 1)
        XCTAssertEqual(stops, 0)
    }

    func testLocalizedBusyMessageCannotChangeOnboardingOperation() throws {
        let controller = HubController(environment: ["TESATLAS_HUB_UI_PREVIEW": "1"])
        let onboarding = OnboardingWindowController(controller: controller,
                                                    previewRoute: "migration", onComplete: { _ in })
        onboarding.setBusy(true, message: "Verbinden…", operation: .connecting)
        let button = try XCTUnwrap(allButtons(in: onboarding.window?.contentView)
            .first { $0.title == "Verbinden…" })
        XCTAssertFalse(button.isEnabled)
        onboarding.setBusy(false)
    }

    func testConfiguredCarsMessageUsesTranslatedTextAndCurrentNumberConvention() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let italian = try XCTUnwrap(Bundle(url: resources.appendingPathComponent("it.lproj")))
        let german = try XCTUnwrap(Bundle(url: resources.appendingPathComponent("de.lproj")))
        let italianLocale = Locale(identifier: "it_IT")
        XCTAssertEqual(OnboardingWindowController.configuredCarsMessage(0, bundle: italian, locale: italianLocale),
                       "Auto configurate: 0")
        XCTAssertEqual(OnboardingWindowController.configuredCarsMessage(1, bundle: italian, locale: italianLocale),
                       "Auto configurate: 1")
        XCTAssertEqual(OnboardingWindowController.configuredCarsMessage(3, bundle: italian, locale: italianLocale),
                       "Auto configurate: 3")
        XCTAssertEqual(OnboardingWindowController.configuredCarsMessage(12345, bundle: italian, locale: italianLocale),
                       "Auto configurate: 12.345")
        XCTAssertEqual(OnboardingWindowController.configuredCarsMessage(3, bundle: german,
                                                                         locale: Locale(identifier: "de_DE")),
                       "Konfigurierte Fahrzeuge: 3")
    }

    func testConfiguredCarsMessageFallsBackForInvalidAndMissingFormats() throws {
        let folder = HubTestScratch.directory
            .appendingPathComponent("hub-configured-cars-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let english = folder.appendingPathComponent("en.lproj", isDirectory: true)
        try FileManager.default.createDirectory(at: english, withIntermediateDirectories: true)
        let table = english.appendingPathComponent("Localizable.strings")
        try "\"hub.signIn.discovery.configured\" = \"Invalid %d\";\n"
            .write(to: table, atomically: true, encoding: .utf8)
        let invalid = try XCTUnwrap(Bundle(url: folder))
        let locale = Locale(identifier: "en_US")
        XCTAssertEqual(OnboardingWindowController.configuredCarsMessage(12345, bundle: invalid, locale: locale),
                       "Cars configured: 12,345")
        let missingFolder = folder.appendingPathComponent("missing", isDirectory: true)
        try FileManager.default.createDirectory(at: missingFolder, withIntermediateDirectories: true)
        let missing = try XCTUnwrap(Bundle(url: missingFolder))
        XCTAssertEqual(OnboardingWindowController.configuredCarsMessage(2, bundle: missing, locale: locale),
                       "Cars configured: 2")
    }

    func testConfiguredCarsFormatIsConsistentAcrossTheCatalogue() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let languages = Bundle.main.localizations.filter { $0 != "Base" }
        XCTAssertEqual(languages.count, 56)
        for language in languages {
            let url = resources.appendingPathComponent("\(language).lproj/Localizable.strings")
            let plist = try PropertyListSerialization.propertyList(from: Data(contentsOf: url), format: nil)
            let table = try XCTUnwrap(plist as? [String: String])
            let value = try XCTUnwrap(table["hub.signIn.discovery.configured"], language)
            XCTAssertEqual(value.components(separatedBy: "%1$@").count, 2, language)
            XCTAssertFalse(value.replacingOccurrences(of: "%1$@", with: "").contains("%"), language)
        }
    }

    func testMissingAndInvalidFormatsFallBackSafely() throws {
        let folder = HubTestScratch.directory
            .appendingPathComponent("hub-localization-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let english = folder.appendingPathComponent("en.lproj", isDirectory: true)
        try FileManager.default.createDirectory(at: english, withIntermediateDirectories: true)
        try "\"greeting\" = \"Bonjour %2$@, %1$@\";\n\"invalid\" = \"Bad %2$@\";\n\"plain\" = \"Prêt\";\n\"unexpected\" = \"Bad %@\";\n"
            .write(to: english.appendingPathComponent("Localizable.strings"),
                   atomically: true, encoding: .utf8)
        let bundle = try XCTUnwrap(Bundle(url: folder))
        XCTAssertEqual(HubL10n.text("absent", fallback: "English", bundle: bundle), "English")
        XCTAssertEqual(HubL10n.format("greeting", fallback: "Hello %1$@, %2$@",
                                       arguments: ["Alice", "Bob"], bundle: bundle), "Bonjour Bob, Alice")
        XCTAssertEqual(HubL10n.format("invalid", fallback: "Hello %1$@",
                                       arguments: ["Alice"], bundle: bundle), "Hello Alice")
        XCTAssertEqual(HubL10n.format("plain", fallback: "Ready", arguments: [], bundle: bundle), "Prêt")
        XCTAssertEqual(HubL10n.format("unexpected", fallback: "100% ready", arguments: [], bundle: bundle),
                       "100% ready")
        XCTAssertEqual(HubL10n.format("missing", fallback: "100% ready", arguments: [], bundle: bundle),
                       "100% ready")
    }

    func testEnglishPluralResourcesSelectByNumericCount() throws {
        let resources = try XCTUnwrap(Bundle.main.resourceURL)
        let bundle = try XCTUnwrap(Bundle(url: resources.appendingPathComponent("en.lproj")))
        XCTAssertEqual(HubL10n.plural("hub.HubController.3748.1243", count: 1,
                                      one: "%d vehicle", other: "%d vehicles", bundle: bundle), "1 vehicle")
        XCTAssertEqual(HubL10n.plural("hub.HubController.3748.1243", count: 3,
                                      one: "%d vehicle", other: "%d vehicles", bundle: bundle), "3 vehicles")
        XCTAssertEqual(HubL10n.plural("hub.DiagnosticsWindowController.182.223", first: 1,
                                      count: 1, one: "%1$d of %2$d check passed.",
                                      other: "%1$d of %2$d checks passed.", bundle: bundle),
                       "1 of 1 check passed.")
    }

    func testPluralUsesBundleLocaleAndDenominatorWhenArgumentsAreReordered() throws {
        let folder = HubTestScratch.directory
            .appendingPathComponent("hub-plurals-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let french = folder.appendingPathComponent("fr.lproj", isDirectory: true)
        try FileManager.default.createDirectory(at: french, withIntermediateDirectories: true)
        let plural: [String: Any] = [
            "vehicles": [
                "NSStringLocalizedFormatKey": "%#@value@",
                "value": ["NSStringFormatSpecTypeKey": "NSStringPluralRuleType",
                          "NSStringFormatValueTypeKey": "d",
                          "one": "%d véhicule", "other": "%d véhicules"]
            ],
            "checks": [
                "NSStringLocalizedFormatKey": "%2$#@value@",
                "value": ["NSStringFormatSpecTypeKey": "NSStringPluralRuleType",
                          "NSStringFormatValueTypeKey": "d",
                          "one": "%2$d vérification, %1$d validée",
                          "other": "%2$d vérifications, %1$d validées"]
            ]
        ]
        let data = try PropertyListSerialization.data(fromPropertyList: plural,
                                                      format: .xml, options: 0)
        try data.write(to: french.appendingPathComponent("Localizable.stringsdict"))
        let bundle = try XCTUnwrap(Bundle(url: folder))
        XCTAssertEqual(HubL10n.plural("vehicles", count: 0, one: "%d vehicle",
                                      other: "%d vehicles", bundle: bundle), "0 véhicule")
        XCTAssertEqual(HubL10n.plural("vehicles", count: 3, one: "%d vehicle",
                                      other: "%d vehicles", bundle: bundle), "3 véhicules")
        XCTAssertEqual(HubL10n.plural("checks", first: 0, count: 0,
                                      one: "%1$d of %2$d check passed.",
                                      other: "%1$d of %2$d checks passed.", bundle: bundle),
                       "0 vérification, 0 validée")
        XCTAssertEqual(HubL10n.plural("checks", first: 1, count: 2,
                                      one: "%1$d of %2$d check passed.",
                                      other: "%1$d of %2$d checks passed.", bundle: bundle),
                       "2 vérifications, 1 validées")
    }

    private func allButtons(in view: NSView?) -> [NSButton] {
        guard let view else { return [] }
        let current = (view as? NSButton).map { [$0] } ?? []
        return current + view.subviews.flatMap(allButtons(in:))
    }
}
