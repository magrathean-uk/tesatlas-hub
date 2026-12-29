# Source schema compatibility review

The history importer admits exactly one reviewed source schema: the complete,
ordered migration set and the physical shape of every relation, column and
enum it reads. This page records each review. The admission rules are in
[Migration](migration.md#data-differences); the contract is
`src/import/source_db/schema.rs`.

## Current contract: schema 20261208120000

| Fact | Value |
|---|---|
| Source application release | `v4.6.0` |
| Annotated tag peeled revision | `accf75e5c9353f7a851e6cd1951e3abc841208c7` |
| Newest migration | `20261208120000` |
| Migration count | 109 |
| Migration set SHA-256 | `0861c6d541fdc92df5f5a7fd7351e4bda0dd26b6ae1cef0415b03af6c72d4fbe` |
| Refused | any newer migration, any other set, and the earlier sets below |

The SHA-256 covers the sorted, newline-terminated, 14-digit migration versions.
Several application releases can share one schema, so a match proves the
schema, not the running release.

## Review of 20261102130000 to 20261208120000

On 28 December 2026 the latest stable release was 4.6.0. Its annotated tag
`59b0a2e20be108d32c830ea70461522e570b5477` resolved to the commit above.
Read-only catalogue probes showed 109 sorted migrations. The first 108 matched
the 4.5.0 set exactly, and the only added migration was `20261208120000`.
The 169 previously reviewed column shapes and all 13 enum labels were unchanged.
The catalogue showed one new column, `car_settings.usable_kwh_new`, as nullable
`numeric(5,2)`, with a check requiring a positive value when present. The recorder
enforces this check. The Hub reads the value without writing to the recorder.

Hub pins the new column's type and includes its nullable value in the history
basis and checkpointing. The value is outside the published schema 2.2 rows.
A position can now serve more than one reference at drive or charge boundaries.
Earlier signed history and legacy tuples remain verifiable.

The required release is `4.6.0`. A matching source check reports
`v4_6_compatible_schema`. Older and newer sets report
`older_than_v4_6_compatible_schema` and `newer_than_v4_6_compatible_schema`.
The other relevant codes are `v4_6_version_unconfirmed` and
`v4_6_schema_acknowledgement_required`. Only the current reviewed set is
admitted for new reads.

The command-line `source-check` reads history only, even on a Hub that can
record. Its `versionAcknowledged` field records whether the user accepted
schema evidence. Its `applicationVersionStatus` stays `unknown` because
the database cannot identify the running application release.

Mac setup also checks that `schemaSetLabel` is `0861c6d541fd`, the first twelve
hexadecimal digits of the migration set digest. This keeps the setup report
consistent with the Hub. The reader still checks the full set at import.

## Review the next release

To check whether a review is due, find the latest stable release tag in the
source application's public release metadata. From the repository root, pass
that tag to this opt-in local check. Replace the example value with the tag you found.

```sh
SOURCE_RELEASE_TAG=v4.6.0 cargo test --locked --lib latest_stable_release_requires_compatibility_review -- --ignored
```

The one selected test passes for the reviewed release. A different release needs
review even when it shares the schema. A missing or mismatched tag fails with
guidance. This tag-only check cannot detect a tag that now points to a different
commit. If public tag metadata provides the fully peeled commit, also set
`SOURCE_RELEASE_REVISION` to its full 40-character commit ID alongside the tag
in the same invocation. For an annotated tag, follow tag objects until reaching
the commit. A tag object has its own ID. A missing tag or a blank,
malformed or different supplied revision fails the check. The comparison uses
the reviewed pin. It does not fetch or authenticate metadata, inspect source
code, prove schema compatibility or change admission.

For a local metadata lookup, use an authenticated GitHub CLI. Set
`SOURCE_PUBLIC_OWNER` and `SOURCE_PUBLIC_REPOSITORY` in the environment to the
public owner and repository name. Run this from the repository root.

```bash
bash <<'BASH'
unset SOURCE_RELEASE_TAG SOURCE_RELEASE_REVISION
[[ -n ${SOURCE_PUBLIC_OWNER:-} && -n ${SOURCE_PUBLIC_REPOSITORY:-} ]] || exit 1
pair=$(gh api --hostname github.com graphql \
  -f owner="$SOURCE_PUBLIC_OWNER" -f repo="$SOURCE_PUBLIC_REPOSITORY" \
  -f query='query SourceRelease($owner:String!, $repo:String!) {
    repository(owner:$owner, name:$repo) {
      latestRelease { isDraft isPrerelease tagName tagCommit { oid } }
    }
  }' --jq '
  .data.repository.latestRelease
  | select(.isDraft == false and .isPrerelease == false
    and (.tagName | type == "string") and (.tagCommit.oid | type == "string"))
  | "\(.tagName):\(.tagCommit.oid)"') || exit 1
[[ $pair =~ ^(v[0-9]+[.][0-9]+[.][0-9]+):([0-9a-f]{40})$ ]] || exit 1
SOURCE_RELEASE_TAG=${BASH_REMATCH[1]} SOURCE_RELEASE_REVISION=${BASH_REMATCH[2]} \
  cargo test --locked --lib latest_stable_release_requires_compatibility_review -- --ignored
BASH
```

Count one selected test in the output. A pass means the fetched stable tag and
commit match the reviewed pin. A failed lookup or invalid metadata stops the
isolated shell before the test. The manual tag-only command above needs no
network access.

1. Check the latest stable release and the exact release tag using public
   release metadata. Resolve an annotated tag to its commit and record both.
2. Use read-only catalogue probes on a database at that release. Sort the
   14-digit migration versions, terminate each with a newline, record their
   count and SHA-256, and compare the complete set with this review.
3. Compare the reviewed column types, physical formats, nullability, enum
   labels and relevant constraints. Record additions and behavioural changes,
   including shared references and their effects on the history basis and rows.
4. Review admission, interrupted publication, retry, restart, rollback and
   verification of earlier signed artefacts using synthetic data. Record the
   evidence and results before changing the pin. A later release is not
   admitted automatically.

## Review of 20261014120000 to 20261102130000

Reviewed on 19 November 2026 against a restored, read-only copy of a household
source database running v4.5.0 (released 17 November 2026), using only the
database catalogue, the schema dump of the same database at v4.4.0 and the
source application's public v4.5.0 release notes. No source code or migration
file of the source application was read.

- The copy's first 107 migration versions hash to the v4.4.0 set
  (`c497f904ef7426ea2468f7ed13044d6f74fe34e0c3e14e5c3360eea0ed35edea`), so
  v4.5.0 added exactly one migration, `20261102130000`. The release notes and
  the public tag comparison did not mention it. The database did.
- The schema dumps before and after differed only by the new table
  `terrain_elevation_queue` (`drive_id integer not null` primary key with a
  cascading foreign key to `drives(id)`, and `attempted_at timestamp`). The
  importer does not read it, and no column, type, format, nullability, enum
  label or constraint of a relation the importer read changed.
- Behaviour change: v4.5.0 adds missing elevation to every ended drive and
  updates its ascent and descent, including drives closed long ago and imported
  drives. A drive the Hub already imported can therefore change its ascent,
  descent or position elevation. The importer reads those columns, digests each
  projected row whole and re-reads the whole history on every import, so the
  next import publishes the changed rows as an update and the Hub keeps the new
  values. Parity does not cover these columns, so it is unaffected. A backfill
  that changes very many position rows makes that update large; if it no longer
  fits the vehicle's sync history, an import for a vehicle the Hub has also
  collected is refused without changing anything, as for any other large
  source change.

Consequences:

- At the time of this review, a source still at `20261014120000` (the
  v4.4-compatible set) was refused as an older schema and had to be upgraded
  to v4.5.0 first. The source check reported
  `older_than_v4_5_compatible_schema` with that guidance, and the Mac app's
  guided import asked for release 4.5.0 or later before it connected. Imports and
  published packs recorded the v4.5.0 revision and set hash. A successful check
  reported `v4_5_compatible_schema` with required release `4.5.0`, which was the
  only report the Mac app accepted for import.

## Review of 20260808090000 to 20261014120000

Reviewed on 12 November 2026 against a restored, read-only copy of a household
source database at `20261014120000`, using only the database catalogue and the
source application's public v4.4.0 release notes. No source code or migration
file of the source application was read.

Method:

- The copy's first 105 migration versions hash to the previous pinned set
  (`ea850d1b038c4af950db32e7a0939aa5ebe8f1dcefe5e56dcd592f3451038868`), so
  the new schema adds exactly two migrations: `20261009120000` and
  `20261014120000`.
- The importer's own column probe (`SCHEMA_PROBE_SQL`) and enum probe
  (`ENUM_PROBE_SQL`) were run on the copy and compared with every pinned
  column: 169 columns in the eleven read relations, with type, physical format
  and nullability.
- Constraints on the read relations (primary keys, foreign keys, checks and
  not-null) were listed from `pg_constraint`.

Differences that reach the importer:

| Relation | Column or type | Before | After | Effect on the importer |
|---|---|---|---|---|
| `settings` | `preferred_range` column type | enum `range` | enum `preferred_range` | Admission now expects the new type name. Same labels (`ideal`, `rated`) in the same order and still not null, so imported values keep their meaning. The reader casts the value to text and is unchanged. |
| (enum) | `range` | labels `ideal`, `rated` | renamed `preferred_range`, same labels | The enum probe now reads `preferred_range`. |

Differences outside the importer's reads:

- `import_runs.car_id` is now `smallint`, matching `cars.id` (release note
  "align import_runs.car_id type with cars.id"). The importer never reads
  `import_runs`.

No other column, type, format, nullability, enum label or constraint read by
the importer changed. The release notes also say that editing a geofence's
location or radius re-assigns drives and charges by distance. That changes which
geofence id a row may carry after an edit, not the meaning of the column, and
the importer already imports whatever id the row holds.

Consequences:

- At the time of this review, a source still at `20260808090000` (the
  v4.2-compatible set) was refused as an older schema and had to be upgraded
  to v4.4.0 first. The source check reported
  `older_than_v4_4_compatible_schema` with that guidance, and the Mac app's
  guided import asked for release 4.4.0 or later before it connected. Imports
  and published packs recorded the v4.4.0 revision and set hash; a successful
  check reported `v4_4_compatible_schema` with required release `4.4.0`.
- Earlier contracts: v4.2.0 (`e8d24886f97f22469c2675f89be843f6d401c76a`) and
  v4.1.1 (`d6c43bc8c48784da8f0b701945b80b20911b3d1a`) share the 105-migration
  set ending at `20260808090000`.

## Verifying artefacts published under an earlier set

Source admission accepts only the current set. Artefacts that an earlier
import already published (source witnesses, captures and packs) keep the
revision they were captured under. Each reviewed set is a tuple of revision,
migration-set hash, migration count and newest migration, and an artefact is
verified against the tuple of its own revision:

| Revision | Release | Set SHA-256 | Count | Newest migration |
|---|---|---|---|---|
| `accf75e5c9353f7a851e6cd1951e3abc841208c7` | 4.6.0 (current) | `0861c6d5…4fbe` | 109 | `20261208120000` |
| `83652a688ef4ff2118572e9f48c49807e348453f` | 4.5.0 | `65c5af75…b3da` | 108 | `20261102130000` |
| `42d187daadd0104fc9c4509785df47a26705845a` | 4.4.0 | `c497f904…edea` | 107 | `20261014120000` |
| `e8d24886f97f22469c2675f89be843f6d401c76a` | 4.2.0 | `ea850d1b…8868` | 105 | `20260808090000` |
| `d6c43bc8c48784da8f0b701945b80b20911b3d1a` | 4.1.1 | `ea850d1b…8868` | 105 | `20260808090000` |

Under the v4.4.0 pin, an import from a 4.4.0 source could publish a successor
snapshot over a store from the 4.2.0 set. A store from the 4.4.0 set remained
verifiable after the v4.5.0 pin. A store published under an earlier reviewed
set remains verifiable after the v4.6.0 pin. The next import must use the current reviewed source set. An
unknown revision, or a known revision with another set's hash, count or newest
migration, is refused.
