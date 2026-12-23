# Brief DESIGN-M03-T27-SPLIT - split the broken-drive repair publication (M03-T27) and schedule (M03-T28) into small serial tasks (read-only)

<task>
Read-only design. Outcome: one file that splits M03-T27 into three to five serial tasks and M03-T28 into two or three, each with exactly one observable outcome, so that each can be given to one worker and reviewed alone. No code change. Opus because the split has to hold across the import, hand-back and phone-publication paths that changed this week.
</task>

<context>
The approved design is /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T26/design.md (read it whole; the task blocks for T27 and T28 are at its end). M03-T26 (evidence capture and the repair planner, schema v83) is landed: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T26/notes.md. The design predates four changes you must fit the split to; read their notes, then the code with `git show`/`git grep` (the worktree is hub main 4173bbbd; the two storage branches are refs you can read):
1. Issue #60, landed: import publication intents and revision-bound serving (/Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md; `src/storage/db/import_publication.rs`).
2. STORAGE-T3a, about to land (branch task/STORAGE-T3a-t3a): the frozen final physical base record (/Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md).
3. STORAGE-T3b, in review (branch task/STORAGE-T3b-t3b): after the takeover from the source, hand-backs publish from the frozen base plus the Hub's rows through `publish_takeover_lane`, under the invariant that imported rows are final (/Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3b/notes.md, sections "The invariant and its refusal" and "Known limits"). A repair changes how imported drives are presented, so say exactly how repairs compose with that lane without breaking its invariant (for example as a layer applied after the frozen rows are read), and with the raw-stage path that still runs before the takeover.
4. Issues #98 and #109, about to land (branch task/ISS98-109): offered packs stay fetchable under leases (/Users/owner/dev/source/teslatlas-service/.plan/work/ISS98-109/notes.md); prepared-map caches and old packs are now leased objects.
Fences: never open TeslaMate source code; no builds, tests, network, installed Hub or owner data; UK English, no em dashes, no time estimates.
</context>

<output>
Write /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T27-SPLIT/design.md, at most 140 lines:
- For each task: id (M03-T27a ...), the one observable outcome, what it must not do yet, files (repository-relative, as narrow as the outcome allows), a new test filter name with the cases that prove the outcome, the existing filters that must still pass, what it depends on, the model it needs (Sonnet, or Opus with the reason) and whether it is Tier A (schemas, storage deletion, phone-facing contract).
- Order the tasks so each lands on main alone and leaves main correct: a task whose behaviour is not reachable in production until a later task lands must say so.
- A short section "Composition with the takeover lane and #60" with the rule you chose and the code points (file:line) it attaches to.
- A short section "What changed against the old design" listing anything in the old T27/T28 blocks that is now wrong or already done.
- The phone witness in T28 belongs to the App session: keep it as an external item, not a task.
Finish with the RESULT block; put nothing after it.
</output>
