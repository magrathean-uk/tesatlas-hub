# Brief M03-T25 (repair) - the import with broken drives after its one review

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (how heavy commands run on this Mac; lane label M03-T25). Your worktree: `/Volumes/4TB/dev/worktrees/hub/M03-T25`, branch task/M03-T25-broken-drives, head 03489619. The review of that commit: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M03-T25/findings.md` (verdict changes-required: B1, S1 to S4, three notes). This is the one repair round; the reviewer then gives one yes or no. The lead's rulings, each its own commit with its tests:

1. B1. The positions of the one open drive that the import hands over to the lifecycle are not detached: they are excluded from detachment exactly as before your change, and the position parity check counts them as held by the open session. Test, as the reviewer asks: a source with one open drive, import, the lifecycle closes the drive, a second import, then every position id exists in exactly one form.
2. S1. Add the test the production path lacks: a direct or staged import that follows a base which omitted the positions of broken rows produces one successor delta holding exactly those positions, and no full rebuild. Then look again at commit e9c884ae: if `publish_history` has no production caller, the fingerprint versioning there serves nothing in production; remove that change, or say in your notes what in production needs it.
3. S2. The number the report gives the owner is the number of broken rows by their shape, as DEC-191 defines them (no end, no distance, one position), including a broken row that is the car's last, rows tied on start time and the last row of a run at the end of the history. If the count of those confirmed by a following drive is still useful, report it as a second field with a name that says so.
4. S3. Make the three tests able to fail for their named faults: the end-date check (a fixture whose completed drive is not the latest), the car filter (a second car in the fixture), and the native check (an exact relation between detached positions and broken rows, not "at least").
5. S4. An accounting check that fails the import: the positions detached are exactly the positions under rows set aside as broken, and a completed drive's positions can never be detached. One test that breaks it on purpose.

Limits: nothing is written to the source; no change outside `src/import/source_db/`, its tests and `src/application/main/migration.rs`; the hand-back publication files (`importer/physical_kept.rs`, `physical_publication.rs`, `stage.rs`) belong to another writer and are not edited. A test file of the modules you change is always in scope: do not stop to ask about one. Verify in one lane entry: check for all targets; the broken_drive and import tests by name; Clippy with -D warnings; the layout, provenance, strict name-policy and own-code gates. No native run is needed again unless a ruling changes what the two receipts counted; if it does, say which number changes and why, and rerun it inside a lane entry with the server on loopback only and stopped afterwards.

Done when: the five points hold at your final commit, the worktree is clean, and the RESULT names that commit and, for each point, the test that fails without it.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T25

## RESULT M03-T25
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T25/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T25/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T25 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
