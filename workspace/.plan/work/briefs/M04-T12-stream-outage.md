# Brief M04-T12 - the live connection to the car drops as a protocol violation and recovers slowly

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Make your own worktree and branch and work only there: `git -C /Users/owner/dev/source/teslatlas-service/hub worktree add -b task/M04-T12-stream-outage /Volumes/4TB/dev/worktrees/hub/M04-T12 main`. `main` is 1ac8196a.
- Acceptance criteria: the block whose heading starts "### M04-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`.
- What was seen on the owner's Mac on <date>, with the installed build of commit 172de47 (same collector code as main, before the rename), inside an open collection window, Legacy login. The service's own log lines for that hour, with the car's id removed: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/hub-log-<date>-drive.txt` (state changes and warnings) and `hub-collections-<date>-drive.txt` beside it (the time of every completed read).
  - <car-event-time> the car woke; <drive-time> `stream_outage`, source `protocol_violation`, first failure;
  - <drive-time> `stream_recovered` after 9 failures and 614 seconds; from then until the drive the stream gave data;
  - <drive-time> the drive began on stream evidence; <drive-time> `stream_outage`, source `protocol_violation`, again; no `stream_recovered` before the drive ended at <drive-time>. For that part of the drive the Hub read the car every ten seconds, which worked.
  - Another logger was connected to the same car's stream with its own login throughout (the owner still runs it beside the Hub). Whether that matters is part of the question.
- The project's own-code rule: nobody opens, copies, translates or adapts TeslaMate's source code. Its documented behaviour and Tesla's publicly documented or publicly described streaming behaviour are fair inputs. A question only its source could settle is recorded as such.

## Task
1. Find in the code what the live-connection client classifies as a protocol violation (every condition), and what it does afterwards: the back-off schedule, when it tries again, what resets the failure count, and how the reads every ten seconds relate to it. Write this down in `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/notes.md` with path:line.
2. Reconstruct the two outages from the log files and the code: which condition can have produced each, and why the first took 614 seconds and nine attempts to recover and the second did not recover within eight minutes of driving. If the log and the code cannot tell which condition it was, say so: that is itself a defect of the diagnostics.
3. Fix what is wrong. A message, an error frame or a close that the service sends in normal operation (the car going out of reach for a moment, the service ending a session, a second listener, an idle car) is not a protocol violation and must not cost minutes: the client reconnects promptly inside the window with a bounded back-off, and never faster than the tree's existing limits on requests to Tesla allow. A real violation (bytes the client cannot parse, an answer for another car) still stops the stream and is recorded as one.
4. Every outage records a fixed reason class that says which condition it was, with no payload, no token and no identifier of the car beyond what the log already has.
5. Tests with the tree's Tesla stub for each condition you found and for the recovery timing. List what only a live car can show, so the lead can look for it in the next live drive.

## Verify
- In a heavy slot, in this shape: `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M04-T12 -- /bin/bash -c 'export RUSTUP_TOOLCHAIN=1.98.1; cd /Volumes/4TB/dev/worktrees/hub/M04-T12 && /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh "$PWD" cargo test --locked --lib collector 2>&1 | grep -E "^test result|FAILED|panicked|^error" | head -40'`. Let it block until it has its slot: a busy slot is normal and a wait shorter than 14400 is not acceptable. If your runner cannot block that long, use `run-job <folder> -- ...` and `~/.agents/skills/plan/scripts/wait.sh --timeout 14400 <folder>`.
- `cargo check --locked --all-targets`; `cargo test --locked --lib collector`; Clippy with `-D warnings`; `python3 scripts/verify-repository-layout.py`; `python3 scripts/verify-name-policy.py --strict`; `python3 scripts/verify-own-code.py`.

## Constraints
- No request to Tesla and no connection to any real car: the stub only. Do not run the installed Hub's binary and do not touch its data or its service; its log is read-only.
- Other writers are at work on other branches in the Fleet collector's files (`src/collection/collector/fleet_*`) and in the collector's commit path (an intake latency figure): stay out of the Fleet files, and keep any edit to the shared commit path to what this fix needs.
- No Keychain call of any kind on this Mac (never run `security`). Commit after every step that compiles, with conventional messages and pathspecs. Never push, merge, rebase or squash. UK English, no em dashes, no time estimates.

## Done when
- Items 1 to 5 are done, the verify list passes at your final commit, and the RESULT names that commit, the cause you found for each outage (or why it cannot be told), and the list for the next live drive.
