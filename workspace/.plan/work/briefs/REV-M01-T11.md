# Brief {{TASK_ID}} - independent review of V2 at the frozen m2v2a and m2v2b snapshots (M01-T12)

## Context
- Placement: the workspace checkout, in place. Read-only except `{{WORK_DIR}}/` and the runner's own log directory. You review frozen copies, never the live mirrors.
- Frozen snapshots, made by the lab's `m-snapshot.py`:
  - stage A: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2a/complete-round-1` (tree sha256 `{{V2A_TREE_SHA256}}`);
  - stage B: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/v2b/complete-round-1` (tree sha256 `{{V2B_TREE_SHA256}}`).
  Each has `snapshot/` (the tree), `draft.diff` (against its `complete-start` snapshot), `changed-files.json` and `receipt.json`. Recompute both tree hashes from `snapshot.sha256.json` first; stop if either differs. Stage B's snapshot holds the complete V2 (accepted V1, V2a, V2b); stage A's holds V2a alone, plus V2b's re-base lifecycle files (fold F0).
- Criteria:
  - the blocks "### M01-T11" and "### M01-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`;
  - the V2 row of `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-checklist.md` (focused tests, fence audit, review lens);
  - the interface sheet `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/sheet/interface-sheet.md` (sha256 `a58bd430fad010b2218d122cf71fd2a5364dba13d65a176561d2a20c5e95c99f`; check it with `shasum -a 256`, and also against the copy in each snapshot's `inputs/`; a mismatch stops the review), final against V1 round-3 (section 8, P1 to P6);
  - the frozen specs `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/inputs/C10-spec-r11.md` (Part V2, lines 897-1013; sections 2, 2.1, 3.5, 3.6, 5 and 10), `C5-spec.md` and `C5-X8-adoption-amendment.md`;
  - the fixture contract `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/fixture-contract-v1.json` (digest `607c465b60da6019ae61e93c794d61e12aaa0e2cab762b283004ee1ff9f363ed`), with the coordinator's rulings on sheet open item O-3.
- Rulings: DEC-020 item 3, DEC-030, DEC-038 and DEC-039 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Also any decision that the coordinator records on sheet open items O-1 to O-4. DEC-045 (V1's once-only claims, fixture restart helpers, 30-second bounds) and V1's final `api_changes_for_v2` in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json`, as stated in sheet section 8.
- Writer evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T11/report-a.json` and `report-b.json`, with `notes-a.md` and `notes-b.md`. The coordinator's out-of-sandbox runs, named in the final RESULT, are authoritative for test counts.
- The writers were Codex (`gpt-6.1-sol`). You are the other family, in a fresh context, and you wrote none of this. V2 carries credentials, secrets and service control: Tier A.

## Task
1. Scope:
   - every changed path in each `changed-files.json` is in sheet section 4 for its stage, or is logged in that stage's report as a defect fix with requirement and reason;
   - no read-fenced module (sheet section 4) changed;
   - `Cargo.lock` is unchanged and `Cargo.toml` changed only by the one feature line, with no dependency;
   - list any unlogged change.
2. Review the delta against the specification through the checklist's V2 lens:
   - **No secret in logs, status or errors.** R70's never-list holds on every log line. No secret-bearing type has `Clone`, `Display` or a serialiser, and `Debug` is redacted. Every secret buffer is zeroised on every path, including the grant secret, state, verifier, request body, answer, every `WireSecret`, the client secret, settings and redirect lines. The authorization address goes to standard output only. Error texts are R69's.
   - **Sign-out completeness.** The persistent stop comes before admission and vault. Both slots are cleared independently in fixed order, each with its barrier. The scrub runs when any clear committed. Keyring, fences, attempts and key usage are kept. The exit is non-zero unless both clears passed and no row remains. Provider-switch ordering is write, then clear.
   - **Service duty, partial stops and deadlines.** The restart duty is recorded before any stop and survives every ending, panics included. The release is structural, with the scope's admission unwrapped last before the first start. Partial-stop cases keep the duty. Every child and loop is bounded by its share's deadline from one timing value. Storage and Phase B have no deadline. Pause and start issue no `disable` or `enable`. Unknown status is never proof of a stop. A restart failure on the panic path is not lost, and a secondary panic never replaces the original outcome.
   - **Fixture isolation behind the feature.** The feature is debug-only, adds no dependency and has a recorded Release refusal; ordinary builds are unchanged. The context and digest are validated before any effect. There is no system fallback, and a missing backend refuses. The system executor and real PID query are unavailable before command construction. No owner label or real-home plist is used. The allow-list is exactly the contract's four entries. Traces hold no secret, with no system executor selected, no owner target and zero children. The isolation controls lie outside ordinary mutants' ranges.
   - **V1 contract use only through the landed V1 API.** Sign-in, entry, clear and rotation go through the vault forms and the open bridge. No vault visibility change and no new vault API. Status reads decrypt nothing, read no generation and take no vault lock (R68, E-A9). The post-grant Phase B goes through `finish_hub_grant_aftercare`. The supplied-entry continuity check runs before keyring, reservation or seal. Check the call sites against sheet section 8 P1 to P6 (final at V1 round-3). Each V2 process opens the vault once and passes it on. Nothing reopens after a drop, and nothing calls an `open_for_runtime` caller after a bridge open on the same admission (P3; DEC-045 item 1). The P1 and P2 constructors get the shared vault, and status never reaches the decrypting Fleet seams of P4. Library tests use the P5 fixtures, and every simulated new process uses `restart_fixture_context` or `restart_after_revocation`. No test relies on a cfg(test)-only re-take for a binary or integration path.
3. Check sheet section 1 items 1 to 11 and section 6's requirements 1 to 26 one by one: met, not met or not applicable, with file:line. For R78, walk steps 1 to 7 and M2 requirements (i) to (iii) against the code.
4. Tests, from the coordinator's run logs:
   - confirm the 68 frozen V2 tests with exact counts: m2v2a lib 23 and bin 29; m2v2b bin 9 and feature 7;
   - confirm that m2v2b also passes lib 23 and `g24_m2_cli::` 37, and that the Release refusal is recorded;
   - confirm the retained selections of sheet 5.2: V1 43, C5 4, E 10, K 9, S 29 and 2, M 20 and 4, Fleet 29, the five M2P-165 tests, D-052 5, r78 18 and doc 4;
   - confirm the named V2 ledger entries.
   For a sample of at least ten behaviour tests, judge whether the test can fail: a recorded red run or mutant, or an assertion that a revert of the behaviour would break. Name any tautology.
5. Fence:
   - run `PART_CHECK_AUDIT_ONLY=1 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V2` and confirm 0 open for the rounds `writer-v2a-c1` and `writer-v2b-c1`;
   - sample at least 30 CLS-V2 dispositions across classes and both logs, and check each class against DEC-020 item 3, DEC-030, DEC-038 and DEC-039 item 4;
   - confirm that the snapshot fence scans hold only `identity` lines for the changed and added files.
6. Open items: say whether sheet O-2 (read-fenced V2 work, 18 markers, 22 hashed ledger entries, the IF c1 and c2 removal) is routed or ruled. If it is still open, it is a gap for M01-T06, not for this review's verdict.
7. Write `{{WORK_DIR}}/findings.md`: numbered gaps, each with path:line, the spec clause or sheet item, the problem and the required fix. Write no code fixes.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/` and the runner's own log directory.
- No cargo, no builds and no git writes.
- Quote no code in plan files; cite path:line.
- Never print secrets.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: <stage A tree sha256> <stage B tree sha256>`.
- `findings.md` covers steps 1 to 6, each met or not met with evidence.

## V1 final snapshot (coordinator, after V1 round 12)
- V1 is final at snapshot round-4 (tree `c10b40374cb6e7fa12022b406e77058b0d57b25db19fa5be05a1808f51c20709`). It is identical to round-3 except two Collector test files (`collector/tests/loop_waiting.rs`, `collector/tests/supervised_fix2.rs`; DEC-048). The V2 sheet's round-3 file:line references to V1 interfaces stay valid.
