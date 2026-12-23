## RESULT REV-M01-T02
status: done
summary: verdict: changes-required
reviewed: a266435bb0cbf59e54a739ba96e8949ded0d59e34d7df0df498db36fab08701a
Round-1 findings: 1, 3, 4 and 6 met; 2 met in design (10x repeat runs are tonight's coordinator gate); 5 mostly met. One blocking gap (G1): Part S and the admission hand the connection out again after a drop, contrary to C10 R55 and R73.
Fixture lifecycle meets DEC-041 and DEC-042. Coordinator counts, ledger 190/190, the V2-only storage failures and the fence audit (0 open, 21/21 samples consistent) all check out.
Detail: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/findings.md
changes: .plan/work/REV-M01-T02/findings.md (rewritten for round 2), disposition-sample-r2.txt, part-check-audit-V1-r2.txt (new); findings-r1.md unchanged (sha256 c1932504...)
verification: tree hash recomputed from the manifest and from disk: pass. PART_CHECK_AUDIT_ONLY=1 part-check.sh V1: pass (CLEAN, open 0). Coordinator logs parsed: counts as expected, 190 ledger entries ok: pass. Disposition sample 21/21: pass.
risks: G1 is pinned by CT14 (tests.rs:238), so gating the release under cfg(test) leaves the tests working while production goes back to once per store. Ordinary restarts on one store context reuse a live vault or open a new one depending on holders (G3.1). The 10 s fixture bounds may be tight under night load (G3.2).
questions_for_g: none
### Findings
1. G1 blocking: `S2/storage/db/credential_pairs.rs:387-405` (release at `:401`) and `S2/platform/hub_user_process.rs:24-27` release the once-only take on drop in production builds. Clause: C10 R55 (line 862), R73 (line 734), sheet 1.1, DEC-020.1, DEC-026/027. Fix: gate both under `#[cfg(test)]`, or a coordinator ruling recording the deviation.
2. G2.1 non-blocking: `credential_vault.rs:255-258`, the `cfg(test)` branch of `open_for_runtime`, returns the live vault where production refuses (`fixtures.rs:114-116`), so a double open in composition goes undetected.
3. G2.2 non-blocking: `credential_vault.rs:272` overwrites the retained admission without the identity check of `fixtures.rs:119-122`.
4. G2.3 non-blocking: `hub_user_process.rs:13`, `:17-21`, `:53`, `:64` wrap the lock in `Option` with `expect` in production accessors; a leftover of approach 2 with no behaviour change.
5. G3.1 non-blocking: `fixtures.rs:104` decides by remaining holders whether a same-context "restart" gets the old vault or a new one. `supervised_restart.rs:982` now simulates processes on one store context.
6. G3.2 non-blocking: `fixtures.rs:150-157` polls for holders while holding the `current` registry mutex; 10 s bounds there and at `:189-193`.
7. G4 non-blocking: `fleet_setup.rs` is missing from `report.json` `changed_files`; the `credential_pairs.rs` log entries share one whole-file line list; `m-snapshot.py` hashes the mirror with `.DS_Store` files, so `snapshot_equals_mirror` is always false.
8. Product behaviour changes accepted: one live vault per admission across store handles (`credential_vault.rs:280`); the Fleet path checks loss before opening (`credential_vault.rs:255`); error mapping preserved.
