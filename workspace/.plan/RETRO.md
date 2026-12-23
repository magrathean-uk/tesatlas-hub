# Retro

> Dated record. Only M01 has a section of its own. The run ledger that its figures come from is private.
<!-- Rolling lessons, pruned. luna-retro appends a section at each milestone end; the orchestrator prunes what no longer applies. -->

## Keep
- none yet

## Change
- dispatch.sh: a Codex workspace-write worker with --repo hub or teslatlas-home-assistant fails at start ("symlinked writable root is unsupported") because --add-dir gets <repo>/.plan/work/<id> through the .plan symlink; resolve it with realpath. Until fixed, Claude writes there and Codex reviews (DEC-006). Fix goes to the skill master copy, not here.
- Codex sandboxes deny ps and pgrep, heredoc temp files in read-only mode, Swift macro compilation and Apple trust evaluation (CSSMERR_TP_NOT_TRUSTED); verifies that need them run in merge.sh or with a Claude reviewer.
- Workers in Plan Creator hub worktrees fell back to bare cargo (1.99.1) because scripts/dev/run-worktree.sh refuses $W/worktrees/hub/<task>; briefs for hub builds must load the workspace environment until M00-T16 lands.
- Two workers unset the routed PYTHONPYCACHEPREFIX to diagnose or pass a gate (M00-T13, M00-T15); briefs must say outright that routed variables are never unset, not even for a diagnostic run.
- One-off briefs need a load gate that matches the work: 12 (core count) stopped the M00-T02 by-day measurement at load 20.9 with eight workers running; run by-day measurements in a quiet batch or at night.

## M01

Selection: 90 ledger rows across 38 ids (`M01-*`, `REV-M01-*`, plus `ARCH-M01-T05`, `CHK-M01-parts`, `PREP-M01-T02/T04/T11`, `PROP-M01-T11-gaps`, `VEC-M01-T11`, `M05-T03`, `M04-T02`, `M05-T04`, `APPLY-DEC071`, `REV-M02-T03`, `REV-REPO-04`, `TOOL-BUILD-01`, whose result.md names an M01 task). Plan-level files that cite only the milestone file (`PLAN-v2`, `REV-PLAN-v2*`, `VAL-v2`, `REPLAN-DEC070`) are excluded. No malformed rows. Detail: `.plan/work/RETRO-M01/notes.md`.

### Spend

Cost is recorded for Claude launchers only. All 45 codex and codex2 rows have a blank `cost_usd`, so totals below exclude them and are not a full spend figure. Seconds are as recorded.

| launcher | runs | cost_usd | seconds | non-zero exits |
|---|---|---|---|---|
| claude-5 | 23 | <cost> | 23185 | 6 |
| claude-4 | 9 | <cost> | 10009 | 1 |
| claude-1 | 11 | <cost> | 9496 | 1 |
| claude-3 | 2 | <cost> | 15471 | 1 |
| claude-2 | 1 | <cost> | 790 | 0 |
| codex | 2 | blank | 1052 | 0 |
| codex2 | 42 | blank | 128390 | 27 |
| **total** | **90** | <cost> | **188393** | **36** |

| role | runs | cost_usd | seconds | non-zero exits |
|---|---|---|---|---|
| sol | 31 (1 blank) | <cost> | 50874 | 5 |
| terra | 14 | <cost> | 7287 | 4 |
| luna | 1 | <cost> | 790 | 0 |
| codex | 44 | blank | 129442 | 27 |

Non-zero exits: 14 blocked, 17 partial, 4 failed, 1 timeout (exit 124). 54 rows are done.

### Failures and retries

