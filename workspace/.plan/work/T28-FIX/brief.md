# Brief T28-FIX - repair round after REV-CX-T28

<task>
New hub worktree from task/T27-FIX-t27fix (d27339a7), which carries M03-T27a-e, T28a-c and the T27 repair round. The Codex Tier A review asks for changes: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-T28/findings.md (read it whole; eleven P2 findings on the repair scheduler and owner-channel verbs, reviewed at 9448ba2a). One outcome: every P2 in it is fixed, each proved by a test that fails on d27339a7 and passes after (name each test after the finding, prefix t28_fix_), or, where you show a finding is wrong or already closed by the T27 round, a test that pins the correct behaviour and a reasoned line in your notes. Design reference: .plan/work/DESIGN-M03-T27-SPLIT/design.md sections T28a and T28b. The Mac app files are not in scope. No vehicle command may become reachable.
</task>

<scope>
Files: the files the findings name and their tests. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR, rules 19 to 22 for machine load and lane checks). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Each lane check as `run-job --timeout 3600 /Volumes/4TB/dev/work/jobs/tesatlas/T28-FIX-check-N -- <lane command>` with an `expect` file, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 3700 <folder>`, naming only the changed tests plus the acceptance filters; after one timeout do not retry: commit and report `status: done-unverified` with the commands not run. Never push, merge or switch branches.
</instructions>

<acceptance>
The new tests pass; still passing: broken_drive_repair_, runtime::operator, handback, import_seam, the real-binary journey tests/broken_drive_repair_journey.rs and the bin test service_cli. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/T28-FIX/notes.md: each finding, its fix or reason, its test. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT T28-FIX

## RESULT T28-FIX
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T28-FIX/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T28-FIX/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label T28-FIX -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T28-FIX/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
