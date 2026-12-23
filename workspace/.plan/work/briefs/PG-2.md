# Brief PG-2 - the hand-back's stored-row reads are consistent and take no write lock

<task>
Hub worktree from integ/20261121d (db395b0f). Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/design.md (read sections 0, 1.2 and the PG-2 entry under 1.8). Why now: the COLLECT-GATE branch lets poll ticks commit while a hand-back holds the publication gate, and its Codex review (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/findings.md, the P2 on charge samples) shows the hand-back's separate SELECTs can then read a charge sample without its charging process. One outcome: `import_seam_stored_rows` reads its four tables in one read transaction; the seam dry run runs in a DEFERRED read transaction and holds no SQLite write lock; a `PlanBasis` read (design 1.2 items 1 to 5) exists as one store call. Behaviour otherwise unchanged (still under the gate).
</task>

<scope>
Files: `src/storage/db/import_seam_publication.rs`, `src/storage/db/import_seam_ahead.rs`, `src/storage/db/physical_v3_admission.rs` (the basis read only) and their tests. Another branch (M03-T27c) changed import_seam_ahead.rs lines 782-808 for the repair layer; keep your change away from that comparison so the merge stays clean. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/PG-2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `pg2_` (more than zero tests): a writer committing between the drives and positions reads cannot produce a mixed `ImportSeamStoredRows` (a test hook between statements); a collector-style IMMEDIATE commit succeeds while a seam dry run is in progress; the `PlanBasis` read returns the same values as the separate reads on a quiet store. Still passing: `handback`, `seam_physical_route_`, `import_seam`, `design_later_60_`, `kept_archive`, `live_delta_`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md. End with the RESULT block, at most 6 lines.
</output>
