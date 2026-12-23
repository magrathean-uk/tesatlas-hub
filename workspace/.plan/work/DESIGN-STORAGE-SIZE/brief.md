# Brief DESIGN-STORAGE-SIZE - the Hub's disk use within about 1.5x the source database

Read-only design. Hub at main (git show only; no build). Read DEC-250 at the end of /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md, the M08-T20 storage design /Users/owner/dev/source/teslatlas-service/.plan/work/M08-T20/design.md, M08-T29 (census and reclaim: src/storage/db/catalogue_maintenance.rs) and the kept raw stage (src/import/source_db/importer/physical_kept.rs and its hand-back users).
Facts on the owner's Hub (counts only): hub.sqlite 2.1 GB; packs/sha256 0.47 GB; packs/physical-kept/.staging holds two 10.0 GB sqlite stages, one named by the vehicle id (kept for the next hand-back) and one by another id; the TeslaMate database is 2.3 GB.
Answer: (1) what the kept stage holds and what a hand-back actually reads from it; (2) the smallest correct design that keeps hand-backs exact while the stage shrinks to what they need (row subset, compaction, compression, VACUUM), with expected size for this store; (3) when the stage can be dropped (after a takeover ends imports from the source, DEC-172), and how; (4) whether the second stage is reclaimed by the M08-T29 census on current main, and if not why; (5) any other large item (sqlite free pages, WAL, old packs) and its fix. Then 1 to 3 implementation tasks with files, acceptance (a size check on a fixture plus a projection for this store) and verify commands.
Rules: no TeslaMate source; counts only. Output /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md (at most 150 lines).


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DESIGN-STORAGE-SIZE

## RESULT DESIGN-STORAGE-SIZE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label DESIGN-STORAGE-SIZE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
