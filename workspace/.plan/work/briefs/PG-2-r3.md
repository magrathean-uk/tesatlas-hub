# Brief PG-2 round 3 - seam and stored rows from one snapshot, and no write lock while planning

<task>
Same worktree and branch (task/PG-2-pg2, head 4f4e78d7; notes /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md; design /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/design.md). The Codex review of the COLLECT-GATE + PG-2 pair (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE-PG2/findings.md, read it whole) closes COLLECT-GATE's own findings and leaves the pair's read consistency to you. Lead ruling, two outcomes, each with a test that fails on 4f4e78d7 (merged with task/COLLECT-GATE-cg where the case needs concurrent ticks) and passes after:
1. P2 "Hand-back can serve a head built from rows its seam did not see": the hand-back's seam decisions and the stored rows the stage copies come from one snapshot (or the stage copies only what the seam plan saw), so a tick that closes a drive between the seam commit and the stage read cannot put rows into the published head that the seam did not plan; those rows reach the next head instead.
2. P2 "A dry run can block collection on SQLite's write lock": planning and replanning never hold SQLite's write lock; only the final apply upgrades, and the IMMEDIATE fall-back does not hold the lock across planning reads. The regression test expects a collector-style IMMEDIATE commit to succeed during the whole dry run (change `pg2_consistent_reads.rs:221` accordingly).
Item 5 of the PlanBasis (the repair-layer digest and pre-row digests) moves to PG-4 by this ruling; leave it out and say so in the notes.
</task>

<scope>
Files: `src/storage/db/import_seam_publication.rs`, `src/storage/db/import_seam_ahead.rs`, `src/storage/db/physical_v3_admission.rs`, `src/import/source_db/importer/physical_route.rs` and `physical_kept.rs` (the stage's read of stored rows only), and the PG-2 tests. Another writer (M03-T27d) is changing `import_finalization/base_publication.rs`, `import_publication.rs` and `importer.rs`; stay out of those. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/PG-2-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Two new `pg2_` tests for the two outcomes; round 1's five still pass (with the changed expectation); `handback`, `seam_physical_route_`, `import_seam`, `design_later_60_`, `kept_archive`, `live_delta_` pass. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md. End with the RESULT block, at most 6 lines.
</output>
