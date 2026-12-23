# Brief REV-AS-M09-TAKEOVER - the one review of the TeslaMate login take-over path

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Two frozen commits on unmerged branches, both cut from `b742dbc6`. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
  - `c9d7b32b` (branch `task/M09-T04-takeover-verb`, tasks M09-T01 to M09-T04): review `git diff b742dbc6..c9d7b32b`. Production files: `src/import/source_db/token_row.rs` (new), `src/auth/source_token_envelope.rs` (new), `src/application/main/source_takeover.rs` (new), `src/application/main/dispatch.rs`, `src/runtime/operator/cli.rs`, `src/runtime/operator/admission.rs`, `src/auth/credential_vault.rs` with `credential_vault/entry.rs` and `types.rs`, `src/auth/credential_sign_in/discovery.rs`, `src/storage/db/credential_pairs.rs`, `src/import/source_db/reader/connection.rs`.
  - `2e6d1ab2` (branch `task/M09-T05-migration-app-path`, the Mac app's migration path): review `git diff b742dbc6..2e6d1ab2` (`HubController.swift`, `OnboardingWindowController.swift`, `SourceDiscovery.swift`, and their tests).
- The feature (the owner's decision): when a user migrates from TeslaMate, the Hub takes over TeslaMate's Tesla login. It reads the single row of TeslaMate's token table through a read-only database connection, decrypts it with the TeslaMate encryption key that the user pastes once, and stores the pair in the Hub's own credential vault as a taken-over login that the Hub alone refreshes. TeslaMate must be stopped first and stay stopped: two programs refreshing one Tesla login break it for both.
- Design and task list: `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-TOKEN-ONBOARDING/design.md` (tasks T-A0 to T-A4) with the surveys beside it. Acceptance criteria: the blocks M09-T01 to M09-T05 in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`.
- Envelope facts, from the source program's database schema and documented behaviour, proved against one real row: the key is the SHA-256 of the configured key text; the envelope is `01 0a "AES.GCM.V1"`, then a 12-byte IV, then the ciphertext, then a 16-byte tag; AES-256-GCM with the associated data `AES256GCM`.
- The project's own-code rule: nobody opens, copies, translates or adapts TeslaMate's source code. Do not open its repository or any copy. Its schema and public documentation are fair inputs. A question that only its source can settle is recorded as such.
- The Hub's standing rules: Tesla is contacted only inside signed collection windows; logins live in the credential vault with an origin and a refresh owner; secrets never appear in arguments, the environment, logs, reports, crash text or files outside the vault.
- Executing results at these commits: `cargo test --test cli_admission` 12 of 12; the take-over, discovery, token-reader and operator library filters pass (7, 40, 23, 22 tests); Clippy with -D warnings passes; the Mac app's 16 focused tests pass. No live take-over has been run.

## Task
Review for correctness and for the safety of the secrets. Walk each of these through the code and say what you found:
1. The pasted key: its whole path from the Mac app's field to the service; how it travels (never an argument, an environment variable, a log line, a defaults entry or a file); how long it lives and how it is cleared; what a wrong or malformed key produces, and whether the error reveals anything.
2. The token row: that the connection cannot write; exactly what is read; the refusals for no row and for more than one; every way decryption can fail; that no plaintext token reaches a log, an error, the printed report, the journal or a test fixture.
3. The write into the vault: one transaction; origin and refresh owner as designed; what happens when the Hub already holds its own login, on a second take-over, on a crash between the read and the write, while a collection window is open and while an import is running; the vault's generation and rollback rules still hold.
4. After the take-over: the first refresh happens only inside a window; the spent-refresh-token marker; what happens if TeslaMate was in fact still running, how the stop check is made, what a wrong "stopped" answer leads to and what the user is told; that the printed report is truthful.
5. Admission: every other origin is refused wherever it was refused before; the taken-over origin is accepted only on the owner slot with the Hub as refresher; car discovery; a supplied write under that origin is refused; no other verb, API route or phone request can plant a token.
6. The Mac app: the key field (secure entry, never logged, never in defaults or window restoration), how the app hands the key to the verb, the stop check over SSH (what it runs, whether the host or user fields can inject a command, host-key handling), the failure and retry states, and that the finish page says what is true.

Report blocking defects, then at most eight should-fix items, then at most five notes. Blocking means: a key or token can leak, be lost or be used outside its rules; the user's Tesla login can be broken without being told; the Hub is left without a working login; or data is lost. Every item needs path:line at the frozen commit and the concrete sequence (state before, event, wrong outcome). No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-TAKEOVER/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one review of this path: list every defect class now. One repair follows, then one yes or no.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: c9d7b32b 2e6d1ab2`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-AS-M09-TAKEOVER

## RESULT REV-AS-M09-TAKEOVER
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-TAKEOVER/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-TAKEOVER/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-AS-M09-TAKEOVER -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
