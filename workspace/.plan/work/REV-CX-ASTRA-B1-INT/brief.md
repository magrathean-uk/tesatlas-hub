# Brief REV-CX-ASTRA-B1-INT - the one review of the changes made while merging the first batch of review fixes

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `3d3ae142` (branch `task/ASTRA-B1-INT-astra-b1`, not on main). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- What it is. An outside review of the Hub opened 23 pull requests. A Claude model read each one against the code and gave a verdict: land, land with a named change, or hold. Twenty were merged on this branch as true merges (`git log --merges 7a6e17b5..3d3ae142`); three are held and not on it. For eleven of the twenty the verdict named a change, and a Claude model (Opus) made those changes while merging. Nobody of another vendor has read these changes yet: that is your task. The pull requests themselves are not: each was written by a GPT model and read by a Claude model.
- The twelve commits to review (each alone, with `git show`):
  - `2f7f0b3b` window: pin a close only before its handback, not in begin_close (part 03, finding F01)
  - `fbf0dffa` window: clamp every handback end at the signed expiry (part 03, F06)
  - `4a761e98` docs: name the open refusal clock_offset in the NTP tolerance text (part 03)
  - `2d2b2af9` auth: trim the source access token before reading its client claim (part 02, F01)
  - `cf54cf62` auth test: the owner-code body is built at its exact length (part 02, F02)
  - `8b51ea01` lifecycle: require a battery rise to corroborate a gap charge (part 07, F05)
  - `4c4e39fa` storage: persist the lifetime lock's data root and use the device flush (part 15, F04)
  - `dc084b6f` storage: keep path admission but drop SQLITE_OPEN_NOFOLLOW (part 15, F02)
  - `718fbb2d` and `5d4756b1` operator tests: test data folders 0700; the owned data path in the import admission tests (part 17, F02)
  - `1e325ee9` cli test: expect the omitted location in the status shape test (part 17, F03)
  - `f37cace2` geocoder test: isolate the rate limiter in the slow-refusal test (part 21, F02)
  and the hand resolution of one merge conflict: the merge `6a4b1e27` in `src/runtime/lifecycle/charge_tests.rs` (`git show --remerge-diff 6a4b1e27`).
- The readers' verdicts, with the change each one asked for and why: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/part-02.md`, `part-03.md`, `part-07.md`, `part-15.md`, `part-17.md`, `part-21.md`; the summary `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/verdicts.md`; the merging writer's record `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/integration.md`.
- Reported executing results at 3d3ae142: `cargo check --locked --all-targets`; 562 lib tests of the touched areas passed, none failed; 4 tests of the binary; Clippy with -D warnings. The whole suite runs on this branch tonight.

## Task
Correctness only. This is the one review of these changes: list every defect class now. For each of the twelve commits and for the conflict resolution:
1. Does the commit do what the reader's verdict asked, and nothing else in behaviour?
2. Is the change itself right? If the reader's requested change was wrong, or reopens the defect the pull request fixed, say so: the reader is not the standard, the code is.
3. Does it weaken, skip or remove a test that the pull request added for its defect?
Then, across the twelve: is there a pair of these changes, or one of them together with a merged pull request it did not belong to, that is right alone and wrong together (the two window changes with the pull requests of part 03 in particular)?

Answer per commit with yes or no, and one overall verdict. Blocking means: a change reopens the defect its pull request fixed, introduces a defect, or changes behaviour beyond its verdict. Anything else is a note, five at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-INT/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 3d3ae142`, then one line per commit.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-ASTRA-B1-INT

## RESULT REV-CX-ASTRA-B1-INT
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-INT/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-INT/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-ASTRA-B1-INT -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
