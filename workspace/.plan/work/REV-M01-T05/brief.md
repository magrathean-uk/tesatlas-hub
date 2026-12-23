# Brief REV-M01-T05 - second and last review of M01-T05 (rounds 5 and 6 by a Claude writer)

## Context
- Placement: read-only, detached at the head of `task/M01-T05-admit-ekms` in the hub repository (public). Base: `main`.
- Criteria: the block "### M01-T05" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`. Rulings: DEC-014, DEC-016, DEC-019 and DEC-022 in that workspace's `.plan/DECISIONS.md`. Author's report: `.plan/work/M01-T05/result.md`, with earlier rounds in `result-r0.md` to `result-r3.md`.
- Admission manifest: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/integration/admitted-M01.sha256` (sha256 51a56eb6a31e). Source mirror: `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2demo`.
- The writer was Codex, so you are the other family.

## Task
1. Run `git diff --stat main...HEAD`, then the diff. Every changed path must be one of: an admitted path; `provenance-manifest.json`; `.gitleaks.toml` (new); or `.gitleaksignore`. List anything else.
2. Run `shasum -a 256 -c` with the manifest from the worktree root. All 66 must match.
3. `provenance-manifest.json`: each new tracked file is classified the way its neighbours are. List any odd entry.
4. Secrets allowlist:
   - `.gitleaks.toml` extends the default rules and allowlists exactly `tests/fixtures/credential-pre-upgrade-vectors.json` by an anchored path, citing the synthetic-only provenance (`/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2m/fixtures-provenance.json`);
   - `.gitleaksignore` adds exactly two fingerprints, for `src/application/main/tests.rs` lines 1993 and 1999;
   - look at those two lines without printing their values, and say whether they are test literals.
5. Do not run cargo; the merge's verify runs `cargo check --locked` outside any sandbox.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: <full sha of the branch head>`.
- Findings: the path check, the hash check, the provenance check and the allowlist check, each met or not met with evidence. Every required change as path:line, the problem and the fix.

## Round 2
- Rounds 5 and 6 were written by a Claude writer, so you review as Codex, the other family. Your round-1 predecessor (an Opus review) is at `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T05/result-r1.md`. The rulings are DEC-023 (name policy), DEC-019 and DEC-022.
- Check: the three sqlite fixtures are tracked and match the manifest (66 of 66); the name-policy changes are exactly those DEC-023 names; `python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py && python3 scripts/verify-name-policy.py --strict` pass; gitleaks over `main..HEAD` reports no leaks; the two stale `.gitleaksignore` lines are gone.
- This is the last round; the manager rules on whatever remains.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M01-T05

## RESULT REV-M01-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M01-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
