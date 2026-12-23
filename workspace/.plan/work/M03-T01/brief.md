# Brief M03-T01 - record the import sources

## Context
- Working directory: the private workspace checkout, in place.
- Criteria: the block "### M03-T01" under "## Acceptance criteria" in `.plan/milestones/M03-import.md`; DEC-002 in `.plan/DECISIONS.md`.
- Rehearsal source: the private restored TeslaMate copy ("store-copy pg18": PostgreSQL 18 on loopback 127.0.0.1:<port>, token columns excluded, restored in late October 2026). Its restore records are in the lab (`$TESLATLAS_LAB`) and under `~/dev/machine/records/teslatlas/`; search for store-copy, pg18 and restore.

## Task
1. Record the rehearsal source's snapshot identity from its restore records: dump file name and location; sha256 (as recorded, or computed read-only if the dump file is on disk); dump and restore times; PostgreSQL version; TeslaMate schema version if recorded; and the evidence that token columns were excluded.
2. If the server is already running and accepts a loopback connection without a credential, add read-only per-table row counts (`SELECT count(*)` only). Never start, stop or reconfigure it, and never call op-cached or 1Password. If a credential is needed, skip this step and say so.
3. State the beta-source procedure per DEC-002 (a fresh dump only on G's instruction, restored into the private local copy, nothing changed on TeslaMate's side), and what a fresh-dump request to G must contain.

## Constraints
- No write to TeslaMate, its host or the restored copy. No network access beyond loopback. Raw data stays where it is; write only `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/` (hashes, counts, paths).
- Never print secrets or credentials; do not open `.env` files.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/source.md` passes and covers items 1 to 3.


## Round 2 (G's dump gate, DEC-036 item 3 and DEC-002; this round overrides the round-1 constraints)
- G approved one fresh dump, 9 November 2026 07:26 GMT:
  - a snapshot-consistent read-only `pg_dump` of the source TeslaMate database, streamed over SSH;
  - token data excluded;
  - nothing written on the <private-server> and no change on TeslaMate's side (no role, config, container or host change);
  - restored into a new private loopback PostgreSQL copy on this Mac's internal drive.
- Access: load the `<private-server>` skill and follow its read-only access path and runbooks. Run `pg_dump` inside TeslaMate's database container with its output to stdout over SSH; no file and no temp file on the <private-server>. Any credential comes only through `op-cached` into a variable, never printed. Do not run `<private-server>` or anything that changes TeslaMate.
- Steps:
  1. Read-only preflight on the source: server and pg_dump versions, `pg_database_size`, the newest schema migration version, and the list of tables and columns that hold tokens or secrets (TeslaMate's `tokens` table at least).
  2. Dump with `--format=custom` and `--exclude-table-data` for every such table, streamed to `~/dev/machine/records/teslatlas/hub-evidence/M03-T01/teslamate-readonly-<UTC stamp>/teslamate.pgcustom` (directory 0700, file 0600). Record the start and end UTC and the archive sha256.
  3. Prove the exclusion: `pg_restore -l` lists no TABLE DATA entry for any excluded table.
  4. Restore: `initdb` a new PostgreSQL 18 cluster (Homebrew `postgresql@18`) at `~/dev/machine/records/teslatlas/store-copy/pg18-20261109/` (0700), listening only on 127.0.0.1:<port>, with database and role `teslamate`. Start it with `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/tools/detach.sh`, so it outlives this session. Run `pg_restore --no-owner --no-privileges` and keep the restore log beside the archive.
  5. Verify:
     - per-table row counts on the restored copy, and the same counts on the source for cars, drives, positions, charges and charging_processes (one read-only statement each);
     - 0 rows in every excluded table;
     - the restored schema migration version equals the source's.
- Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/receipt.md`, a redacted attestation with paths, hashes, versions, UTC times, counts and the exclusion proof. Write no personal data, VINs, addresses, coordinates or credentials. Then rewrite section 1 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/source.md`: this restore becomes the rehearsal source, with its snapshot identity. Rollback is to stop the cluster; nothing on TeslaMate needs undoing; deleting the restore needs G.
- Constraints:
  - write only the two internal directories named above and `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/`;
  - never write raw data to the 4TB, the repos or plan files;
  - stop and report if the internal drive would fall below 40 GB free, if port <port> is in use, or if any step would write on the <private-server>.
- Done when `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/receipt.md` passes, the restored copy answers on 127.0.0.1:<port>, the counts match, and the exclusion is proven.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T01

## RESULT M03-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
