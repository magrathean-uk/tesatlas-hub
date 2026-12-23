# REV-M01-T02 findings: independent review of V1 (M01-T03)

verdict: changes-required
reviewed: cf3aae2eb07f7c9613d9f7db18806aba802f240955ca3651ad8eb8070a1e7d5a

Reviewer: Claude Opus (other family; writer Codex gpt-6.1-sol), fresh context, read-only.
Snapshot: `$L/v7/G2-4/M2-prep/part-V1/m2v1g/round-1/snapshot` (S below = `snapshot/hub/src`).
Tree hash recomputed from `snapshot.sha256.json` with the `m-snapshot.py` algorithm and from disk: both `cf3aae2e...7e5a`, 1,273 files, 0 mismatches. Spec copies C10 r11 (`4b532db3...`) and X8 amendment (`3c13c139...`) match the sheet's sha256.

## Numbered gaps

1. **M row selection `g24_m2_recovery::` (4 tests) never ran on m2v1g; no coordinator test run exists for round 7.**
   - Where: `$L/tmp/m2v1g-writer/test-components-251.log` holds `g24_m2_e` 10, `g24_m2_k` 9, `g24_m2_m` 20, `g24_m2_s` 29 (68). `g24_m1_suffix` 2 passed in `test-ledger-246.log`. `g24_m2_recovery::` occurs only in the listing logs (`test-list-*.log`, newest `test-list-257.log`), never in a run. V1 edited `S/auth/credential_recovery/tests/g24_m2_recovery.rs` (+9) and `S/auth/credential_recovery.rs`.
   - Clause: checklist M row (`g24_m2_m::` = 20; `g24_m2_recovery::` = 4); DEC-026 ("focused E, K, S and M selections in m2v1g must still pass"); DEC-020 consequence (part-check S rerun on m2v1g).
   - Problem: every count is from the writer's logs. The part-check V1 runs at 10:25 and 10:29 are audit-only, and `report.json` marks the night suite, the full library suite and the coordinator audit as pending.
   - Required fix: the coordinator runs, out of sandbox on the frozen tree, V1 43, C5 4, E 10, K 9, S 29 + suffix 2, M 20 + recovery 4, Fleet API 29 and the 190 ledger entries, then records the logs.

2. **The intermittent failures are wider than GAP-FIXTURE-OPEN-INTERMITTENT states, and the fixture design is not isolated.**
   - Evidence: the full Legacy run `test-ledger-233.log` (lines 1414-1432) failed 4 tests with three different signatures:
     - `auth::credentials::tests::hub_source_db_store_refreshes_and_reopens_with_the_successor` panicked at `credentials/tests.rs:152` with `Auth(SignedOut { reason: StoredPairInvalid })`;
     - `post_send_refresh_failure_is_terminal_until_explicit_new_credentials` failed the `refresh_now` outcome assertion at `tests.rs:312`;
     - `runtime_replacement_after_refresh_receipt_begin_cancels_before_token_post` failed the same kind of assertion at `tests.rs:247`;
     - `c5_r3_01_k2_a_completed_unrotated_refresh_is_no_obligation_after_a_restart` failed the fixture open at `credential_vault/fixtures.rs:113` (`credential_store_unavailable`).
   - The full Collector run `test-ledger-247.log` failed 5 more (ct33 restart, imported legacy pair refresh, observer, open-drive close, sleeping car). All 9 passed only in focused reruns (`test-legacy-238.log`, `test-collector-249.log`), and the report counts them as passes.
   - Fixture flaws:
     - `fixtures.rs:28` keeps a process-global `VAULTS` registry of `Weak<CredentialVault>` keyed by data path. `open_fixture_vault` checks it (`:110`), opens without holding the registry lock (`:111-113`) and inserts afterwards (`:114`), so the check and the open race.
     - `CredentialVault::open` registers every test vault (`credential_vault.rs:311`).
     - The fixture vault opens on an independent `HubStore::initialize` handle with a fixed clock (`now_ms` 1,800,000,000,000; `fixtures.rs:111-113`). Managers open their own vault on the test's store with the real clock (`credentials.rs:591`, `:617`). Lazy helpers then reach the registry from any thread (`auth_state.rs:308` `test_legacy_vault`).
   - Consequences: a test can hold two live vaults, each with its own credential connection and counters, on one database. A "restart" can silently reuse the previous live vault. A reopen can race a vault whose last `Arc` is being dropped on a detached exchange thread.
   - Judgement: the fixture-open failure is a test-isolation flaw. Production builds one manager per collector command (`terrain.rs:155`, `:414`, `:478`; `fleet_setup.rs:46`), and the shared take flag blocks a second credential connection on one store. The three outcome failures (`tests.rs:152`, `:247`, `:312`) are not root-caused, so a product race is not excluded.
   - Clause: sheet 6.11 (fixture lifecycle: everything dropped before the target opens; independent previous-process store), 5.3, R55.
   - Required fix:
     - make the registry atomic, or pass the vault explicitly;
     - never open a second vault on a database that has a live one, and use one clock source;
     - report every failure signature;
     - get clean repeated full Legacy and Collector selections out of sandbox (for example 10 runs each) before acceptance.

