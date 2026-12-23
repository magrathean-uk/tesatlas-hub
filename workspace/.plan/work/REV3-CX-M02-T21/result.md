## RESULT REV3-CX-M02-T21
status: done
summary:
verdict: changes-required
reviewed: baaed40
Prior findings 1 and 3 are closed; finding 2 retains a markerless-start gap. One release-build restriction is incomplete.
The read-only sandbox prevented writing findings.md and progress.md; the review is returned below.
changes: none
verification: PASS frozen HEAD, clean tree and git diff --check; inspected both requested ranges and supporting paths; no builds or tests run
risks: markerless catalogue loss; release-profile doubles with debug assertions enabled; execution evidence supplied by coordinator
questions_for_g: none
### Findings

All code paths are relative to the Hub repository.

1. **Blocking: an absent marker still permits a previously configured installation to become fresh.**
   `src/storage/setup_marker.rs:120` accepts marker absence without checking surviving configured-state evidence. `src/application/main/dispatch.rs:1322` then initialises the catalogue before classifying the installation; the legacy marker is written only after full admission at `dispatch.rs:1398`.
   A pre-change installation with zero cadence, a stored login and a surviving `secrets/credential-keys`, whose catalogue disappears before its first upgraded start, passes preflight as idle. Serve creates a new catalogue and installation identity, then admits it idle. Direct Serve also reinitialises a zero-byte catalogue. Losing the marker together with the catalogue recreates this gap.
   **Smallest fix:** inspect legacy state before initialisation. Refuse fresh admission when a missing or empty catalogue accompanies surviving configured-state evidence, including the credential keyring; backfill the marker from an intact legacy catalogue.
   **Regression:** simulate that pre-marker signed-in installation, then separately remove, truncate and replace its catalogue with an empty catalogue. Require refusal without creating or changing catalogue identity. Repeat after marker loss. Existing marker tests retain the marker throughout and miss these cases.

2. **Blocking against DEC-116 condition 4: the guard forbids disabled debug assertions, rather than release-profile doubles.**
   `src/api/owner_api.rs:223` permits `journey-doubles` whenever `debug_assertions` is true. A build requested as `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo build --locked --release --features journey-doubles --bin teslatlas-hub` satisfies that guard. Its executable contains the doubles module and the `TESLATLAS_HUB_JOURNEY_DOUBLES` switch, including the replacement anchor, time probe, confirmation and HTTP Owner API override.
   **Smallest fix:** reject the feature in the release profile independently of debug assertions.
   **Regression:** an actual negative release-profile build with the feature and debug assertions enabled must fail. `tests/fresh_install_journey.rs:695` currently checks dependency resolution, source text and the HTTPS parser in the test build. It neither compiles a release executable nor detects this counterexample. The command above was not run in this review.

| Prior finding | Ruling | Would the regression detect reverting the repair? |
| --- | --- | --- |
| 1. Setup leaves collection disabled | **Closed.** Setup persists the interval and synchronously reloads the shared collector slot before replying. | Yes. The journey checks the written interval, reply, lease and durable observation. Reverting persistence or reload breaks those checks. |
| 2. Catalogue loss becomes first use | **Not closed across markerless migration.** Present-marker protection works for missing, empty and different-installation catalogues. | Yes for the covered marker repairs; the markerless cases above are uncovered. |
| 3. Required binary transition untested | **Closed.** The journey runs the real binary through idle, window opening, sign-in, collection, closure and a configured restart. It writes only the initial default configuration and performs no import. | Yes. Its interval and collection assertions reject the round-2 behaviour. |

For finding 1, a configuration failure returns refusal after the login, car and marker have been stored. Before rename, the old interval remains; a directory-sync failure after rename can leave the new interval persisted while the slot remains unchanged. A retry in the running service can complete the operation; stopping while the persisted interval remains zero leaves startup refused. Reload itself is an infallible memory assignment; subsequent collector-start failures are asynchronous and retried by the supervisor. The served `config_sha256` remains the startup digest until the next start, as the author reports.

For finding 2, deleting only the marker does not hide a healthy configured catalogue. A present marker prevents idle classification; malformed markers and installation-id mismatches refuse. The marker is unauthenticated, but a matching forged marker still leads through full admission. No additional marker-authentication hardening is requested.

For the feature boundary, the self dev-dependency and lockfile edge do not enable doubles in ordinary builds. Without the feature, the new module, environment reader and HTTP override are excluded by `cfg`; no new runtime flag, configuration key or command activates them. The release-profile exception is finding 2 above.

DEC-119 is correct: the only production exclusion change is `TMUTIL_RUN_LIMIT` from 10 to 30 seconds. Both exclusion commands must still succeed before key creation; timeout or failure refuses sign-in without storing a key or credential pair. The new focused tests cover the limit and refusal behaviour.

No copied or adapted foreign code or new foreign attribution was identified in the reviewed changes. TeslaMate source was not opened.
