# Brief M09-T17 - second run: build, repair and verify the Mac app side of the take-over repair

## Context
- Your first run wrote the repairs and the tests and then stopped: you asked hostload for a slot with `--wait 120`, it was busy, and you reported partial. A busy slot is normal tonight (several tasks share one). The first brief said `--wait 14400`; that is the rule.
- The lead committed your working tree as 243e9804 on `task/M09-T05-migration-app-path`, in the worktree `/Volumes/4TB/dev/worktrees/hub/M09-T05` (not compiled). Continue there. The first brief still holds: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T17-takeover-repair-app.md`. Your notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T17/progress.md`, `evidence.md` and `notes.md`.
- The interface you built against is final for this round: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T16/interface.md`.

## Task
1. Build and run the focused tests, repair what fails, and repeat until they pass. The command, verbatim in shape:
   `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M09-T17 -- /bin/bash -c 'cd /Volumes/4TB/dev/worktrees/hub/M09-T05 && TESATLAS_HUB_SNAPSHOT_RESULT_BUNDLE="$OUT/appkit.xcresult" scripts/test-macos-appkit-focused.sh SourceTakeoverFlowTests SourceDiscoveryHarnessTests > "$OUT/appkit.log" 2>&1'`
   with `OUT` a folder of yours under `$TMPDIR`. Let the command block until it has its slot and has finished; the wait can be long. If your command runner cannot block that long, start the same command under `run-job <job folder> -- ...` and wait for the job folder's `.done` file with `~/.agents/skills/plan/scripts/wait.sh --timeout 14400 <job folder>`. A wait shorter than 14400, or a report of "slot busy", is not an acceptable outcome.
2. Read results from the result bundle: `xcrun xcresulttool get test-results summary --path "$OUT/appkit.xcresult" --compact`. Read compile errors with `grep -n "error:" "$OUT/appkit.log" | head -40`. Never print a whole log.
3. Commit after every state that builds, with conventional messages and pathspecs, on top of 243e9804.
4. When the focused tests pass, run the wider classes your change can touch once (`OnboardingWindowControllerTests` and the controller tests that cover the sign-in and migration paths) the same way, and report the counts.

## Constraints
- As in the first brief: only the four Swift files (plus localisation resources if needed); no Rust changes; no Keychain call of any kind on this Mac; no Tesla traffic; no SSH to a real server; install nothing; never push or merge.

## Done when
- The focused run and the wider run pass with counts taken from result bundles at your final commit, and the RESULT names that commit and, per review item (B2, B3, B5, S1, S2, S3, N4), what closed it with path:line.
