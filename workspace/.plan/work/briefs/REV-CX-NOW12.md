# Brief REV-CX-NOW12 - Tier A review of NOW-1 and NOW-2 (unresolved catalogue beside a keyring; orphan keyring quarantine)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Frozen at task/NOW-2-n2 fda2b8cb; the change is `git diff db395b0f...fda2b8cb`. Author notes and briefs: /Users/owner/dev/source/teslatlas-service/.plan/work/NOW-1/notes.md and NOW-2/notes.md. Every lane named in those notes was re-run by the lead (check, clippy, focused filters pass).
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure (inputs or state, then the wrong result). Focus: a keyring is quarantined only when no credential pair can use it and the catalogue was never configured; a signed-in Hub whose catalogue was replaced is refused, never quarantined; the move is crash-safe and never deletes; serve, preflight and the app's Start agree.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-NOW12/findings.md with verdict approve or changes required.