3. **An unlogged C5 assertion adaptation has a self-referential expected value.**
   - Where: `S/auth/credentials/tests.rs:504`, test `production_constructors_take_the_endpoint_and_key_the_fence_by_the_stored_bytes` (`:452`).
   - Problem: the expected value changed from `expected_generation`, an independent OLD-G derived from the stored bytes, to `managed.generation()`. `input_generation` is itself `managed.generation()` (`:503`), so the assertion always passes. The adaptation is missing from `report.json` `c5_adaptations` (7 entries, none in this file).
   - Clause: DEC-028 item 1 (adapt only the expected value, and list each adaptation by file:line and clause); sheet 6.12.
   - Required fix:
     - list it under DEC-028.1(a) / C10 R28;
     - compare against an independent value, such as the generation the seed returned or `stored_generation` read at `:491-494`, not the manager's own getter.
   - The adjacent `:505` change (dropping `Some(...)`) is a permitted type adaptation.

4. **The manager constructors open their own vault instead of taking one.**
   - Where:
     - Fleet: `FleetAuthManager::from_store_for_supervised_start` (`S/auth/fleet_credentials.rs:469-486`) and `from_store_for_admitted_user` (`:504-520`);
     - Legacy: `credentials.rs:585-601` and `:611-627`.
   - Problem: each takes a `HubStore` and calls `CredentialVault::open` itself. `take_credential_connection` (`credential_pairs.rs:395-399`) never releases the flag after a successful take; no `Drop` resets it. A second construction on the same store in one process therefore fails permanently with `CredentialConnectionTaken`, and one on an independent handle would create a second credential connection. "One vault per admitted process" holds only because callers construct exactly one manager.
   - Clause: sheet 1.4 ("the `FleetAuthManager::from_store*` constructors take the vault"); R55 (one per admitted process, `Arc`-shared); sheet 2.4 (the facade opens once).
   - Required fix: constructors take `Arc<CredentialVault>` (or the entry) and the caller opens it once. Alternatively, the coordinator rules that the per-constructor open is transitional until V2 wires the facade and records it as TRANSITIONAL.

5. **The file:line logging of outside-section-4 edits is stale or whole-file.**
   - Problem: `outside_section_4_edits` entries carry `line_basis` `inherited_round_4` or `containing_file_pending_coordinator_snapshot`. The `credential_pairs.rs` entry lists lines 753-1177, but in the snapshot the counted-commit hooks sit at about 788, 947, 1082, 1214, 1252, 1316, 1362 and 2054. Other entries give `[1, N]`.
   - Two edits are logged only under the generic `compiler_follow_through` requirement:
     - the R61 refresh-owner demotion added to C5's constructor (`credentials.rs:678`);
     - the nine new production S helpers (`credential_pairs.rs:388-394`, `:597-665`), logged under one grouped requirement.
   - Clause: DEC-026 and DEC-027 (each edit logged with requirement and file:line); sheet 7.
   - Required fix: regenerate the per-edit lines against the snapshot and log the R61 demotion under R61. Path coverage itself is complete (gap 0 in step 1).

