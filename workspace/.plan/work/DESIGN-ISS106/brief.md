# Brief DESIGN-ISS106 - design for issue #106 (collection publication blocked at a full import lineage) (read-only)

<task>
Read-only design. Outcome: one file that settles how the Hub recovers publication capacity when a mixed or import lineage is full, small enough to implement in one to three serial tasks with one observable outcome each. No code change. Opus because it replaces a compatibility base under the publication gate and must be correct before and after the takeover from the source.
</task>

<context>
Read the issue with `gh issue view 106 --repo magrathean-uk/tesatlas-hub` (read only; never comment or edit). Earlier design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md, the row for #106 and section "#106 - capacity recovery without weakening the seam" (line numbers there are from an older main). A first attempt stopped before code; its findings and proposed shape are in /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md under "#106 - not delivered": the trigger is in the collector (`src/collection/collector/owner_supervision.rs`, `compact_v2_lineage_if_needed_with_limits_guarded`), there is no production fold of a lineage into one snapshot, and a base built from the materialised read model would drop imported positions and charges.
What has changed since, which the design must fit (read the notes, then the code with `git show`/`git grep`; the worktree is hub main 4173bbbd, the storage branches are readable refs):
1. Issue #60, landed: every import writes a durable capture and a publication intent (`src/storage/db/import_publication.rs`, `src/import/source_db/importer/import_publication.rs`); notes in the BATCH-A1 file above.
2. STORAGE-T1/T2, landed: the kept raw stage is a compact archive with reference-led reclaim.
3. STORAGE-T3a and T3b (branches task/STORAGE-T3a-t3a and task/STORAGE-T3b-t3b, notes /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md and /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3b/notes.md): after the takeover the raw stage is retired and the only copy of imported history is the frozen physical base (2.2 physical packs) plus the store's own rows. So name the source of imported rows for the fresh base in both states: before the takeover (kept capture) and after it (frozen base), or show that one source serves both.
Decide and justify: where the recovery runs (collector loop, hand-back thread or a maintenance step) given that the collector loop must not stall (a live stream is being consumed there); the transaction boundaries and what a crash at each leaves; how pending sync mutations are consumed; which refusal stays generic (the unplanned-seam refusal is not relaxed) and what the distinct capacity refusal says.
Fences: never open TeslaMate source code; no builds, tests, network, installed Hub or owner data; no new wire format or protocol profile; UK English, no em dashes, no time estimates.
</context>

<output>
Write /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISS106/design.md, at most 110 lines: the mechanism step by step with the code points (file:line) it attaches to; the crash table; then the tasks (id ISS106a ...), each with one observable outcome, files, a test filter `design_later_106_...` with the cases that prove it, existing filters that must still pass, dependencies, the model it needs (Sonnet, or Opus with the reason) and whether it is Tier A. Say plainly if any part must wait for STORAGE-T3c (the finalisation transition) or can land before it.
Finish with the RESULT block; put nothing after it.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DESIGN-ISS106

## RESULT DESIGN-ISS106
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DESIGN-ISS106/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DESIGN-ISS106/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label DESIGN-ISS106 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/DESIGN-ISS106/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
