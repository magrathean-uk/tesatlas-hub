## RESULT REV-M03-T09
status: done
summary: verdict: approve
reviewed: 1b5319c (hub, task/M03-T09-importer-single-pass). Same-vendor review on another account (author Opus on claude-3, reviewer Opus on claude-1), not a cross-family review.
Single-pass bytes equal the two-pass reference by construction: each field goes through the same `to_value` and `Value::serialize`, and keys are escaped and byte-sorted the same way (`preserve_order` is off in Cargo.lock).
The fallback covers every other shape and the serde_json private tokens. Accounting and the digest use the returned bytes, and the spool verify path uses the two-pass reference, so any divergence fails closed.
All five tests compute their reference at runtime. Two non-blocking findings; details in .plan/work/REV-M03-T09/findings.md.
changes: .plan/work/REV-M03-T09/findings.md, .plan/work/REV-M03-T09/progress.md (workspace repo; no hub changes)
verification: none (read-only review; checked against the serde_json 1.0.151 registry source; no builds or suites)
risks: the equivalence depends on serde_json `preserve_order` staying off across the dependency graph; the current tests catch a change but nothing documents it
questions_for_g: none
### Findings
1. Non-blocking - src/import/source_db/canonical_json/tests.rs:101-121: the `Mixed` fixture has no negative zero, exponent-form floats, infinity, non-BMP string, `i64::MIN` or `u128`. Fix: add these fields so `assert_identical` pins them against future serde_json upgrades.
2. Non-blocking - src/import/source_db/canonical_json.rs:7-9: the module doc relies on `preserve_order` being off. Fix: state that the `source_db_canonical_json_*` tests are the guard for it (doc-only change).
No blocking findings. Rule 1: no copied code or attribution markers. The new files carry the standard SPDX header and the existing provenance globs cover them.