6. **The CT103 cut-point probe is a duplicate (low).**
   - Where: `credential_pairs.rs:~1933` (test-only) re-implements the accepted probe (`:1816-1868`) instead of adding one callback to it.
   - Status: the logic matches today, apart from the test probe-event hooks. A future change to the accepted probe would not reach the copy that CT103 exercises.
   - Clause: sheet 3.5 item 3 ("otherwise identical to the probe").
   - Required fix: share one body with a test-only cut hook, or record the duplication as accepted.

## Step 1: scope (met at path level)

- `changed-files.json`: 70 modified, 9 added.
- 72 paths are logged in `outside_section_4_edits` (more than needed; no logged path is unchanged).
- The 7 unlogged paths are the section 4 new vault files: `credential_vault.rs`, `types.rs`, `entry.rs`, `fixtures.rs`, `tests.rs` and its children `tests/admitted.rs` and `tests/power.rs`.
- Unlogged changes: none. Line accuracy is gap 5.

## Step 2: delta against the V1 lens

- **Lock discipline: met.**
  - Vault functions are synchronous on one `std::sync::Mutex` (`credential_vault.rs:240`). There is no `.await` under it and no call into a manager from inside it.
  - Locked helpers (`reserve`, `rotate_locked`, `phase_b`) take `&mut VaultState` and never re-lock.
  - Managers call the vault while holding their own lock (`owner_supervision.rs` `manager.lock().await.collector_credential_identity()`), so the order is manager lock, then vault lock.
  - The second lock, `keys: RwLock` (`:241`), is always taken after the mutex. In `load` (`:386-388`) its read guard outlives the mutex only while decrypting. No cycle exists.
- **Persist-before-use and retry timing: met.**
  - `persist_refreshed` (`:484-513`) refuses a non-canonical successor before the lock. It answers `AlreadyComplete` after a barrier with no reservation or seal. Otherwise it computes R74 candidates, reserves (R22), seals with the caller's output generation and the input row's origin and owner, runs R31 and returns after the barrier.
  - C5 draws one UUID v4 per successor (`legacy_auth/attempt.rs:539`) and reuses it on retries.
  - The reread maps "stored is input or successor" to `StillInput`, so the retry is R31 itself (X8 R24).
- **Durability barriers and power cuts: met in code and tests.**
  - Open runs, in order: sensitive access, probe (read-only on failure), exclusion, keyring file and directory barriers (`:294`, `:334-342`), then Phase B (`:299`).
  - Counted commits increment in the before-commit closures (`:463`, `:510`, `:569`, `:593`, `:620`, `:727`; Phase B `:359`).
  - The begin barrier failure cancels via R32 (`:464-468`).
  - Tests: CT88 `tests.rs:630`, CT92 `tests/power.rs:76`, CT103 `tests.rs:570` and `:682`.
- **Rotation during refresh: met.** A completion seals under the key current at lock time (`:504-508`). CT70 (`tests.rs:494-517`) proves the order with the request, acquire and release seam, including `rotation_finished` before the completion acquires.
- **Secret scrubbing: met.**
  - `WireSecret` (`fleet_api.rs:1478-1532`): exact-length copy in `visit_str` and `visit_borrowed_str`, move in `visit_string`, `Zeroize`, redacted `Debug`.
  - Hand-written seeded visitor; decode errors reduced to `InvalidResponse`; tokens moved by `mem::take` into constructors that wrap immediately (`:121`, `:149`).
  - The request body copy (`:297-298`) is the KL7 fallback: `bytes` is not a direct dependency and `Cargo.toml` is frozen.
  - Empty secrets: `ProviderSecrets::new` already drops empty strings (`owner_api/provider_secrets.rs:107`; unchanged).
  - `CredentialStoreError` and `CredentialPlain` `Debug` print codes and lengths only (`credential_vault.rs:50-59`, `:131-138`).
