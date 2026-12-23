# Hub ideas from the source project's Rust roadmap (2026-10-18)

Owner request (2026-10-18): "for the hub, read from these guys. 1: ensure they dont steal my code 2: if they implement anything useful what we coudl "steal" but idea wise, not code." Answers: docs-only harvest; copy check on Rust only; results here.

**Provenance.** Ideas below come only from prose: discussion https://github.com/teslamate-org/teslamate/discussions/5558 (opened 2026-07-29, read with all comments to 2026-10-09), the conversation text of the PRs and issues it links (#5557, #5652, #5699, #5714, #5742, #5846), the source CHANGELOG, and the provider's public field catalogue https://api.teslemetry.com/fields.json (no licence stated). Nobody on the harvest side opened source code, diffs or branches. Every entry is rewritten in the Hub's own terms and carries no source thresholds or mechanisms. Hub implementers get this file only; the raw harvest stays out of git. Plan references are "date | topic" rows of `docs/development/MASTER_PLAN.md`.

## 1. Copy check (Rust only)

No evidence that any source-side Rust copies Hub Rust (2026-10-18, separate team, read-only, nothing built or run).

- **Scope:** all their Rust: the `rust/` skeleton on main (7 files, 477 lines), branch `rust_diesel` and PRs 5792, 5846 and 5854 (diesel trial, 12 files, 1,354 lines), and the maintainer's personal repos `brianmay/robotica-rust` (from 2022) and `brianmay/fake_luxary_api` (from 2023). All of the org's Rust dates from 2026-09-05 or later. The Hub's public history starts 2026-08-17.
- **Method:**
  - 57,427 distinctive Hub fingerprints (identifiers, strings, comments, constants) searched in their Rust;
  - MOSS-style token winnowing between the two code bases;
  - a GitHub-wide Rust code search for the 25 most distinctive Hub strings.
- **Result:** 10 matches, every one schema-implied (source-database column and table names), build idiom or crate API. The GitHub-wide search found 0 hits outside magrathean-uk.
- **The one residual match runs the other way.** Three generic handler names in `hub/src/collection/fake_tesla.rs` (`vehicle_data_handler`, `token_handler`, `validate_refresh_token`) already existed in the maintainer's 2023 `fake_luxary_api`. The verifier judged it coincidence, since the names are generic. Renaming them in the G2-10 independence work would remove even that.
- **Limits:** token-level detection misses reimplementation from reading. Their clones are shallow, so file dates show merge dates.
- **Evidence:** in the lab, never in git: `$TESLATLAS_LAB/v7/independence/watch-rust-20261018/` (`evidence.md`). It is dirty material: not for clean-room spec writers or implementers.

## 2. Take (ranked by value for effort)

1. **Absent, explicit null and unknown stay distinct (S).**
   - A field missing from a record leaves the current-state projection unchanged.
   - An explicit null records "asserted unknown".
   - An unknown value is stored as null, never as 0.
   - Property tests cover the projection and observation-persistence path, so a partial update never erases a known value and a missing power reading never becomes 0 kW.
2. **Arrival cap in the shared ordering code (S).** A vehicle was seen sending wake records dated 5 to 85 s ahead of arrival and carrying pre-sleep values. These pass the 300 s skew rule.
   - Cap a record's ordering time at its arrival time in the shared watermark and ordering code. This is the code the Teslemetry provider adapter uses, and production exposure comes through provider mode, not the lab receiver.
   - Per-field watermarks that survive a restart are already planned (`hub/docs/development/v7/edge-carry-over.md` item 4).
   - Add a regression test with a future-dated wake record.
3. **Delivery class and receive-time stamping (S).** Receive time and gap quality already exist in `hub/protocol/docs/reference/data-model.md`. Two things are missing:
   - a check that every collection path stamps receive time;
   - a delivery-class value (live, back-dated replay, cached state on wake) derived from the gap between event time and receive time.

   The provider's replay flag is unreliable: it was never true in 40,303 records from one car. Never base dedupe or backfill on it.
