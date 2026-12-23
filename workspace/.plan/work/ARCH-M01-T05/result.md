## RESULT ARCH-M01-T05
status: done
summary: Of the 46 differing files: 40 are clean-room demolition stubs (A), 6 are lab base changes under M2P-27 (B), 0 are missed part dependencies (C), 0 are other (D). All 46 are byte-identical to m2base in hub.
summary: Cause: the parts were written on the demolished m2demo tree, but transfers carried only part-written files. Admitted db.rs and credentials.rs drop the two store types, their methods and LegacyAuthPersistence::hub, which non-admitted hub callers still use, and db.rs imports a cap constant defined only in m2demo.
summary: Recommendation (d): widen T05 to the m2demo closure (46 files, the test fixture, 2 deletions, Cargo pair rebased) on the branch, do not merge, stack T06 on it, and make one --no-ff merge at T07.
summary: Separate finding: the branch's Cargo pair reverts hub c5eebce (zip 9.4.2 back to 8.6.0). The 66 admitted files already carry 167 seam lines.
changes: .plan/work/ARCH-M01-T05/analysis.md (124 lines), evidence.md, closure-M01-draft.sha256 (47 entries)
verification: shasum -a 256 -c closure-M01-draft.sha256 in m2demo pass (47 of 47); no builds, per brief
risks: Provisional V2 mirrors still hold 208 seam lines (56 in production files), so the M2P-125 zero-warning gate will likely fail at T07 (inferred). Rebasing the Cargo pair changes 2 hashes in admitted-M01.sha256 and needs a DEC. 11 name-policy entries in 4 closure files may shift and need a DEC-023-style ruling.
questions_for_g: May hub main carry demolished credential paths (panicking Fleet, owner-token and refresh flows; 259 expected test failures) between the E, K, S, M and the V1, V2 admissions? Recommendation: no, hold on the branch until V1 and V2 land (option d).
### Findings
- Classes: A 37, A+fmt 2, A+B 1, B 6, C 0, D 0. Markers: 0 in hub, 418 in m2demo (V1 331, V2 80, E 7).
- Errors: 36 = fleet_credentials.rs 18, legacy_owner_credentials.rs 9, legacy_auth/state.rs 3, rejection_support.rs 3, effective.rs 1, macos_launch_agent.rs 1, db.rs 1. The credentials.rs and diagnostics.rs hits in verify.log are warnings.
- Options: (a) compiles but breaks main; (b) needs the same closure and gives one huge review; (c) rejected (resurrects removed code, still panics); (d) recommended.
- Tasks: T05 round 7 (closure, Cargo rebase, verify adds a closure-M01.sha256 check and cargo test --no-run); REV-M01-T05c hash-only dirty-side review; T06 branched from T05; T07 gates then one merge; widen T05 file globs (23 of the 46 fall outside both T05 and T06 globs).
