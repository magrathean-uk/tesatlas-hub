## RESULT M03-T01
status: done
summary: Fresh snapshot-consistent dump of the source TeslaMate (PG 18.6, schema 20261014120000), streamed read-only over SSH with `private.tokens` data excluded, restored to a new private PG 18.6 cluster on 127.0.0.1:<port>.
summary: Archive sha256 `391850c7637db5ea1f73d3b7fa5cbcc48b9ee1da5fa9237295014fbcd0d4083e`, 213191559 bytes; dump 07:31:33Z to 07:32:30Z, restore 07:33:09Z to 07:33:54Z, 0 restore errors. Exclusion proven by `pg_restore -l` and 0 restored token rows.
summary: Counts equal for cars, drives, positions, charges and charging_processes, and the schema migration versions are equal. `receipt.md` is written and `source.md` section 1 is rewritten.
changes: `.plan/work/M03-T01/receipt.md` (new); `.plan/work/M03-T01/source.md` (rewritten); outside the repo, `~/dev/machine/records/teslatlas/hub-evidence/M03-T01/teslamate-readonly-20261109T073131Z/` (archive, sha256, dump/restore/initdb logs, toc.txt, initdb-attempt1-stubs/) and `~/dev/machine/records/teslatlas/store-copy/pg18-20261109/` (cluster).
verification: `ssh <private-server>` preflight, dump and exclusion proof (`pg_restore -l`, 16 TABLE DATA entries for 17 tables, none `private.tokens`) pass; restore exit 0 pass; `pg_isready` on 127.0.0.1:<port> pass; counts and migration compare pass; `test -s receipt.md` and `test -s source.md` pass.
risks: none
questions_for_g: none
