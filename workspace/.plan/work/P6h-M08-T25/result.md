## RESULT P6h-M08-T25
status: done
summary: Built main f92404c9 in the day lane from a frozen export, with output under hub-build-f92404c9 (service sha256 0cc15812..., same identifier and team; app ad-hoc, verifies deep and strict). No app tests were run.
H and H-r on the same 2.28 GB store: main window 4.5 s and 5.3 s, new service serving at +1.8 s and +2.2 s, the hand-over's serving check done about 1.5 to 2.5 s into its 45 s. No alert, no Keychain dialog, earlier LaunchAgent file gone.
Six Start presses on that store, each after the app's own Stop: running shown at 2.35 / 1.10 / 2.28 s cold and 0.83 / 0.82 / 0.82 s warm. The Start check took 0.05 to 0.56 s and no alert appeared. Command-line `preflight`: 1.24 / 1.12 / 1.30 s cold, 0.06 / 0.08 / 0.08 s warm.
H2: idle 0.5 s, warm 0.8 s, cold 5.0 s. E alert at 45.4 s, F window 2.0 s after Try Again, A 1.5 s: all pass. Guest stopped (tart exit 0, `vm-tart list` stopped).
changes: .plan/work/M08-T12/guest-proof.md (Part 7 appended, workspace plan); hub/.plan/work/P6h-M08-T25/notes.md, progress.md; evidence ~/dev/machine/records/teslatlas/hub-evidence/M08-T25/guest-proof-f92404c9/ (README, logs 00-54, scripts incl. new gwatch.js, gstart.sh, gstop.sh, gpreflight2.sh, guest-files, shots); build in /Volumes/4TB/dev/jobs/teslatlas-service/hub-build-f92404c9/. No source change, no commit.
verification: build: day lane prio-M08-T25-guest, build-macos-app.sh via run-worktree.sh, exit 0, codesign deep and strict: pass
verification: guest run: H, H-r, Start x6, H2 x3, E, F, A pass; Keychain watcher 0 in every case; 365 capture lines, none naming Tesla; /etc/hosts restored: pass
verification: read-only worktree still clean at f92404c9 (git status empty), export removed: pass
risks: Times are from the guest, with another heavy job on the host. They are as seen, not scaled. The owner's 19 GB of packs are not part of this proof.
risks: In the guest a backup of this store needs about 6.3 GB free in the temp folder ("recovery staging needs 6275808973 bytes"). This explains the "scheduled backup failed" that P6f and P6g saw. On the owner's Mac the packs would add to that.
risks: During a Start the Service Details page never showed "Starting…": it went straight from "Installed but stopped" to running. After a cold restart the window says "needs attention" until a few seconds after the service serves.
questions_for_g: none
### Findings
| Case | Part 6 (7a6e17b5) | Now (f92404c9) |
|---|---|---|
| store | 2,280,214,528 B, 556,693 pages, 14,000,010 rows | the same, H and H-r |
| H cold hand-over | served +1.6 s; window 6.3 s | served +1.8 s; window 4.5 s; pass |
| H-r cold hand-over | served +1.6 s; window 4.1 s | served +2.2 s; window 5.3 s; pass |
| 180 s after serve | 5.3 / 6.5 CPU s, never busy | 3.5 / 4.3 CPU s, never busy; 64 / 63 probe rounds all `serving` |
| Start cold x3 | - | running 2.35 / 1.10 / 2.28 s; check 0.56 / 0.08 / 0.32 s; no alert |
| Start warm x3 | - | running 0.83 / 0.82 / 0.82 s; check 0.05 / 0.09 / 0.09 s; no alert |
| CLI preflight cold | 66.9 / 98.6 / 37.8 s | 1.24 / 1.12 / 1.30 s |
| CLI preflight warm | 7.2 / 7.3 / 11.7 s | 0.06 / 0.08 / 0.08 s |
| H2 idle / warm / cold | 2.0 / 1.6 / 12.2 s (served 17.2 s) | 0.5 / 0.8 / 5.0 s (served 8.5 s) |
| E / F / A | Part 5: 45.6 s / 2.0 s / 1.7 s | 45.4 s alert / 2.0 s window / 1.5 s; pass |
Plain line 1: yes, an owner with a store of this size comes through the upgrade on this build. The margin to the 45 s check is about 42 to 43 s.
Plain line 2: yes, Start works on that store. The Start check took at most 0.56 s of its 30 s, a margin of about 29.4 s.
Details: hub/.plan/work/P6h-M08-T25/notes.md
