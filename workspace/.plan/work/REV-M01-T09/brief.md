# Brief REV-M01-T09 - second and last review of M01-T09 (round 2: globs, rollout cwd, unparsed argument shapes)

## Context
- Placement: read-only. These lab files are not in git:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh` (sha256 9eca0d5774c89478ac04e13883f7f76b35ba3268a94d966d5661611f0cb75642);
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-dispositions.json` (sha256 9e4e8aefebd9589af8c947055fb76144db6d8369acbf94a6503d7d1600f7dd03).

  The earlier copies are in `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-logs/M01-T09/`.
- Criteria: the block "### M01-T09" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`. Rulings DEC-016 and DEC-019 are in `.plan/DECISIONS.md` there. Author's report: `.plan/work/M01-T09/result.md`, `notes.md` and `evidence.md`.

## Task
1. Diff the runner against the M01-T08 round-3 runner. The only intended change is the rollout and transcript family's new path fragments, plus the tests for them. Nothing else may be looser.
2. Try to get a Codex rollout read of one of the three modules, or of the workspace path, past the runner: other spellings, relative paths, cwd and workdir fields, and tool-call arguments. Report every miss as a synthetic case.
3. Spot-check 10 of the 30 new M entries against their records.
4. Run `bash -n` and `part-check.sh selftest`. If the sandbox blocks `$TMPDIR`, report it under risks.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T09/`. No builds. Quote no fenced content.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: part-check.sh 9eca0d5774c8`.

## Round 2
- Your round-1 findings: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T09/result-r1.md`. The round-2 brief is `.plan/work/briefs/M01-T09-r2.md`, and the report is `.plan/work/M01-T09/result-r2.md`. Mark F1, F2 and S16 fixed, partly fixed or not fixed, and rerun S13 to S16. This is the last round; the manager rules on whatever remains.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M01-T09

## RESULT REV-M01-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
