## RESULT INV-app
status: done
summary: Read-only inventory of app/ at 401b79c7 is complete. Targets, Rust core and FFI, storekit, release docs and rename status are mapped with paths. Main issues: release state contradicts itself between README and release index, the project is at 6.6 with no 6.6 doc, and one referenced script is missing.
changes: none in repo; notes written to /Users/owner/dev/source/teslatlas-service/.plan/work/INV-app/notes.md
verification: git log -1 and git status --short (pass, clean); shasum -a 256 on four header copies (pass, identical); rg and grep reads of pbxproj, Cargo.toml, storekit and docs (pass); no asc, xcodebuild, cargo or test runs (per brief)
risks: release-state contradiction could mislead the App and ASC plan; the 392 dead-candidate count is a weak heuristic; Hub schema migrations may still be needed for upgrades (inferred)
questions_for_g: Which release state is current, README (6.0.1 in draft) or docs/releases (6.1 (32) WAITING_FOR_REVIEW)? Should Hub-era schema migrations v24 and v25 stay in the core?
### Findings
1. exists: see notes.md section "Targets", "Rust core", "Swift app", "Commerce"; key paths app/Teslatlas.xcodeproj/project.pbxproj:640-810; app/teslatlas-core/Cargo.toml:2-12; app/teslatlas-core/src/c_ffi.rs:102-103; app/Teslatlas/Teslatlas.storekit:18-20, 111.
2. works: git status clean at HEAD 401b79c7; four identical header copies (sha256 prefix f719a679a621); no Hub identifiers in Swift (rg -w); 5 synchronised root groups (grep -c); missing Scripts/repair-localizations.py referenced at Scripts/check-source-rules.sh:387.
3. broken: Scripts/repair-localizations.py missing but referenced at Scripts/check-source-rules.sh:387; behaviour of that gate not read.
4. dead candidates: 392 of 750 Swift files with no basename reference (weak heuristic), e.g. Teslatlas/Core/Models/VehicleCatalog.swift, Teslatlas/Core/UserDefaultsKeys.swift; duplicate headers under Teslatlas/ and teslatlas-core/; none for TODO or FIXME in Swift or teslatlas-core/src.
5. contradictions: README.md:74-79 vs docs/releases/README.md:3-10 and docs/releases/v6.1-ios.md:7-8 (release state); pbxproj MARKETING_VERSION 6.6 vs release index top 6.1 (32) and docs/releases/v6.5-ios.md:3; README title "Tesatlas" vs Teslatlas paths, bundle IDs and storekit IDs; README Hub-removed claim vs migrations.rs:489-494 Hub schema.
6. open questions: release state (ASC readback); 6.6 version origin (git log -S MARKETING_VERSION); TESLATLAS_DISPLAY_NAME value (grep pbxproj); Localizable_all_languages.csv consumers (Scripts/test_lint_localizations.py); yearly storekit product status; true-unused Swift files (type-level analysis); neighbouring hub/ tree not inspected.
