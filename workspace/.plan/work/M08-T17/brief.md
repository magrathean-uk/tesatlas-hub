# M08-T17 round 3 - route (a): the Clippy fix, and the golden fixtures refreshed with proof

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T17; all eleven rules). Your branch is `task/M08-T17-dependency-advisories` (83e6c959). First merge `origin/main` into it (a true merge: main has moved and now holds M08-T19 and M08-T25), then `cargo check --locked --all-targets`.

Why. A whole-suite run on a candidate that held this branch failed twice because of it: Clippy at `src/storage/db/tests/b3_c9_cc.rs:215` (a conversion that rusqlite 0.41 makes useless) and the test `sync::hub_pack::tests::delta_v2_fixtures_regenerate_deterministically_and_validate_lineage` (`src/sync/hub_pack/tests/deltas.rs:669`, NotFound). The other vendor then read both commits; its findings are the standard for this round: `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-M08-T17-PACKBYTES/findings.md` (sections 1, 2, 5 and 6). Route (a) is decided (DEC-232): SQLite 3.54.0 writes its own version into the file header, so the same rows give another pack digest; an installed Hub does not depend on reproducing an old digest; the frozen fixtures are refreshed. No header rewriting, no migration.

The task, in this order:
1. The Clippy fix (section 6 of the findings).
2. Before you refresh anything, prove what changed. For every golden pack: decode the frozen file and the pack that the new library writes for the same request, and compare (a) the decoded SQLite contents table by table and row by row, the schema included, (b) application id, user version and page size, (c) the manifest's fields other than digests and sizes, (d) the lineage relations the test validates. Do it as a test or a small ignored tool in the test module, with no new dependency. Put the result in your notes as a table: per pack the old digest, the new digest, "decoded contents equal" yes or no, and the offsets of the header bytes that differ. Expected: only header bytes within 24-27, 92-95 and 96-99 differ in the decoded image. If a row, the schema or any other byte differs, STOP and report it; do not refresh.
3. Refresh the golden set through the repository's own refresh path (the test file documents it, `deltas.rs` near lines 594 to 685): packs, manifest, SHA256SUMS and every copy inside this repository (search `protocol/`, `sdk-typescript/`, the tests and the conformance data for the old digests; list what you found). Pack files that the manifest no longer names leave with `git rm`.
4. Search the repository for any other frozen digest of a pack that the new library writes differently (conformance vectors, profiles, documents) and treat each the same way; list them. Do not edit a protocol contract file that states allowed values unless a test demands it: report instead.
5. Run by name: the fixture test, the `sync::hub_pack` and `storage::db` test groups, Clippy with `-D warnings`, `scripts/audit-dependencies.sh` (expected: no line naming a vulnerability), the protocol conformance checks that read these fixtures (name them), and the four gates. The lead runs the whole suite at night.

Limits: test code, fixtures and the one Clippy line. No change of the pack format, of header bytes, of writer settings or of product behaviour. No app tests: they are on hold on this Mac and the lane refuses them.

Notes go to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T17/round3-notes.md`.

Done when: the notes hold the comparison table and the list of refreshed files, and the RESULT names your final commit, the test counts, the audit result and anything you had to leave.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T17

## RESULT M08-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