- **R55 S delta: logged; within DEC-020.1 as widened by DEC-026 and DEC-027.**
  - Before-commit hooks and `StoreError::CredentialCommit` at every counted COMMIT (`credential_pairs.rs` hunks at 785, 944, 1079, 1211, 1249, 1313, 1359, 2051; `errors.rs:61-62`).
  - `reseal_credential_pairs` (3.5.2), the K insertion `load_keyring_read_only` (`credential_keys.rs:349-359`, 3.5.1), the vector insert and the CT21 `query_only` control (test-only).
  - Beyond DEC-020.1, admitted by DEC-026 and DEC-027: nine production read and check helpers (`:388-394`, `:597-665`), test-only power and probe hooks in S, and one test-only hook in E (`credential_envelope.rs:409`).
  - M forwards the R22 callback (`credential_migration.rs:454`, `:510-517`, `:770`).
- **C5 tests: met except gap 3.**
  - t30 (`refresh_tests.rs:1037`), t32 (`:1145`, calls the CT96 barrier variant), t77 (`:1965`) and t87 (`:2227`) gain the X8 section 4 assertions only.
  - The 7 listed `c5_adaptations` match their clauses: `fix_tests.rs:2161` and `:2633` (Unbound to Bound, DEC-028.1a); `supervised_restart.rs:1127` and `:1152` (DEC-028.1a); `fix_tests.rs:287` and `:1521`; `r3_fix_tests.rs:151` (DEC-028.1b).
  - The other C5 test edits replace stub expressions without changing the expected values.

## Step 3: sheet section 6

1. Rotation resume never fails an open: **met**. `credential_vault.rs:304-309`; a store error is recorded and the vault stays writable; `DurabilityUnavailable` makes it read-only; an undecodable row returns an error from `rotate_locked` that is recorded. Tests CT20 `tests.rs:233`, CT21 `:292`, CT88 `:630`.
2. Keyring proof before any mutation: **met**. `:294` runs whenever a keyring exists, independent of exclusion. R36 is exempt from exclusion (`:712` uses `writable(false)`); only a forced rotation needs exclusion (`:720`).
3. WAL scrub after rotation: **met**. `:603` covers open-time completion and records no migration scrub state.
4. CT22 tests V1's own trigger: **met**. `reserve` `:521-523`; test `tests.rs:322-341` covers 2^31 - 2 and 2^31, four reservations, and the receipt kept.
5. CT70 lock ordering: **met**. `tests.rs:494-517`.
6. CT19 merged barrier order: **met**. `tests/admitted.rs:107`; a fence and an attempt are seeded (`fixtures.rs:95`) and checked unchanged (`admitted.rs:114`). The `reservation_barrier` label is noted after S's internal barrier returns.
7. R36 handover: **met in code** (`credential_vault.rs:711-729`). The cases with an opaque fence and a NULL or migrated origin were not individually confirmed by this review.
8. Counted-COMMIT accounting: **met**. The mutex covers open, probe and Phase B (`:261-310`); the reseal hook runs inside the hold (`:593-596`); there are no production hooks.
9. CT97 phase 3, zero closing calls: **met**. `tests.rs:394`; `refresh_tests.rs:994`.
10. Construction: **met**. `VaultOptions::default()` in production (`entry.rs:16`, `credentials.rs:591`, `:617`, `fleet_credentials.rs:482`, `:517`); the observer path keeps the admission preflight (`credentials.rs:611-617`).
11. Fleet fixture lifecycle: **not met**. See gap 2 (`fixtures.rs:101-115` reuses a live registered vault).
12. C5 code stays C5's: **not met**. See gap 3.
    - Met parts: the cached generation comes from the constructor's load (`credentials.rs:675-677`, `:799`); restore wraps `restore_from_facts`; the non-admitted effective auth follows X8 section 7 (`legacy_auth/effective.rs`).
