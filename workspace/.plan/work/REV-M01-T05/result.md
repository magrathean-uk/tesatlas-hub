## RESULT REV-M01-T05
status: done
summary: verdict: approve
reviewed: 3ed2c15ff4f2ca8534857c44825d3cdc88deb814
changes: none
verification: PASS - git diff --stat main...HEAD and diff inspected; shasum -a 256 -c manifest; all three policy gates; gitleaks git --redact --log-opts=main..HEAD --no-banner. Host: <owner-mac>. Cargo not run, as instructed.
risks: cargo check --locked remains for merge verification outside the sandbox
questions_for_g: none
### Findings
- Path check: met under DEC-023. All 71 changed paths comprise 66 admitted paths, provenance-manifest.json, .gitleaks.toml, .gitleaksignore, and the two authorised additions: scripts/name-policy/allow.json and scripts/name-policy/pins.json. No other paths.
- Hash check: met. Manifest SHA-256 starts 51a56eb6a31e; all 66 files match and are tracked, including catalogue-floor.sqlite, catalogue-residue.sqlite and data-backup/data/hub.sqlite.
- Provenance check: met. All 30 new tracked files follow neighbouring classifications: 19 Rust files in hub-original-rust, 10 fixtures in fixture-data-and-facts, and .gitleaks.toml in project-root-material. No odd entries. Gate passes: 1719 tracked files, exactly one classification each.
- Allowlist check: met. .gitleaks.toml extends default rules and allows exactly ^tests/fixtures/credential-pre-upgrade-vectors\.json$, citing m2m/fixtures-provenance.json, whose synthetic_only flag is true. The two added fingerprints target tests.rs lines 1993 and 1999, both JSON test literals containing dummy unsigned tokens. Stale fingerprints for lines 2007 and 2013 are gone.
- DEC-023 check: met. Exactly the two obsolete count entries were removed, seven binary fixture hashes were pinned, and the g24_m2_recovery.rs legacy_names:: reference was listed with its rationale. Strict name policy passes with 0 errors and 0 uncovered matches; repository layout also passes.
- Gitleaks check: met. main..HEAD reports no leaks.
- Required changes: none.
