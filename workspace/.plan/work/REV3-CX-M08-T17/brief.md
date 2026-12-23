# Brief REV3-CX-M08-T17 - yes or no on the third round of the dependency update: the Clippy line and the refreshed golden packs

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `b7e8fe48` (branch `task/M08-T17-dependency-advisories`). The round is `06578571..b7e8fe48` (06578571 merges main as of f92404c9). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. Binary pack files may be decoded with tools you have (zstd, sqlite3) into your own scratch folder; do not run cargo.
- You approved the update itself earlier (`/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T17/findings.md`) and analysed its effect on pack bytes (`/Users/owner/dev/source/teslatlas-service/.plan/work/INV-M08-T17-PACKBYTES/findings.md`). The lead took route (a). The brief of this round: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T17/round3.md`; the writer's notes with the comparison table and the list of refreshed files: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T17/round3-notes.md`; its result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T17/result.md`.
- The writer states: in all three golden packs the schema, rows, application id, user version, page size, manifest fields and lineage are equal before and after; only decoded bytes 98 and 99 differ, and in the two deltas also the stored text of the parent pack's digest; the set was refreshed with the repository's own writer test; three pack files left and three came; `scripts/name-policy/pins.json` changed for the three packs; no other frozen digest in the repository needed a refresh; archived evidence that names the old digests was left as it is.
- Reported executing results at b7e8fe48: the dependency audit passes with no vulnerability line; Clippy with -D warnings; the fixture test; the comparison tool; `sync::hub_pack` 68 passed; `storage::db` 590 passed; the four gates.

## Task
Answer yes or no: is this round safe to land? Check in particular:
1. The comparison tool (`compare_delta_v2_fixtures_with_regenerated_packs` in `src/sync/hub_pack/tests/deltas.rs`): does it really compare every table, every row and the schema of the old frozen pack with the regenerated one, and the header fields it names, so that a changed row, a missing table or another changed byte would fail it? Is the "parent digest mapping" the only tolerated difference, and is it exact (old digest text replaced by the new one, nothing wider)?
2. Decode the three removed and the three added pack files yourself (they are in the commit) and confirm or refute the table: differing decoded bytes, equal contents.
3. `fixtures/delta-v2/manifest.json` and `SHA256SUMS`: do they differ only in digests and sizes that follow from the new files? `scripts/name-policy/pins.json`: only the three pack entries?
4. The Clippy line: the fix of your findings, section 6, and nothing else in that file.
5. Scope: no change of the pack format, of writer settings, of header handling or of product behaviour in `06578571..b7e8fe48`. Name any other file the round touched.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M08-T17/findings.md`.

## Constraints
- Read-only except that folder and your own scratch. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this round.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: b7e8fe48`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV3-CX-M08-T17

## RESULT REV3-CX-M08-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M08-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M08-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV3-CX-M08-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
