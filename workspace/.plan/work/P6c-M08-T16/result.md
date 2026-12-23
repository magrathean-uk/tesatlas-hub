## RESULT P6c-M08-T16
status: done
summary: Built c73399b3 in a heavy slot; the service keeps `uk.magrathean.teslatlas.hub.service` and team <apple-team-id>. In the guest, cases A to E were each seen and each passed; no Keychain dialog in any case.
A Hub with a login and a car now reaches its main window between windows (A, 31.4 s) and inside an open window (B, 31.8 s, window still open, collector running again). After the faulty 1ac8196a it completes with nothing moved twice (C). The plain case passes (D), and a real fault is refused with its reason while the earlier LaunchAgent file is kept (E).
Extra findings: about 30 s of every first start is launchd's restart throttle, so a fault alert takes about 75 s. After a successful Try Again the app shows no window until it is opened again (reproduced twice).
changes: .plan/work/M08-T12/guest-proof.md (Part 3 appended, workspace plan, outside this repo); evidence and scripts under ~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-c73399b3/; hub/.plan/work/P6c-M08-T16/progress.md; no source changed
verification: build (hostload P6c-M08-T16-build, cargo 1.98.1, `scripts/build-macos-app.sh`): pass, exit 0; host `codesign -dvv` and `--verify --deep --strict` on fixed, old and faulty bundles: pass; guest cases A, B, C, D, E: pass (seen, logs 03 to 37); guest stop: tart exited 0, `vm-tart list` stopped; worktree `git status --porcelain`: empty
risks: The owner sees only the bouncing Dock icon for about 31 s on every hand-over, and about 75 s before a fault alert (bootstrap then an immediate `kickstart -k` in `src/platform/macos_launch_agent.rs` `start_installed_with_runner`, held by ThrottleInterval 30).
After Try Again succeeds the app finishes launching with no window; the owner has to click the app again.
Case E's fault (another program on 127.0.0.1:8080) was timed to take the port during the hand-over; it is a real state, but its timing was set up for the test.
questions_for_g: none
### Findings
| Case | Expected | Seen | Result |
|---|---|---|---|
| A login+car, between windows | main window, same account/car, no alert/welcome, ready, earlier plist gone, no dialog | dashboard "Connected · Owner sign-in", "SYNTHETIC lab car" after 31.4 s; same origin hub_login, generation 10300e42, car; serving-check between_windows; earlier plist gone; 0 sightings | pass |
| B login+car, window open | as A, window still open, collector running again | 31.8 s; window open (seq 2), resumed Open; new collector at the stub 06:57:24; serving-check ready; same generation 6ac5af2f | pass |
| C after faulty 1ac8196a | faulty alert; fixed completes, nothing moved twice | faulty alert after 37.0 s (as Part 2); fixed: window after 1.2 s; inodes and config digest unchanged; note and earlier plist gone; login/car unchanged | pass |
| D plain | Part 1 steps 3 and 4 | window after 32.3 s (welcome, as old build); ready; earlier label disabled, plist gone; folders, config, defaults current | pass |
| E real fault (port taken) | alert names reason, earlier plist kept | after 75.3 s: "...is not serving its configuration on its listener"; service log "Address already in use"; earlier plist and note kept; repeat on a car Hub 75.7 s | pass |
| E Try Again (extra) | - | hand-over completes; no window until reopened (twice) | recorded |
How driven: app through System Events and CGEvent in the guest; CLI in the guest; Keychain verbs in its GUI session. Synthetic: sign-in, tokens, car, observation, issuers, grants, backup password, port-taker. Full table: .plan/work/M08-T12/guest-proof.md "Part 3: the hand-over fix".
