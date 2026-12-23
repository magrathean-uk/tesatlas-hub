# Brief REV-M05-R912-O - comparison review against upstream (M05-T06 pre-cleared parts; DEC-031, DEC-036 item 5, DEC-044)

## Context
- Placement: a detached hub worktree at the frozen commit (your cwd). Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M05-R912-O/`.
- Upstream, read-only and temporary: `/Volumes/4TB/machine/cache/scratch/c-0cf06575177d/tmp/upstream/tm-e8d24886` (the pinned revision e8d24886, release v4.2.0) and `/Volumes/4TB/machine/cache/scratch/c-0cf06575177d/tmp/upstream/tm-v4.3.0` (what the October comparers used). Read them in place. Never copy them, never quote them, and never write anything that reproduces their code.
- You are a dirty-side reviewer. You wrote neither side. Your output may later reach clean-side writers, so it cites path:line on both sides and quotes no code from either.
- Criteria: the block "### M05-T06" in `.plan/milestones/M05-independence.md` and its Definition of Done; DEC-011, DEC-029, DEC-031, DEC-036 item 5 and DEC-044 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`; the audit `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/audit-20261010.md` (rows 5, 9 and 12) and `comparison-20261010.md`.
- Areas, by task id:
  - `REV-M05-R5B-*` (row 5): C3 (collector cadence), C4 (stream) and C5 (auth fuse and refresh) at hub eefa1b1. Paths: the audit's row 5 and `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-R5/receipt.md` line 13, followed to their current files. Close O1 to O4 from that receipt:
    - O1: the comparison itself.
    - O2: re-check the R3-LIVE-HEALTH equivalence claim.
    - O3: recompute the state-hash convention used for `bf076937` over `git archive f576e79`, and state whether it equals the f576e79 tree (67993019).
    - O4: confirm the recorded rulings for mutants M24, M25 and M27 and the carried limits still hold.
  - `REV-M05-R912-*` (rows 9 and 12) at hub eefa1b1:
    - row 9, the non-SQL part only: `src/import/source_db/schema.rs` and `schema/tests.rs`. Skip the SQL text of `reader/schema.rs`, which is approved (DEC-036 item 5).
    - row 12: `src/import/source_db/projection.rs`, `fragments.rs`, `projection_state.rs` and `projection_state/*`, `reader/binary_rows.rs`, with their tests. Also check whether a comment citing the upstream UI (audit 12) survives.
- Lenses, by task suffix:
  - `-O` (Claude Opus): spec lens (does the behaviour need to match upstream, or is it the Hub's own contract?), tests lens (do the tests encode upstream expectations or the Hub's own?) and comparison lens;
  - `-X` (Codex): comparison lens only.

## Task
1. Map each reviewed hub unit to the nearest upstream unit, in either revision, if any.
2. Classify every comparable item:
   - INDEPENDENT: different structure and expression;
   - SAME-FACTS: only facts that a public interface, data format or the vehicle API requires (names, fields, units, protocol constants), expressed independently;
   - DERIVED: structure, sequence, naming or comments follow upstream beyond what the facts require;
   - VERBATIM: copied text or code.

   Each item gets hub path:line, upstream path:line, the class and one line of reasoning.
3. Verdict per area: `independent` (no DERIVED or VERBATIM) or `rewrite-needed`, with the item list a clean rewrite must cover. Row 5's verdict includes O1 to O4.
4. Write `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M05-R912-O/findings.md` with the items, verdicts and method: which files you compared, and how you searched for similar structure.

## Constraints
- No builds, no cargo, no git writes, no network. `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1 if you need scripts.
- Quote no code. Never print secrets.

## Done when
- `findings.md` covers every area of your task id with a verdict, and the RESULT summary starts with `verdict: independent` or `verdict: rewrite-needed` per area, then `reviewed: <hub sha>`.

## Opus lens, round 2 (after an 80-turn stop with nothing written)
- You have up to 250 turns. Create `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M05-R912-O/findings.md` within your first 15 turns and update it after each area or unit, so a stop never loses your work.
- Order:
  1. List the hub units and map each to upstream.
  2. Apply the spec and tests lenses.
  3. Compare the units most likely to follow upstream: state machines, policy tables, timers, parsers, fixtures and test scenarios.
  4. Only then read the Codex lens's result for your area (`.plan/work/REV-M05-R5B-X/result.md` or `.plan/work/REV-M05-R912-X/result.md`). Reconcile: for each Codex item, say confirm or dispute, and add anything it missed.
- The Codex lens found: row 5, one VERBATIM fixture (C3-T1) and O2 to O4 closed; row 12, one DERIVED selection rule; row 9, independent. Check these yourself; do not adopt them unchecked.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M05-R912-O

## RESULT REV-M05-R912-O
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M05-R912-O/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
