# Brief M09-T06 - third pass: bring the take-over docs to the repaired behaviour

## Context
- Your docs are commit 54301136 on branch `task/M09-T06-takeover-docs`, in the worktree `/Volumes/4TB/dev/worktrees/hub/M09-T06`. Continue there. The first two briefs still hold for style and naming: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T06-takeover-docs.md` and `M09-T06-takeover-docs-r2.md` beside it (the source product is named only in the migration guide's key citation; strict name policy must pass).
- Since you wrote them, the take-over path was reviewed and repaired, and one thing you were told to write is no longer true. The behaviour to describe now is the code on branch `int/M09-takeover` at 2d401b99 (read it with `git -C /Users/owner/dev/source/teslatlas-service/hub show 2d401b99:<path>`), and these records, all under `/Users/owner/dev/source/teslatlas-service/.plan/work/`: `M09-T16/interface.md` (the contract between the service and the Mac app), `M09-T16/result.md`, `M09-T17/result.md` with `evidence.md`.

## Task
Correct the five files (`docs/architecture/security-model.md`, `docs/operations/collection-windows.md`, `docs/guides/collection-paths.md`, `docs/releases/migration.md`, `docs/releases/changelog.md`) so that they say:
1. The car. The take-over belongs to a migration: the history is imported first, and the import sets up the car. Remove every statement that the cars "appear when the first window opens" or are found after the take-over. Say that the take-over command refuses on a Hub with no car and tells the user to import the history first.
2. Stopping the source first works: the app finds a source application that is already stopped. Say what "stopped" must mean and that it must stay stopped.
3. When the take-over fails or is declined, "Sign in with Tesla Instead" leads to an ordinary sign-in: the Hub starts with collection off and waits for the sign-in, then collects without a restart.
4. Running the take-over again is safe: when the same login is already taken over it reports that and writes nothing; a different login in the slot is refused.
5. What the app says about the first refresh, in the four cases the status distinguishes, and what each means for going back to the source application: untouched until the first refresh; a refresh in progress (keep the source stopped until the outcome is known); completed (the Hub holds the login and the source application's copy no longer works); a new sign-in is needed.
6. After an app restart or a dropped connection the take-over step resumes without importing again; with a password sign-in to the server the password is asked for again and is not kept.
7. Nothing about Fleet beyond what is already there, and nothing that contradicts it.

## Verify
- `python3 scripts/verify-name-policy.py --strict` with `"uncovered": 0`; `python3 scripts/verify-repository-layout.py`; `python3 scripts/verify-provenance.py`; the acceptance block's `verify:` search still finds nothing; and `rg -n -i "cars appear|appear once the first" docs` finds nothing.

## Constraints
- Only the five docs (and `scripts/name-policy/allow.json` only if a count you already added must change). One conventional commit with a pathspec. Never push, merge or switch another worktree's branch.
- UK English, no em dashes, no time estimates. No builds, no network, no Keychain access. Do not open TeslaMate's source code.

## Done when
- The verify list passes and the RESULT gives the new head and, per item 1 to 6, the file and heading where it is now said.
