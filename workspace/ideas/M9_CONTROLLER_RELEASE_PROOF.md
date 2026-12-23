# M9 — controller-only release, device, and archive proof

> **SUPERSEDED 2026-08-14. DO NOT DISPATCH.** Its release-branch instructions
> conflict with the current main-only rule. See
> [current programme plan](../docs/development/MASTER_PLAN.md).

Do not submit this card to Agent Fleet. Scheduler worktrees are `ai/*`, while
release acceptance requires a clean `main` or `release/*` checkout. The
controller runs M9 only after accepted M8B, from a new clean local
`release/app-local-intelligence` branch at the exact final integration commit.
No GitHub, remote write, Hub source inspection/change, or API-key path. The only
permitted Hub access is controller-owned read-only HEAD/status/manifest hashing
needed for the before/after boundary fingerprint; app workers receive none.

## Preconditions

- Exact M0 route/cardinality/artifact proof accepted.
- M0–M8 receipts merged; no unresolved base marker.
- Final app range from `5c654ddd` contains zero forbidden Hub/Hub-client paths.
- Controller records the separate Hub HEAD/status/content fingerprints before
  and after M9; app workers never inspect Hub.
- Clean Release checkout, Xcode beta `/Applications/Xcode-beta.app`, iOS 27
  runtime, paired iPhone available, signing material referenced only from the
  existing private local credentials path and never copied/logged.

## Required local gates

1. Run lightweight tests, full locked Rust suite, exact focused Swift/UI suites,
   then `./Scripts/local-release-gate.sh` from the clean release branch.
2. Create one new bounded output directory with
   `M9_OUTPUT_DIR="$(mktemp -d /private/tmp/teslatlas-m9.XXXXXX)"`, record its
   resolved absolute path, and set
   `DEVELOPER_DIR=/Applications/Xcode-beta.app/Contents/Developer`. Capture
   effective settings, then run these exact lanes from the clean app root:

   ```sh
   xcodebuild -project Teslatlas.xcodeproj -scheme Teslatlas -configuration Release -destination 'generic/platform=iOS' -showBuildSettings > "$M9_OUTPUT_DIR/ios-showBuildSettings.txt"
   xcodebuild -project Teslatlas.xcodeproj -scheme Teslatlas -configuration Release -destination 'generic/platform=macOS,variant=Mac Catalyst' -showBuildSettings > "$M9_OUTPUT_DIR/catalyst-showBuildSettings.txt"
   xcodebuild -project Teslatlas.xcodeproj -scheme Teslatlas -configuration Release -destination 'generic/platform=iOS' -archivePath "$M9_OUTPUT_DIR/Teslatlas-iOS.xcarchive" archive
   xcodebuild -project Teslatlas.xcodeproj -scheme Teslatlas -configuration Release -destination 'generic/platform=macOS,variant=Mac Catalyst' -archivePath "$M9_OUTPUT_DIR/Teslatlas-Catalyst.xcarchive" archive
   ```

   Record SDK/toolchain, commit, destination, and archive hashes.
3. Invoke M8B exactly against both real archives and retain both manifests:

   ```sh
   ./Scripts/audit-release-archive.sh --archive "$M9_OUTPUT_DIR/Teslatlas-iOS.xcarchive" --platform ios --settings "$M9_OUTPUT_DIR/ios-showBuildSettings.txt" --manifest "$M9_OUTPUT_DIR/ios-archive-manifest.json"
   ./Scripts/audit-release-archive.sh --archive "$M9_OUTPUT_DIR/Teslatlas-Catalyst.xcarchive" --platform catalyst --settings "$M9_OUTPUT_DIR/catalyst-showBuildSettings.txt" --manifest "$M9_OUTPUT_DIR/catalyst-archive-manifest.json"
   ```

   Verify strict codesign,
   allow-listed entitlements, App Sandbox/Hardened Runtime where applicable,
   no forbidden exceptions, bundle inventory, symbol stripping, dSYM location
   and UUID match, no dSYM/test/debug/demo/preview/secret/dev payload in `.app`.
4. Install/launch the final iOS build on the paired iPhone. Exercise Rewind,
   five saved places/Habits, drive and charge Session Explorer, Conditions,
   metric replay, all five Shortcuts, Journey Album private/redacted PDF,
   protected-data lock/restart/source switch, Files/save/share/print, Dynamic
   Type, VoiceOver, Reduce Motion, light/dark, and explicit privacy confirmation.
   For the M1C vault assertion, write a safe fixture envelope, lock the physical
   device, verify read returns typed locked/unavailable without key rotation or
   empty-state fallback, unlock, decrypt the exact original envelope, and record
   its on-device protection class plus backup-exclusion attribute.
5. Inspect Album PDFs: pagination, vector/searchable content, gaps, private vs
   redacted route, text/binary/object/image metadata and filenames, photo EXIF/
   GPS removal, accessibility outcome. Once shared, record that app protection
   ends.
6. Sol/max gives final integration-risk approval, then Gemini Pro independently
   reviews the final diff/evidence. Both must approve. No readiness-only result is
   promoted to device/archive/release proof.

## Output

Write one controller receipt with final branch/commit, commands, exact test
denominators, archive/app/dSYM hashes, auditor manifests, device/OS, visual and
accessibility evidence, reviewer verdicts, Hub fingerprint comparison, gaps,
and rollback commit. Release fails on any missing mandatory proof.
