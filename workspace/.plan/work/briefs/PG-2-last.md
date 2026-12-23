# Brief PG-2-last - two bounded safety nets, no further review

<task>
Same worktree and branch (task/PG-2-pg2, head 3465c17d). The last Codex re-check (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-PG2/findings.md, read it whole) closes both earlier P2s and raises two new ones. Lead ruling at the review cap: one bounded last fix, each item proved by a test that fails on 3465c17d and passes after; no third review.
1. "Five stale snapshots can strand 1.4 publication": after the fifth stale snapshot the hand-back makes one final attempt under IMMEDIATE (the old behaviour, now only as the last resort), so gate-free writes (paired clients' authentication stamps, unrelated catalogue writes) cannot leave a vehicle unpublished; a conflict on one vehicle no longer aborts the vehicles after it in the loop.
2. "Production can commit and serve a seam the applied store would reject": the post-apply digest check runs in production again (inside the committing transaction, after apply): if the applied store's replan differs from what was accepted, the transaction rolls back with the existing conflict and the next attempt replans.
</task>

<scope>
Files: `src/storage/db/import_seam_ahead.rs`, `src/import/source_db/importer/physical_kept.rs` (the vehicle loop), and the PG-2 tests. Not `authority.rs`. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/PG-2-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Two new `pg2_` tests (five forced stale snapshots then a successful IMMEDIATE attempt, and the next vehicle still published after one vehicle's conflict; the reviewer's held-to-packed seam case rolled back by the post-apply check); the earlier seven pass; `handback`, `seam_physical_route_`, `import_seam`, `design_later_60_`, `kept_archive`, `live_delta_`, `rebind` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/PG-2/notes.md. End with the RESULT block, at most 5 lines.
</output>
