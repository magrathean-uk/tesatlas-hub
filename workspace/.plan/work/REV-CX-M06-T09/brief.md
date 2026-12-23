# Brief REV-CX-M06-T09 - independent review of M06-T09 at 2a69435

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `2a69435` (branch `task/M06-T09-restore-regenerates-cursor-key`). Review `git diff 21edb34...2a69435` only.
- Criteria: the block "### M06-T09" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: by the author on 2a69435: confirmation  cargo test --locked --lib restore_revocation_  with the regeneration call disabled: 4 failed as expected, then the file was restored. Block verify on 2a69435:  cargo test --locked --lib restore_revocation  pass (6 passed);  cargo test --locked --lib data_recovery  pass (72 passed, 1 ignored). Layout, provenance and name-policy --strict: pass. No full suite or clippy run (DEC-081).. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: You are the other-vendor reviewer (Codex); the author is a Claude model and no review of this commit has been done: say so first. The code is NOT in this checkout: read it in the worktree /Volumes/4TB/dev/worktrees/hub/M06-T09 (branch task/M06-T09-restore-regenerates-cursor-key, head 2a69435) and take the diff with `git -C /Users/owner/dev/source/teslatlas-service/hub diff 21edb34...2a69435` (the base is the M06-T08 commit, reviewed separately: do not review it here). Read the block M06-T09 in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md, /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T09/result.md, notes.md and evidence.md, and finding 3 in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/result.md, which this task answers. This is risk:high (signing keys, sync state). Judge: (a) after a restore the Hub serves without the old host's key export, and every stored signed thing a paired App may present or receive (sync manifests, retired lineages, heads, schema 2.2 no-ops, any 1.4.0 route state) verifies under the new key; name anything signed that is NOT re-signed; (b) the claims are preserved exactly, so an App that synced before the backup continues without a full re-sync or is told plainly to start again, never left with a cursor that fails silently; an App holding a cursor issued after the backup was taken; (c) one transaction: an interruption at any point (before, during, after publication) leaves either the old tree or a complete new one, never a mix of old-key and new-key signatures, and a second restore attempt recovers; (d) the new key is generated from the system random source, written with owner-only access, never logged, and the old key material in the bundle is not carried into the restored tree or left in staging; (e) a catalogue with no signed state gets no key at restore and one on first serve; the changed assertion in tests/m06_t02.rs is a correct change of meaning and not a weakened test; (f) the tests would fail without the change. For each finding: file and line, why it is a fault, the smallest fix. List every defect class now; a re-check will judge only the repair..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T09/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T09/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 2a69435`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M06-T09

## RESULT REV-CX-M06-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M06-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
