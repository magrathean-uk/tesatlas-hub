## RESULT M08-T09
status: done
summary: Added 108 keys (backup, device list, collection status, sign-in refusals) to all 56 locales; 52 non-English have real translations and en/en-AU/en-GB/en-IN hold the English text. Count pin raised 613 to 721, he direction mark removed. l10n.py check reports 0 problems; the full test-macos-appkit.sh run passed once at 2347a9f.
changes: macos/TeslatlasHubApp/TeslatlasHubApp/{BackupSettingsView,DeviceListView,HubBackupPresentation,HubDiagnosticsPresentation,HubMaintenance,HubController}.swift; macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings; macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift
verification: python3 -I .plan/work/M08-T09/l10n.py check pass (0 problems; output in .plan/work/M08-T09/check-output.txt); plutil -lint on all strings files pass; scripts/test-macos-appkit.sh full run via run-job with HEAVY_BUILD_SLOT=hub, retry-lock.sh and with-heavy-build-lock.sh, PASS at 2347a9f (log has no executed count, so none recorded; the script takes no filter)
risks: Translations are model-written and not reviewed by native speakers; interval "Every N hours" is not plural-aware in Slavic, Baltic and Arabic locales, so those use an "h" abbreviation form where that fits; es-419 and es-US are derived from es with only the car wording changed to "auto".
questions_for_g: none
