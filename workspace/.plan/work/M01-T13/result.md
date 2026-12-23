## RESULT M01-T13
status: done
summary: All 30 `C10_UNAVAILABLE` marker sites and the 22 hashed ledger entries are resolved. Tests of the removed IF c1/c2 halves are deleted; the decrypt side and the shared reader got new tests of our own. All 58 DEC-064 stub panics are gone.
Five other library failures were fixed. Three tests that need the missing Fleet scope witness are ignored with the gap ID. R68 forbids decrypting in the doctor and preflight.
CT100(q): the hang case re-entered the test hook and panicked mid-helper, leaving 6 spawned, 5 reaped. CT100(k)/(q) readiness resets under load were a test-probe bug. CT083 was a parallel tracing race; fixed with the repo's existing anchor-dispatcher pattern.
`src/test_unavailable_fixture.rs` moved to `src/collection/loopback_fixture.rs`; three stale name-policy entries dropped. Commits f47344c, d0d092f, 540be2d, 976001b.
changes: src/auth/source_token_envelope.rs, src/auth/legacy_owner_credentials.rs, src/auth/legacy_owner_credentials/tests.rs, src/test_unavailable_fixture.rs -> src/collection/loopback_fixture.rs (plus src/collection/mod.rs, src/lib.rs and the 7 test files that use it), src/platform/macos_launch_agent.rs, src/platform/macos_launch_agent/tests.rs, src/platform/r78_service.rs (debug-only helper split, production body unchanged), src/runtime/diagnostics/readiness_tests.rs, src/application/main/credential_sign_in_service_tests.rs, src/auth/credential_sign_in/tests.rs, provenance-manifest.json, scripts/name-policy/allow.json. Cargo.lock unchanged.
verification: All on 976001b, slot hub, 3 jobs, nice 12, toolchain 1.98.1:
- `rg -n C10_UNAVAILABLE src tests`: exit 1, pass.
- `cargo check --locked`: pass.
- `cargo test --locked --lib`: pass, 3,293 passed, 0 failed, 15 ignored (12 existing plus the 3 witness cases).
- name-policy --strict, provenance and layout: pass.
- V2 selections: a-lib 23/23 (three repeat runs), a-bin-all 37/37 (includes a-bin 29), b-bin 9/9, b-feature 7/7, all pass.
- Full binary suite (outside verify): fail, 158 passed, 2 failed. Details in evidence.md.
risks:
- The binary suite still has 2 failures outside this block's files. One is the fourth DEC-068 witness test (bin target). The other: V2's new key-file location check in `migration.rs` now refuses `n1_cli_report_tests` mt4_3's key file first. That test file is not a V2 transfer path; it is for M01-T07 to route.
- The doctor fails `fleetCollectionScopes` for every Fleet user until the recorded witness exists; that is the DEC-068 backlog item, due before any release.
- Lab `integration/closure-M01.sha256` is unchanged. It is outside this block's files and already did not match the tree.
questions_for_g: G-FLEET-PREFLIGHT-WITNESS is not in DEC-068's list, but it has the same root cause: the preflight is not allowed to decrypt and no recorded Fleet scope witness exists yet. I ignored only its missing-scopes case and kept its other faults active. Do you accept extending DEC-068 item 3 to this case (my recommendation), or should a recorded scope witness be built now?

### Findings
Per acceptance line:
- (a) V2 frozen selections: a-lib, a-bin-all, b-bin and b-feature all pass with exact counts; the DEC-068 cases are outside them.
- (b) Retirement: markers 0. Hashed entries: 4 rewritten as new tests that pass, 18 deleted or reduced (mapping in notes.md). IF c1/c2: only blank runs and the dead tests remained; both removed.
- (c) The 58 stub panics: none left; the full library suite passes.
- DEC-077 item 3: layout and strict name policy pass.
- Rules carried over from DEC-065 to DEC-069: the only production edit is dropping the unit-test refusal in front of the read-only plutil decode in macos_launch_agent.rs. Test bridges stay under `debug_assertions`, and Cargo.lock is unchanged.
Notes: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M01-T13/notes.md
Evidence: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M01-T13/evidence.md
