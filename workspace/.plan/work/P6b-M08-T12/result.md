## RESULT P6b-M08-T12
status: done
summary: A Hub with a login and a car does not get through the 172de47 to 1ac8196a hand-over: the renamed app stops on "replacement Hub service did not become stably ready" every time it starts and never shows its main window.
The data, the service label and the login (origin hub_login, refresher hub, same generation and car) move intact; there is no welcome page and no Keychain dialog.
Cause: the hand-over's readiness check accepts only HTTP 200, while a Hub with a car answers 503 collector_absent between windows; inside a window the hand-over's own restart takes longer than the check allows.
Step 4 passes: the renamed collector used the stored login and was stopped by the guest's stub. The state was written by the product itself (172de47 debug build with the tree's test doubles); the guest is stopped.
changes: none in the repository. Appended "Part 2" to ~/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md; wrote .plan/work/P6b-M08-T12/notes.md and progress.md; evidence and scripts in ~/dev/machine/records/teslatlas/hub-evidence/M08-T12/guest-proof-1ac8196a-part2/
verification: debug build of 172de47 with test doubles in heavy slot P6b-M08-T12-build: pass. Guest run in slot M08-T12-guest2: step 1 pass, step 2 recorded, step 3 fail, step 4 pass. Guest stopped (tart exit 0, `vm-tart list` shows stopped): pass
risks: the renamed build on the owner's Mac would move the Hub and keep collecting but stop on this alert at every app start until the readiness check is fixed (DEC-184).
The guest state differs from the owner's: synthetic 24-hour token, no paired phone, two observations only.
questions_for_g: Should the hand-over's readiness check accept the "between windows" answer (same process and config check that pairing already uses), with a regression test for a Hub with a car and no open window? That fix is needed before the renamed build goes onto your Mac.
### Findings
- Step 1: old app's own first set-up installed the service, then the debug build's `setup` stored the login and car (`signed_in`, `hub_login`, 1 car); old release app shows "Connected · Owner sign-in" and the car with no welcome page. Pass.
- Step 2: old build `status` shows login present, origin hub_login, refresher hub, 1 car; generation b0441b07-fc76-4dd1-96ef-fcc657102bf0; label `com.teslatlas.hub` pid 2131; 4 Keychain items under the old names. Recorded.
- Step 3: service moved to `com.tesatlas.hub` with folders, config and settings; login, generation and car unchanged; no Keychain dialog; but only the failure alert appears and the earlier plist stays behind. Try Again and a fresh app start both repeat it. Fail.
- Step 4: grant 2 opened at 05:54:21; the collector tried owner-api.teslamotors.com at 05:54:32 and the stub logged and closed the connection; closing released the collector; login unchanged. Pass.
- Overall: no. The login survives the hand-over and there is no welcome page, but the hand-over itself does not complete.
