# Brief {{TASK_ID}} - hash-only review of the M01-T05 closure (DEC-024 item 5)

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
- Read-only everywhere except `{{WORK_DIR}}/`. No builds. Use cheap commands only (`shasum`, `diff -q`, `git diff --stat`, `rg -c`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: <full sha of the branch head>`.
- Findings give each of items 1 to 4 as met or not met, with counts and every mismatch.