13. Exact selector count: **met**. 30 + 12 + 1 `#[test]` = 43; `test-v1-250.log` 43 passed.
14. Compile first: **met** (writer's `compiler-r7.json`: 0 errors, 316 warnings, no positive per-file delta).

## Step 4: tests (from the logs; writer-run, see gap 1)

| Selection | Log | Result |
|---|---|---|
| V1 | `test-v1-250.log` | 43 / 0 |
| C5 | `test-c5-256.log` | 4 / 0 |
| Fleet API | `test-fleet-api-252.log` | 29 / 0 |
| E, K, M, S | `test-components-251.log` | 68 / 0 (E 10, K 9, M 20, S 29) |
| S suffix | in `test-ledger-246.log` | 2 ok |
| M recovery | none | missing (gap 1) |
| Ledger Legacy | `test-ledger-233.log` | 159 / 4; rerun 4 / 0 (gap 2) |
| Ledger Fleet | | 19 / 0 |
| Ledger State | | 122 / 0 |
| Ledger Stream | | 164 / 0 |
| Ledger Collector | `test-ledger-247.log` | 705 / 5 / 1 ignored; rerun 5 / 0 (gap 2) |
| Ledger Storage | `test-ledger-246.log` | 538 / 3 / 1 |

- Ledger: 190 V1 entries, all passed in the end (with reruns).
- The 3 Storage failures (`source_db_legacy_token_store_zeroizes_ciphertext`, `source_db_token_import_loads_and_reopens_as_one_row`, `source_db_token_replacement_is_atomic_and_refresh_schedule_is_strict`, all in `storage/db/tests/database_and_migrations.rs:287-301`, a file V1 did not change) are named in the ledger's V2 list and absent from its V1 list. They are V2's.
- CT21 against DEC-036 item 1: **met**.
  - Step 1 (disk full on keyring write) passes through K's thread-local fault.
  - Step 2 (`tests.rs:300-311`) arms `set_test_query_only(true)` on the credential connection (`credential_pairs.rs` test control) immediately before the reseal. It asserts `SQLITE_READONLY` recorded, the row still under the preceding key and readable, and the keyring still rotating.
  - The control is lifted (`:311`), and the next open completes the rotation (`:315-316`).

## Step 5: fence

- My audit-only run (`part-check-audit-V1.txt` here; logs `part-check-logs/V1-20261109T103207Z-22257`): **CLEAN, 0 open**. 8 rollouts; 5,779 dispositioned; dispositions sha256 `0ed3fe89...2b35`. This matches CLS-V1 and DEC-038.
- 36 dispositions sampled (`disposition-sample.txt` here): every rollout and every class (ruled DEC-019, DEC-020 item 3, DEC-030 and their combinations; resolved-safe; path-mention). Each record's workspace paths are only the root cwd, the lock wrapper, `.plan/work/M01-T02/` or `.plan/DECISIONS.md`. The two path-mention records (535, 968) are lock-wrapper refusal output, as DEC-038 confirms. The resolved-safe unverifiable items carry no workspace path. **All consistent.**
- Snapshot fence scan: 79 hit records, all `identity` (70 "sha256 differs from base record", 9 "not in base record"). The path set equals `changed-files.json` exactly. There is no path, symlink or content hit.

## Fixture-open judgement (round 7 additional item)

Test-isolation flaw: the global registry, a non-atomic lookup and open, a second store handle and a second clock (gap 2). Not a demonstrated product defect. The three non-open C5 failures in the same run are unexplained, and acceptance should wait for clean repeated full runs.
