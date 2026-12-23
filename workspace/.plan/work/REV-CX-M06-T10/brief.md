# Brief REV-CX-M06-T10 - independent review of M06-T10 at 1e08acf

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `1e08acf` (branch `task/M06-T10-no-member-cap`). Review `git diff 2a69435...1e08acf` only.
- Criteria: the block "### M06-T10" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 1e08acf: base confirmation  cargo test --locked --lib m06_t10 : fail as expected;  cargo check --locked  and  cargo check --locked --tests  on d4c3903: pass, no warnings; layout, provenance and name-policy --strict gates: pass; the verify on be0b66a: 76 passed, 1 failed, a test-side check fixed in 1e08acf (restored no-op bodies are re-signed by M06-T09, so the test now compares packs only); block verify  cargo test --locked --lib data_recovery  on 1e08acf: pass (77 passed, 0 failed, 1 ignored). You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: You are the other-vendor reviewer (Codex); the author is a Claude model and no review of these commits has been done: say so first. The code is NOT in this checkout. Read it in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T10 (branch task/M06-T10-no-member-cap, head 1e08acf) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff 2a69435...1e08acf` (three commits; the base is M06-T09, reviewed separately). Read the block M06-T10 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md and /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T10/result.md with its notes. Judge: (a) with the fixed member cap gone, backup, verify and restore of a large catalogue stay bounded in memory and cannot be driven to exhaust memory, disk or time by a crafted or damaged bundle (member count, name length, declared sizes, nesting, duplicate or colliding names, path escapes), since the bundle is read before it is fully authenticated in places; (b) every limit that replaced the cap is checked before allocation, and arithmetic on sizes and counts cannot overflow; (c) a real large catalogue (many monthly packs, a long history) backs up and restores completely, with nothing silently skipped; (d) the tests would fail without the change and none was weakened. For each finding: file and line, why it is a fault, the smallest fix. List every defect class now; a re-check will judge only the repair. Faults already listed in the reviews of the neighbouring tasks (.plan/work/REV-CX-M06-T08/result.md, REV-CX-M06-T09/result.md, REV-CX-M06-T12/result.md) are known: do not repeat them, say only whether this diff makes one worse..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T10/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T10/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 1e08acf`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M06-T10

## RESULT REV-CX-M06-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M06-T10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
