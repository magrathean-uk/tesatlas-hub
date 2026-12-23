# Brief FIX-APP-LAYOUT - two Mac app layout tests fail on main cc799372

The full Mac app run on main cc799372 (966 tests): 964 pass, 2 fail, both in HubLayoutIntegrityTests:
- testThreeCommandGroupsFitAlignedDesktopRows: XCTAssertEqual failed ("0") is not equal to ("3").
- testVehiclesAtActualMinimumKeepsFleetCardAndFooterReachableByScrolling: XCTAssertGreaterThan failed ("473.0") is not greater than ("590.0").
Result bundle: /Volumes/4TB/dev/jobs/teslatlas-service/appkit-cc799372/out/tests.xcresult.
Likely cause to confirm: M08-T36 (DEC-246) removed vehicle actions from the Mac app, so the command groups and the vehicles page height the tests expect no longer exist. Decide per test: if the product is right (DEC-246: the Mac app shows no vehicle actions), update the test to the current layout while keeping what it protects (rows aligned, Fleet card and footer reachable by scrolling at minimum size); if the layout is really broken, fix the layout.
Files: macos/TesatlasHubApp/TesatlasHubAppTests/HubLayoutIntegrityTests.swift and, only if the layout is broken, the view file it names.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 6 for AppKit, rule 12 built-in display, rule 13). The owner is at the Mac now, so one focused run of HubLayoutIntegrityTests through the day lane is allowed (capped at 20 minutes). Commit with pathspecs. Notes in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-APP-LAYOUT/notes.md. End with the RESULT block.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT FIX-APP-LAYOUT

## RESULT FIX-APP-LAYOUT
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-APP-LAYOUT/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-APP-LAYOUT/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label FIX-APP-LAYOUT -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
