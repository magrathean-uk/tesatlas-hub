# Brief P6b-M08-T12 - lab-guest proof, second part: the hand-over of a Hub that has a login and a car

## Context
- The first part passed and the rename is on Hub main at 1ac8196a: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`, with every command, script and output in `~/dev/machine/records/teslatlas/hub-evidence/M08-T12/guest-proof-1ac8196a/` (its `scripts/` folder holds the guest scripts: reuse them). Your working directory is a checkout of 1ac8196a.
- What it could not show: step 4's "no onboarding after the hand-over". The guest's Hub had no login and no car, and in that state both builds show the first-run welcome. The Hub on the owner's Mac has its own Tesla login (origin `hub_login`), one car, collected data and a paired state. On that Mac the hand-over cannot be cleanly undone, because it moves Keychain items, so this state must be shown in the guest before the renamed build is installed there (DEC-184).
- Builds: the old bundle from `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-172de47/` and the renamed bundle the first part built (`/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-1ac8196a/`); do not rebuild them if they are still there.
- Guest `<lab-guest>`, farm `/Volumes/4TB/dev/lab/VM`, wrapper `./vm-tart`, README first. Never touch `macos27-base` or another project's guests.

## Task
1. In the guest, bring the old release build (172de47) to a state as close as possible to the owner's: a stored login in the Owner slot with origin `hub_login` and the Hub as refresher, at least one configured car, the service running, the app's main window showing the account as configured (no welcome). No real Tesla account may be used and nothing may be sent to Tesla. Find the smallest honest way to make that state and say exactly what in it is synthetic. Ways to look at, in this order: the tree's own test doubles (the `journey-doubles` feature in a debug build of 172de47, used only to write the state, after which the release bundle is started on the same data folder); a local stub of the sign-in endpoints if the release build can be pointed at one by configuration; anything else that leaves a store the release build itself accepts. Do not hand-edit the Hub's database or vault files: a state the product did not write proves nothing.
2. Record that state with the old release build running on it: `status` (login present, origin, car count), the app's main window (a screenshot inside the guest), the launchd label, the folders.
3. Hand over to the renamed release build as in the first part's step 3. Show: no welcome and no set-up page, the main window with the same account and car; `status` from the renamed build with the login present, the same origin, the same generation and the same car; the service ready under the current label; no Keychain dialog.
4. Open and close one collection window with a throwaway issuer after the hand-over and show the collector reaches the point where it would contact Tesla and is held there by what you put in its way (the stub, or a refusal you can name), so that the login is shown to be usable by the renamed build without real traffic. If this cannot be done without real traffic, do not do it; say so.
5. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T12/guest-proof-1ac8196a-part2/` and a table appended to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` under a heading "Part 2: a Hub with a login and a car" (step, expected, seen, pass or fail, how driven, what was synthetic).

## Constraints
- Keychain: every Keychain command and every Keychain-touching binary runs inside the guest only. On this Mac run no `security` command and nothing that reads or writes a keychain, except what `codesign` does if a build must be signed.
- A dialog in the guest is a result: record it, never kill the process that waits in it. A Keychain dialog during the hand-over fails step 3.
- The guest boots only inside a heavy slot (`~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M08-T12-guest2 -- ...`) and is stopped and confirmed stopped at the end, also when you fail. Any build is its own heavy run before that. Export RUSTUP_TOOLCHAIN=1.98.1 and print `cargo --version`. Never install a toolchain in the guest; copy built binaries in over SSH.
- On this Mac: install nothing, start nothing, no launchctl for `com.teslatlas.hub` or `com.tesatlas.hub`. The Hub installed here is collecting for the owner.
- No real Tesla sign-in, no real token, no Tesla traffic. Synthetic tokens must be obviously synthetic.
- Change no source in the repository. Never mark a step passed that you did not see. If the state of item 1 cannot be made honestly, stop there and report what would be needed (for example the owner signing in inside a guest).
- No TeslaMate source. No time estimates.

## Done when
- The table says, for each step, what was seen, and the overall line says whether a Hub with a login and a car comes through the hand-over without a welcome page and with its login intact; the guest is stopped.
