# Brief M03-T28b round 2 - owner-channel repair controls and the fixture journey

<task>
New hub worktree from task/M03-T28a-t28a (6d36456f: M03-T27a-e plus the monthly scheduler; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T28a/notes.md). Split design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T27-SPLIT/design.md, section "M03-T28b". One outcome: Check now, on/off, Protect, attest selected candidates, Undo (batch or component), Retry and a summary work over the authenticated owner channel, each returning a job receipt at once; a fixture Hub with imported broken drives is attested, repaired, restarted and undone through that channel, and its served packs show each state. This is the first task that makes repairs reachable in production (a manual Check now); automatic runs stay off.
</task>

<scope>
Round 2, same worktree and branch. Round 1 stopped on scope (notes /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T28b/notes.md). Lead ruling: add `src/application/main/dispatch.rs` (the service backend, its construction, command forwarding and the Command arm) and a unit-test module beside `src/runtime/operator/` (or the existing operator tests file) for `broken_drive_repair_control_`. Another branch (NOW-2) changes the serve start in dispatch.rs; keep your change to the backend and forwarding.
Files as the design: `src/runtime/operator/channel.rs`, `authority.rs`, `admission.rs`, `cli.rs`, `src/application/main/control.rs`, `tests/broken_drive_repair_journey.rs` (new), `provenance-manifest.json` if needed. Other branches (STREAM-STOP-ALLOWANCE, ISS106) also change `authority.rs`; keep your change to the new operator verbs so merges stay clean. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/M03-T28b-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. No vehicle commands; the repair controls touch only the Hub's own history.
</instructions>

<acceptance>
Filters `broken_drive_repair_control_` (more than zero tests) and `cargo test --locked --test broken_drive_repair_journey` pass; still passing: `broken_drive_repair_`, `runtime::operator`, `service_cli` (binary tests), `handback`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T28b/notes.md: the verbs, their authority checks, what T28c calls. End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T28b

## RESULT M03-T28b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T28b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T28b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label M03-T28b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T28b/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
