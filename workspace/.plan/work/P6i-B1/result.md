## RESULT P6i-B1
status: done
summary: Built main 00c05d06 in the day lane from a frozen export into hub-build-00c05d06 (service sha256 fda93e0f..., same identifier and team; app ad-hoc, verifies deep and strict); no app tests run.
Cold hand-overs on the 2.28 GB store, no alert: H 9.6 s, H-r 32.9 s, and an extra H-r2 4.3 s. The 45 s check confirmed the service about 6, 21 and 2.5 s into its wait. H-r was a slow guest moment: even the app took 3 s to take its first step.
Start: cold 0.85 / 2.26 / 1.14 s, warm 0.66 / 0.66 / 0.64 s, Start check at most 0.08 s. CLI preflight: cold 0.45 to 0.47 s, warm under 0.05 s. H2: 0.5 / 0.9 / 6.1 s. E 45.5 s, F 4.1 s, A 1.6 s: all pass.
Modes: admin:staff, 700 folders, 600 files, no -journal, before and after every hand-over. No refusal found. The listener behaved as in P6h in F and A. Guest stopped (tart exit 0, `vm-tart list` stopped).
changes: .plan/work/M08-T12/guest-proof.md (Part 8 appended, workspace plan); hub/.plan/work/P6i-B1/notes.md, progress.md; evidence ~/dev/machine/records/teslatlas/hub-evidence/B1/guest-proof-00c05d06/ (README, logs 00-54, scripts incl. new gmodes.sh and grefusals.sh, guest-files, shots); build in /Volumes/4TB/dev/jobs/teslatlas-service/hub-build-00c05d06/. No source change, no commit.
verification: build: day lane prio-B1-guest, build-macos-app.sh via run-worktree.sh, exit 0; codesign deep and strict on both bundles: pass
verification: guest run: H, H-r, H-r2, Start x6, CLI preflight x6, H2 x3, E, F, A pass; Keychain watcher 0 in every case; 387 capture lines, none naming Tesla; /etc/hosts restored: pass
verification: refusal search (logs, app.log, unified log) after every case: 0 matches; read-only worktree clean, export removed: pass
risks: H-r's slowness is not explained. Between launch and "serve starting", H took 4.9 s and H-r 10.1 s, against 1.2 s in P6h and 1.35 s in H-r2. Two other heavy jobs were running on the host and the guest disk is on the external drive. The new F_FULLFSYNC runs only when a directory is created, which a hand-over does not do.
risks: Times are from the guest, as seen, not scaled. The owner's 19 GB of packs are not part of this proof.
risks: In F, nothing was listening when Try Again was pressed (in P6h launchd had already restarted the service), so the hand-over restarted it itself: 4.1 s instead of 2.0 s. This is launchd timing, still a pass.
questions_for_g: none
### Findings
| Case | Part 7 (f92404c9) | Part 8 (00c05d06) |
|---|---|---|
| H cold | window 4.5 s; served +1.8 s | window 9.6 s; served +6.2 s; margin about 38 s; pass |
| H 180 s | 3.5 CPU s; 64 rounds serving | 3.6 CPU s; 62 rounds serving; slowest 1.32 / 0.33 / 1.72 s |
| H-r cold | window 5.3 s; served +2.2 s | window 32.9 s; served +15.7 s; margin about 24 s; pass |
| H-r 180 s | 4.3 CPU s; 63 rounds | 3.6 CPU s; 58 rounds; serving from serve +10.5 s |
| H-r2 cold (extra) | - | window 4.3 s; served +2.0 s; margin about 42 s; pass |
| Start cold x3 | 2.35 / 1.10 / 2.28 s; check up to 0.56 s | 0.85 / 2.26 / 1.14 s; check 0.06 / 0.03 / 0.08 s; no alert |
| Start warm x3 | 0.83 / 0.82 / 0.82 s | 0.66 / 0.66 / 0.64 s; check 0.03 to 0.04 s; no alert |
| CLI preflight cold / warm | 1.24 / 1.12 / 1.30; 0.06 / 0.08 / 0.08 s | 0.46 / 0.45 / 0.47; 0.03 / 0.03 / 0.04 s |
| H2 idle / warm / cold | 0.5 / 0.8 / 5.0 s (served 8.5 s) | 0.5 / 0.9 / 6.1 s (served 11.0 s) |
| E / F / A | 45.4 s / 2.0 s / 1.5 s | 45.5 s alert, same text / 4.1 s / 1.6 s; pass |
| Modes old to new | - | admin:staff 700 / 600 before and after; no -journal |
| Refusals; listener in F, A | - | 0 matches; same answers, all probes under 1 s |
Plain line 1: yes, an owner with a store this size comes through the upgrade on this build. The margin to the 45 s check was about 38, 24 and 42 s across the three cold runs.
Plain line 2: yes, Start works on that store. The Start check took at most 0.08 s of its 30 s, a margin of about 29.9 s.
Plain line 3: no path-admission or listener refusal appeared in any log or case.
Details: hub/.plan/work/P6i-B1/notes.md
