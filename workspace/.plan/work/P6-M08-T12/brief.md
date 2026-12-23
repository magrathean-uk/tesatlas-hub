# Brief P6-M08-T12 - lab-guest proof of the Hub rename hand-over (the build on the owner's Mac to the renamed build)

## Context
- What this proves: an owner who runs the Hub build that is installed on the owner's Mac today (main `172de47`, old name) can replace it with the renamed build and keep the data folder, the service, the collection-window anchors, the backup password and the settings, with no Keychain dialog. Nothing from the rename branch may be installed on the owner's Mac before this proof passes (DEC-169).
- Renamed build: the Hub at the commit your working directory is checked out at (`git rev-parse HEAD`; branch `task/M08-T12-hub-rename`). Build it with `scripts/build-macos-app.sh` through the workspace wrappers (`/Users/owner/dev/source/teslatlas-service/scripts/dev/`), signed as the script signs it.
- Old build: the app bundle that was installed on the owner's Mac from `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-172de47/` (find `Teslatlas Hub.app` under it; `build.sh` there shows how it was made). Do not rebuild it. Check with `codesign -dvv` that both bundles and both embedded service binaries carry the same team and that the service's signing identifier is `uk.magrathean.teslatlas.hub.service` in both.
- Guest: `<lab-guest>` in the external farm `/Volumes/4TB/dev/lab/VM` (Tart, through the guarded `./vm-tart` wrapper there). Read that farm's README first. The guest has an admin user and this Mac's SSH key. How an earlier proof started the guest, copied bundles over SSH and installed the app and the service: `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/probe2/host-run4.sh` and the notes beside it. Never touch `macos27-base` or another project's guests.
- The steps: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/part-b.md`, section "Lab-guest proof", steps 1 to 9, with "old" meaning the 172de47 bundle above. What the last repair changed and why: `repair-notes.md` beside it.

## Task
1. Build the renamed app in a heavy slot. Copy both bundles into the guest over SSH. Never install a toolchain in the guest.
2. Start from a clean guest: remove earlier Hub installs and state there (apps, data, log and cache folders, LaunchAgents, defaults domains, the Hub's Keychain items) and record the clean state. Do not clone or snapshot unless the farm README says how.
3. Run steps 1 to 9 of part-b.md. Use standalone mode with fixture data: no Tesla sign-in and no Tesla traffic. Make the window anchors with a throwaway issuer created inside the guest.
4. Added step 10, old recovery export: before the hand-over, make a credential-recovery export with the old build (the operator verbs are in the old bundle's `--help`). After the hand-over, show that the renamed build reads it (restore into a scratch folder, or the verb that verifies it). This is the direct proof of defect B1 with bytes an old build wrote.
5. Added step 11, locked keychain: bring back an earlier-name window anchor (from the step 2 state), lock the guest's login keychain inside the guest, start the renamed build and run a path that loads the anchor. The Hub cannot tell that the keychain is locked (DEC-181), so macOS may show its unlock dialog, raised by the system's `security` helper. Expected: the Hub does not kill or signal that helper; after about five seconds the load ends with the anchor unavailable; the earlier item is still there; the service keeps running; the guest's security daemon does not crash or restart (compare its pid before and after, and look for a new crash report in the guest). Record whether a dialog appeared (a `screencapture` inside the guest), then cancel it inside the guest, unlock the keychain inside the guest, and show that the next load finishes the step.
6. Added step 12, Delete Hub and Data, only if it can be driven: after the hand-over, with the step 10 export file saved inside the data folder, run Delete Hub and Data in the renamed app and show the export is kept and the earlier-name folders and settings are gone. If it cannot be driven without unreliable clicking, say so; the AppKit tests cover it.
7. Write the evidence: every command and its output (no secret values) under `~/dev/machine/records/teslatlas/hub-evidence/M08-T12/guest-proof-<first 8 of the commit>/`, and a table (step, expected, seen, pass or fail, how driven) in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`.

## Constraints
- Keychain: every Keychain command and every Keychain-touching binary runs inside the guest only. On this Mac run no `security` command and nothing that reads or writes a keychain; the one exception is what `codesign` does while the build script signs.
- A dialog in the guest is a result, not an obstacle: record it (screenshot inside the guest, copied out), never kill the process that waits in it, answer it inside the guest only when you must to go on, and say so. A dialog in steps 4 to 7 fails that step. In step 11 a dialog is allowed; a killed helper or a crashed security daemon fails it.
- The guest boots only inside a heavy slot: `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M08-T12-guest -- ...`, and it is stopped and confirmed stopped at the end, also when you fail. The build is its own heavy run before that; do not hold a slot while idle. Export RUSTUP_TOOLCHAIN=1.98.1 and print `cargo --version`. Long commands run under run-job.
- On this Mac: install nothing, start nothing, and run no launchctl command for `com.teslatlas.hub` or `com.tesatlas.hub`. The Hub installed here is collecting for the owner and must not be touched.
- Drive steps through the command line or the app's own test hooks where they exist; where a step needs the app's window, drive it inside the guest (osascript with System Events, after granting it there) and name the method per step. Never mark a step passed that you did not see. A step that cannot be done is "not done" with the reason.
- Change no source. If the proof shows a defect, describe it with the evidence; do not fix it.
- No TeslaMate source. No time estimates.

## Done when
- The table has a seen value for every step, the overall line says "proof passes" only if steps 3 to 8 and 10 pass with no dialog and step 11 passes as described, and the guest is stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6-M08-T12

## RESULT P6-M08-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6-M08-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6-M08-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6-M08-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
