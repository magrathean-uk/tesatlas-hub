# Brief M09-T20 - make the take-over line pass the whole suite before it lands on main

## Context
- Repository: the Hub. Your worktree is the working directory, on a new branch cut from `int/M09-takeover` at 937cc004. That branch is the take-over line ready to land: the take-over service work with its repairs (M09-T01 to T04, M09-T16), the Mac app's take-over screens (M09-T05 with the M09-T17 repair), the docs (M09-T06) and Hub `main` (1ac8196a, the rename), merged cleanly as text. No Fleet commit is in it.
- Each part was verified with focused tests on its own branch. The first run of everything together, by the lead on 17 November (log `/Volumes/4TB/dev/jobs/teslatlas-service/int-m09-takeover-out/full.log`, AppKit result bundle `appkit.xcresult` beside it): `cargo check --locked --all-targets` and Clippy with -D warnings pass; the layout, provenance, own-code and strict name-policy gates pass; `cargo test --locked --no-fail-fast` gives 3,962 passed and 2 failed; the AppKit classes SourceTakeoverFlowTests, HubRenameMigrationTests, OnboardingWindowControllerTests and HubDataRemovalTests give 262 passed and 1 failed.

## The three failures
1. Library test `import::source_db::reader::tests::source_credential_disabled_import_never_names_source_credential_relations` (`src/import/source_db/reader/tests.rs:1630`): "src/import/source_db/token_row.rs names private.tokens". This is the guard that the history import never names the source's credential relations. The take-over's token reader lives in the import's folder and names that table on purpose (the owner's decision: at a migration the Hub takes over the source login, through a separate read-only reader).
2. Integration test `source_binary_standalone_mode_serves_seeded_schema_21_snapshot` (`tests/tls_import_e2e.rs:429`): the smoke binary exits with "control channel path is too long for a Unix socket". The lead's worktree had a long directory name (`.../worktrees/hub/int-M09-takeover`); yours is shorter. Find out whether the path length is the whole cause.
3. AppKit test `OnboardingWindowControllerTests/testDeleteFinalMessageNamesKeptItemsOlderInstallerAndFinalEnable`: `XCTAssertTrue failed`. The rename's repair on main changed what Delete Hub and Data removes and restored the earlier installer's folder path; this class was not run in full on main after that.

## Task
1. The guard. Keep it meaning what it says for the import: no file of the import pipeline names a source credential relation, and no import code path reaches the token reader. Let the take-over's reader be the one named exception, by exact path, and add what makes the exception safe to rely on: a check that nothing in the import pipeline refers to the token reader's module, and that the token statements are not among the statements the import prepares or runs. If moving the reader out of the import's folder is the smaller and cleaner change, do that instead and say why. Do not weaken the guard to a pattern that a new file could slip through.
2. The socket path. If the failure is only the length of the checkout path, say so with the measured lengths and make the test independent of where the checkout lives if the tree's rules for temporary files allow it; if the take-over or the rename made the path longer than on main, fix that.
3. The delete message. Establish whether main at 1ac8196a fails this test as well (read both sides; run it once on your branch). Then make the message and the test agree with what Delete Hub and Data really does after the rename's repair, including the earlier installer's folder. Say which side was wrong.
4. Then run everything once: `cargo test --locked --no-fail-fast` in full, and `scripts/test-macos-appkit-focused.sh SourceTakeoverFlowTests HubRenameMigrationTests OnboardingWindowControllerTests HubDataRemovalTests HubControllerTests OnboardingHubControllerTests` with counts from the result bundle. Anything else that fails is yours to fix when the take-over line or its meeting with main caused it; a failure that main has by itself is reported with its evidence.

## Verify
- The two runs of item 4 pass at your final commit; Clippy with `-D warnings`; `python3 scripts/verify-repository-layout.py`, `verify-provenance.py`, `verify-own-code.py` and `verify-name-policy.py --strict`.

## Constraints
- Heavy commands go through hostload with `--wait 14400`: wait for the slot, a busy slot is normal. Export RUSTUP_TOOLCHAIN=1.98.1 and print `cargo --version`. Keep full logs in a job folder and read them with `grep` and `head`; never print a whole log.
- No Keychain call of any kind on this Mac (never run `security`). No Tesla traffic. Install nothing; no launchctl for the Hub's labels; the Hub installed here is collecting for the owner.
- Commit after every step that compiles, with conventional messages. True merges only, never a squash or a rebase. Never push or switch branches.
- A small edit in a neighbouring file that an item needs is yours to make without asking; list each one. No time estimates. UK English, no em dashes. Do not open TeslaMate's source code.

## Done when
- Items 1 to 3 are closed with path:line, item 4's two runs pass with their counts, and the RESULT names the head.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T20

## RESULT M09-T20
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T20/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T20/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T20 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
