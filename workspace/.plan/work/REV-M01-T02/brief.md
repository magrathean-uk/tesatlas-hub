# Brief REV-M01-T02 - independent review of V1 at the frozen m2v1g snapshot (M01-T03)

## Context
- Placement: the workspace checkout, in place, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/`. You review a frozen copy, never the live mirror.
- Frozen snapshot: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-1` (made by the lab's `m-snapshot.py`), with `snapshot/` (the tree), `draft.diff` (against the pristine base), `changed-files.json` and `receipt.json` (tree sha256 `cf3aae2eb07f7c9613d9f7db18806aba802f240955ca3651ad8eb8070a1e7d5a`). Recompute the tree hash from `snapshot.sha256.json` first; stop if it differs.
- Criteria:
  - the blocks "### M01-T02" and "### M01-T03" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`;
  - the V1 row of `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-checklist.md` (focused tests, review lens);
  - the interface sheet `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/interface-sheet.md`;
  - the frozen specs in `.../part-V1/m2v1g/inputs/` (C10 r11; C5 with the X8 adoption amendment).
- Rulings: DEC-020, DEC-024, DEC-026, DEC-027, DEC-028, DEC-030 and DEC-036 (CT21 step 2 amended by G) in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- Writer evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json`, with earlier rounds in `report-r*.json` and `result-r*.md`. The coordinator's out-of-sandbox runs are authoritative for test counts.
- The writer was Codex (gpt-6.1-sol). You are the other family, in a fresh context, and you wrote none of this.

## Task
1. Scope: every changed path in `changed-files.json` is in sheet section 4, or is logged in `report.json` under `outside_section_4_edits` with a C10 requirement. List any unlogged change.
2. Review the delta against the spec through the checklist's V1 lens:
   - lock discipline: no await, re-entry or manager call under the vault lock;
   - persist-before-use and retry timing;
   - durability barriers and power-cut points;
   - rotation during refresh;
   - secret scrubbing (WireSecret, empty secrets);
   - the R55 S delta (DEC-020 item 1) and nothing more in S or K;
   - C5 tests changed only as the X8 amendment's section 4 states, plus the DEC-028 item 1 adaptations, each listed under `c5_adaptations` and checked against its clause.
3. Check the behaviour requirements in sheet section 6 one by one: met, not met or not applicable, with file:line.
4. Tests: from the coordinator's run logs named in the RESULT of the final round, confirm the 43 V1 selectors, the 4 C5 tests, the 190 ledger entries and the E, K, S, M and Fleet selections. CT21 step 2 follows DEC-036 item 1 (read-only refusal); check it against that ruling.
5. Fence:
   - run `PART_CHECK_AUDIT_ONLY=1 /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh V1` and confirm 0 open;
   - sample at least 30 V1 dispositions across classes and logs, and check each class against DEC-019, DEC-020 item 3 and DEC-030.
6. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/findings.md`: numbered gaps, each with path:line, the spec clause, the problem and the required fix. Write no code fixes.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/` and the runner's own log directory. No cargo, no builds, no git writes. Quote no code in plan files; cite path:line. Never print secrets.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: <snapshot tree sha256>`.
- `findings.md` covers steps 1 to 5, each met or not met with evidence.

## Additional items (round 7 state)
- The writer's final report is `report.json` (round 7; copy `report-r7.json`). Open gaps: GAP-INHERITED-METADATA (the snapshot's `changed-files.json` is authoritative) and GAP-FIXTURE-OPEN-INTERMITTENT (`src/auth/credential_vault/fixtures.rs`: one full Legacy run failed once and the focused rerun passed). Judge the fixture-open path for a real race (shared paths, lock files, parallel tests) and say whether it is a test-isolation flaw or a product defect.
- Three storage tests fail and are claimed to be V2's only (`storage::db::tests::source_db_legacy_token_store_zeroizes_ciphertext`, `source_db_token_import_loads_and_reopens_as_one_row`, `source_db_token_replacement_is_atomic_and_refresh_schedule_is_strict`). Confirm against the sheet, the ledger and the C10 V1-to-V2 split that they belong to V2.
- The snapshot fence scan (`fence-scan-snapshot.json` beside the snapshot) has 79 identity hits, equal to the 70 changed and 9 added files, and no path, symlink or content hit.

## Round 2 (second and last review round; snapshot round-2)
- Frozen snapshot: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-2`, tree sha256 `a266435bb0cbf59e54a739ba96e8949ded0d59e34d7df0df498db36fab08701a`. Recompute it from `snapshot.sha256.json` first and stop if it differs. Your round-1 findings are `findings-r1.md`; leave that file unchanged.
- Writer evidence for rounds 8 to 10:
  - `report.json` and `result.md` (round 10);
  - `report-r9.json`, `report-r8.json`;
  - `result-r8-coordinator.md`, `result-r9-coordinator.md`.

  New rulings: DEC-041 and DEC-042.
- Task:
  1. For each round-1 finding, state whether it is met in the round-2 snapshot, with file:line.
  2. Review the delta from `round-1/snapshot/hub` to `round-2/snapshot/hub` (exclude target) through the same V1 lens. Focus on the fixture lifecycle under DEC-041 and DEC-042:
     - no process-global registry;
     - atomic lookup and open;
     - one live vault per database and one clock source;
     - one retained admission per store context, with explicit revocation, and a restart after a revocation modelled as a new process;
     - no re-admission that depends on drop timing.

     Name any production-module change made only for tests, and any change of product behaviour.
  3. Check the 5 changed constructor signatures (`api_changes_for_v2`) against sheet 1.4, R55 and R58.
  4. Tests: take counts from the coordinator's out-of-sandbox runs in `round-2/coordinator-day/`: `summary.txt`, whose first and last lines carry the mirror tree hash; it must equal the snapshot receipt's `mirror_tree_hash`. Expected counts:
     - V1 43, C5 4, E/K/S/M 74 (part M recovery included), Fleet API 29;
     - Legacy 163, Collector 710 with 1 ignored, Fleet 19, State 122, Stream 164;
     - storage 538 passed, with exactly the 3 permitted V2 failures.

     Confirm the 190 ledger entries (`report.json` ledger.V1.entries) passed inside those module logs. The 10 repeated full Legacy and Collector runs and the full library suite are a coordinator gate tonight; do not wait for them.
  5. Fence: `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh V1` reports 0 open. Sample at least 15 of the dispositions added by CLS-V1 round 2 (`.plan/work/CLS-V1/summary.md`) against DEC-030.
  6. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/findings.md`, with each gap marked blocking or non-blocking.
- This is the last review round. After it, the coordinator rules on anything left.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M01-T02

## RESULT REV-M01-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
