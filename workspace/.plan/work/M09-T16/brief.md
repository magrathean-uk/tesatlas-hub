# Brief M09-T16 - small follow-up after the reviewer's yes-or-no on the service repair

## Context
- Repository: the Hub. Your worktree is the working directory, on branch `task/M09-T16-takeover-repair-service` at 19834a3a (the service repair). Continue on it.
- The reviewer's answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-SERVICE/findings.md`. B1, B3 and B5 are closed; B2 and B4 are fixed for the cases they were raised for, with notes N1 and N2. Its two blocking points (R1, R2) are about another branch (M09-T15, finding the cars after a take-over), which the lead has dropped (DEC-183): the guided migration always imports the history first, and the import sets up the car, so a taken-over login without a car arises only when the verb is run by hand on a Hub with no history. That state is now refused instead of repaired. There is no further review round; the lead checks this follow-up by its diff.
- Export RUSTUP_TOOLCHAIN=1.98.1 in every job script and print `cargo --version`. Heavy commands go through hostload with `--wait 14400`; wait for the slot.

## Task
1. `take-over-source-token` refuses when the Hub has no car set up. Check it before anything is read from the source and before the key is used, with the same test of "a car is set up" that the awaiting-sign-in admission uses. Exit 1 with a new fixed code (for example `history_import_required`) and a plain message: the take-over belongs to a migration, so the history is imported first. Nothing is read, nothing is written. Tests: the refusal on an empty Hub, and the unchanged success once a car is set up.
2. Note N1: the awaiting-sign-in admission (and the `preflight` answer that reports it) must not call a Hub ready when its key store exists but cannot be used. An absent key store stays admitted, because the sign-in creates it; an existing one that is unreadable or malformed is refused at admission with the refusal the vault would give later. Add the test the reviewer says is missing.
3. Note N2, wording only: in `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T16/interface.md` and in the code comments, say what the replacement rule proves (the stored pair does not descend from the stopped one by refresh, and no refresh is unresolved), not that it was written later. No code change for N2.
4. Add the new refusal of item 1 to `interface.md` (section 2), so the app writer can map it.

## Verify
- `cargo check --locked --tests`; `cargo test --locked --lib` filtered to source_takeover and launch_agent; `cargo test --locked --test cli_admission`; `cargo test --locked --bin tesatlas-hub source_takeover`; Clippy with `-D warnings`; `python3 scripts/verify-repository-layout.py`; `python3 scripts/verify-name-policy.py --strict`.

## Constraints
- Nothing else changes. Files: `src/application/main/source_takeover.rs`, `src/platform/macos_launch_agent.rs`, their tests, `tests/cli_admission.rs`, and `interface.md`. A neighbouring one-line edit that an item needs is allowed; list it.
- No Keychain call of any kind on this Mac. No Tesla traffic. Install nothing; no launchctl for the Hub's labels.
- Commit with conventional messages. Never push, merge or switch branches. No time estimates.

## Done when
- Items 1 to 4 are done, the verify list passes, and the RESULT names the new head.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T16

## RESULT M09-T16
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T16/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T16/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T16 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