4. **Clean-room acceptance cases for U1, U4 and U5 (S).** Written from our own spec into the G2-10 equivalence suite:
   - session rows are built from the last-known vehicle state, not from the record that triggered them;
   - a drive with an unknown start odometer is marked incomplete, never silently dropped;
   - short drives survive the slowest declared sampling rate;
   - a reconnect after silence triggers a resync, without a double fetch.
5. **Capability record per collection path (M).** Each path (legacy, provider mode for each provider, Fleet polling, Fleet Telemetry) declares:
   - whether event time is available;
   - whether full-state records arrive whole;
   - what initial state arrives on connect;
   - the reconnect behaviour (replay, resync, or neither);
   - whether charging data comes only by poll;
   - the slowest default sampling rate.

   The core stops guessing from silence, and this becomes the one place that documents each provider's fidelity. Note that providers differ in wire format: MyTeslaMate is Owner-API-compatible, Teslemetry is Fleet API plus SSE, and Tessie is WebSocket plus REST.
6. **Field register per provider, internal (M).** A machine-readable register, kept under collection code or in the lab and not beside the public `field-semantics.json` client contract. Per field it records:
   - the unit;
   - observed enum values, with date, path and firmware;
   - meaning changes across firmware versions;
   - the sign convention for derived power.

   Public catalogues lack units as data and enum value lists, and they change without notice (239 fields became 258). Keep only a dated, hashed reference snapshot of theirs, because it states no licence.
7. **Gap intervals with cause, pull resync, repeatable backfill (M).** The visible-gap rule exists (2026-10-08 | Availability). Missing:
   - stored gap intervals with their cause;
   - a pull-based state resync on every reconnect, because unchanged fields may not be resent for up to a day and nothing missed during sleep is resent;
   - a backfill that is safe to run twice.
8. **Recorded-capture fixtures with a first-divergence differ (M).** In the equivalence harness:
   - store our own passive captures as data, in the lab and never in git;
   - assert on stored rows and served pages;
   - report the first record where outputs diverge.
9. **Session open, split and close reasons, plus a redacted support bundle (M).**
   - Store why each drive or charge opened, split or closed, with the IDs of the records that triggered it.
   - Offer an export a user can attach to a report: no coordinates or tokens by default.
10. **Per-vehicle field availability and age (M).** For each field: supported, seen or never seen, and when last seen. Serve it only as an additive block on the current-state page, not in `/readyz`. The App can then say "not supported by this car or provider" or "9 h old" instead of showing stale values as live.
11. **Segmentation clock written down (S).** One spec page under `hub/docs/development/v7`:
    - segmentation uses event time;
    - where a path has no event time, receive time stands in as the fact time and the quality block flags it. Arrival order is not semantic order (data-model.md).
    - only closed segments are published, and late data bumps the revision (G2-7).

    Check first whether any active path actually lacks event time. If none does, drop the stand-in clause.
12. **Silent-drop fault injection (M).** Drop packets on the Hub side of the provider's outbound stream connection during normal passive drives, compare with a clean close, and check the gap records and the resync. No vehicle commands are involved.
13. **Charge model review input (M).** Proposed rules:
    - each session is typed AC, DC or unknown;
    - every derived energy figure stores its method and inputs;
    - aggregates fail loudly on rows of mixed shape.

    This goes to the C2 spec owner as review input against R19 and R76-R79. It must not pre-empt the deferred R19 rows 3-5 (unknown-energy AC sessions) or the zero-versus-missing ruling.
14. **Wake and sleep policy lives only in polling paths (S).** Push paths never wake the car. Proposed as a plan row; it narrows the U4 clean-room scope. One active path per vehicle already holds (`hub/docs/guides/collection-paths.md:105`).
15. **Client read patterns as read-API input (S).** List how the App and Home Assistant actually read data (ranges, period summaries, per-session detail). This is input to the read-API target in G2-5 and G2-9. The storage choice is already made (2026-10-10 | Storage: pack-backed reads, columnar only if the target is missed).

