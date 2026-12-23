# Brief M09-T06 - docs for the TeslaMate login take-over

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub` (public). Make your own worktree and branch and work only there: `git -C /Users/owner/dev/source/teslatlas-service/hub worktree add -b task/M09-T06-takeover-docs /Volumes/4TB/dev/worktrees/hub/M09-T06 c9d7b32b`. Commit c9d7b32b is the head of `task/M09-T04-takeover-verb`, where the take-over verb is finished.
- Acceptance criteria: the block whose heading starts "### M09-T06" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`. Design reference: section C and task T-A5 in `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- The behaviour to describe is the code, not the plan:
  - the verb `take-over-source-token` at c9d7b32b: `src/application/main/source_takeover.rs`, the help text in `src/runtime/operator/cli.rs`, and `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T04/result.md` with `evidence.md` beside it (what it refuses, what it prints);
  - the Mac app's migration path at 2e6d1ab2 (branch `task/M09-T05-migration-app-path`; read it with `git show`): the stop check, the key entry, the take-over step and the finish page in `OnboardingWindowController.swift`;
  - the cars after a take-over: they appear once the first collection window opens, with no new sign-in. That part is being built now (M09-T15); say what the user sees, not how it works.
- The owner's decision: at a migration from TeslaMate the Hub takes over TeslaMate's Tesla login; TeslaMate must be stopped first and stay stopped; the Hub is then the only program that refreshes that login; the first refresh happens inside a collection window. A new user who does not migrate signs in and is offered Fleet or Legacy; Fleet's own docs are another task, so do not write Fleet onboarding here and do not contradict it.
- The encryption key: TeslaMate's public documentation, page "Environment Variables", `https://docs.teslamate.org/docs/configuration/environment_variables`, checked by the lead on 17 November 2026. Its row for `ENCRYPTION_KEY` reads: "A key used to encrypt the Tesla API tokens (required)". Cite that page for where the user finds the key. Do not open TeslaMate's source code or any copy of it: the project's own-code rule forbids it.

## Task
1. Rewrite every statement that design section C lists for these files to the behaviour above: `docs/architecture/security-model.md`, `docs/operations/collection-windows.md`, `docs/guides/collection-paths.md`, `docs/releases/migration.md`, `docs/releases/changelog.md`.
2. The migration guide says, in the order a user meets them: stop TeslaMate and leave it stopped; where the encryption key is and that it is pasted once and not kept; what the take-over does and what the Hub stores; that the first refresh waits for a collection window; when the cars appear; what a wrong key or a still-running TeslaMate looks like; how to go back to TeslaMate.
3. The security model says what is new in plain terms: what the Hub reads from the source database and with what kind of connection, where the key travels and that it is never an argument, an environment variable, a log line or a file, what is written to the vault and under which origin, and what is still refused.

## Verify
- The acceptance block's `verify:` line (run from the worktree, with `docs` in place of `hub/docs`): no match.
- `python3 scripts/verify-name-policy.py --strict`; `python3 scripts/verify-repository-layout.py`; `python3 scripts/verify-provenance.py`.

## Constraints
- Only the five files above. One conventional commit with a pathspec. Never push, merge or switch another worktree's branch.
- UK English, no em dashes, no time estimates, no emojis. The product is called Tesatlas: no older spelling in new prose (literals that the tree keeps on purpose stay as they are).
- No builds, no tests beyond the three scripts, no network, no Keychain access.

## Done when
- The verify list passes and the RESULT names the commit and lists, per file, which statements changed.
