# M09-T19a (the Fleet line takes main again) - merge main 0746980d into the Fleet line

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T19a; all eleven rules). Your worktree: `/Volumes/4TB/dev/worktrees/hub/M09-T19a`, branch task/M09-T19a-fleet-repair-service, head 7c5688bc (the Fleet service and library repairs, main as of 7a6e17b5, the Fleet tests and the `setup-fleet figures` verb). No other writer is in this worktree. The Mac app's Fleet screens (task/M09-T12-fleet-app, 1ff043b4) are cut from this line and will merge your result. The earlier merge of main is recorded in `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/merge-main.md`; the same rules hold.

The task. `git merge --no-ff --no-edit 0746980d` (main as of 18 November, 05:07 GMT; a true merge, never a rebase). Git reports conflicts in four files: `src/application/main/dispatch.rs`, `src/auth/credential_sign_in/exchange.rs`, `src/platform/macos_launch_agent/tests.rs` and `src/runtime/diagnostics.rs`. Resolve them so that both sides hold:
- Main brings, since this line last took it: a hand-back with nothing new costs nothing (M08-T19); the app's Start asks `preflight`, which answers on bounded reads (M08-T25), and that check now lives in `src/platform/start_preflight.rs`, compiled on every Unix platform (M08-T25-LINUX); the first batch of an outside review, 20 pull requests: among them the token request bodies are owned and wiped on release (`exchange.rs`, `src/auth/legacy_auth/wire.rs`), the catalogue paths are admitted before every connection open (`src/storage/db/store_opening.rs`), the listeners have a resource policy (`src/api/server/connection_policy.rs`), `status` no longer prints the current place (`diagnostics.rs`), and the source login's client claim is checked before a take-over; the dependency update (rusqlite 0.41.0 with SQLite 3.54.0: `column_names()` returns an iterator now).
- This line keeps all of its Fleet repairs (`/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md` is its contract, sections 10 to 12 included).
- `exchange.rs`: every token request body this line builds, the Fleet exchange and refresh included, is owned and wiped as main's are; main's tests for it (`the_prepared_token_request_wipes_its_body_on_drop` and its neighbours) pass, and no Fleet request path builds a body the old way. Say in your report which Fleet paths you changed for this.
- `dispatch.rs`: both sides' verbs. No code that every platform compiles may name a macOS-only module: the Hub must compile for Linux with the Fleet verbs in it.
- `diagnostics.rs`: `status` and every diagnostic stay free of place names, addresses and coordinates, the Fleet lines included.
- The test file: every test of both sides is kept. A test that can no longer be expressed is named in your report with the reason, never dropped silently.
- Any store that Fleet code opens goes through the admitted openers; no Fleet path opens the catalogue around them.

Verify in one lane entry: `cargo check --locked --all-targets`; `cargo test --locked --lib` for `fleet`, `macos_launch_agent`, `preflight`, `production_start_admission`, `runtime_and_setup`, `write_guard`, `credential_sign_in`, `legacy_auth`, `diagnostics`, `doctor`, `catalogue_path_admission` and `http_connection_policy_`; the binary's tests (`--bin tesatlas-hub`); Clippy with `-D warnings`; the Linux compile check `/bin/bash /Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/linux-check.sh <your worktree> <a job folder on the 4TB>` (result line `LINUX RESULT 0`); all four gates. Run the tests with umask 022. No app tests: they are on hold on this Mac and the lane refuses them; do not start them another way.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/merge-main-2.md`: for each conflicted file, what each side had and what you kept, and every place outside the four files where you changed something so that both sides hold. Done when: the merge is committed, the checks pass, and the RESULT names the merge commit and any later commit.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T19a

## RESULT M09-T19a
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T19a/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T19a/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T19a -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
