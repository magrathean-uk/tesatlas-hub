# Brief M03-T28c - History repairs panel in the control app

<task>
New hub worktree from task/M03-T28b-t28b (9448ba2a: the repair chain with the monthly scheduler and the owner-channel controls; the lead's lane passed check, clippy, broken_drive_repair_ 76, runtime::operator 42, handback 58, the journey and service_cli; notes /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T28b/notes.md). Split design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T27-SPLIT/design.md, section "M03-T28c". One outcome: Service details > History repairs shows automatic on/off, next and last run, counts and sync state, and offers Attest, Protect, Check now, Undo and Retry through the T28b verbs, localised in every language the app ships.
</task>

<scope>
Files as the design: `macos/TesatlasHubApp/TesatlasHubApp/HubMaintenance.swift`, `HubController.swift`, `ServiceDetailsWindowController.swift`, `HistoryRepairsView.swift` (new), `.../Resources/*.lproj/Localizable.strings*`, `macos/TesatlasHubApp/TesatlasHubAppTests/BrokenDriveRepairTests.swift` (new), `docs/guides/history-repairs.md` (new), `provenance-manifest.json` if needed. No Rust change. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rules 6, 10 and 12 for the app; rule 17 for the TMPDIR). No subagents, lean reads. Build the app target in the lane (xcodebuild build-for-testing). App test runs need G at the Mac: do not run them yourself; name the test class and leave the run to the lead. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/M03-T28c-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. UK English in the English strings; neutral feature copy (normal measurements, no risk or legal framing).
</instructions>

<acceptance>
The app target builds; `BrokenDriveRepairTests/testScheduleAndUndo` and `HubLocalizationTests` are written or updated for the lead to run; the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T28c/notes.md: the panel, the strings, the test classes to run. End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T28c

## RESULT M03-T28c
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T28c/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T28c/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label M03-T28c -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T28c/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
