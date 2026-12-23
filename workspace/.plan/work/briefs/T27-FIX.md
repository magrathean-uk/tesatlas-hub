# Brief T27-FIX - repair round after REV-CX-T27

<task>
New hub worktree from task/M03-T28c-t28c (2e711060). The Codex review asks for changes: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-T27/findings.md (read it whole). One outcome: every P1 and P2 in it is fixed, each proved by a test that fails on 2e711060 and passes after (name each test after the finding), or, where you show a finding is wrong, a test that pins the correct behaviour and a reasoned line in your notes. The branch carries M03-T27a-e and T28a-c; the review covers T27b-e. The Mac app files are not in scope.
</task>

<scope>
Files: the files the findings name and their tests. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/work/jobs/tesatlas/T27-FIX-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
The new tests pass; still passing: broken_drive_repair_, import_seam, handback, seam_physical_route_, design_later_60_, kept_archive, frozen_base_, catalogue_maintenance, storage_reclaim, data_recovery, runtime::operator. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/T27-FIX/notes.md: each finding, its fix or reason, its test. End with the RESULT block, at most 8 lines.
</output>

<resume>
An earlier run on this branch was stopped by the Mac restart (22 Nov 16:25 GMT). Your worktree already exists: read its commits since the base and any uncommitted work first, keep what is sound and continue from there; do not restart. Machine load rules changed: read DAY-RULES rule 19 (it replaces rules 13 and 14).
</resume>
