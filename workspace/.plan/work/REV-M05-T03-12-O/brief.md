# Brief REV-M05-T03-12-O - M05-T06 comparison review of the area 12 rewrite (charger type; ind-12)

## Dispatch (coordinator; prepared by PREP-M05-T03-12)
- Two task ids, each a fresh session that wrote neither the sheet nor the code:
  - `REV-M05-T03-12-O`: Claude Opus (`claude-opus-5-5`, effort high), `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`, no Agent or Task tool; spec, tests and comparison lenses. With a Codex writer (the default) this is the other-family lens that must approve.
  - `REV-M05-T03-12-X`: Codex `gpt-6.1-sol`, reasoning high, on the account with more weekly headroom; comparison lens only. With a Claude fallback writer (DEC-013) this lens is the other family and must approve on its own.
- Preconditions: the writer's RESULT is done; the coordinator steps 1 to 5 of `.plan/work/briefs/M05-T03-12.md` passed (rollout audited with zero open hits, snapshot frozen, fence scan as expected, `part-check.sh independence` PASS). Record the snapshot directory `R = /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/round-N` (N the accepted round) and its `receipt.json` tree hash in the rendered brief.
- Upstream access (DEC-031 recommended option, as applied by DEC-044): read-only shallow copies of the pinned revision e8d24886 (release v4.2.0) and of v4.3.0 in the coordinator's session scratch, made only while no clean-side writer runs (V1, V2, any `ind-*` writer), read only by these two reviewers, and deleted by the coordinator when both lenses finish. No clean-side writer starts until they are deleted. The coordinator records the two paths in the rendered brief as `U1` and `U2`.
- Placement: the workspace checkout, read-only; the Hub is read only through `git -C /Users/owner/dev/source/teslatlas-service/hub show` or `git archive` at `fadcafc`; never change its HEAD, index or branch.

## Context
- Old side (the area's code before the rewrite, which the clean writer never saw): hub `fadcafc284c2fb2b13a3ca54c97c770fe841bdb0`, files `src/import/source_db/projection.rs` (accumulator, `project_charge`, the `project_vehicle` charge loop, `normalise_efficiency`), `fragments.rs` 771-821, `direct.rs` 2032-2145, `src/runtime/lifecycle/imported_charge_aggregates.rs`. The removed extents are in `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/stub-map.json` (original line ranges; no content).
- New side: `R/snapshot/hub` (frozen copy of the writer's mirror), `R/changed-files.json` and `R/draft.diff` against the stubbed base `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/base-pristine`; the writer's `report.json` and `notes.md` in `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T03-12/`.
- Contract: the sheet `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/12-charger-type.md` (sha256 `c608d57e8a32d3b273df711ff132723cceff33c6266b7a3893be815b0aedea59`).
- Criteria: the block "### M05-T06" and the Definition of Done in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M05-independence.md`; DEC-011, DEC-031, DEC-044, DEC-047 and DEC-050 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`; the earlier row 12 findings `.plan/work/REV-M05-R912-O/findings.md` and `REV-M05-R912-X/findings.md` (R12-1, R12-2, R12-3), and the audit `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/audit-20261010.md` row 12.
- You are dirty-side reviewers. Your findings may reach a clean-side writer in a fix round, so they cite path:line on each side and quote no code from any side.

## Task
1. Spec lens (`-O` only). For each sheet rule (1 to 5), each caller, the R12-3 comment and the C2 caller-contract text: does the new code implement it as the sheet states, with the C2 file as the one definition of the evidence and the session result? Name each gap with sheet clause and new path:line.
2. Tests lens (`-O` only). For the nine equivalence tests and the nine `ind12_` tests: does each pin the sheet behaviour it claims; could it fail (a recorded red run, a caught mutant in the writer's report, or an assertion a revert would break); does any encode an upstream expectation rather than the Hub's own contract? Check the writer's mutant runs: every missed mutant is fixed or has a sound equivalence argument.
3. Comparison lens (both). Map each new unit to the nearest old-side unit and to the nearest upstream unit in U1 and U2, if any. Classify every comparable item: INDEPENDENT (different structure and expression), SAME-FACTS (only facts a public interface, data format or the vehicle API requires, expressed independently), DERIVED (structure, sequence, naming or comments follow the old side or upstream beyond what the facts require), VERBATIM (copied text or code). In particular: does the new type rule, kind rule or accumulator follow the removed R12-1 rule or its upstream source beyond the sheet; does the new efficiency comment cite another product, interface or log.
4. Independence evidence (`-O` only): the snapshot tree hash equals `R/receipt.json`; the audit summary of the round shows zero open hits; the writer's notes list its environment reads and renamed names.
5. Verdict for area 12: `approve` (no DERIVED or VERBATIM, spec and tests lenses satisfied), `changes_needed` (gaps a fix round can close, listed), or `rewrite-needed` (DERIVED or VERBATIM items, listed).
6. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-T03-12-O/findings.md`: items (new path:line, old or upstream path:line, class, one line of reasoning), the gaps, the verdict and the method (files compared, how you searched for similar structure).

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-T03-12-O/`. No builds, no cargo, no git writes, no network. `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1 if you need scripts.
- Never copy the upstream trees or write anything that reproduces their code. Quote no code from any side. Never print secrets.
- Do not open any other `ind-*` mirror or another area's snapshot.

## Done when
- `findings.md` covers area 12 with a verdict, and the RESULT summary starts with `verdict: approve`, `verdict: changes_needed` or `verdict: rewrite-needed`, then `reviewed: fadcafc and <snapshot tree hash>`.

## Coordinator, after both lenses
- Delete the upstream copies (DEC-031). Record the area 12 row (both verdicts, findings paths, snapshot hash) in `.plan/work/REV-M05-T03/result.md`. Both lenses approve: M05-T04 admits area 12. Otherwise one fix round by a fresh clean writer from a checkpoint summary that lists the gaps by sheet clause and new path:line only, then one more review round; after that the manager rules (at most two review rounds).

## Rendered values (coordinator, 10 November 2026)
- R = `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/ind-12/round-1`, receipt tree hash `eacd55f1ba8de2f8d6aa8f9ded5c6b940c528090786e969a8dc184189a96edcf`. The writer's files are in `R/writer-files/`. They include crate copies with the inherited modules, so search them only with the mandated exclusions, or leave them alone.
- U1 = `/Volumes/4TB/machine/cache/scratch/c-0cf06575177d/tmp/upstream/tm-e8d24886` (revision e8d24886f97f22469c2675f89be843f6d401c76a, release v4.2.0).
- U2 = `/Volumes/4TB/machine/cache/scratch/c-0cf06575177d/tmp/upstream/tm-v4.3.0/elixir` (repository revision 33d200b2fba9d5138803916a788cef5eae31b1aa, v4.3.0).
- Rulings since the brief: DEC-063 and its outcome (area 12 round 1c, CLS-IND12). The writer's non-equivalent survivor `direct.rs:2063` sits outside sheet item 4's unit fixture; judge it under the tests lens.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M05-T03-12-O

## RESULT REV-M05-T03-12-O
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-T03-12-O/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
