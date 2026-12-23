# Brief TOOL-BUILD-02 - make the hub build cache safe: no artefact of one worktree may be reused by another

## Context
- TOOL-BUILD-01 (workspace commit 3b50bfa) made every hub worktree share one cargo target, `$CLEAN_DEVELOPMENT_BUILD_ROOT/cargo-target-hub`. Its files: `scripts/dev/run-worktree.sh`, `scripts/dev/test-run-worktree.sh`, `docs/development/ENVIRONMENT.md`. Its notes: `.plan/work/TOOL-BUILD-01/` (evidence.md, result.md).
- Fault found the same day (M02-T04, `.plan/work/M02-T04/result.md`, verification line): a `cargo check` in one worktree passed falsely because the shared target held newer artefacts of the workspace crate built from another worktree. Cargo names a workspace member's artefacts without the worktree's absolute path, and judges freshness by file times, so when worktree B builds after worktree A's last edit, A's next run reuses B's build of `teslatlas-hub`. A test run could then report on another branch's code. This must be impossible.
- The slot change of TOOL-BUILD-01 (`with-heavy-build-lock.sh`: `hub` no longer borrows `app`) is right and stays.

## Task
1. Correctness first. Each hub worktree builds its own workspace crates (`teslatlas-hub`, `teslatlas-compute` and any other workspace member) in its own target directory again, so no worktree can ever see another's artefacts of those crates. The default when the caller sets no `CARGO_TARGET_DIR` is the worktree's own `target/`, as before TOOL-BUILD-01.
2. Keep the saving for third-party dependencies, if it can be done without weakening point 1. Preferred design: one shared, read-mostly template that holds only registry and git dependency artefacts (no fingerprint, dep-info or output of any workspace member); a worktree whose `target/` does not exist yet is seeded from it once (APFS clone copy where the volume supports it, an ordinary copy otherwise), and the template is refreshed only by an explicit command. If you cannot make that provably safe within this task, do point 1 alone and say so; a slower correct build is acceptable, a fast wrong one is not.
3. The existing shared directory `cargo-target-hub` is no longer used by default. Do not delete it; say in the RESULT that it can be removed.
4. A test that reproduces the fault and fails on 3b50bfa: two throwaway copies of a tiny cargo workspace (a few lines each, created by the test under `$TMPDIR`, different source text, same package name) built one after the other through the wrapper's target selection, then the first re-run with no edit; the first must still run its own code. No hub build is needed for this test.
5. `docs/development/ENVIRONMENT.md` describes what is shared and what is not, and how to refresh or clear the template.

## Constraints
- You own `scripts/dev/run-worktree.sh`, `scripts/dev/test-run-worktree.sh`, a new helper script under `scripts/dev/` if the seeding needs one, `docs/development/ENVIRONMENT.md` and `.clean-development.json`. Nothing else; no `.plan/` path except `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-BUILD-02`; nothing in `hub/`, `app/` or any hub worktree.
- Load the `clean-development` skill before choosing any path; template and seeds live on the 4TB under the routed builds area, never on the internal drive; internal storage mode keeps plain per-worktree targets with no seeding.
- Delete nothing that this task did not create. Shell stays BSD-compatible. Install nothing. No hub cargo build in this task except, at most, one `cargo check` to fill the template, run under `HEAVY_BUILD_SLOT=hub` with `scripts/dev/retry-lock.sh` in front.
- No `git add -A`, no `--no-verify`, no push. Commit with explicit pathspecs and a conventional message. UK English, hyphens not em-dashes.

## Done when
- `bash -n` passes for the scripts; `scripts/dev/test-run-worktree.sh` and `scripts/dev/test-with-heavy-build-lock.sh` pass; the new stale-artefact test passes and is shown to fail against 3b50bfa's `run-worktree.sh`.
- The RESULT states plainly which design landed (per-worktree only, or per-worktree with a dependency template), the commit id, and each file changed.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT TOOL-BUILD-02

## RESULT TOOL-BUILD-02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-BUILD-02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
