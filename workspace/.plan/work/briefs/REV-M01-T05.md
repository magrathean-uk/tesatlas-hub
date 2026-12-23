# Brief {{TASK_ID}} - review the M01-T05 admission commit before it merges into hub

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
