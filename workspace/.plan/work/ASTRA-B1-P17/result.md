## RESULT ASTRA-B1-P17
status: done
summary: All four part 17 pull requests read against deb0b194 and main 259bf7dd. #17 and #42 land as they are. #28 needs its operator test folders created with mode 0700. #34 must also change b3_c6_s2_tests.rs:163 to None. Issues: #20 fix before the Mac install (lands with #42); #26 fix before 1.0, rated medium not high; #37 backlog, owner decides; #38 fix before 1.0, measure exit times on the Mac first.
changes: .plan/work/ASTRA-INTAKE/b1/part-17.md (workspace), .plan/work/ASTRA-B1-P17/progress.md
verification: none (read-only reading; no builds or tests)
risks: #28's existing operator tests (import_admission_follows_the_window, locks_before_it_reads_the_state, restore_admission_follows_the_host_claim) likely fail on the Mac under umask 022 unless the 0700 fixture change is made; #34 breaks c6_st_s32_status unless amended, and it passes on the test commit too, so it is not in PROOFS; #34 leaves the app's Location row reading "Unavailable" until the App writer hides it
questions_for_g: none
### Findings
| PR | severity | verdict | reason |
| --- | --- | --- | --- |
| #17 | high | land | observe hid collector cleanup errors; two-line fix, observe only |
| #28 | medium | land-with-change | fix right; Rig data dir and other-data must be 0700 or existing tests are refused |
| #34 | medium | land-with-change | also set b3_c6_s2_tests.rs:163 to None; app Location row to be hidden by App writer |
| #42 | medium | land | docs order matches export routing and the closed-window guard |
Issues: #20 before Mac install (closed by #42); #26 before 1.0 (medium); #37 backlog (owner); #38 before 1.0 (measure Stop Hub, logout and restart exit times; plist ExitTimeOut is 270).
PROOFS
17 e2ef02f7 b0076cb9 bin=shutdown_error_tests
28 e1e39938 1179a99d lib=import_admission_does_not_reconcile
34 a144e41f 133f0382 bin=status_does_not_disclose_the_current_private_geofence
42 none 8e4b5811 none
