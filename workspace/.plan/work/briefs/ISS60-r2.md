# Brief BATCH-A1 round 2 - repair issue #60 after its review

<task>
Same worktree and branch (task/BATCH-A1-a1 at 4c6c8754). Outcome: every finding in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/findings.md (two P1, four P2, one P3) is closed with a regression test that fails before the fix. Issue #106 stays out of scope. Opus because the faults are crash and recovery orderings across durable boundaries.
</task>

<context>
Author notes for the code under repair: /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md ("#60 - what was built"). Finding 2 is about the reclaim that lands just before this work, so first run `git merge task/STORAGE-T2-st2` (5c30476e; it merges cleanly; a merge commit, never a rebase).
</context>

<instructions>
Lead rulings, so you do not have to choose:
1. Finding 1: take the reviewer's smallest fix. Both backup formats refuse under the shared gate at `begin_backup_snapshot` while a committed or unreadable import-publication intent exists, before any kept conversion, with a clear operator line (finish publication locally, then retry). Do not carry intent members through backup and restore.
2. Findings 2, 5, 6 and the P3: one rule. Files named by a pending intent (capture, adopted generation, source sessions, schema-2.2 facts, the capture `.staging` candidate of a live run) are protected in every sweep: `storage-census --reclaim`, the legacy conversion sweep, kept-base pruning in hand-back (`forget_physical_kept`) and the staging sweep. An abandoned capture candidate with no intent is swept. A failed adoption never discards the capture and never reports publication success.
3. Finding 4: a committed intent stays live until its publication finishes or a successor import commits. A new run does not overwrite it with a staging intent; refuse the new run clearly, or keep both, whichever is the smaller change.
4. Finding 3: every history-changing import commit path records the stale revision in its transaction, compatibility-only paths included; with no recovery capture the physical head is refused until the next full import.
Stores with no revision recorded keep today's behaviour. No schema rung unless a finding cannot be closed without one. No protocol or App change.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2, with the runner at its absolute path /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Rules 13 and 14 apply: one lane entry per verification, started as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/ISS60-r2-check-N -- <lane command>` and awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; never wait for a slot in your session.
</instructions>

<acceptance>
In one lane entry: `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked --lib` with the filters design_later_60_, kept_archive, handback, catalogue_maintenance, storage_reclaim, seam_physical_route_ and the backup tests you touched (each filter runs more than zero tests; design_later_60_ gains at least one test per finding). The four repository gates of rule 11 pass. One commit per finding or per rule above, with pathspecs. If the lane gave no slot, commit and report `status: done-unverified` with the commands not run.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md a table: finding, fix (file and function), test name. End with the RESULT block, at most 10 lines.
</output>
