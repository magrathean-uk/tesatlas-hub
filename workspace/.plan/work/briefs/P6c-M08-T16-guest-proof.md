# Brief P6c-M08-T16 - lab-guest proof of the hand-over fix: a Hub with a login and a car, and the plain case again

## Context
- The rename on Hub main (1ac8196a) failed the second guest proof: for a Hub with a login and a car the renamed app stopped on "replacement Hub service did not become stably ready" at every start. Table and cause: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` (Parts 1 and 2) and `/Users/owner/dev/source/teslatlas-service/.plan/work/P6b-M08-T12/notes.md`.
- The fix is the commit your working directory is checked out at (`git rev-parse HEAD`, branch `task/M08-T16-handover-readiness`, two commits on 1ac8196a): the hand-over now confirms its start with the binary's own `serving-check`, waiting up to 45 seconds. Writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/result.md`.
- Everything the earlier runs made is still there and is to be reused: the old release bundle from `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-172de47/`, the faulty renamed bundle from `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-1ac8196a/`, the 172de47 debug build with the tree's test doubles that Part 2 used to write a signed-in state, the lab stub, and all guest scripts under `~/dev/machine/records/teslatlas/hub-evidence/M08-T12/guest-proof-1ac8196a/scripts/` and `.../guest-proof-1ac8196a-part2/` (read that folder's README first). If something is gone, rebuild only that.
- Guest `<lab-guest>`, farm `/Volumes/4TB/dev/lab/VM`, wrapper `./vm-tart`, README first. Never touch `macos27-base` or another project's guests.

## Task
1. Build the renamed app at your commit in a heavy slot (the same way Part 1 built 1ac8196a). Check with `codesign -dvv` that the service keeps the signing identifier and team of the old bundle.
2. Case A, the one that failed: make the Part 2 state again with the old release build (a login with origin `hub_login`, one car, the service running, the app showing the account, no window open). Hand over to the fixed build. Expected: the main window with the same account and car, no alert, no welcome page; `status` with the same origin, generation and car; the service ready under the current label; the earlier LaunchAgent file gone; no Keychain dialog. Record how long the app took from start to main window.
3. Case B, inside a window: the same state, but with a collection window open (throwaway issuer, the lab stub in the way of any Tesla request) when the fixed build starts. Expected as in case A, with the window still open afterwards and the collector running again; record the time.
4. Case C, recovery: the same state, hand over with the faulty 1ac8196a bundle first (it must stop on its alert, as Part 2 recorded), quit it, then start the fixed build. Expected: the hand-over completes, nothing is moved twice, the earlier LaunchAgent file is gone, the login and the car are unchanged.
5. Case D, the plain case must still pass: Part 1's steps 3 and 4 (a Hub with no login and no car) with the fixed build.
6. Case E, a real fault is still refused: make the replacement service unable to serve in one honest way that the product itself can be in (say which), start the fixed build, and show the alert names that reason and the earlier LaunchAgent file is kept.
7. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-<first 8 of the commit>/`, and a table appended to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` under a heading "Part 3: the hand-over fix" (case, expected, seen, pass or fail, how driven, what was synthetic).

## Constraints
- Keychain: every Keychain command and every Keychain-touching binary runs inside the guest only. On this Mac run no `security` command and nothing that reads or writes a keychain, except what `codesign` does while the build is signed.
- A dialog in the guest is a result: record it, never kill the process that waits in it. A Keychain dialog in cases A to D fails that case.
- The guest boots only inside a heavy slot (`~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M08-T16-guest -- ...`) and is stopped and confirmed stopped at the end, also when you fail. The build is its own heavy run before that. Export RUSTUP_TOOLCHAIN=1.98.1 and print `cargo --version`. Never install a toolchain in the guest.
- On this Mac: install nothing, start nothing, no launchctl for `com.teslatlas.hub` or `com.tesatlas.hub`. The Hub installed here is collecting for the owner.
- No real Tesla sign-in, no real token, no Tesla traffic: synthetic values only, obviously synthetic.
- Change no source. Never mark a case passed that you did not see. No TeslaMate source. No time estimates.

## Done when
- The table has a seen value for every case and an overall line that says whether a Hub with a login and a car now comes through the hand-over to its main window, between windows and inside one; the guest is stopped.
