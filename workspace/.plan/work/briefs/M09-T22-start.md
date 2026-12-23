# M09-T22 - write, build and test the change

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` for the project rules (lane label tesatlas-M09-T22; all rules apply).

Your branch is new, cut from `main` (2012bb8b, pushed). The acceptance is the block `### M09-T22` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`; read the decisions it cites in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.

## Task
1. Make the change the acceptance block describes, inside the files it names (or the reader's notes it points to), with the tests it asks for. Read the surrounding code carefully: develop with `cargo check` through the lane. Keep each file's existing style; never run `cargo fmt`.
2. Commit with pathspecs and a conventional message.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T22/notes.md`: what changed and why, the verify commands run with their counts.

## Limits
No Tesla traffic, no Keychain call (never run `security`), the installed Hub is not touched, TeslaMate's source is not opened, legal files (`docs/legal/`) are not edited. No change beyond the acceptance block.

## Done when
The verify line of the acceptance block passes (app classes: drive them yourself; exit 75 means NOT RUN), the change is committed and the notes are written. End with the RESULT block.
