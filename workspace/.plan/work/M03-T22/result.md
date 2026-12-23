## RESULT M03-T22
status: done
summary: Fixed REV2-CX-M03-T22 finding 1 (DEC-140). `reconcile_coverage` now writes nothing and returns false while a window is Pending or Open, so the supervisor's retry waits for that window to close. A service start inside a window skips reconcile and seal. It records the ledger handbacks the store lacks as unreconciled, so the heads stay refused and the retry runs after the close. A new regression test covers the case: the first window's handback write fails, then a later window collects an open drive and an open charge. Both stay open through the retry and through a restart, close at their last evidence at their own window's handback, and the older handback then reconciles without closing anything. Each criterion of the block is still met; nothing else changed.
changes: src/collection/window/controller.rs, src/collection/window/tests/seam_repair_handback.rs (commits b13af8b, 208f606 in /Volumes/4TB/dev/worktrees/hub/M03-T22 on top of 1d481b3, no rebase)
verification: Through hostload.sh run --strict --wait 3600 with HEAVY_BUILD_SLOT=hub, on 208f606:
  cargo test --locked --lib seam_physical_route -- --test-threads 3: PASS (10 passed)
  cargo test --locked --lib seam_repair_handback -- --test-threads 3: PASS (14 passed)
  cargo test --locked --lib seam_repair_packs -- --test-threads 3: PASS (17 passed)
  cargo test --locked --lib collection::window -- --test-threads 3: PASS (61 passed)
  lint (ARCHITECTURE has no lint entry, so the own-code check stood in): verify-name-policy.py --strict, verify-provenance.py and verify-own-code.py PASS. rustfmt --check is clean on my changes; older formatting drift in these files was left alone.
  Negative case: the new test run against the unfixed controller (1d481b3) failed with "panicked at src/collection/window/tests/seam_repair_handback.rs:284:5", the "no retry while a window is open" assert; the retry ran inside the later window.
  git status --porcelain: empty
risks: After the retry succeeds, the supervisor does not seal a restored window that was left open in the store; that waits for the next service start or import admission. Before this change, a start inside a window sealed it at once, which could close the running window's sessions.
  The unreconciled marks are kept in memory only, as before; the start-time deferral rebuilds them from the ledger after a restart.
questions_for_g: none
### Findings
1. REV2-CX finding 1 (P1, an older handback retry closing a later window's drive or charge): fixed in b13af8b. The test is seam_repair_handback_retry_waits_for_a_later_window_to_close.
