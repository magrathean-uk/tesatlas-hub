# Brief REV-M01-T05c - hash-only review of the M01-T05 closure (DEC-024 item 5)

## Context
- Placement: read-only, detached at the head of `task/M01-T05-admit-ekms` (4f98f22) in the hub repository. Base: `main` (fdf932b).
- Rulings: DEC-023, DEC-024 and DEC-025 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Author's report: `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T05/result-r7.md`, with notes in `hub/.plan/work/M01-T05/round7-notes.md`. Analysis: `.plan/work/ARCH-M01-T05/analysis.md`.
- Manifests: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/integration/closure-M01.sha256` (47) and `admitted-M01.sha256` (66, two Cargo hashes replaced under DEC-024). Sources: `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2demo` and m2base.

## Task
1. Every closure file in the branch is byte-identical to m2demo, and to m2base where the analysis says so. The two deletions equal the demolition manifest's deleted files. Report counts and every mismatch.
2. Cargo rebase: compared with main, the branch's Cargo pair changes only E's aes-gcm zeroize feature and the 4 lock edges the author names. zip stays at 9.4.2, and no other dependency moves.
3. `provenance-manifest.json`: the new fixture's classification matches its siblings.
4. `scripts/name-policy/allow.json`: the 5 removed entries are exactly those whose names no longer occur.
5. Read no code beyond what these checks need, and quote none.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M01-T05c/`. No builds. Use cheap commands only (`shasum`, `diff -q`, `git diff --stat`, `rg -c`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: <full sha of the branch head>`.
- Findings give each of items 1 to 4 as met or not met, with counts and every mismatch.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M01-T05c

## RESULT REV-M01-T05c
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M01-T05c/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
