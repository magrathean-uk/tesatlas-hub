# Brief REV-CX-ASTRA-B1-FIX - yes or no on the repair of pull request 25's catalogue path admission

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `59a91c69` (branch `task/ASTRA-B1-FIX-binary-tests`), three commits over `3d3ae142`: `43b16966` (production: `src/storage/db/store_opening.rs`), `2bfa936e` and `59a91c69` (tests). Read with `git show`, `git diff 3d3ae142..59a91c69` and `git grep`; do not check out or switch branches.
- Background. Pull request 25 of the outside review (merged on this branch as 5a57d082, with the intake change dc084b6f) admits the catalogue paths before every connection open. In the night's whole suite two tests of the service binary then failed: `tests::doctor_does_not_create_or_initialize_a_missing_data_directory` (the error no longer contained "cannot inspect hub catalogue") and `tests::immutable_diagnostic_waits_for_a_transient_wal` (`UnsafeSharedSqlite` for the WAL file). The lead's brief for the repair: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-B1-FIX/start.md`; the writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-B1-FIX/notes.md`; its result: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-B1-FIX/result.md`.
- The writer states: admission now leaves a missing data folder or catalogue to each opener's own earlier error and nothing is created for it; unsafe paths that exist are still refused first; the WAL test's witness file gets the catalogue's mode 0600, as SQLite would give it; a new test refuses a WAL with an unsafe mode without a wait; the check and the open are separate calls, a gap that pull request 25 already had.
- Reported executing results at 59a91c69 with umask 022: `cargo check --locked --all-targets`; the whole binary target 170 passed; `--lib storage::` 728 passed; `catalogue_path_admission` 3 passed; Clippy with -D warnings; the four repository gates.

## Task
Answer yes or no: is this repair safe to land with pull request 25? Check in particular:
1. For every path class that pull request 25 refuses when the path exists (owner, mode, type, symbolic links, a shared or unsafe SQLite side file), does the repaired admission still refuse it before any connection is opened, on every opener that pull request 25 covered? Name any opener that lost the check.
2. The missing case. For a data folder, a catalogue or a side file that does not exist at admission: does any opener create, follow or open something at that path afterwards without a check of what then is there? Compare three states: before pull request 25 (main `7a6e17b5`), pull request 25 as merged (`3d3ae142`), and the repair. Does the repair give an attacker with write access to a parent folder anything that `3d3ae142` refused and that main before the pull request also refused? Say plainly if the repair only returns the missing case to main's earlier behaviour.
3. `doctor` and the other read-only verbs: do they still create or initialise nothing for a missing data folder?
4. The tests: is mode 0600 for the transient WAL witness what SQLite gives a WAL beside a 0600 catalogue; does the new unsafe-mode test fail if the refusal is removed; do the two repaired tests still prove what their names say?
5. Scope: nothing else of pull request 25 changed.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-FIX/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this repair.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 59a91c69`.
