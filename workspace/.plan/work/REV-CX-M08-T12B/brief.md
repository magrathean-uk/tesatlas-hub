# Brief REV-CX-M08-T12B - yes or no on the Hub rename, part B, at 208e9f0d

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `208e9f0d` (branch `task/M08-T12-hub-rename`). You judged the rename migrations at `b515df71` and left findings 4 and 5 open. This round covers only what came after: `git log --oneline b515df71..208e9f0d` (five commits). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your earlier re-check: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12A/findings.md`. Findings 4 and 5 are claimed fixed by `17b4e5d9`.
- The writer's result and its list of what was kept and why: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/result.md` and `part-b.md` beside it. Claims to be checked, not trusted.
- Rulings that are not up for review (DEC-169): crypto and stored-format domain strings keep their bytes; the service's signing identifier keeps its value; the Hub keeps emitting the older wire names (pairing link scheme, headers, discovery path, URN, sync name, media types) and accepts both spellings on input until the phone app switches; the Home Assistant domain is renamed.
- Commit `7c631cfa` is a scripted text swap over 849 files. Do not read it file by file; check it by sampling as task 3 says.
- Executing results at 208e9f0d: `cargo check --locked --tests` and Clippy with -D warnings pass; 81 focused rename-migration tests and 68 tests for findings 4 and 5 pass; the full gate passes 12 checks; `cargo test` stopped at `--test interop_fixture` in one full run and that target passes 8 of 8 alone (a full rerun is in progress and is not yours to settle).

## Task
1. Findings 4 and 5: fixed or not at 208e9f0d, with path:line evidence.
2. The hand fixes `b742dbc6` and `208e9f0d` and the legal-lock commit `372bd6be`: name every blocking defect. Look hardest at:
   - what the Hub emits on the wire: every name the phone app at the old spelling depends on must be byte-identical to main `172de47` (pairing link scheme, `x-` and `X-` headers, discovery path, URN, sync name, media types, the physical delta format id, the prepared payload id);
   - both spellings accepted on input wherever main accepted the old one;
   - old-name fallbacks for environment variables, folders, Keychain item names and the launchd label, so that an upgrading install keeps its data, login, pairing and backup password;
   - nothing that an existing data folder, backup bundle or database holds renamed in a way that makes old data unreadable (staging, sweep and claim prefixes, stored kinds, backup manifest kinds).
3. The swap `7c631cfa`, by sampling: list what kept the old spelling with `git grep -n -i teslatlas 208e9f0d -- src macos scripts`, and judge whether anything that must keep its bytes was changed instead (compare specific strings against `git show 172de47:<path>`). Limit this to stored formats, wire names, crypto domain strings, Keychain service and account names and the launchd label. Do not report prose, comments, docs or test names.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12B/findings.md`.

Blocking means: an upgrading owner could lose data, a login, pairing or a backup password; be left with a Hub that does not start; or a phone app at the old spelling could no longer pair or sync. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes-or-no for part B: list every blocking defect now; there is no further round.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 208e9f0d`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T12B

## RESULT REV-CX-M08-T12B
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12B/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12B/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T12B -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
