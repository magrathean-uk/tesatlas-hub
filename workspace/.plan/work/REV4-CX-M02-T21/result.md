## RESULT REV4-CX-M02-T21
status: done
summary:
verdict: changes-required
reviewed: 56464d8
Point (a) remains open for a schema-empty SQLite replacement; point (b) is closed.
Read-only sandbox prevents writing findings.md and progress.md; findings follow here.
changes: none
verification: PASS frozen HEAD, clean tree and git diff --check baaed40...56464d8; inspected source and recorded logs; no builds or tests run
risks: catalogue identity replacement; orphan keyring can block a fresh installation
questions_for_g: none
### Findings

1. **Blocking - (a) not closed:** `hub/src/storage/setup_marker.rs:185` ignores read-only opening errors despite a surviving keyring.
   A non-zero, schema-empty SQLite replacement has application_id=0 and user_version=0. Preflight refuses it, but direct Serve reaches initialisation, creates the schema and assigns a new installation identity.
   **Smallest fix:** recognise and refuse this empty replacement before initialisation, preserve supported intact catalogues, and add the case to both entry-point regressions.

The existing regression detects reverting (a), corroborated by its recorded failing-first run. It covers missing, zero-length and fully initialised empty replacements, with marker absence and marker loss. Its replacement uses `HubStore::initialize`, so it misses the schema-empty case above. Backfilling an intact current catalogue correctly records its installation id before initialisation.

**(b) closed:** `hub/build.rs:8` refuses the feature independently of debug assertions. Cargo supplies `PROFILE` according to profile inheritance, so another release-derived profile or an inherited caller value of `PROFILE` does not bypass it. [Cargo environment documentation](https://doc.rust-lang.org/cargo/reference/environment-variables.html)

Workspace and dependency builds retain this package’s build script. The manifest has neither `build = false` nor the `links` declaration required for Cargo’s build-script override mechanism. No remaining bypass was identified in these supported Cargo paths. [Cargo build-script documentation](https://doc.rust-lang.org/cargo/reference/build-scripts.html#overriding-build-scripts)

The source-text assertion at `hub/tests/fresh_install_journey.rs:808`, together with the recorded negative release and inherited-profile builds and successful plain release build, adequately protects this bounded repair. Reverting the guard fails the assertion and makes the negative builds unexpectedly succeed.

**Fresh-install consequence:** yes, a crash after key publication but before pair commit, or failed best-effort cleanup, can strand a genuinely fresh installation after restart. Retrying start cannot recover it automatically. Recovery requires stopping the service, retaining the files, confirming the catalogue was never configured and contains no credential pair, then moving the orphan keyring aside and retrying sign-in. Actual catalogue loss requires restoration.

No copied or adapted foreign code or new foreign attribution marker was identified in the fix-up. TeslaMate source was not opened.
