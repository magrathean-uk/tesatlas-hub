# REV-M05-OWN: own-code check under DEC-070 rule 1 (M05-T03)

- Task: M05-T03, read-only. Reviewer: Claude Opus 5.5 (seat claude-5), the other vendor to the Codex-written hub code.
- Frozen hub commit: `4f98f221feebb1e8847713043ebdd81c4149fa95` (branch `task/M01-T05-admit-ekms`), read in a detached worktree at `/Volumes/4TB/dev/worktrees/hub/ro-M05-T03`. No builds, no hub writes.
- Scope run now (proposal REPLAN-DEC070 section 3): areas 11, 13, (d), (e) and the rule-1 exclusion areas 9, 10, 12, 14. Area 8 is deferred to the M01-T07 lens (noted below, not judged here).
- Method: TeslaMate source was never opened (rule 1). The lens is the DEC-071 one: code that tracks another project's structure, upstream-attribution or "ported/adapted/translated from" markers, and constants that no documented behaviour, database schema or public interface explains. Steps: a tree-wide marker scan (src, protocol, macos, scripts, tests, fixtures); comment extraction from every non-test file in scope; a scan of all read SQL for computed or dashboard-style expressions; targeted reads of the logic and constants of each area. Evidence: `evidence.md` beside this file.

## Verdict

PASS with one low finding. No TeslaMate code copied, translated or adapted was found in the checked areas, and no marker anywhere in the tree at 4f98f22 attributes code to TeslaMate (the one file naming the same author attributes the separate Tesla Auth project, item 2 below). One comment in area 12 cites the source application's UI implementation and should be reworded (F1). No area needs a code rewrite.

## Findings

| id | severity | area | location | finding | action |
|---|---|---|---|---|---|
| F1 | low | 12 | `src/import/source_db/projection.rs:1577-1578` | The comment "Its own UI log multiplies by 1000 for Wh/km" cites the source application's UI implementation as the reason for the conversion. The code is a plain unit conversion (kWh/km to Wh/km, values in (0, 1) read as kWh/km), explained by units and the schema column, so the code is own; the comment is the only source-implementation reference left in the areas. This is the audit-12 comment the gap list could not confirm: it survives at 4f98f22. | Comment-only rewrite, for example: "The source column holds kWh per km; the typed Hub table holds Wh per km." Owner: the next task that holds `projection.rs` (M03-T04/T05) or the M05-T04 residue sweep. No other-vendor re-review needed beyond that task's normal review. |

## Per-area result (proposed DEC-070 column for `.plan/work/M05-T01/gap-list.md`)

