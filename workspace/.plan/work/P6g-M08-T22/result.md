## RESULT P6g-M08-T22
status: done
summary: Built main 7a6e17b5 in the day lane (service sha256 b679b53c..., same identifier and team) and re-ran case H on the same 2.28 GB store as P6f.
H: main window 6.3 s, service served 1.6 s after the app started (P6f 45.5 s). H-r: 4.1 s, served at +1.6 s (P6f: alert at 45.6 s). Same account, car and generation; earlier LaunchAgent file gone; no alert; no Keychain dialog.
The serving check confirmed 2 to 3 s into its 45 s, a margin of about 42 s. In the 3 minutes after serving, the service was never busy and every probe was answered.
H2: idle 2.0 s, warm restart 1.6 s, cold restart 12.2 s (service served after 17.2 s). Guest stopped, tart exit 0, `vm-tart list` stopped.
changes: .plan/work/M08-T12/guest-proof.md (Part 6 appended, workspace plan); hub/.plan/work/P6g-M08-T22/notes.md, progress.md; evidence ~/dev/machine/records/teslatlas/hub-evidence/M08-T22/guest-proof-7a6e17b5/ (README, logs 00-34, scripts, guest-files, shots); build in /Volumes/4TB/dev/jobs/teslatlas-service/hub-build-7a6e17b5/. No source change, no commit.
verification: build: day lane M08-T22-guest-H, build-macos-app.sh via run-worktree.sh, exit 0, codesign verifies deep and strict: pass
verification: guest run: H pass, H-r pass, H2 idle, warm and cold pass; Keychain watcher 0 in every case; capture 464 lines, none naming Tesla, every outgoing SYN to Apple or its CDNs; /etc/hosts restored: pass
verification: worktree still clean at 7a6e17b5 (git status empty): pass
risks: Other heavy jobs ran on the host the whole time, so the guest times are noisy. They are reported as seen and not scaled. The owner's 19 GB of packs are not part of this proof.
risks: After a cold restart the service took up to 17 s to serve (disk waits, not a store check). Until then the window says "Installed · needs attention".
risks: One probe 10 s after a cold serve was answered "not serving" because `/readyz` was slow. A hand-over's serving check could meet the same thing; it did not in H or H-r.
questions_for_g: none
### Findings
| Case | P6f (878cd3ca) | Now (7a6e17b5) |
|---|---|---|
| store | 2,280,214,528 B, 556,693 pages, 14,000,010 rows | the same, for both H and H-r |
| H cold hand-over | served at +44.0 s; window 45.5 s | served at +1.6 s; window 6.3 s; pass |
| H-r cold hand-over | refused at 45.6 s; served at +54.1 s | served at +1.6 s; window 4.1 s; pass |
| 180 s after the serve | - | 5.3 and 6.5 CPU s, never busy; 55 and 64 probe rounds, every serving-check `serving`/`between_windows`; inventory logged 0.1 to 0.2 s after the serve |
| H2 idle | 0.6 s | 2.0 s, pass |
| H2 warm restart | window 1.4 s, served 3.8 s | window 1.6 s, served 0.3 s; "Installed · waiting for the next window" |
| H2 cold restart | window 10.8 s, served about 51.6 s | window 12.2 s, served 17.2 s (two more cold starts: 2.2 s and 7.9 s); "Installed · needs attention" until the serve; stack sample shows no `quick_check` |
| CLI `preflight` (information) | - | cold 66.9 / 98.6 / 37.8 s, warm 7.2 / 7.3 / 11.7 s; it still runs the whole-store check |
Plain line: yes, an owner with a store of this size comes through the upgrade on this build. Both cold hand-overs passed with a margin of about 42 s to the 45 s check. The packs were not part of this proof. Details: hub/.plan/work/P6g-M08-T22/notes.md.
