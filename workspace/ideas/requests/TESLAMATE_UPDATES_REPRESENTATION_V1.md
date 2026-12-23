---
title: Teslatlas TeslaMate updates lossless app representation v20 typed-reserve-proof
task_class: teslatlas_luna_max
candidate_count: 1
parallel_group: updates-representation-isolated
required_base_commit: a42205131d09d00a95f9f395ef9dbf554edac47e
require_clean_base: true
required_controller_commit: 5149d2ea84b16e86cd35cbb6078112601e419b98
owned_paths:
  - teslatlas-core/src/db/schema/schema_version.rs
  - teslatlas-core/src/db/schema/migrations.rs
  - teslatlas-core/src/db/schema/current_schema_tables.rs
  - teslatlas-core/src/db/teslamate_updates_binding.rs
  - teslatlas-core/src/db/mod.rs
  - teslatlas-core/src/db/schema/current_schema_tests.rs
forbidden_paths:
  - Cargo.toml
  - Cargo.lock
  - teslatlas-core/Cargo.toml
  - teslatlas-core/src/db/offline_insights.rs
  - teslatlas-core/src/db/hub_import.rs
  - teslatlas-core/src/db/export_snapshot.rs
  - teslatlas-core/src/db/sync/**
  - Teslatlas/**
  - Hub/**
acceptance_commands:
  - cargo fmt --manifest-path teslatlas-core/Cargo.toml -- --check
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked --lib teslamate_updates_binding_preserves_lossless_selected_car_history
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked --lib teslamate_updates_binding_caps_fail_closed
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked --lib teslamate_updates_schema_v25_fresh_and_migrated_match
  - cargo test --config 'build.rustflags=["-D","warnings"]' --manifest-path teslatlas-core/Cargo.toml --locked --lib teslamate_updates_binding
  - cargo check --config 'build.rustflags=["-D","warnings"]' --manifest-path teslatlas-core/Cargo.toml --locked --release --lib
  - git diff --check
lightweight_commands:
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked --lib teslamate_updates_binding_preserves_lossless_selected_car_history
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked --lib teslamate_updates_binding_caps_fail_closed
  - cargo test --manifest-path teslatlas-core/Cargo.toml --locked --lib teslamate_updates_schema_v25_fresh_and_migrated_match
  - git diff --check
required_output:
  - exact changed files and commit
  - nonzero focused test counts and exit codes
  - v24-to-v25 and fresh-schema equivalence evidence
  - signed IDs raw PostgreSQL microseconds and nullable-field evidence
  - canonical-stream hash count bounds and cap evidence
  - scope proof and residual risks
---

User explicitly authorized this isolated Fleet clone/worktree despite the source
checkout's main-only policy. Work only in the Fleet-owned branch. Do not write,
merge, or integrate into the source checkout or any default branch.

This controller has an intentionally empty private task registry. The immutable
base commit is the prerequisite boundary; do not require or wait for task IDs
from another controller.

Correction: the rejected v2 worker edited unowned
`teslatlas-core/src/db/schema.rs` only to import `migrate_to_v25`. Do not edit
that file. Tests must call `super::migrations::migrate_to_v25`, use the normal
migration ladder, or otherwise stay inside the six exact owned paths. Any
seventh changed path is failure.

The v3 worker stayed within six paths and passed rustfmt/diff checks, but its
commit was rejected because that clone's shared Git metadata was outside the
workspace-write root. A later six-path commit also had zero-match focused tests
and no independent review or integration. Neither candidate is reusable. This
v11 repository is a fresh clone inside the workspace and this task runs under a
fully separate Agent Fleet controller root, state directory, worktree pool, and
build cache. Reimplement and commit normally. Do not depend on any prior task,
commit, candidate, worktree, or cache result.

Correction: v6 commit `dda19442c807dcec5d920bd9f83e5e77203ea473`
is rejected and must not be reused unchanged. All three requested selectors ran
zero tests. Define these exact non-ignored Rust test function names:

- `teslamate_updates_binding_preserves_lossless_selected_car_history`
- `teslamate_updates_binding_caps_fail_closed`
- `teslamate_updates_schema_v25_fresh_and_migrated_match`

Each supplied focused command must report exactly one or more executed tests and
at least one pass. A zero-test exit code 0 is failure. The `-D warnings` module
filter must execute all binding tests, not zero.

Correction: v7 commit `85f47bb03ff1afc05ae97cfa0ce39b54a058255e`
is also rejected and must not be reused unchanged. Its first exact test failed
because a backslash-continued formatted SQL literal produced
`idx_teslamate_updates_lossless_car_startON`. Use explicit raw SQL with visible
whitespace/newlines before `ON`; do not concatenate the index name with `ON`.
Run the exact preservation test before committing.

Implement representation only. No Hub intake, shipping wiring, UI, sync writer,
offline insight, export, production, or parity claim. Acceptance remains 0/5;
do not emit or fabricate a source/Hub/app receipt.

Add schema v25 and a separate lossless TeslaMate updates table. Do not change
the legacy `car_updates` schema or semantics. The new table must preserve:

- `id`: signed i32
- `car_id`: signed i16
- `start_date_pg_us`: signed i64 raw PostgreSQL timestamp microseconds
- `end_date_pg_us`: nullable signed i64
- `version`: nullable exact UTF-8

Use SQLite INTEGER storage with explicit range validation in the binding reader.
Preserve full selected-car history, open rows, null-version rows, negative and
zero signed values, PostgreSQL i64 infinity sentinels, empty strings, whitespace,
Unicode, and exact version bytes. No trim, default, millisecond conversion,
interval completion, renumbering, filtering, row limit, partial success, or zero
coercion. Add a selected-car/order index. Existing v24 databases get an empty
lossless table; never manufacture lossless rows from legacy millisecond rows.
Fresh v25 and migrated v24 table definitions/indexes must match exactly.

Implement the canonical `teslatlas-updates-logical-row-v1` stream:

- ASCII schema header plus LF
- rows ordered numerically by `(start_date_pg_us, id)`
- i32/i16/i64 big-endian two's-complement
- nullable values use `0x00`; present values use `0x01`
- present version uses unsigned u32 big-endian UTF-8 byte length plus exact bytes

Derive selected row count, completed/open/null-version counts, all time bounds,
and SHA-256 from the same canonical stream. Empty history keeps every bound null.
Expose a narrow crate-internal typed reader/summary only. Do not expose FFI or
connect it to production consumers in this slice.

Caps must be caller-supplied row and canonical-byte limits. Any overflow must
return an error and no summary, hash, or partial rows. Enforce a u32 version-byte
length bound before encoding. Use one SQLite read snapshot. Reject a selected car
outside i16 and any stored id/car_id outside source ranges.

Tests must execute one or more tests for every supplied filter. Zero matched
tests is failure. Prove deterministic ordering/hash, all edge values/null rules,
selected-car isolation, empty history, exact-cap success, cap-minus-one failure,
out-of-range rejection, and fresh-v25/v24-migration equivalence. No dependency
or Cargo changes.

The preservation test must encode the frozen six-row source fixture and assert
the exact canonical result, not merely a nonzero digest: selected car `-32768`,
6 rows, 5 completed, 1 open, 2 null versions, 1 empty version, 218 bytes, SHA-256
`0c74cec3c0a5fb956d53600b5cb9bad76479e3234f011a415e47d3b0f4bdabf4`,
start bounds `i64::MIN` through `978307199999999`, end bounds `-1` through
`i64::MAX`, and ordered IDs `[-2147483648, 99, 101, -1, 0, 2147483647]`.
Preserve exact `"  βeta 🚗  "`, empty string, null, and `"release-∞"` values.

Use these exact six fixture values; do not invent substitute timestamps or
versions:

- `(-2147483648,-32768,i64::MIN,Some(-1),Some("  βeta 🚗  "))`
- `(99,-32768,820540800123456,Some(820540800323456),Some(""))`
- `(101,-32768,820540800123456,Some(820540800223457),Some("2026.2.1"))`
- `(-1,-32768,820627200999999,Some(820627201000001),None)`
- `(0,-32768,820728306000001,None,None)`
- `(2147483647,-32768,978307199999999,Some(i64::MAX),Some("release-∞"))`

Check row and byte limits before extending the canonical buffer so configured
caps also bound allocation; checked arithmetic must reject overflow. The schema
test must compare the exact table and index definitions/columns/order from a
fresh v25 database against a v24 database after the real v25 migration, and
prove the migrated table is empty. Substring-only schema assertions are not
enough.

The pinned base has an unrelated release-test cfg defect in unowned
`teslatlas-core/src/lib.rs`: a `#[cfg(test)]` module calls a
`#[cfg(debug_assertions)]` helper. Do not edit that seventh path. Therefore the
required `-D warnings` proof is all binding tests in debug plus a production
`cargo check --release --lib`; do not run or claim a release libtest gate.

The v8 dispatch was cancelled before producing a worker candidate because the
private controller's validation allowlist rejects shell-style leading
environment assignments. The two `-D warnings` commands above deliberately use
Cargo `--config build.rustflags` and must remain in that allowlisted form.

Correction: v9 commit `d0087555760ac5af0b9ef4a7942cbcadc00263bc`
is rejected and must not be reused unchanged. Its exact preservation test passed
the frozen 6-row, 218-byte, `0c74cec3...` fixture and its exact schema test passed,
but its cap test inserted one short row and incorrectly expected a 217-byte cap
to fail. The cap test must insert the same six fixture rows, then prove `(6,218)`
passes, `(5,218)` fails, and `(6,217)` fails. Do not compare the fixture cap to a
different stream.

The same cap test must also prove empty selected-car history at the exact
33-byte header cap: zero counts, all four bounds null, SHA-256
`05bafcb77a5103b8bb07ab9abaae6396bc67604a2b5ea6746dd65373c88f6f88`,
and a 32-byte cap fails. Prove selected car `32768` rejects; stored id
`2147483648` rejects; stored car_id `32768` rejects; and a size-calculation seam
rejects a version length above `u32::MAX` without allocating such a string.

The schema test must additionally assert `CURRENT_SCHEMA_VERSION`, SQLite
`user_version`, durable schema metadata, exact `PRAGMA table_info`, exact
`PRAGMA index_info`, and that one preexisting legacy `car_updates` row remains
byte/value-identical after v24-to-v25 migration while the new lossless table is
empty.

Correction: v10 commit `7140220e94859c2c8f637e9f3513ef41559528b8`
is rejected and must not be reused unchanged. It encoded the header as
`teslamate-updates-logical-row-v1\n`; the required exact 33-byte ASCII header is
`teslatlas-updates-logical-row-v1\n`. The preservation test failed its exact
digest because of this spelling error. Use the required header verbatim.

v10 also omitted the required empty-history assertions and u32 size seam. Keep
all v10 schema/legacy assertions, but complete the cap test exactly as specified
above. To reject an out-of-range stored `car_id` that cannot equal any valid
selected car, perform a bounded-type/range preflight inside the same read
transaction before the selected-car ordered query; do not silently skip it.

The representation reader is intentionally not wired into a production consumer
in this slice, so release `-D warnings` sees it as unused. Do not add production
wiring. Use narrowly documented `#[allow(dead_code)]` only on the staged
crate-internal types/function that must remain callable by the next receipt
slice; keep test helpers under `#[cfg(test)]`. A file-wide or crate-wide warning
suppression is failure.

Frozen Hub requirement artifacts remain read-only:

- binding `dcb1b0a03dc220b06e3b231795435536b1d649fbf70100beaa37467e3477494e`
- validator `2f15e336c54bf754149eb7f04872189b9eaf25694f155a794b116f2aebc70efe`

Correction: v11 commit `ea8062b9403b7f1ccd4618eb6119457e57df564b`
is rejected and must not be reused unchanged. It stayed within the exact six
paths, but failed compilation because the four empty bound accumulators had
unconstrained types before `map_or`/`min`/`max`. Declare all four explicitly as
`Option<i64>` (`start_min_pg_us`, `start_max_pg_us`, `end_min_pg_us`, and
`end_max_pg_us`). Run all three exact focused tests before committing; a source
diff that merely repeats v11 without the typed-bound fix is failure.

Correction: v12 commit `9b61bb90f6c48d54e3b773f0f3fba628977d4706`
is rejected and must not be reused unchanged. It fixed the typed accumulators and
kept the exact six-path scope, but two focused tests failed and no review,
validation, or integration occurred.

Fix the production canonical row-size preflight. A row is 14 fixed bytes
(`i32+i16+i64`), then one end tag plus eight bytes only when the end is present,
then one version tag plus four length bytes and the UTF-8 bytes only when the
version is present. Do not use a fixed 24-byte row size: that falsely rejects an
open row at its exact byte cap. Keep checked arithmetic before every extension.

The preservation test must not assume every nullable end occupies eight bytes.
Prefer returning narrow typed logical rows and asserting the exact six tuples;
otherwise parse the end tag and advance by its optional eight bytes before the
version tag. Assert all ordered IDs and the exact whitespace/Unicode, empty, and
null versions without scanning arbitrary byte windows.

The caps test must additionally call a nonallocating size seam with
`u32::MAX as u64 + 1` and require rejection. For empty history assert all four
counts are zero, all four bounds are null, canonical length is exactly 33, and
the frozen empty SHA is exact. Keep the existing 32-byte rejection and every
range/cap probe.

In the migration test, drop the index before the table (dropping the table
already removes its index). Run the real migration runner for both the fresh
database and the constructed v24 database. Assert both databases have current
version 25 in `CURRENT_SCHEMA_VERSION`, `PRAGMA user_version`,
`sync_metadata.schema_version`, `migration_metadata.schema_version_max_seen`,
and the durable `schema_read_ready_version` marker. Assert these exact arrays
for both fresh and migrated schemas, as well as equality of table/index SQL:

- `PRAGMA table_info`: `(0,id,INTEGER,1,NULL,1)`,
  `(1,car_id,INTEGER,1,NULL,0)`,
  `(2,start_date_pg_us,INTEGER,1,NULL,0)`,
  `(3,end_date_pg_us,INTEGER,0,NULL,0)`,
  `(4,version,TEXT,0,NULL,0)`
- `PRAGMA index_info`: `(0,1,car_id)`, `(1,2,start_date_pg_us)`,
  `(2,0,id)`

Keep the byte-identical legacy `car_updates` row assertion and the empty new
table assertion. All three exact focused tests, debug `-D warnings`, and release
`-D warnings` must pass before committing.

Correction: v13 commit `eae79a07de923af9cf2d38f5051dd5edd28bc07b`
is rejected and must not be reused unchanged. Worker tests, independent Gemini
review, and every deterministic integration command passed, but final Sol review
correctly rejected two acceptance-proof defects, so integration remained null.

In the preservation test, compare the returned `rows` vector directly against
six `TeslaMateUpdateLogicalRow` values containing every exact fixture field:
`id`, `car_id`, `start_date_pg_us`, `end_date_pg_us`, and `version`. IDs plus a
few selected versions plus the digest are not a substitute for this exact typed
tuple assertion.

In the caps/range test, remove the inserted out-of-range ID row before inserting
the out-of-range `car_id` row, or use separate fresh databases. The invalid-car
assertion must be capable of failing only because `car_id=32768` is present; a
retained `id=2147483648` must not mask it.

Also bind the nonallocating u32-length test to production logic. Use one private
production `checked_version_size(u64)` helper from `checked_row_size`, and call
that same helper from the child test module. Do not leave an unused
`checked_version_size_for_test` production function behind `allow(dead_code)`.
Test-only helpers remain under `#[cfg(test)]`.

Add a separate open-row regression with both nullable fields absent: header plus
one row is exactly 49 bytes and must pass at 49 and fail at 48. This directly
proves the nullable-width production preflight. In the migration test, capture
the complete typed legacy `car_updates` tuple before migration and assert the
post-migration tuple is exactly equal to that witness, rather than checking only
an independently repeated expected value.

Correction: v14 commit `76402e7722cc997a6a7b8cbb71feaddbb71ca2c8`
is rejected and must not be reused unchanged. It compiled none of the focused
tests because `rusqlite` does not implement `FromSql` for `u64`. Read
`COUNT(*)` as `i64`, then checked-convert it to `u64`; negative or failed
conversion must fail closed.

Keep v14's exact six typed tuples, isolated invalid-ID/invalid-car probes,
shared production u32 helper, open-only 49/48 proof, exact PRAGMA arrays and SQL
equality, and pre/post legacy witness. Restore the remaining literal proofs:

- In the caps test, explicitly require the six-row fixture to pass at `(6,218)`
  before requiring `(5,218)` and `(6,217)` to fail.
- For empty selected-car history, assert the returned row vector is empty;
  selected row, completed, open, and null-version counts are all zero; all four
  bounds are null; selected-car identity is preserved; canonical bytes are 33;
  and the empty SHA is exact.
- Set `schema_read_ready_version` to 24 together with both other v24 witnesses
  before the real migration, then assert all three durable witnesses become 25.
- Keep raw `PRAGMA table_info` not-null values as exact integers `0`/`1`, not a
  boolean coercion, when comparing against the specified exact array.

Prove ordering and selected-car isolation directly: insert the six fixture rows
in a deliberately noncanonical order, add one valid row for another car, and
still require the selected-car result to equal the exact canonical six-row
vector, counts, bounds, 218 bytes, and frozen SHA.
Explicitly assert `got.selected_car_id == -32768`.

Correction: v15 commit `86f7a1fe64a739da4d401e9ff8a9eb657a731a64`
is rejected and must not be reused unchanged. It failed compilation because the
preflight `Statement` still borrowed the transaction at `commit`. Put the
preflight statement/query in its own block or explicitly drop every statement
and row iterator after the bad-range result is consumed and before commit.

Do not avoid the checked-count requirement. In the same read transaction, read
selected `COUNT(*)` as `i64`, reject a negative value, checked-convert to `u64`,
and reject it before decoding selected rows when it exceeds the caller's row
cap. The final iterated selected-row count must equal that preflight count.

Restore `WITHOUT ROWID` on `teslamate_updates_lossless` in both fresh-schema and
v25 migration DDL. Its absence changes the required primary-key nullability and
must fail the exact PRAGMA gate.

The empty-history test must directly assert `selected_car_id`, empty rows,
selected/completed/open/null-version counts all zero, all four bounds null,
33 canonical bytes, and the exact empty SHA. Do not reduce this to only empty
rows plus byte count/hash.

The migration legacy witness must be observed from the constructed v24 database:
query the complete typed `car_updates` tuple before changing version witnesses
or running v25, then query again afterward and compare those two observed tuples.
An input constant reused in the post assertion is not the requested pre/post
witness.

Correction: v16 worker `19fec540aef66fd7bbab7918a096e80719dd91f2`
and integration `3d6e75084b0ad1d2da270bfdb2b07e1b8d15d46b`
are rejected despite green worker, review, validation, and integration records.
SQLite INTEGER affinity can retain an in-range REAL value: for example, an
`INTEGER PRIMARY KEY` in a `WITHOUT ROWID` table accepts `id=90.5`, and the v16
numeric-bound predicate evaluates false. A malformed unselected row can then be
silently skipped.

Inside the same read transaction and before the selected-car count/query,
preflight every row for both SQLite storage class and source range. Reject when
`typeof(id) <> 'integer'` or `typeof(car_id) <> 'integer'`, as well as when the
integer value exceeds i32/i16. Do not cast or coerce REAL/TEXT/BLOB values into
the logical contract.

Add two isolated, unmasked regressions. First insert a valid-unselected row with
fractional `id=90.5` and an in-range integer `car_id`; reading a different valid
selected car must fail. Remove it. Then insert a distinct row with integer ID
and fractional `car_id=1.5`; reading a different valid selected car must fail.
Remove it. Each assertion must be able to fail only because of the row it names.
Keep all v16 exact tuple, cap, range, empty, open-row, schema, metadata, and
legacy-witness proofs unchanged.

Make the byte cap a literal allocation boundary. The v16 canonical buffer starts
with capacity `min(byte_limit,4096)` but later `Vec` geometric growth can reserve
past the caller cap. Determine the exact canonical byte size inside the same
snapshot before allocating the canonical stream, reject it when above
`byte_limit`, checked-convert it to `usize`, then use `try_reserve_exact` and map
allocation failure to an error. Encoding must not trigger implicit capacity
growth and final encoded length must equal the preflight size. Size/version
preflight must reject `u32` length and arithmetic overflow before decoding or
copying version payloads into the result. Add a >4096-byte selected-stream
regression proving exact-cap success, cap-minus-one failure, and the shared
production sizing/reservation path. Do not expose a production test-only API.

Correction: v17 worker `85a97e4d895bd0bebe021cb8c5f63db9ba25b0c9`
and integration `aea3b12996d8feb5e2956217c8213ea056b16a11`
are rejected despite green Fleet review, validation, and integration. Its strict
SQLite storage-class preflight and isolated REAL probes are correct and must be
retained. Its canonical size preflight and `try_reserve_exact` buffer path are
also correct and must be retained.

v17 still creates the typed result vector with
`Vec::with_capacity(selected_count)`. Capacity multiplication overflow or
allocation failure can therefore panic/abort instead of returning the required
fail-closed error. Convert the checked row count to `usize`, create an empty
typed vector, call `try_reserve_exact`, and map `TryReserveError` to the reader's
error type before decoding rows. Use one private production helper from both the
reader and a nonallocating test seam that proves an impossible capacity rejects;
do not add a production helper used only by tests.

Make the >4096 regression independent of the implementation under test. The
300 rows each encode to exactly 30 bytes, so the canonical stream is exactly
`33 + 300 * 30 = 9033` bytes. Assert literal length `9033`; require `(300,9033)`
to pass and `(300,9032)` to fail. Do not discover the expected cap by first
calling the same reader with `u64::MAX`. Keep all other v17 proofs unchanged.

Correction: v18 worker `c43b53c0e230c0d2dbc2cd25ddd560de839c0da2`
is rejected. Its first focused command did not compile, so it produced no
validated candidate, review, validation, or integration. The compiler found a
missing `?` when converting the SQL version length and an invalid `LowerHex`
format of `[u8; 32]`. Use a byte-iterator hex helper as v17 did.

Do not use v18 as the implementation seed. The fully gated v17 integration
`aea3b12996d8feb5e2956217c8213ea056b16a11` is authorized as read-only source
input inside this private clone. Reproduce its two-pass reader and all six-path
schema/tests, then make only the v19 corrections below. The final candidate must
still be a normal complete six-path diff from required base `a422051...`; do not
change the base or source checkout.

v18 also regressed v17 before compilation:

- It allocated the typed row vector before the byte-cap decision.
- It decoded/copied `Option<String>` values while computing expected size.
- It dropped v17's global storage-class checks for start/end/version.
- It omitted both the impossible-capacity helper test and the literal
  `9033`/`9032` regression.

Required final order, all within one Deferred read transaction:

1. Global storage/range preflight exactly as v17: integer id/car/start,
   nullable integer end, nullable text version, i32/i16 bounds.
2. Checked selected `COUNT(*)` and row-cap rejection.
3. A size-only selected query returning only end presence and nullable
   `length(CAST(version AS BLOB))`; checked-convert every SQL length and compute
   exact canonical bytes without decoding `String` or populating result rows.
4. Reject byte cap and every arithmetic/u32/usize overflow.
5. Fallibly `try_reserve_exact` both the typed-row vector and canonical vector,
   mapping both failures to the reader error. The shared private reservation
   helper must be called by production and by a nonallocating
   `usize::MAX`/capacity-overflow test.
6. Run the typed ordered query, encode/push without growth, and require final row
   count and canonical length to equal both preflight witnesses before commit.

The large regression must insert 300 rows whose 10-byte versions make each row
exactly 30 bytes. Assert literal canonical length `9033`; `(300,9033)` passes and
`(300,9032)` fails. Keep separate fractional id/car tests and every prior proof.

Correction: v19 worker `23f39e6c3e8e1b1fabd575a767beaae93de46cb7`
was cancelled by the operator after its focused tests passed but before review,
full validation, or integration. It is not accepted. Its six-path tree is
authorized as read-only source input for v20 because the final correction is
narrow; do not regress its two-pass reader, strict types, schema, or tests.

The impossible-capacity seam must instantiate the same typed element path being
protected: use `Vec::<TeslaMateUpdateLogicalRow>::new()` and call the shared
production reservation helper with `usize::MAX`. v19 used `Vec<u8>`, which did
not prove typed-result element-size/capacity multiplication failure.

The 300-row test must inspect the returned value. Bind the `(300,9033)` result,
assert `canonical_bytes.len() == 9033` and `selected_row_count == 300`, then
assert `(300,9032)` fails. The v19 constant-only `assert_eq!(9033, 33 + 300*30)`
plus `.is_ok()` is not the requested observed-length receipt. Keep the literal
formula assertion as an additional witness if desired.
