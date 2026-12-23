## RESULT INV-hub-auth
status: done
summary:
- Legacy Owner API is the default: the collector defaults to Legacy and `LegacyAuthConfig` defaults to enabled (`src/runtime/config.rs:645-648`, `:1085-1091`).
- No code guard found that stops Hub refreshing the TeslaMate pair while TeslaMate runs; the only single-owner guards are Hub-internal (flock on the data dir, collector lease).
- The 12 October managed refresh has no receipt; `MASTER_PLAN.md:448` is an authorisation, and row 461 (2026-11-07) still reserves the source stop and refresh handover.
- Refresh ownership is stated three different ways across docs and code header comments (see contradictions).
- Notes file not written (Write tool disabled); findings are in this block.
verification: `rg`, `ls`, `wc -l`, `sed -n` and Read on the paths below (pass); `clean-development doctor` run as the SessionStart hook asked (pass, 0 FAIL lines, WARNs are machine-wide housekeeping); no build, test, network, Tesla or TeslaMate contact; no secrets read.
changes: none
risks:
1. Hub could use or refresh the TeslaMate-derived pair during a TeslaMate run; refresh tokens are single-use, so the second user gets logged out (inferred from `docs/guides/collection-paths.md:42` plus the default-enabled legacy collector).
2. Docs and plan disagree on who refreshes (see contradictions), so an operator cannot tell from the docs which system owns the token.
3. Legacy and Fleet refresh fences are still separate until G2-4 M2 (`MASTER_PLAN.md:413`).
questions_for_g: Should the Hub's first managed refresh be authorised while `MASTER_PLAN.md:468` still says TeslaMate remains refresh owner? Recommend: keep TeslaMate as sole owner until a dated handover row exists that names the stop step.

### Findings

1. exists
- Legacy auth state machine and refresh schedule: `src/auth/legacy_auth/` (10.7k lines; `schedule.rs` holds 28 800 s fallback, 86 400 s ceiling, 300 s retry cap).
- Credential manager: `src/auth/credentials.rs` (2 480 lines), refresh begin/cancel at `:314`, `:335`; tests under `src/auth/credentials/`.
- Fleet OAuth holder and refresh: `src/auth/fleet_credentials.rs` (1 515 lines); `src/api/fleet_api.rs:285` (`refresh`).
- TeslaMate key and token files: `src/auth/legacy_owner_credentials.rs` (978 lines; key at `<data_dir>/secrets/teslamate-encryption.key`, `:52`); envelope decrypt/encrypt in `src/auth/source_token_envelope.rs` (525 lines).
- Recovery bundle including the TeslaMate key: `src/auth/credential_recovery.rs:101`, `:752`.
- Storage: `src/storage/db/legacy_credentials.rs` (873 lines), `src/storage/db/fleet_credentials.rs` (650), collector lease fns at `src/storage/db/maintenance.rs:866`, `:912`, `:944`.
- Process guard: `src/platform/user_lifetime_lock.rs` (flock with identity check).
- Collector auth flow: `src/collection/collector/authentication.rs` (1 834 lines; refresh entry points around `:1100`, `:1119`, `:1576`).
- Import of TeslaMate tokens: `src/import/source_db/direct.rs:121`, `src/import/source_db/importer.rs:734`, `src/import/source_db/reader/credentials.rs`, `src/application/main/migration.rs`.
- Docs: `docs/architecture/security-model.md` (lines 5, 19); `docs/guides/fleet-setup.md` (155-157, 352, 386); `docs/guides/collection-paths.md` (9-14, 30-42); `docs/operations/backup-and-recovery.md` (9, 24, 31-34).
- Plan rows: `/Users/owner/dev/source/teslatlas-service/docs/development/MASTER_PLAN.md` lines 355-358, 371-372, 409-413, 447-448, 461-468.

2. works
- Legacy default: `src/runtime/config.rs:645-648` (CollectorConfig default provider Legacy); `:1085-1091` (LegacyAuthConfig enabled true); test `src/runtime/config/tests.rs:226` asserts it. Method: read.
- Key file modes: `src/auth/legacy_owner_credentials.rs:23-26` (dir 0700, key 0600, key max 16 KiB, cursor key 32 bytes). Method: read.
- Single-Hub guard: `src/platform/user_lifetime_lock.rs:94-145`. Method: read.
- Collector lease functions exist: `src/storage/db/maintenance.rs:866-944`. Method: rg.
- Fleet rotation owner statement: `docs/guides/fleet-setup.md:156-157`. Method: read.
- TODO/FIXME/XXX in `src/auth` and the source-DB credentials reader: none. Method: rg.
- Not run: any build or test; runtime behaviour unconfirmed.

3. broken
- none observed. Every referenced path above was listed or matched; no missing file found in the slice.
- Unverified: whether `src/auth/credentials/rejection_support.rs` is reached from production code (rg `rejection_support` matched one file in `src`); inferred to be the module's own file.

4. dead candidates
- none confirmed.
- Review-round test names (`fix_tests.rs`, `r3_fix_tests.rs`, `supervised_fix2.rs`, `credential_fix_round.rs`) are artefacts by name, not dead; use not checked.
- TeslaMate-named identifiers still in code: `src/runtime/legacy_names.rs` (`teslamate-*/v1` constants), `.teslamate-encryption.previous.key` (`src/auth/legacy_owner_credentials.rs:27`). Plan rows 413 and 453 say these are renamed under C10 in G2-4 M2; not yet done.

5. contradictions
- Refresh owner, four statements:
  - `docs/architecture/security-model.md:19`: resident collector is sole refresh owner (provider credentials).
  - `docs/guides/fleet-setup.md:156-157`: only the resident collector rotates Fleet tokens.
  - `MASTER_PLAN.md:447` and `:468`: TeslaMate remains refresh owner.
  - `docs/guides/collection-paths.md:37-42`: Hub reads the source token at migration and refreshes it automatically; a refresh token is single-use, "Run only one".
- `MASTER_PLAN.md:448` (2026-10-12) authorises "the Hub's first managed refresh on its own grant", which conflicts with the undated standing limit at `:468`.
- `src/auth/credentials.rs:3` header says "Hub owns one encrypted TeslaMate pair"; contradicts `MASTER_PLAN.md:371` ("Never two refresh owners") and `:468`.
- `MASTER_PLAN.md:372` (2026-10-07) requires prompting the user to stop TeslaMate before ownership changes; no matching check found in code (see open questions).

6. open questions
- Did the 12 October managed refresh run? No receipt in the plan after row 448; only the lab receipts under `$TESLATLAS_LAB` could settle it (not read). Inferred: it did not run, because row 461 (2026-11-07) still reserves the source stop and refresh handover.
- Can Hub refresh the legacy pair while TeslaMate runs? No TeslaMate-running or source-stop guard found in `src` (excluding tests). `src/import/source_db/importer.rs:1075` and `src/application/main/control.rs:230` mention a "handover gate"; settle by reading `src/application/main/migration.rs` and the gate code (not read in full).
- Does the legacy collector refresh the pair without any migration step? Settle by reading `src/collection/collector/authentication.rs:1100-1180` and `src/auth/legacy_auth/schedule.rs`.
- At-rest format of Hub-owned tokens (`src/storage/db/legacy_credentials.rs`): not confirmed; inferred to use the TeslaMate-compatible key.
- Doctor output (79 lines) shows "ok cleanup locks: lifecycle: active owner", which conflicts with the hook's "registration failed" text; inferred stale. Worth re-running `clean-development doctor` after the session.
- Neighbouring area: Fleet command proxy docs share the refresh fence; not inspected.
