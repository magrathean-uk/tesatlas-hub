# Brief M09-T19b - second run: finish the library repair (answer to your question, and the commit hook)

## Context
- Your first run wrote the repair and its tests in `/Volumes/4TB/dev/worktrees/hub/M09-T19b` (branch `task/M09-T19b-fleet-repair-library`) and stopped on a boundary question. Nothing is committed: your changes to `src/api/fleet_api/partner.rs` and `src/auth/fleet_keys.rs` are staged in that worktree. Continue there. The first brief still holds: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19b-fleet-repair-library.md`. Your notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19b/interface.md`, `notes.md`, `evidence.md`, `progress.md`.

## The lead's answers
1. Yes. In `src/auth/fleet_credentials.rs` you may change exactly two kinds of line: the arms of the exhaustive matches that map your new refusal variants (`FleetKeyError::BackupExclusion`, `PartnerError::Response1xx` to `Response5xx`) to their fixed codes and messages, and the assertions in `fleet_partner_service_tests` that still expect the guessed "already registered" success and the provider-text causes your repair removes. Nothing else in that file: another writer is repairing the rest of it on a sibling branch, and the two branches are merged afterwards, so keep your edits there as few and as local as you can and list each one with its line in the RESULT.
2. The lead tried to save your work as a commit and the repository's commit hook refused it: the secrets scan flags `src/auth/fleet_keys.rs` near line 251, rule `private-key`, because the code that builds the PEM text has the begin and end markers of a private key close together. There is no key in the source; it is the scanner's pattern. Do not add an ignore entry and do not bypass the hook. Write the two markers so the pattern no longer matches (for example as constants assembled from parts, defined apart from each other), keep the bytes written to disk exactly the same, and pin those bytes in a test. Check with `gitleaks git --pre-commit --staged --redact --no-banner` before each commit.

## Task
- Make the tree compile, commit, then run the whole verify list of the first brief and repair what fails, committing after every state that builds.
- The heavy command, in this shape: `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M09-T19b -- /bin/bash -c 'export RUSTUP_TOOLCHAIN=1.98.1; cd /Volumes/4TB/dev/worktrees/hub/M09-T19b && /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh "$PWD" cargo check --locked --all-targets 2>&1 | grep -E "^(error|warning: unused)" -A6 | head -60'`, and the same shape for the tests and Clippy. Let it block until it has its slot: a busy slot is normal. If your runner cannot block that long, use `run-job <folder> -- ...` and `~/.agents/skills/plan/scripts/wait.sh --timeout 14400 <folder>`.

## Constraints
- As in the first brief, with answer 1 as the only widening. No Keychain call on this Mac; no Tesla traffic; no request to a real domain; no `tmutil` against real folders outside a test's own temporary directory. Never push, merge, rebase or squash.

## Done when
- Every item of the review is closed with path:line, the verify list passes at your final commit, `interface.md` matches the code, and the RESULT names that commit and lists your lines in `fleet_credentials.rs`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T19b

## RESULT M09-T19b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T19b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
