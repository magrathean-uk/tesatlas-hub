## RESULT P6e-M08-T16
status: done
summary: Build 878cd3ca exit 0 through the day lane; guest <lab-guest> was listed and stopped before boot, and is stopped again afterwards (vm-tart list).
A (login and car, between windows) passes: main window after 2.8 s. G (reopen) passes: 0.7 s, no hand-over work. B (window open) passes: 2.6 s. C (after faulty 1ac8196a) passes: fixed build 2.9 s. D (plain) passes: welcome after 2.2 s. E (port taken) passes: alert after 45.3 s naming its reason.
30-second hold: gone from first hand-overs. They bootstrap and never kickstart; the new service starts within 1 s of the old one stopping.
F fails twice (car Hub and plain Hub): after Try Again the hand-over completes and the app logs that it finished launching, but no window comes on screen in 120 s. A second open shows the window at once.
Bundle: /Volumes/4TB/dev/jobs/teslatlas-service/hub-build-878cd3ca/lab/build/hub/dist/Tesatlas Hub.app; service binary sha256 705657dc59a33d7f7939195b7a72f43a47b907a78f846acd1e68d96ad8e161af.
changes: no source changed, nothing committed. Written: .plan/work/M08-T12/guest-proof.md (Part 4 added), .plan/work/P6e-M08-T16/notes.md, .plan/work/P6e-M08-T16/progress.md, evidence folder ~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-878cd3ca/
verification: day-lane build scripts/build-macos-app.sh at 878cd3ca: pass (exit 0)
verification: codesign -dvv: pass (service identifier uk.magrathean.teslatlas.hub.service, team <apple-team-id>, same as old; all bundles verify deep and strict)
verification: guest cases A, G, B, C, D, E, E2: pass; F, F2: fail
verification: guard: capture names no Tesla host; Keychain-dialog watcher 0 sightings in every case
risks: Try Again after a fault still meets launchd's throttle: kickstart -k waited about 51 s, so Try Again took 54 to 55 s of the 60 s limit. A slightly longer hold would refuse it.
risks: Case C: a serving job is no longer restarted, so after recovery from 1ac8196a the service keeps running the replaced 1ac8196a binary until it next starts. /healthz shows the same version, so nothing reveals it.
risks: The F fault means an owner whose first upgrade hits a fault sees no window after Try Again until they open the app again.
questions_for_g: none
### Findings
| Case | Time | Hand-over launchd requests | Result |
|---|---|---|---|
| A login and car, between windows | 2.8 s to main window | bootout, disable (earlier label), bootstrap; no kickstart; runs = 1 | pass |
| G reopen after A | 0.7 s | none from the Hub binary (migrate-names only) | pass |
| B inside a window | 2.6 s | bootout, disable, bootstrap; no kickstart; window open, collector running again | pass |
| C after 1ac8196a | faulty alert 37.7 s; fixed 2.9 s | disable; service already serving, so no start request | pass (risk 2) |
| D plain | 2.2 s to welcome | bootout, disable, bootstrap; no kickstart | pass |
| E fault, car (E2 plain) | 45.3 s (45.4 s) to alert | bootstrap; alert says "not serving its configuration on its listener"; earlier plist kept | pass |
| F Try Again, car (F2 plain) | hand-over done in about 54 s (55 s); no window in 120 s | disable, kickstart -k (held about 51 s by launchd) | fail |
F detail: the app is the active, frontmost app with 0 windows on screen. The window server holds its "Tesatlas Hub" window (960x681) off screen, and a second open puts it on screen in 0.1 s. Screenshots: shots/F-after-try-again.png and shots/F2-after-try-again.png. Likely place to look: presentLaunchWindow (AppDelegate.swift:278), called through LaunchGate.release in main.swift. Details are in .plan/work/P6e-M08-T16/notes.md.
Overall: a Hub with a login and a car comes through the hand-over to its main window, between windows (A) and inside one (B), and every later start is immediate (G). Case F, the window after Try Again, is still broken.
