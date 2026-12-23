## RESULT P6j-FINAL
status: done
summary: Built 0746980d from a frozen export in the day lane (service sha256 9fd302b4..., same identifier and team, bundles verify) and ran P6i's cases in the guest; all pass, no alert, no Keychain dialog.
Cold hand-overs on the 2.28 GB store: H 33.4 s, H-r 8.8 s, H-r2 8.0 s (run because H and H-r differ by more than 5 s); margins to 45 s about 13.5 / 37 / 37.6 s.
Start cold 2.43 / 1.77 / 3.41 s, warm 0.67 / 0.49 / 0.67 s, preflight at most 0.31 s; H2 0.6 / 0.7 / 2.5 s; E 46.2 s, F 4.1 s, A 1.5 s.
Task 8: the new service opened and closed a window on the old build's store and wrote its rows; `doctor` reports SQLite 3.54.0, quick_check ok.
Task 9: the pre-serve wait is SQLite's per-connection `-shm` reset (ftruncate on open, close on drop), not a flush; guest stopped.
changes: .plan/work/M08-T12/guest-proof.md (Part 9 appended, workspace plan); hub/.plan/work/P6j-FINAL/notes.md, progress.md; evidence ~/dev/machine/records/teslatlas/hub-evidence/FINAL/guest-proof-0746980d/ (README, logs 00-54, scripts incl. new gsplit.sh, gwin8.sh, geschild.py, hsample*.py, hfsu.py, samples, fs_usage trace, shots); build in /Volumes/4TB/dev/jobs/teslatlas-service/hub-build-0746980d/. No source change, no commit.
verification: build: day lane prio-final-guest, build-macos-app.sh via run-worktree.sh, exit 0; codesign --verify --deep --strict on both bundles: pass
verification: guest run: H, H-r, H-r2, task 8 window and doctor, Start x6, CLI preflight x6, H2 x3, E, F, A pass; Keychain watcher 0 in every case; 397 capture lines, none naming Tesla; /etc/hosts restored: pass
verification: refusal search after every case: 0 matches; modes unchanged; tart exit 0 and `vm-tart list` stopped; read-only worktree clean, export removed: pass
risks: H's margin to the 45 s check was about 13.5 s, the narrowest of the three guest runs so far. The per-call `-shm` cost varied about tenfold on the same build and store; the guest disk is on the external drive and a night test job was running on the host.
risks: `doctor` exits 1 on this lab store, only from `streamRecovery`: the lab stub closed one stream connection during the old build's debug write. The store checks themselves pass.
risks: Times are from the guest, not scaled, with the split watcher and `sample` running beside each cold start. The owner's 19 GB of packs are not part of this proof.
questions_for_g: none
### Findings
| Case | Part 8 (00c05d06) | Part 9 (0746980d) |
|---|---|---|
| H cold | window 9.6 s; serve +6.2 s | window 33.4 s; serve starting +18.3 s; confirmed about 31.5 s into the check; pass |
| H 180 s | 3.6 CPU s; 62 rounds serving | 3.4 CPU s; 60 rounds; serving from about +33 s; slowest 1.17 / 2.59 / 1.91 s |
| H-r cold | window 32.9 s; serve +15.7 s | window 8.8 s; serve +6.2 s; pass |
| H-r 180 s | 3.6 CPU s; 58 rounds | 2.7 CPU s; 63 rounds, all serving |
| H-r2 cold | window 4.3 s | window 8.0 s; serve +5.7 s; pass |
| Task 8 store | - | window open/close by new service, rows written; doctor sqlite=3.54.0, quick_check ok |
| Start cold x3 | 0.85 / 2.26 / 1.14 s | 2.43 / 1.77 / 3.41 s; preflight 0.05 / 0.11 / 0.31 s |
| Start warm x3 | 0.66 / 0.66 / 0.64 s | 0.67 / 0.49 / 0.67 s; preflight 0.03 to 0.04 s |
| CLI preflight cold / warm | 0.45 to 0.47 / 0.03 to 0.04 s | 0.49 to 0.56 / 0.03 to 0.04 s |
| H2 idle / warm / cold | 0.5 / 0.9 / 6.1 s | 0.6 / 0.7 / 2.5 s |
| E / F / A | 45.5 / 4.1 / 1.6 s | 46.2 / 4.1 / 1.5 s; pass |
| Modes; refusals; listener | unchanged; 0; under 1 s | unchanged; 0; F 0.73 s, A 0.64 s max |
Splits (s; app / service process / serve starting / healthz / first serving):
- H 0.20 / 1.88 / 18.3 / 18.8 / 33.3
- H-r 0.12 / 0.73 / 6.2 / 6.3 / 7.6
- H-r2 0.04 / 0.62 / 5.7 / 5.8 / 6.6
- H2-cold (no app-launch figure) / 0.87 / 5.8 / 5.9 / 7.0
- Start cold (from the press; no app-launch figure): service 0.20 / 0.28 / 0.54, serve starting 1.7 / 1.2 / 2.5, healthz 3.4 / 2.5 / 3.4, first serving 4.3 / 3.2 / 5.3
Wait named: SQLite `-shm` ftruncate and close per short-lived connection, 76 to 94% of the main thread's working samples before serve starting; fs_usage of a cold Start: 97 ftruncate, no fsync or F_FULLFSYNC.
Plain line 1: yes, the upgrade completes on this store; margins about 13.5, 37 and 37.6 s.
Plain line 2: yes, Start works; the Start check took at most 0.31 s of its 30 s.
Plain line 3: no path-admission or listener refusal appeared in any case.
Plain line 4: yes, the new service reads and writes the old build's store with SQLite 3.54.0, and quick_check passes.
Details: hub/.plan/work/P6j-FINAL/notes.md
