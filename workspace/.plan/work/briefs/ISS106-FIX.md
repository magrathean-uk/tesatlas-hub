# Brief ISS106-FIX - repair round after REV-CX-ISS106

<task>
New hub worktree from task/ISS106c-c (4fdd2138). The Codex review asks for changes: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS106/findings.md (read it whole). One outcome: every P1 and P2 in it is fixed, each proved by a test that fails on 4fdd2138 and passes after (name each test after the finding), or, where you show a finding is wrong, a test that pins the correct behaviour and a reasoned line in your notes. 
</task>

<scope>
Files: the files the findings name and their tests. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/work/jobs/tesatlas/ISS106-FIX-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
The new tests pass; still passing: design_later_106_, compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit, live_delta_, retired_lineage, seam_physical_route_, handback, design_later_60_, import_state_compaction_. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/ISS106-FIX/notes.md: each finding, its fix or reason, its test. End with the RESULT block, at most 8 lines.
</output>

<resume>
An earlier run on this branch was stopped by the Mac restart (22 Nov 16:25 GMT). Your worktree already exists: read its commits since the base and any uncommitted work first, keep what is sound and continue from there; do not restart. Machine load rules changed: read DAY-RULES rule 19 (it replaces rules 13 and 14).
</resume>
