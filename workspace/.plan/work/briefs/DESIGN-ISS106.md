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
