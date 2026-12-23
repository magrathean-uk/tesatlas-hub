# Brief REPO-04 - close the two open review findings on the satellite import

## Context
- Review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-REPO-01/result.md`, findings 2 and 5 (finding 7 is already fixed by `bfb1210`, on which this worktree's branch starts).
- Files: `provenance-manifest.json` (the four import entries near lines 712 to 740, and the existing `THIRD-PARTY` entries as the model), `.gitleaksignore` (existing entries as the model), `scripts/verify-provenance.py` (read, to learn the schema rules; do not change it).

## Task
1. Provenance (finding 2). The four import rules classify every imported file as `MAGRATHEAN-ORIGINAL`. Split them into disjoint rules so that third-party material is classified `THIRD-PARTY` with the schema's `origin`, `licensing` and `release_treatment` fields filled truthfully:
   - the canonical licence texts: `home-assistant/LICENSE`, `edge/LICENSE`, `sdk-swift/LICENSE`, `viewer/LICENSE`, and `edge/docs/legal/Apache-2.0-fleet-telemetry.txt`;
   - `edge/packaging/fleet-telemetry-bridge/0001-teslatlas-http-dispatcher.patch`, a patch against `teslamotors/fleet-telemetry` v0.9.4 (Apache-2.0); take origin and licence facts from `edge/NOTICE` and `edge/docs/legal/third-party-notices.md`, do not invent any.
   Then look through the four imported directories for other third-party material the same rules would misclassify (vendored code, bundled licence texts, upstream fixtures with their own notices) and classify what you find the same way; list it in the result. Everything else stays `MAGRATHEAN-ORIGINAL`.
2. gitleaks (finding 5). Run `gitleaks git --no-banner --redact --log-opts='--full-history 25f7ef8..HEAD' .`. For each finding, open the file at that commit and confirm the flagged value is a SHA-256 digest field in a receipt or manifest, not a credential. Add exactly those fingerprints to `.gitleaksignore`, with a comment line in the existing style saying they are SHA-256 digests in imported receipts. If any finding is not a digest, do not ignore it: stop and report its location and kind, never its value.

## Constraints
- You own `provenance-manifest.json` and `.gitleaksignore` only. Nothing inside the imported directories, no `LICENSE`, `NOTICE` or `LICENSES/` file, no script, no `.plan` path except `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-04`.
- No `git add -A`, no `--no-verify`, no rebase, no push. One commit with explicit pathspecs: `fix(provenance): classify imported third-party files; record import digest false positives`.
- Never print a secret value. Temp files under `$TMPDIR`.

## Done when
- `python3 scripts/verify-provenance.py`, `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` pass.
- `gitleaks git --no-banner --redact --log-opts='--full-history HEAD' .` reports no leaks. Also record the finding count of the gate's own line, `gitleaks git --no-banner --redact .`, here and at `25f7ef8` semantics if they differ (other local branches may add findings that are not this task's).
- `git status` is clean. The RESULT block lists the commit id, the files newly classified `THIRD-PARTY`, and the number of fingerprints added. Logs in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-04/logs/`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REPO-04

## RESULT REPO-04
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-04/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
