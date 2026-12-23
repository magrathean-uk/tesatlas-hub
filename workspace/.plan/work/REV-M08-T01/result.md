## RESULT REV-M08-T01
status: done
summary: verdict: changes-required
reviewed: f08e260
Prior findings 1 and 3 fixed; finding 2 remains partly unresolved.
changes: none; sandbox prevents writing findings.md
verification: frozen diff and factual checks completed; provenance PASS; diff --check PASS; strict naming FAIL solely on the excluded stale entry; doctor FAIL on dead/unverifiable lifecycle-lock owner, no repairs
risks: findings returned here only; no builds run
questions_for_g: none
### Findings
1. Blocking - `docs/operations/beta-side-by-side.md:9-11,71-75`: the draft permits import before M02 lands and promises credentials are never read. At the frozen commit, the Mac import flow still extracts the source encryption key (`SourceDiscovery.swift:72-94`) and writes it locally (`SourceServerImporter.swift:494-498`). Required fix: mark credential-free import as planned and prohibit executing that flow until the relevant M02 import and Mac-app guards are implemented, tested and independently approved.
2. Non-blocking - `docs/operations/beta-side-by-side.md:30-33`: opening the app is described as starting its LaunchAgent. The frozen installation guide requires configuration and an explicit **Start Hub** action (`docs/guides/install-macos.md:13-24`). Required fix: document that sequence and distinguish any future beta startup behaviour as planned.
3. Rule 1 check - no copied/adapted-source indicators or attribution markers found in the requested diff. No TeslaMate source opened.