## 3. Already have (no action)

- Provider facts separate from projections (data-model.md).
- Receive time and gap quality.
- Conflicting duplicates rejected.
- Idempotent intake with content-addressed immutable packs.
- Current state served under `query.current`.
- Only closed sessions published, with revisions.
- Public and internal surfaces separated, with additive-only `hub-http-v1` checked by conformance runs.
- Equivalence tests per clean-room rewrite.
- Simulated data never counts as evidence.
- Units and null rules as public data.
- Unknown source schemas refused on import, with a migration-set digest.
- A native app reads only through the API, with per-device, per-car grants.
- Mutation testing.
- Acceptance journeys.
- Contract, fixtures and code in one workspace.
- One active collection path per vehicle.

## 4. Skip

- **Their ORM debate (diesel versus sqlx):** the Hub store is SQLite through rusqlite, and Postgres is read-only import only.
- **MQTT, Grafana and dashboards:** out of scope (2026-10-07 | Hub purpose).
- **Server-rendered web UI:** the Hub's GUI is the macOS app.
- **CI, images, release tooling:** no CI, releases or binary publication under the workspace rules.
- **Their event vocabulary and terms:** the Hub has its own observation and projection model.
- **Their drive, phase and sleep thresholds:** the independence programme removes source-modelled behaviour.
- **Ingesting the provider's `fields.json` or generating types from it:** no licence stated.
- **Their environment-variable names for the import connection, beta surveys, upstream coordination, reading maintainer Rust repos.**

## 5. Hub risks and follow-ups

Owner, 2026-10-18: Hub only; App and legal or commercial exposure to the source project are not Goal 2 concerns ("dont worry"). Plan row 2026-10-18 | Independence: own backend, ideas only.

1. **Source schema will change without notice.** The Rust side takes over their migrations and promises no compatibility. The Hub import already refuses unknown schemas. For each source release, build an empty database from the released image in the lab, diff its catalogue against our digest, and review a policy update. Document "import from a supported version".
2. **Remove `write-back charge-cost`** (`hub/src/import/teslamate/writeback.rs` and its doc sections in `migration.md` and `cli.md`) in the next Hub batch. It contradicts 2026-10-07 | Migration ("Never write back to the source").
3. **Finish N1 neutralisation and the G2-10 rewrites before any further push.** Use a repo-wide `rg` for the name, not a file list. Known extras: `hub/docs/guides/collection-paths.md:30`, `cli.md`, and `migration.md` lines 195-201. Rename the three generic handlers in `fake_tesla.rs` while there. Never rewrite history.
4. **The 42-minute buffer assumption** (2026-10-08 | Availability) conflicts with field measurements:
   - a clean close replays;
   - a silent drop loses about 73 to 103 s;
   - nothing is kept across sleep.

   Measure passively in the lab before gap alerts depend on it.
5. **Clean-room contamination.** Their Rust is in the Hub's language. Implementers never open their Rust, their PR diffs or the raw harvest; this file is the only input.
6. **Imported history carries known defects:**
   - missing charger power stored as 0;
   - null energy on short sessions;
   - null start odometers;
   - a phase sentinel read two ways.

   Keep raw values on import, tag their origin, flag suspect zeros and incomplete sessions, and never recompute silently, so clients can show them as uncertain.

## 6. Differentiators (internal only; never in Hub docs, README or the App listing)

- **A public, versioned client API with additive-only changes:** they refuse any public API or schema promise.
- **A native app path with per-device grants:** they defer apps until their legal question is settled.
- **A working Rust single binary on SQLite, public since 2026-07-30:** their Rust core is a skeleton.
- **Multiple providers, each with a declared fidelity:** their sources are internal.
- **Data quality in the model:** provenance, gaps and field age.
- **A read-only import that refuses unknown schemas and checks row parity.**
- **Depth of verification:** mutation testing, conformance runs, and Home Assistant as a reference consumer.