| task | attempts (ledger rows) | final ledger status | cause |
|---|---|---|---|
| M01-T02 | 13 (5 blocked, 4 partial, 4 done) | done 21:21 | technical: ACL helper refusal and Owner renewal gate repaired over many rounds (result.md) |
| M01-T11 | 10 (5 blocked, 5 partial) | partial 20:07 | design: CT100(q) stopped after two approaches; worker asked G for extents (result.md) |
| M01-T05 | 8 (3 blocked, 2 partial) | done 02:28 | mechanical and technical: the layout gate failed on one closure file; accepted on the held branch (result.md) |
| M01-T09 | 3 | done 02:20 | mechanical: claude-4 attempt exited 5 after 4 s; claude-5 attempt exited 5 after 1464 s; cause not recorded in ledger |
| M01-T07 | 1 | timeout, 9003 s | technical: no RESULT block, exit 124 at the 9000 s limit; no retry row |
| M01-T14h | 5 (1 blocked, 1 partial) | done | technical: first worker blocked, then partial; later rows done |
| M01-T06 | 1 | partial | technical: 50 paths outside the brief's `files:` globs; gitleaks hook refused commits without `.gitleaksignore` edits (result.md) |
| M01-T14 | 2 | done | partial then done |
| REV-M01-T02 | 2 (1 failed 42 s, 1 done) | done | mechanical: exit 5 at 42 s, retry succeeded |
| REV-M01-T14h | 2 | partial | technical: read-only sandbox prevented writing findings.md; findings went to the result block (result.md) |
| PREP-M01-T11 | 3 | done | mechanical: first attempt exited 5 after 1093 s; terra retry done |
| M05-T04 | 1 | partial | not M01; included because it names M01-T13 |

Ledger gaps:
- No ledger row for M01-T03 or M01-T04 (only `PREP-M01-T04`), or for M01-T07, T11, T13, T15 or T16 reviews.
- The milestone table marks M01-T06, T07 and T11 done, but their last ledger rows are partial, timeout and partial. Either a row is missing or the table is ahead of the ledger.
- REV-M01-T14h has no completed row after two partial runs; its result.md verdict is changes-required.

### Proposed brief fixes

- M01-T11 (10 attempts, 5 blocked): name the edit extents and the approach budget in the brief, so the worker does not stop to ask G after two approaches.
- M01-T06 (partial): list `.gitleaksignore` and `provenance-manifest.json` in `files:`, and cover the manifest paths the globs missed.
- REV-M01-T14h and REV-M01-T09 (partial): tell read-only reviewers to return findings in the RESULT block and name a writable scratch path; both lost output to the sandbox.
- M01-T07 (timeout at 9000 s, no RESULT): require the RESULT block to be written before the long gate runs, and set a seconds budget with a stop rule.

### Keep

