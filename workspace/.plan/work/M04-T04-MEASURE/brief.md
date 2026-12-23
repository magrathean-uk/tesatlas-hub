# Brief M04-T04-MEASURE - write the measurement script for the Hub's live targets (S2b)

## Context
- Workspace `/Users/owner/dev/source/teslatlas-service` (your working directory is a read-only copy of it; write only where this brief says). Hub source: `/Users/owner/dev/source/teslatlas-service/hub` at main (read only).
- The Hub is a service installed on this Mac: app `/Applications/Teslatlas Hub.app`, CLI `/Applications/Teslatlas Hub.app/Contents/Resources/teslatlas-hub`, LaunchAgent label `com.teslatlas.hub`, data and `config.toml` under `~/Library/Application Support/Teslatlas Hub/`. It collects from the owner's car only inside signed collection windows. A chain of four-hour windows is about to run until <date> (decision DEC-170), with a real drive and charge during the window.
- The targets to measure (task M04-T04, block "### M04-T04" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`; definition "S2b" in `/Users/owner/dev/source/teslatlas-service/.plan/archive/MASTER_PLAN.md`, grep S2b and read that section): idle CPU at most 1 percent of one core averaged over one hour; steady memory at most 200 MiB and peak at most 1 GiB (phys_footprint); intake p95 at most 250 ms; read API p95 at most 200 ms. Read the exact wording and use it. No measurement script exists yet.

## Task
1. Read the Hub code and docs only as far as needed to find, with file:line: how to get the service's pid without privileges (`launchctl print gui/$UID/com.teslatlas.hub`), what the Hub already exposes about intake latency and read latency (status or diagnostics output, a metrics or readiness endpoint, log lines, tables in its store), and which read API calls a paired client makes that a local unauthenticated or operator-authenticated probe may call. If intake latency is not exposed anywhere, say so plainly and propose the smallest Hub change that would expose it; do not make that change.
2. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T04/measure.sh` (bash, BSD userland: no GNU timeout, `sed -i ''`): given a duration and an output folder it samples the Hub service process every 10 seconds (CPU time delta as percent of one core from `ps -o cputime` or `proc_pidinfo`, and phys_footprint from `footprint -p PID` or `vmmap --summary`, whichever works without sudo and without attaching a debugger), records `window status` phase at each sample (phase only: never write addresses, coordinates, VINs, tokens or links to the output), and at the end prints and writes a summary: average and maximum CPU percent, median and maximum footprint, sample count, the window phases seen, start and end time in UTC, the Hub's source commit (from the app's Info.plist key `TeslatlasHubSourceCommit`). Add the read API p95 probe and the intake p95 extraction if step 1 found a safe way; otherwise leave clearly marked stubs that print "not measured: <reason>".
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T04/measure.md`: how to run it, what each number means against its target, what it cannot measure and why.
4. Test it for 60 seconds against the running service (read-only: it must not stop, start, reconfigure or sign anything, and must not open or close a window). Show the summary it printed.

## Constraints
- Write only those two files (and a throwaway output folder under `$TMPDIR`). No changes to the Hub repository. No builds.
- No Keychain access of any kind: never run `security`. No sudo. No network beyond 127.0.0.1.
- Never print or store a secret, token, pairing link, address, VIN or coordinate.

## Done when
- Both files exist, the 60 second test ran, and the RESULT says which of the four targets the script measures today and what is missing for the others.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T04-MEASURE

## RESULT M04-T04-MEASURE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T04-MEASURE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T04-MEASURE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T04-MEASURE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
