# Brief M02-INT - integrate batch 2 (M02-T02, M02-T04, M02-T09), align the tests the new rules change, and run the one full suite

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-076, DEC-080 and DEC-081 only. Rule 1 (DEC-070): no TeslaMate source is read, copied or adapted.
- Your worktree starts at the stack head (hub `main`, 48238ca). Three finished branches to bring together:
  - `task/M02-T02-own-login-default` at b2ce725: source credentials off, Fleet rows refused at load, pre-upgrade pairs refused unread. Notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T02/notes.md` (Round 3 lists the older tests that now fail by design) and `result.md`.
  - `task/M02-T04-refresh-fence` at 104808e: one refresh fence. It was written on top of M02-T02 at c5729de, before round 3. Notes: `.plan/work/M02-T04/notes.md` and `result.md` (four tests it expects to fail).
  - `task/M02-T09-window-egress-gate` at 45dee81: every Tesla send asks the window gate. Notes: `.plan/work/M02-T09/notes.md`.
- Design and rulings for all three: `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/design.md` and `rulings.md`.

## Task
1. Merge the three branches into your branch with merge commits (never a rebase): M02-T02, then M02-T04, then M02-T09. Resolve conflicts keeping both intents; M02-T02 round 3 and M02-T04 both edited `src/auth/credential_sign_in/manager_fixture.rs`, `src/auth/credential_vault/fixtures.rs` and `src/auth/credential_sign_in.rs`. Where they disagree, the round-3 rule wins (no supplied or Fleet pair is admitted; fixture seeding is absent from release builds) and the fence rule holds (a refresh starts only under the lease and process lock, one origin at a time).
2. `cargo check --locked --tests` until it compiles, including the unused pre-upgrade reader items M02-T02 reports in `src/storage/db/credential_migration/readers.rs` (remove what nothing uses).
3. Align the tests that the new rules change. A test that asserted pre-upgrade conversion, a usable supplied or Fleet pair, two origins refreshing at once, or a refresh without a lease now asserts the refusal the product gives; a test whose whole subject is gone is deleted. Change test code only. If a test fails for another reason and shows a product fault, do not patch the product: list it with file, line and the failing assertion.
4. The one full run for this batch (DEC-081): `umask 022`, then `cargo test --locked --lib -- --test-threads=3` once on your final tree. If it fails, fix test-side causes and re-run only the failing tests by name; do not run the full suite a second time unless more than ten tests failed. Then `cargo test --locked --bin teslatlas-hub -- --test-threads=3` once, and list what fails there without fixing files that belong to M02-T10 (`src/application/main/credential_sign_in_entry_tests.rs`, `credential_sign_in_fault_tests.rs`, `cli.rs`, `dispatch.rs` beyond what the merges changed).
5. Classify every new tracked file in `provenance-manifest.json`; `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` must pass. No clippy.

## Constraints
- Product code changes are limited to what the merges need to compile and the removal of unused items in step 2. Everything else is test code, `provenance-manifest.json` and the name-policy list files.
- Builds use your own `target/` (the wrapper no longer shares one); use `HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, toolchain 1.98.1, nice 12 through `scripts/dev/run-worktree.sh` with `retry-lock.sh` and `with-heavy-build-lock.sh` in front; on exit 75 wait and retry. Put long runs under `run-job` and leave no job running when you finish.
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit in small steps with explicit pathspecs. Never print secrets. UK English.
- Two failed approaches on one failure: stop on it, record both, carry on with the rest.

## Done when
- The branch holds the three merges and the alignment commits, `git status` is clean, and the full library suite result (passed, failed, ignored) on the final commit is recorded with its log in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT/logs/`.
- The RESULT gives the final commit id, the suite counts, every test changed or deleted with a one-line reason, every product fault found, and the bin-target failures left for M02-T10.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-INT

## RESULT M02-INT
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
