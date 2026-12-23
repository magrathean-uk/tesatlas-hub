# Brief STORAGE-T3a - frozen final physical base: the record and its retention

<task>
First of four serial tasks that let the Hub drop the kept raw stage after the takeover from the source (design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md section 3 and implementation item 3; DEC-250, DEC-172). This task delivers one thing: a durable "frozen base" record for a vehicle that names the pack objects of one verified, published physical head, and every sweep keeps what it names. Opus because this is deletion authority over the only copy of imported history.
</task>

<context>
Hub worktree from the integration tip that is about to become main (STORAGE-T1 kept archive, STORAGE-T2 reference-led reclaim, issue #60 import publication intents with `ImportPublicationHolds`). Read their notes for the patterns to reuse, not to redo: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T2/notes.md and /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md. Later tasks, not yours: T3b publishes hand-backs from the frozen base plus Hub rows; T3c is the finalisation transition and the import refusal; T3d retires the kept stage.
</context>

<scope>
In: a library function that freezes the current physical head of a vehicle into the record (it refuses a withheld or restating head, a pending import-publication intent, or a head that does not verify); the record itself (hub_metadata key per vehicle, a schema rung after v83 only if a key cannot carry it); retention in pack garbage collection, `storage-census` and `--reclaim`, backup member selection and restore. The record carries the source binding and enough provenance for T3b to tell, for every row in the frozen packs, whether it came from the source import or from the Hub; use what the head publication already knows and write down exactly how in your notes.
Out: no production caller of the freeze function (tests only), no change to the hand-back publisher, the takeover command, import entry points or the kept stage, no protocol or App change. Likely files: `src/storage/db/{physical_v3_admission.rs,catalogue_maintenance.rs,maintenance.rs}`, `src/sync/hub_pack/` readers, backup modules under `src/storage/data_recovery/`, and their tests.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Rules 13 and 14: one lane entry per verification, started as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-check-N -- <lane command>` and awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; never wait for a slot in your session. Write tests first where the seam is clear (the record round trip and each sweep).
A damaged, ambiguous or non-canonical record is refused ownership, as in STORAGE-T2: nothing it could name is deleted. Stores with no frozen record behave exactly as today.
</instructions>

<acceptance>
New test filter `frozen_base_` (more than zero tests), covering: (1) freeze then read back, with the refusals above; (2) after several successor heads and a pack garbage collection, every frozen pack is still present and decodes with the existing authenticated decoder to the logical digest recorded at freeze; (3) `storage-census --reclaim` keeps them and counts them as needed, twice in a row with identical receipts; (4) backup, restore, then (2) again on the restored store; (5) a damaged record makes reclaim refuse and delete nothing. Existing filters still pass: catalogue_maintenance, storage_reclaim, kept_archive, design_later_60_. `cargo check --locked --all-targets`, clippy `-D warnings` and the four repository gates pass. Commits with pathspecs. If the lane gave no slot: commit and report `status: done-unverified` with the commands not run.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md: the record's shape, the freeze function's signature and refusals, how T3b reads provenance, and what each sweep now does. End with the RESULT block, at most 10 lines.
</output>
