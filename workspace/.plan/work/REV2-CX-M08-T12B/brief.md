# Brief REV2-CX-M08-T12B - yes or no on the repaired Hub rename at 9447623d

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `9447623d` (branch `task/M08-T12-hub-rename`). This round covers the repair only: `git diff 208e9f0d..9447623d` (five commits, 19 files), and the sweep table named below. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. Main baseline: `172de47`.
- Your review of 208e9f0d: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12B/findings.md` (B1, B2, finding 5, notes N1 to N3).
- What the repair was told to do: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M08-T12-repair-b.md` (items 1 to 7). The lead's ruling on finding 5 is settled and not up for review (DEC-179 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`): the rename path keeps reading the earlier anchor through the system's `security` tool; before that tool starts, the Hub checks in process and without interaction that the keychain is unlocked; a tool that outlives its wait is abandoned and never killed or signalled, because killing a client that waited in a Keychain dialog crashed the security daemon on the owner's Mac (`/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/incident-2026-11-14.md`). A redesign of who owns the anchors is out of scope.
- The writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/repair-notes.md`. The sweep table: `literal-sweep.md` beside it. The worklists it was made from: `changed-literals.tsv` (at 208e9f0d, 1,247 rows) and `changed-literals-9447623d.tsv` (at the new head), both made by `changed-literals.py` beside them. Claims to be checked, not trusted.
- Executing results at 9447623d, as reported: `cargo check --locked --tests` clean; 90 focused library tests pass; Clippy with -D warnings passes; 74 AppKit tests pass; the rename tool's `--check` reports changed=0 unknown=0; name policy, layout and provenance pass. At 208e9f0d a full `cargo test --no-fail-fast` passed (3,920 tests). A full gate at 9447623d is being run by the lead.

## Task
1. B1 and B2: fixed or not, with path:line evidence at 9447623d.
2. Finding 5, against the ruling: is the unlock check in process and free of interaction, and does it run immediately before every `security` child on the rename path; is a late child abandoned with no kill and no signal on any path, including when a handle is dropped; does a skipped step return what the existing unavailable-anchor policy returns. Name a defect only where the code does not do what the ruling says, or where the repair itself can raise a dialog, block a load for longer than its bound, or lose an anchor.
3. N2: fixed or not.
4. The new removal code (Delete Hub and Data now also removes what an install under the earlier name left): can it delete anything it must not, for example a path outside the Hub's own roots, the current data when earlier and current names resolve to one place, or an export that the B2 guard protects.
5. Audit the sweep table:
   - every value classed `bytes` is at main's exact bytes at 9447623d;
   - for the lines classed `moved`, the carrying code named exists and carries that value;
   - read the lines classed `shown` and `build` under `src/` and `macos/` and name any that is in fact stored, hashed, signed, authenticated, compared with data an earlier build wrote, or sent to a peer that has not switched. Report misclassifications only, not agreement.
6. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12B/findings.md`.

Blocking means: an upgrading owner could lose data, a login, pairing or a backup password; be left with a Hub that does not start; a phone app at the old spelling could no longer pair or sync; or the product could raise a Keychain dialog and then kill the process that waits in it. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes-or-no after the repair. It is not a fresh review of the rename: judge the repair diff, the items above and the table.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 9447623d`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M08-T12B

## RESULT REV2-CX-M08-T12B
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12B/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12B/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M08-T12B -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
