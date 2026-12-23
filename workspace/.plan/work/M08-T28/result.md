## RESULT M08-T28
status: partial
summary: Scratch of DevelopmentEventLogTests moved to the private test volume (canonical path), lab variable and the rename:keep line removed, all assertions unchanged, skips with a plain reason when the volume is missing. The focused run is NOT RUN: the day lane hold DEC-231 refused it (exit 75), and an earlier run (job j2) died with exit 247 before producing a result bundle. Commit 846a516d. Gates pass.
changes: macos/TesatlasHubApp/TesatlasHubAppTests/DevelopmentEventLogTests.swift
verification: grep for TESATLAS_LAB or TESLATLAS_LAB in the app tests prints nothing (pass); verify-repository-layout, verify-provenance, verify-own-code and verify-name-policy --strict pass; scripts/test-macos-appkit-focused.sh DevelopmentEventLogTests NOT RUN (hold DEC-231, exit 75); no counts available
risks: the class has not run on the volume, so no pass or no-skip evidence yet; job j2's exit 247 is unexplained and may be linked to the host hold
questions_for_g: none
