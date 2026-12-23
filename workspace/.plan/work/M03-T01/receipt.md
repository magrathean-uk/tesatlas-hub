# M03-T01 receipt: fresh TeslaMate dump restored to a private loopback copy

Redacted attestation. No personal data, VINs, addresses, coordinates or credentials. Authority: G, 9 November 2026 07:26 GMT (DEC-036 item 3, DEC-002). Written 9 November 2026 by the M03-T01 round-2 worker.

## Source and method
- Source: source TeslaMate PostgreSQL, container `<private-server>` on the <private-server> (`ssh <private-server>`, read-only path from the `<private-server>` skill). Server and `pg_dump` both 18.6 (Debian 18.6-1.pgdg13+2).
- Source size at preflight: `pg_database_size` 2270672575 bytes. Newest schema migration `20261014120000` (107 versions).
- One `sudo docker exec -i <private-server> bash -s` session over SSH. It opened one `REPEATABLE READ READ ONLY` transaction, exported its snapshot, counted tables inside it, then ran `pg_dump --format=custom --snapshot=<id> --exclude-table-data='private.tokens'` with output to stdout (no `-t`). The counts and the dump therefore share one snapshot.
- Nothing written on the <private-server>: no file, no temp file, no role, config, container or host change. The in-container role is the local trust role, so no credential was needed and `op-cached` was not called. `<private-server>` was not run.
- Token and secret columns found by name pattern (`token|secret|refresh|access|passw|key|encrypt|credential|cipher|auth`) over `private` and `public`: `private.tokens.access` and `.refresh` (bytea) only. One other match, `public.import_runs.source_key` (varchar), is an import key, not a secret, and that table has 0 rows. Excluded: `private.tokens` (1 row on source).

## Archive
- Directory (0700): `~/dev/machine/records/teslatlas/hub-evidence/M03-T01/teslamate-readonly-20261109T073131Z/`
- File (0600): `teslamate.pgcustom`, 213191559 bytes, format custom, gzip.
- sha256: `391850c7637db5ea1f73d3b7fa5cbcc48b9ee1da5fa9237295014fbcd0d4083e` (computed locally after the stream; sidecar `teslamate.pgcustom.sha256`).
- Dump start 2026-11-09T07:31:33Z (archive header "created 07:31:33 GMT"); dump end 2026-11-09T07:32:30Z; `pg_dump` exit 0; `ssh` exit 0. Other files beside it: `dump.log`, `toc.txt`, `initdb.log`, `restore.log`, `initdb-attempt1-stubs/` (three stub files from a first `initdb` that failed because my own log file made the directory non-empty; moved aside, not deleted).

## Exclusion proof
- `pg_restore -l` lists 182 TOC entries and 16 `TABLE DATA` entries for 17 base tables; none is `private.tokens`. Its remaining entries are structure only (`TABLE`, `SEQUENCE`, `SEQUENCE SET`, `DEFAULT`, `CONSTRAINT`). The `SEQUENCE SET` is a counter value, not token data.
- On the restored copy `private.tokens` has 0 rows.

## Restored copy
- Cluster: PostgreSQL 18.6 (Homebrew `postgresql@18`), data directory (0700) `~/dev/machine/records/teslatlas/store-copy/pg18-20261109/`, <local-database-access>, `unix_socket_directories=''` (no socket). Server log under `<data dir>/log/`.
- Started with the lab's `detach.sh` (`postgres -D <data dir>`, pid 92483 at start), so it outlives the session. Stdout log `<data dir>/postmaster-stdout.log`.
- `pg_restore -v --no-owner --no-privileges -j 2`: start 2026-11-09T07:33:09Z, end 07:33:54Z, exit 0, 0 errors in `restore.log`. Restored `pg_database_size` 2269853375 bytes.
- Answers on 127.0.0.1:<port> (`pg_isready`: accepting connections; `psql` queries ran over TCP).

## Counts (source = restored)
Source counts were taken inside the dump's snapshot, one `SELECT count(*)` per table.

| Table | Source (snapshot) | Restored |
|---|---|---|
| cars | 1 | 1 |
| drives | <count> | <count> |
| positions | <count> | <count> |
| charges | <count> | <count> |
| charging_processes | <count> | <count> |
| private.tokens (excluded) | 1 | 0 |
| schema_migrations max version | 20261014120000 | 20261014120000 |

Other restored tables (no source counterpart queried): <count> in each.

## Preconditions and rollback
- Internal free space before the run: 239 GiB (limit 40 GB). Port 54329 was free. No heavy local job ran (restore 45 s, `-j 2`).
- Rollback: `pg_ctl -D ~/dev/machine/records/teslatlas/store-copy/pg18-20261109 stop` (or `kill` the postmaster pid in `postmaster.pid`). Nothing on TeslaMate needs undoing. Deleting the restore or the archive needs G.
- Not done: no write to the <private-server>, the 4TB, any repo or any plan file other than this directory.
