# Brief REV-CL-M03-T25 - the one review of the import with broken drives at 03489619

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `03489619` (branch `task/M03-T25-broken-drives`). Review `git diff 878cd3ca...03489619` (five commits; `src/import/source_db/{projection,direct,fragments,importer}.rs` with their tests, and `src/application/main/migration.rs`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A GPT model (Codex) wrote it.
- Why it exists. The source logger keeps one row per drive. When it loses the car's live stream during a drive and gets it back, it opens a new drive row each time, so the owner's source database holds runs of rows with no end time, no duration, no distance and exactly one position each, followed by the real drive. The owner's ruling (DEC-191 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`): such rows stay in the source, other users have them too, and the import must work with them. The rule the writer was given: the import neither fails nor presents a broken row as a drive of its own; the positions that hang on broken rows are not lost; the import's report says how many broken rows the source holds; nothing is written to the source. Task brief: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M03-T25-broken-drives.md`; acceptance: the block "### M03-T25" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; the writer's notes and receipt: `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T25/notes.md` and `evidence.md` (counts only; it ran two native imports of read-only copies of the owner's source: 31 and 83 broken rows, every position kept). Claims to be checked, not trusted.
- Reported executing results at 03489619: all-target check; 7 broken_drive tests; 485 import tests; Clippy with -D warnings; the repository gates; the two native runs.

## Task
1. The rule: follow one broken row and its one position from the source to what the phone would be served. Is it never a drive of its own, is its position kept, and where is it attached or kept detached? Is the count in the report the count of the predicate?
2. The predicate for "broken": state it from the code. Can it take a real drive for a broken one, or the reverse? Walk through at least: a drive still in progress at the snapshot (no end yet, many positions); a finished real drive with a single position; a row with no end but with a distance; a broken row that is the last row of the car; two cars interleaved.
3. Accounting: the per-table parity checks now count what is set aside. Can a real loss (a position or a drive that should have been imported) now hide inside "set aside" without failing a check?
4. The commit "version the projection fingerprint to recover omitted samples" (e9c884ae) and the change in `migration.rs`: what happens on a Hub that imported with the earlier fingerprint, at its next start, at its next hand-back publication and at its next import? Is anything projected or published again in full, on which trigger, and can rows be lost or doubled by it? The owner's store holds about 11.9 million imported positions, and a full re-publication costs him 12 to 14 minutes of one core today: say plainly whether this change causes one, and when.
5. Idempotence: the same source imported twice gives the same store; a source whose broken rows were later closed or removed, imported again, gives no duplicate and no orphan.
6. Nothing is written to the source, and nothing in the change was taken from the source logger's own code (the project's own-code rule: its schema and documented behaviour are fair inputs, its source is not).
7. The tests can fail for the faults they are named for; name any that cannot.
8. One paragraph on `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T25/repair-proposal.md` (a proposal for a later routine that repairs broken drives in the Hub on a schedule; nothing of it is built): the one thing in it most likely to lose or misattribute data.

Report blocking defects, then at most five should-fix items, then at most three notes, each with path:line and the concrete sequence. Blocking means: imported data can be lost, doubled or attached to the wrong drive; an import can fail on a valid source; an upgrade silently repeats heavy work or changes history that was already published. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M03-T25/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code. Do not start or connect to any database; the owner's data is not to be read.
- This is the one review of this change: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 03489619`.
