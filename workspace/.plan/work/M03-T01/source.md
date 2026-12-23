# M03-T01 import sources

## 1. Rehearsal source: store-copy pg18-20261109 (fresh dump, G's gate of 9 November 2026)

This restore is the rehearsal source. It replaces the late-October "store-copy pg18" (23 October dump), whose data directory, dump file and restore log no longer exist and whose token exclusion was never evidenced. Full attestation: `.plan/work/M03-T01/receipt.md`.

### Snapshot identity
- Source: source TeslaMate PostgreSQL 18.6 on the <private-server>, read through `ssh <private-server>` and `docker exec` in `<private-server>`; one `REPEATABLE READ READ ONLY` snapshot; nothing written on the <private-server> or changed on TeslaMate.
- Archive (0600): `~/dev/machine/records/teslatlas/hub-evidence/M03-T01/teslamate-readonly-20261109T073131Z/teslamate.pgcustom`, custom format, 213191559 bytes.
- sha256: `391850c7637db5ea1f73d3b7fa5cbcc48b9ee1da5fa9237295014fbcd0d4083e` (computed locally; sidecar `teslamate.pgcustom.sha256`).
- Dump: 2026-11-09T07:31:33Z to 07:32:30Z, `pg_dump` 18.6, `--format=custom --exclude-table-data='private.tokens'`. Restore: 07:33:09Z to 07:33:54Z, `pg_restore --no-owner --no-privileges -j 2`, 0 errors (`restore.log` beside the archive).
- Versions: source and copy PostgreSQL 18.6; TeslaMate schema (newest migration) `20261014120000`, 107 versions, equal on source and copy.
- Token exclusion: `pg_restore -l` shows no `TABLE DATA` entry for `private.tokens` (16 data entries, 17 tables); the restored `private.tokens` has 0 rows (source 1). The only token columns by name pattern are `private.tokens.access` and `.refresh`.
- Copy: data directory (0700) `~/dev/machine/records/teslatlas/store-copy/pg18-20261109/`; <local-database-access>; started detached with the lab's `detach.sh`. Restart: `/opt/homebrew/opt/postgresql@18/bin/pg_ctl -D <data dir> start` (or `postgres -D` under `detach.sh`); stop: `pg_ctl -D <data dir> stop`.
- Rollback: stop the cluster; nothing on TeslaMate to undo; deleting the restore or archive needs G.

### Beta imports and the older snapshots
- The 30 September 2026 snapshot (`$TESLATLAS_LAB/snapshots/teslamate-readonly-20260930T085322Z/`, sha256 `9b288bd6...0783`, full dump with token columns, schema 20260808090000) is a different, older copy. Do not conflate it with this source.
- A beta import cites this identity (archive sha256 plus dump start) unless a newer fresh dump has been approved.

## 2. Row counts (restored copy; source counts from the dump's own snapshot, equal)
cars 1; drives, positions, charges and charging_processes <count> each; `private.tokens` 0 (source 1, excluded). Other tables, with the full list, are in `receipt.md`. Queries were `SELECT count(*)` only, over loopback.

## 3. Beta-source procedure (DEC-002, 8 November 2026)
1. Between G-approved collection windows the Hub imports only from a TeslaMate dump restored into the private local copy on this Mac (loopback only).
2. A fresh dump of the source TeslaMate happens only on G's instruction; each request is a G gate like a collection window.
3. Nothing changes on TeslaMate's side: no role, config or host change; read-only dump only, credentials only via op-cached, never printed. A live read-only route needs a new decision.
4. Every beta import cites a recorded snapshot identity (section 1).

A fresh-dump request to G must contain: purpose and import it feeds; exact route and read-only method (e.g. snapshot-consistent pg_dump, existing route, no TeslaMate-side change); token tables/columns excluded and how that will be shown; target restore location, port and storage (size estimate; over 5 GB needs telling G); credential item name (1Password) to approve, or that none is needed; time window and expected load on the live host; outputs to record (file name/location, sha256, start/end UTC, PG and schema versions, per-table counts, restore log); and rollback (stop the restore, nothing on TeslaMate to undo; deleting a restore needs G).

This round's measured figures for such a request: dump 57 s, 213 MB archive, source database 2.27 GB; restore 45 s; restored copy 2.27 GB on the internal drive.
