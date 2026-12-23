# Brief STORAGE-T3b - publish hand-backs from the frozen base, with no raw stage

<task>
Second of four serial tasks that let the Hub drop the kept raw stage after the takeover from the source (design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md section 3, the "takeover publication lane" bullet; DEC-250, DEC-172). One outcome: a library publication lane that builds the ordinary full 2.2 physical head and delta from a frozen base record plus the store's own Hub rows, with the raw stage, kept archive and source session files absent from disk. Opus because this replaces the input of the phone-facing publication and must not apply the seam twice.
</task>

<context>
Your worktree starts at STORAGE-T3a (98ba14c2): the frozen base record, `freeze_physical_v3_base`, `verify_frozen_physical_v3_base`, the strict reader and the provenance rule `hub-id-range/v1`. Read /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md first ("How T3b reads provenance"). The existing path you sit beside: `src/import/source_db/importer/physical_kept.rs` and `physical_route.rs` (hand-back publisher and planner), decoder `src/sync/hub_pack/physical_row_scan.rs`. Later tasks, not yours: T3c records that source imports have ended and makes the hand-back publisher choose this lane; T3d deletes the kept stage.
</context>

<scope>
In: a new lane (new module beside physical_kept.rs) that decodes the frozen packs with the existing authenticated decoder, keeps every imported row exactly as frozen, removes the Hub-owned rows of the frozen head by provenance, adds the store's current Hub rows with the parent and endpoint closure they need, deduplicates repeated root rows exactly, and publishes through the existing physical publication (full head, delta, revision stamping as issue #60 left it). No-op detection without decoding where the existing path has it. A damaged or missing frozen record or pack is a clear refusal; the lane never falls back to a raw stage.
Out: no production caller (the hand-back publisher still takes the raw-stage path; tests call the lane directly), no change to freeze or retention (T3a is under review: do not edit `frozen_physical_base.rs` or `catalogue_maintenance.rs`; if you need something there, say so in the RESULT), no takeover command, import entry point, protocol or App change. Do not feed frozen packs back through the raw-source seam planner.
You must settle and write down one invariant: why the imported rows of the frozen head stay final after imports end (which later coverage changes, corrections or deletions of Hub rows could ever need a source row that the frozen head no longer holds). Enforce it with a refusal where it could be violated, and test that refusal.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Rules 13 and 14: one lane entry per verification, started as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3b-check-N -- <lane command>` and awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; never wait for a slot in your session. Write the equivalence test first.
</instructions>

<acceptance>
New test filter `takeover_lane_` (more than zero tests), each with the kept stage, archive and session files deleted from the test store before the lane runs: (1) equivalence: for the same store state after the freeze (new drives and charges, a corrected and a deleted Hub row, a month rollover) the lane's head has the same logical row digest and per-table counts as the head the existing raw-stage path publishes on a twin store, with time fixed; (2) three lane publications in a row: imported rows stay digest-identical to the frozen ones and Hub rows are neither duplicated nor lost; (3) an unchanged hand-back publishes nothing; (4) a kill after the publication intent and before the head is stamped resumes to the same head; (5) backup, restore, then a lane publication on the restored store; (6) a damaged frozen record or a missing frozen pack refuses clearly; (7) the invariant refusal above. Existing filters still pass: handback, seam_physical_route_, frozen_base_, design_later_60_, kept_archive. `cargo check --locked --all-targets`, clippy `-D warnings` and the four repository gates pass. Commits with pathspecs. If the lane gave no slot: commit and report `status: done-unverified` with the commands not run. If equivalence (1) cannot hold for a reason in the design, stop there and report `status: blocked` with the smallest counter-example instead of weakening the test.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3b/notes.md: the lane's entry point and signature, the invariant and its refusal, what T3c must call and when. End with the RESULT block, at most 10 lines.
</output>
