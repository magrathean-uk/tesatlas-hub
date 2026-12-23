# Brief REV-REPO-04 - second and last review round of the satellite import (frozen at d5ca2ef)

## Context
- Round 1: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-REPO-01/result.md` (findings 2, 5 and 7 were blocking). Finding 7 was fixed by `bfb1210` and approved separately.
- Under review now: hub branch `task/REPO-04-import-review-fixes` at `d5ca2ef`, checked out at `/Volumes/4TB/dev/worktrees/hub/REPO-04`. Review the range `bfb1210..d5ca2ef` (two files: `provenance-manifest.json`, `.gitleaksignore`), and confirm the whole stack `25f7ef8..d5ca2ef` is fit to become hub `main`.
- The writer's result and logs: `/Users/owner/dev/source/teslatlas-service/.plan/work/REPO-04/`.

## Task
Correctness only; change nothing; give evidence.
1. Finding 2 closed: the six files named in the writer's result are classified `THIRD-PARTY` with truthful `origin`, `licensing` and `release_treatment` (check against `edge/NOTICE` and `edge/docs/legal/third-party-notices.md`); the rules are disjoint, every imported file still matches exactly one rule, and no file that is the project's own work was moved to `THIRD-PARTY`. Say whether any other third-party material in the four imported directories is still classified as original.
2. Finding 5 closed: the nine added `.gitleaksignore` lines are one comment plus exactly the eight fingerprints of round 1, each an exact commit, file, rule and line (no path-wide or rule-wide ignore), and each flagged value is a SHA-256 digest field. `gitleaks git --no-banner --redact --log-opts='--full-history d5ca2ef' .` reports no leaks.
3. The four verifiers pass at `d5ca2ef` (`verify-repository-layout.py`, `verify-provenance.py`, `verify-name-policy.py --strict`, `verify-own-code.py`), and `d5ca2ef:<dir>` for `edge`, `sdk-swift` and `viewer` still equals each source's `main^{tree}`; `home-assistant` differs from its source only by the three files of `bfb1210`.
4. Whether the 31 findings of the gate's own line (`gitleaks git --no-banner --redact .`) all come from refs outside the ancestry of `d5ca2ef`, and from which refs (names and counts only, never values).

## Constraints
- Read-only. No edits, commits, pushes or installs. Never print a secret value or a process environment. At most 40 lines in the final message.

## Done when
The final message is the RESULT block. `summary:` starts with `verdict: approve` or `verdict: changes-required` and `reviewed: d5ca2ef`. Blocking findings are marked BLOCKING with evidence and the exact change required; others NOTE.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-REPO-04

## RESULT REV-REPO-04
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-REPO-04/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
