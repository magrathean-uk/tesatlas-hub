# Brief ASTRA-B2-INT - one branch that lands batch 2 (cloud half) of the Astra review

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (how heavy commands run on this Mac; lane label ASTRA-B2-INT).

## Context
- Nine GPT-6 Astra chats reviewed the Hub at `0746980d` and opened 33 pull requests, each a failing test and then a fix. A Claude reader judged every one. All verdicts in one table: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/verdicts.md`. The readers' full notes, with the exact change each `land-with-change` needs and the collisions they saw: `part-04.md`, `part-05.md`, `part-06.md`, `part-09.md`, `part-10.md`, `part-11.md`, `part-12.md`, `part-13.md`, `part-14.md` in the same folder. The pull requests' heads are in the Hub repository as `pr/<number>` (fetch `pr/<number>` from `origin pull/<number>/head` if one is missing).
- Each pull request is being proved on the Mac by the lead's job while you work: `/Volumes/4TB/dev/jobs/teslatlas-service/astra-b2-proofs/summary.tsv` gains one line per pull request (`PROOF: yes` or `PROOF: no (why)`); logs under `pr-<number>/job/log.txt` beside it.
- Your branch starts at `task/M09-T12-fleet-app` (7cdf8930): the Fleet line, which goes to main tonight after its whole Rust suite, so the review's fixes are merged against it once. Fleet's own files win where a reader's change and the Fleet line disagree only in form; where they disagree in meaning, stop and report.

## Lead's rulings on the held ones
- #90: declined. Instead, as one commit of yours, correct `docs/guides/configuration.md` (about lines 285-286, see part-04.md) so it says what the base does: an offline update keeps being read on purpose. Message `docs(collector): ... (Astra P04, ruling on #90)`.
- #92: held, not merged (it breaks `m1_t3_floor_fixture_rows_survive_to_head`; #101's fix may remove its need).
- Every `decline` and `not reachable` stays out.

## Task
1. For every pull request with the verdict `land` or `land-with-change`, in this order: claimed critical first, then high, medium, low; inside a level by number. Merge it with `git merge --no-ff --no-edit pr/<number>`: a true merge, never a squash, a rebase or a cherry-pick. Try each with `--no-commit` first; resolve conflicts by keeping both intents and note each one. Known collisions: #96 before #107, both rewrite `drive_requests` in `src/collection/collector/tick.rs` (hand-merge #107 onto #96); #62 lands together with its named `drop(transaction)` change; #87 and #94 and #62 touch the physical admission and pack code; the readers name more.
2. Straight after a `land-with-change` merge, make exactly the change its reader named, as its own commit: `fix(<area>): <what> (Astra P<part>-F<nn>, changed at intake)`, with the test the reader asked for where one was asked. If a named change turns out to be wrong, or larger than its reader described, abort that merge before committing and record why.
3. A pull request whose proof line says `PROOF: no` is not merged unless the reason is one its reader already predicted and your change removes it: say so. If its proof has not run when you reach it, merge it and check the proof line before you finish; back it out with a revert of the merge if the proof then says no, and record it.
4. When all are in, merge `task/M09-T12-fleet-app` again if it has moved, then main if it has moved.
5. Verify in as few lane entries as possible: `cargo check --locked --all-targets`; every test filter of the readers' PROOFS blocks for the pull requests you merged, and the tests your own changes added; `cargo test --locked --test cli_admission`; Clippy with `-D warnings`; the four gates. Never run `cargo fmt`; keep each file's existing style. The whole suite is the lead's, at night. App tests: only if a merged pull request changes a file under `macos/`, then those classes, owner at the Mac (exit 75 means NOT RUN: owner away; do not retry in a loop).
6. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/integration.md`: one row per pull request (merged at which commit, change made at which commit, conflicts, tests run with counts), then the ones not landed with the reason, then everything a reader said must be checked on a Mac or against live PostgreSQL that you could not check.

## Limits
- No code change beyond the merges, the named changes, the #90 docs correction and conflict resolution. No write to GitHub of any kind. No Keychain call (never run `security`); no Tesla traffic; the Hub installed on this Mac is not touched; TeslaMate's source is not opened; no connection to the owner's source database.
- Commit as you go; a stopped run must leave a branch another writer can continue from, and `integration.md` current.

## Done when
- Every `land` and `land-with-change` pull request is merged with its change, or listed as not landed with a reason; the verify list passes at your final commit; `integration.md` is complete; the RESULT names the commit and the counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ASTRA-B2-INT

## RESULT ASTRA-B2-INT
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ASTRA-B2-INT/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ASTRA-B2-INT/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label ASTRA-B2-INT -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
