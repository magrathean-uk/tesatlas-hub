# Brief REV-CX-R5 - four reviews (one pass each)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Read with git show and git diff; do not check out or build. Read issues with gh issue view N --repo magrathean-uk/tesatlas-hub (read only). Designs: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md and /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T26/design.md.
- ISS-A1332 (#13, #32): main..task/ISS-A1332-a1332. Charge counter reset held one reading; drive elevation coverage and the proposed hub-http-v1 1.4.0 profile (old clients must see exactly the 1.3 fields). Note: its coverage table has no numbered migration step; say whether that is a defect.
- M03-T26: main..task/M03-T26-repair. Broken-drive repair evidence and planner, schema v81 repair tables; planning only, no served rows change.
- FIX-B6 (#52, #53, #76): main..task/FIX-B6-b6. Single-read pack admission, batched seam publication reads, admitted watermark on promote.
- FIX-HANDOVER-TLS: main..task/FIX-HANDOVER-TLS-tls. Serving check and launch-agent probe pin the exact configured certificate (older CA-style LAN certificates accepted); no other certificate may be accepted; hand-over off the main thread.
For each: is the issue fixed, and is there a new correctness defect (data loss, wrong rows served, a weakened certificate check, an unbounded wait, a migration hazard on an existing store)? Report only P1/P2 with file, line and a concrete failure. No style, no new scope.
Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R5/findings.md: per change, verdict, then findings.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-R5

## RESULT REV-CX-R5
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R5/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-R5/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-R5 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
