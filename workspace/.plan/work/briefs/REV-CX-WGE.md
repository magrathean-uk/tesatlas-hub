# Brief REV-CX-WGE - Tier A review of the drive-grace edges WGE-a and WGE-b

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Frozen at task/WGE-b-wgb 5e92fa3b; the change is `git diff db395b0f...5e92fa3b`. Author notes and briefs: /Users/owner/dev/source/teslatlas-service/.plan/work/WGE-a/notes.md and WGE-b/notes.md; findings they repair: .plan/work/REV-CX-RECHECK-WDG-B/findings.md. Every lane named in those notes was re-run by the lead (check, clippy, focused filters pass).
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure (inputs or state, then the wrong result). Focus: the signed hard end always holds; a normal window (no grace field) behaves exactly as before; the in-grace probe pauses new grants without cutting held permits; a held permit never acts on a successor grant; the hand-back gap ends at the tick's own reading.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WGE/findings.md with verdict approve or changes required.
