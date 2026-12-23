# Brief REV-CX-ISS98-109 - Tier A review of issues #98 and #109 (offered packs fetchable across a swap)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/ISS98-109 frozen at 1a37f16c, base main 4173bbbd (commits 44be5711 "Fixes #98", 1a37f16c "Fixes #109"). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/ISS98-109.md. Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISSUES-LATER/design.md, rows #98 and #109 and section "#98 and #109 - finite offers, not indefinite retention". Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/ISS98-109/notes.md.
Read with git show, git diff 4173bbbd..1a37f16c, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Access: can any device fetch an object it was never offered, after revocation, after its vehicle grant is removed, after a restore generation, or with a digest or range that does not match the offered object? Does every fetch recheck pairing, grant, generation and digest? Is anything old advertised as current?
2. Retention: are leased objects kept by reclaim, repair, garbage collection and backup exactly while the lease lives, and freed after; can expiry delete an object a current head still needs? Is the new schema rung (migrations.rs) safe on upgrade of an installed store at v83?
3. Bounds: the author notes no byte cap on leases (row caps only) and a 24 h grace. Is there a way for one device to grow retained bytes without limit?
4. The changed expectation in src/sync/prepared_map/journey6_invalidation.rs: is the new behaviour (old receipt 404, issued pack 200 while leased, 404 after a restore generation) what the issues ask for, with no other contract weakened?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS98-109/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-ISS98-109

## RESULT REV-CX-ISS98-109
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS98-109/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS98-109/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-ISS98-109 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS98-109/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
