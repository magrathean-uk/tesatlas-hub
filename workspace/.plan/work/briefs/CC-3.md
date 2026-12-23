# Brief CC-3 - the charge rule holds through a real hand-back on a store

<task>
New hub worktree from task/CC-2-cc2 (74494f7f: main 836529ed plus CC-1, the charge session ledger, and CC-2, the stored fee flag at schema rung 84; the lead's lane passed check, clippy and cc2_ 7, charge_continuity_ 29, lifecycle 410, migration 99, handback 58 and the rest). Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/design.md, the CC-3 entry and the case table. One outcome: the rule holds through `close_open_sessions_at_handback`, the state blob's encode, a store reload and the next window's intake on a real store, proved by end-to-end tests.
</task>

<scope>
Files: a storage test module beside `src/storage/db/collection_coverage.rs` (tests only) and its module line. No production change: if a test shows a defect, stop and report `status: blocked` with the failing case, file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/CC-3-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Filter `charge_continuity_store_`: C01, C07, C17 and C18 end to end with a store reopen between windows (C24); C27 (an idle vehicle: no event, no rows, catalogue order unchanged); C31 pinned. Still passing: `charge_continuity_`, `cc2_`, `lifecycle`, `handback`, `coverage`. clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/CC-3/notes.md. End with the RESULT block, at most 5 lines.
</output>
