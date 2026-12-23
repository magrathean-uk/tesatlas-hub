# Brief REV2-AS-M09-SERVICE - yes or no on the service side of the take-over repair, and on the car discovery added beside it

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Two frozen commits on unmerged branches, both cut from `c9d7b32b`, which you reviewed. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
  - `19834a3a` (branch `task/M09-T16-takeover-repair-service`): the service side of the one repair. Review `git diff c9d7b32b..19834a3a` (three commits).
  - `18491da3` (branch `task/M09-T15-takeover-cars`): finding the cars after a take-over. Review `git diff c9d7b32b..18491da3 -- src` only. Its first commit is a copy of the earlier Mac app commit and its Swift changes belong to the app side's own yes or no: skip them.
- Your review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-TAKEOVER/findings.md`. The app sides of B2, B3 and B5, and S1 to S3, are being repaired by another writer and are not in this round.
- The lead's ruling on B1: not a code defect. The brief you were given stated the envelope order wrongly. The module's order (header, 12-byte IV, 16-byte tag, then the ciphertext) is the one the Cloak library documents publicly, and it authenticated both columns of one real row (`/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T01/evidence.md`). The repair adds the independently made vector you asked for.
- The settled interface between the service and the app: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T16/interface.md` (`refreshProgress` in the status, the `already_taken_over` answer, the awaiting-sign-in admission). The writers' results: `.plan/work/M09-T16/result.md` and `evidence.md`, `.plan/work/M09-T15/result.md` and `evidence.md`, under `/Users/owner/dev/source/teslatlas-service/`. Claims to be checked, not trusted.
- Executing results as reported at 19834a3a: `cargo check --locked --tests`; library filters source_takeover 9, source_token 24, credential_sign_in 33, legacy_auth 126, launch_agent 58; `--test cli_admission` 13; Clippy with -D warnings; layout, name-policy and provenance gates. One known failure that predates this work (a data-backup fixture repaired on another branch). At 18491da3: credential_sign_in 36, cli_admission 12, Clippy clean.
- The own-code rule holds: do not open TeslaMate's source code or any copy.

## Task
1. B1: the vector is made by another implementation (the committed script), its key and tokens are synthetic, the test decrypts it with the production parser, and the `.gitleaksignore` entry covers exactly that fixture line and nothing real.
2. B3 (service side), B4, B5 (service side) and B2 (service side): fixed or not, with path:line at 19834a3a. Look hardest at:
   - B2, the new awaiting-sign-in admission: any state in which it lets the Hub serve when it should refuse (a blocked or unreadable credential store, an unresolved refresh, a development or test bypass in a production build), and anything it could send to Tesla before the owner has signed in;
   - B4, the proven-replacement rule: whether anything other than a genuinely different pair written after the stop can satisfy it (a refresh successor of the stopped pair, a restored backup, a supplied write, a clock change);
   - B3, the same-login comparison: that no fingerprint is printed, logged or returned, and that the answer tells the caller nothing about a stored login beyond what the source row it already holds implies;
   - B5: that each value follows from stored facts only, and that the precedence in the interface is what the code does.
3. M09-T15 at 18491da3: the discovery at collector start runs only inside an open window and through the same gate as sign-in; only for a taken-over login with no car configured; once per window; fails closed and retries at a later window; cannot run for the Hub's own login or for Fleet; sends no vehicle command; leaves a Hub that has its cars exactly as it is.
4. Name a new defect only where the repair or the discovery itself introduces one.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-SERVICE/findings.md`.

Blocking means: a key or token can leak, be lost or be used outside its rules; the user's Tesla login can be broken without being told; the Hub is left without a working login; data is lost; or anything reaches Tesla outside a collection window or before sign-in. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for the service side. It is not a fresh review of the take-over path.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 19834a3a 18491da3`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-AS-M09-SERVICE

## RESULT REV2-AS-M09-SERVICE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-SERVICE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-SERVICE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-AS-M09-SERVICE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