- Fresh-context review before acceptance caught real blockers: REV-M01-T02 (G1, a once-only take released on drop), REV-M01-T09 (four escape cases), REV-M01-T14h (detection gaps), REV-M01-T06 (changes-required).
- Byte and hash verification on frozen closure files: REV-M01-T05c approved on pure comparisons, with no build.
- Small terra jobs for cheap fixes: M01-T10 (done first try, <cost>), M01-T14 (done at round 2, <cost>), M01-T14h (first done row, <cost>).
- Splitting one large task into reviewed rounds: M01-T02 went 13 rounds, and M01-T09 kept its reused patch and dispositions after review.
- 17 November 2026 (rename part B): a hand-kept keep-list missed a stored-format marker that the scripted swap then changed (found by the one Codex review, not by 5,746 mechanical changes passing every test). Before a scripted rename is reviewed, make the list of every literal whose bytes change (`.plan/work/M08-T12/changed-literals.py`) and have the writer class each identifier-like one; the reviewer audits the table instead of sampling the tree.
- 17 November 2026: `dispatch.sh --gc` removed the read-only worktree of a review that was still running (it was put back by hand and the review finished). Do not run the collection while a read-only job is in flight.
- 17 November 2026: a Codex writer asked hostload for a slot with `--wait 120` although its brief said 14400, got "busy" and reported partial with its work uncommitted (M09-T17). A brief for a Codex writer must give the hostload command verbatim, say that a busy slot is normal and that a short wait is not an acceptable outcome, and name `run-job` plus `wait.sh` for runners that cannot block.
- 17 November 2026: a "small" measurement task given to a Sonnet writer (M04-T11) came back with six blocking defects from its one review: a lock on the write path and figures that were not the target's. Anything that touches the collector's write path or a concurrency boundary starts on Opus or Codex at high effort, whatever its size tag says.
- 17 November 2026: the external drive dropped off for two minutes while seven jobs ran. A `dispatch.sh` call made during the gap resolved the storage mode to internal and refused; read-only worktree registrations of the workspace were pruned while their folders were missing, so a later dispatch refused until the stale folders were removed. After a drop: wait for the mount, check `git worktree list`, remove stale `ro-*` folders, then dispatch.
- 17 November 2026: a restart of the Mac wipes `/private/tmp`, and with it the private copy of the window issuer key and the 1Password cache: the window chain then needs the owner's Touch ID. After any restart, re-make the key copy while the owner is at the keyboard, before the chain needs it.
- 17 November 2026: a writer ran the whole suite with a plain `cargo test` (no wrapper): full priority, three threads at 100%, and the owner killed it. A brief that names a cargo command must give it through `run-worktree.sh` inside the day lane, verbatim, and say that a plain cargo is not acceptable (`.plan/work/briefs/DAY-RULES.md`). `renice` on this Mac needs `-n`.
- 17 November 2026: under DEC-188 seven writers and two build slots ran by day beside another project's jobs and a drive check; the owner's Mac became unusable. Parallel writers are fine; parallel heavy runs by day are not (DEC-197).
- 17 November 2026: a whole-store check added to the service's start by the take-over line passed its review, its tests and five guest cases, all on stores of a few megabytes; on a 2 GB store it made the upgrade's 45-second confirmation fail (guest case H, DEC-203). "A realistic state" includes the size of the owner's data: a large store is part of every guest proof that touches start-up, and a brief for start-up code asks what each step costs on a store of that size.
- 17 November 2026: the first Linux build of main in weeks (the owner's Codex cloud check) failed twice: a type that differs by platform, and a macOS-only module imported by test code that the day's own landing had added. A product that names Linux as a target needs a Linux build in its gates; code under `cfg(any(test, target_os = "macos"))` must not name a macOS-only module.
- 18 Nov 2026 (DEC-229): by day, branches landed on focused checks chosen from the files they touched; nobody ran the binary's own tests or the fixture tests, so two failures (one from a pull request of the outside review, one from a dependency update) stayed hidden until the night's whole suite. Rule: a branch that changes how the store is opened, or a dependency of the store, runs the whole binary test target and the pack fixture tests in its own check, by day too; and a dependency update is not merged into a candidate before its own Clippy and whole-suite run.
- 18 Nov 2026: a guest run built the app inside its read-only worktree; dispatch then moved 969 MB of build output into the plan folder on the internal drive. Guest briefs must say: build in the job folder on the 4TB, never in the read-only worktree.
- 18 Nov 2026 (DEC-230): both night runs sat for up to two hours in one app test that creates a folder on the external drive; the test host, which Xcode starts as its own app, waited where only the owner can answer, with the screen locked, and each run kept its host slot while four jobs queued. An unattended run must need no consent: app tests keep their scratch on the private test volume. And nobody looked at the night runs between events: look at each running night job whenever any event arrives.
- 18 Nov 2026 (DEC-233): a test that wrote a fixture file with the process umask passed in worker sessions (umask 077) and failed in the night suite (umask 022). Fixtures set their modes explicitly; a repair is verified under both umasks.
- 18 Nov 2026 (M09-T23): two take-over tests failed only when the Mac was short of pipe memory (many jobs with open pipes): a new pipe then holds 512 bytes, and a test that feeds a long script to a shell that exits early gets a broken pipe. A reproduction that holds pipe memory on purpose made an unrelated timing test of another job fail at the same time: such a reproduction runs alone in the lane.
- 18 Nov 2026: the desktop app restarted the lead's session; the dispatch wrappers of two running writer jobs ended with it. One writer had finished and its result was collected from raw.json by hand; the other died with an empty result but had committed its fix, and its detached test run went on. A writer commits after every step so that a lost session loses only notes.