| Area | Result | Basis |
|---|---|---|
| 9 Schema probe and admission | rule-1 exclusion (schema); Rust own: pass | `schema.rs` pins column types, nullability, enum labels (in source order), the migration count (105) and a SHA-256 of the migration-version list, plus two public revision ids. All are database schema facts observable in any source database. The probe, validator and bounded-row design is Hub-specific; nothing tracks an upstream module. |
| 10 History extraction SQL | rule-1 exclusion (read SQL); Rust own: pass | Every read statement is a fixed column selection with keyset pagination, `COPY ... FORMAT BINARY` and `LIMIT` guards; the only expression is `COALESCE(MAX(id), 0)`. No computed, unit-converting or dashboard-style SQL. Decoders, bounded readers and snapshot leases are Hub designs. |
| 11 Latest position and current state | own-code check: pass (no rewrite) | `reader/current_position.rs` selects documented `cars`/`positions` columns only. `source_db_current.rs` has Hub-own bounds and cadence (5-minute age, 30 s poll, 2,000 km range and 10,000,000 km odometer caps, capped backoff). The summary (`current_state.rs`, `summary_fields.rs`, `summary_composites.rs`) is driven by the Hub's C6 rule set (R21 to R71), reads Tesla API groups and vocabulary (charging states, update statuses, window state names), and its field set matches the source's documented public interface. The contributor-agreement overlap is an owner matter, not code. |
| 12 Import projection | rule-1 exclusion (schema; copies stored values); Rust own: pass apart from F1 | Projection copies stored values; the charge aggregate keeps first/last/max sample facts and falls back to last-minus-first energy only when the stored value is absent; `source_column_defaults` (15 and 21 minutes, false/true flags) are the schema's public column defaults and are labelled as such. Fragments, sealed stage, spool and transfer validation are Hub-specific. |
| 13 Sync pack schema | own-code check: pass (no rewrite) | The pack SQL is a SQLite STRICT image of the public source tables plus Hub-only operation tables (`row_roles`, `tombstones`, `affected_projected_ids`, `impacted_roots`); the protocol and `src` copies are identical. `grafana_url` is a source schema column name and stays until a later contract revision (hub-sync-v1@1.4.0 frozen for App v7; BACKLOG). VIN decoding cites the regulator filing (49 CFR 565.15, ISO 3779), not the source. |
| 14 macOS importer and deployment identifiers | rule-1 exclusion (documented deployment facts); Swift own: pass | `SourceDeploymentFacts.swift` holds the documented environment variable names, the compose service name, the OCI version label and the PostgreSQL port. Discovery is own shell and Swift (SSH tunnel, compose-label discovery, error mapping); zero source-name hits. |
| (d) Rust residue | rule 1: pass | Residue is name-only (a serialised parity key, a test credential file name, comments naming the source in `credentials.rs:3`, `source_token_envelope.rs`, `fake_tesla.rs:37`), covered by `scripts/name-policy/allow.json`; strict name policy passes. `credential_recovery.rs:101` no longer carries the alias at 4f98f22 (it lives in `legacy_names.rs:29`). Renames stay with M01-T13, M02-T02, M03-T04 and M06-T02. |
| (e) Stored and key-file names | rule 1: pass | `.teslamate-handover-pending` (macOS, 10 hits) and `.teslamate-encryption.previous.key` (3 test hits) are stored names, not code. `legacy_owner_credentials.rs` and `credential_recovery.rs` carry no source-name hits at 4f98f22. Rename depends on area 8 (M01-T13, M02-T02). |

## Deferred and informational (no finding in this check)

1. Area 8 (M01-T07 lens; retirement owner M01-T13): `src/auth/source_token_envelope.rs`, `src/import/source_db/reader/credentials.rs` (reads `private.tokens`) and the area 14 discovery script (reads `ENCRYPTION_KEY`) still implement legacy token import at 4f98f22. The envelope decoder is own RustCrypto code, but its constants (tag `AES.GCM.V1`, AAD `AES256GCM`, key = SHA-256 of the key variable) are explained by the stored data format, not by a documented interface. M01-T07 should rule on them together with the "no TeslaMate token is imported" constraint; if token import retires, the area 14 discovery should stop reading the key.
2. `macos/TeslatlasHubApp/TeslatlasHubApp/TeslaAuthWindowController.swift:1-2,10` carries `SPDX-FileCopyrightText: 2021 Adrian Kumpf`, MIT, "derived from Tesla Auth v0.15.0". This is the separate Tesla Auth project, declared in `provenance-manifest.json:167-168` and `docs/legal/third-party-notices.md`; it is not TeslaMate and is outside these areas. The M01-T14h `verify-own-code.py` marker search will hit it and needs an allow entry.
3. <note on a fixture identity, since replaced>
4. Area 9 comments describe the pinned source as "upstream" (`schema.rs:1451,1570,1590`) and the migration table as "Ecto" (`schema.rs:60`). These state schema facts, not attribution; rewording is optional.

## Limits

- The check cannot compare against TeslaMate source (rule 1), so its assurance rests on markers, provenance, explainability by schema, documentation and the Tesla API, and design judgement (REPLAN-DEC070 risk, line 132).
- `scripts/verify-own-code.py` does not exist at 4f98f22, on hub `main` or on `task/M01-T14h-own-code-check`, so the mechanical own-code gate was not run; the marker scan here stands in for it.
- 4f98f22 and hub `main` (fadcafc) have diverged from fdf932b (6 and 4 commits). Main's changes inside these areas are protocol status metadata and the synthetic fixture identity, with no rule-1 effect; the M01-T07 merge should re-run the marker scan (or `verify-own-code.py`) on the merged commit.
