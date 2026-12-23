# Brief M03-SEAM-R3 - design sheet for the import seam after a failed review (read-only, no code)

## Context
- You run from the workspace checkout `/Users/owner/dev/source/teslatlas-service`, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/`. Hub code is read at branch `task/M03-T10-apply-import-seam` (f73f835) with `git -C /Users/owner/dev/source/teslatlas-service/hub show` and `grep` only; never change any checkout's HEAD, index or branch. The hub repository is public. Rule 1 (DEC-070): no TeslaMate source is opened; its documented schema and behaviour are fair inputs.
- Goal line (M03 Definition of Done): "Import cutoff to own collection and back loses and duplicates nothing". Blocks `### M03-T04`, `### M03-T05` and `### M03-T10` in `.plan/milestones/M03-import.md`.
- What exists: M03-T04 (plan, a046ff1) and M03-T10 (applied in the store, f73f835; clashing source ids become 2^50+id). Reports: `hub/.plan/work/M03-T04/result.md` and `notes.md`, `hub/.plan/work/M03-T10/result.md`.
- The review that failed it: `.plan/work/REV-M03-T10/result.md` and `findings.md` (7 blocking, 5 non-blocking). Its findings are evidence: confirm the important ones against the code before building on them.
- Constraints that do not move: the sync profile the App is built against is frozen (`hub-sync-v1@1.4.0`; see `.plan/ARCHITECTURE.md`); the source is read-only and never written back; rows the Hub collected in a window are the Hub's; `.plan/archive/MASTER_PLAN.md` rows "Migration" and "History" (search those words) are owner decisions; a schema change is allowed when it is the sound answer, but must be named with its migration and its effect on backups, restore and the frozen profile.

- Extra notes (they take precedence over the task list below where they differ): Revision round, the only one. A first design exists: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM/design-v1.md. Ignore every other file in that folder and the folder /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R2: two earlier runs were started by mistake without these notes and may be rewriting them. An other-vendor validation of v1 returned 'build with changes' with blocking findings: /Users/owner/dev/source/teslatlas-service/.plan/work/VAL-M03-SEAM/result.md. Write the revised design as design.md in your own work directory (at most 180 lines), starting from v1, not from scratch. Confirm each validation finding against the code before accepting or rejecting it, and say which you reject and why. The ones that change the design most: (1) the App's Rust core carries drive and charge ids as i32 in many readers, caches and the binary map bridges (/Users/owner/dev/source/teslatlas-service/app/teslatlas-core, read-only for you), so ids at 2^52 break the App: either choose a Hub id range that every existing consumer can hold (state the largest id each surface can carry per table, and the size of the source's ids from the code and the figures in /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T02/receipt.md, never from private data), or add the App-side work as explicit prerequisite tasks with their cost, and choose; (2) import seeding and restored lifecycle state can still allocate Hub rows below the range; (3) whole-session replacement loses Hub children beyond the source copy's extent; (4) a later source time correction separates a skipped source row from the Hub row it matched; (5) clients can see the replacement before the tombstone; (6) base replacement after collection; (7) restored-open coverage against standalone positions; (8) the v80 inference is wrong for stores holding 2^50-translated rows: M03-T10 never landed on main and no collection window has run, so say plainly whether v80 may assume no such store exists and what guard refuses one; (9) the credential guards that require schema version exactly 78 or 79. Weigh the validator's simpler design if it gave one. Prefer the design with the fewest moving parts that meets the goal line; a design that needs App changes names them as tasks for the App plan. Hard stop: end before 15:40 GMT today. Finish with the same RESULT shape and the updated task list.

## Task
Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md` (at most 150 lines, plain UK English, path:line references, no code beyond names and one-line signatures) that settles:
1. Identity: how imported rows and Hub-collected rows get ids that can never clash, are stable across replays and later imports, and are the same id everywhere a reader sees them (store, packs, sync, tombstones, exports, backups, the collector's id allocation). Compare at least two approaches (the current numeric offset; a separate id space or origin marker; any better one) against the frozen profile, and choose one.
2. Ownership: the signal that says a stored row came from the import or from the Hub, stable across relabel, source rewrites and deletions.
3. The cutoff: where the handed-back window intervals live so that a restore, a new host and a later import all see them; store or backup or refusal, with the consequence of each, and one choice.
4. Charges, charge samples and positions: the same rules as drives, including a row that straddles a window edge and a session the Hub inherited from an open import.
5. What of M03-T04 and M03-T10 stays, what changes and what is removed.
6. The build order: the smallest list of tasks, each about 90 minutes for one writer, each with its files, its focused tests (named scenarios, including the review's missing ones: replay after a clash, a row across a window edge, publishing between two windows, restore, charge supersession, sync ids against pack ids) and a verify command; mark which are risk:high (schema) and which can run in parallel. Say where M03-T05 (later imports are incremental) fits.
7. Open points that only the owner can decide (product behaviour, not code), if any, each with a recommendation. Expect none or one.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/`. No builds, no test runs, no git writes. No VINs, addresses, coordinates or credentials. Write flags out in full in commands.

## Done when
Finish with this block and nothing after it (at most 40 lines):
```
## RESULT M03-SEAM-R3
status: done | partial | blocked
summary: <the chosen answer to points 1 to 3 in one line each, then the task list as ids and titles>
changes: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md
verification: <what you read and confirmed>
risks: <up to 3>
questions_for_g: <product behaviour only, with a recommendation, or none>
```


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-SEAM-R3

## RESULT M03-SEAM-R3
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-SEAM-R3 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
