# Brief REPO-05 - two exact provenance corrections from review round 2

## Context
- Review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-REPO-04/result.md`, the two BLOCKING findings only.
- File: `provenance-manifest.json` in this worktree (branch starts at `d5ca2ef`). Read `scripts/verify-provenance.py` for the schema's allowed classes and fields; do not change it.

## Task
1. Apache licence text entries (near lines 852 and 878): the `licensing` string wrongly says modifying the Apache licence is forbidden, and the entries claim "Copyright 2004 The Apache Software Foundation", which the bundled texts do not contain. Correct the licensing wording to what is true (Apache-2.0 licence text, kept verbatim as a release policy) and remove the unsupported copyright claim in both places. Check the AGPL text entry for `edge/LICENSE` the same way: state only what the file itself says.
2. `viewer/artifacts/teslatlas-sdk-2026.36.2.tgz` is still matched by a `MAGRATHEAN-ORIGINAL` rule (near line 807). It is a built package of the project's own TypeScript SDK that embeds `package/LICENSE` (Apache-2.0 text). Give it its own disjoint entry with the class `GENERATED` (if the schema has no such class, use the closest existing class and say which), naming the project SDK as origin, the embedded Apache-2.0 licence, and "preserved as imported" as the treatment. Every imported file must still match exactly one rule.

## Constraints
- You own `provenance-manifest.json` only. No other file, no `.plan` path except `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-05`.
- State facts you can read in the tree; invent no origin, date or copyright holder.
- No `git add -A`, no `--no-verify`, no rebase, no push. One commit with an explicit pathspec: `fix(provenance): correct licence-text metadata and classify the bundled SDK archive`.

## Done when
- `python3 scripts/verify-provenance.py`, `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` pass.
- `git diff --name-only d5ca2ef HEAD` lists only `provenance-manifest.json`; `git status` is clean.
- The RESULT block gives the commit id and quotes the corrected `licensing` strings and the new archive entry's id and class.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REPO-05

## RESULT REPO-05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
