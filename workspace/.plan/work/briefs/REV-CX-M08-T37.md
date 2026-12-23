# Brief REV-CX-M08-T37 - Tier A review of command-line car actions

## Context
- Hub repository /Users/owner/dev/source/teslatlas-service/hub, branch task/M08-T37-t37 frozen at 3305c522, base 7d90afd2. Read with git show, git diff 7d90afd2..3305c522, git grep; do not check out, switch branches or build anything (no cargo).
- Acceptance: block "### M08-T37" in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md and DEC-246 in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md. Writer notes: /Users/owner/dev/source/teslatlas-service/.plan/work/M08-T37/notes.md.
- Intent: the command line may send only Wake, Flash Lights and Honk Horn, over Legacy, only inside an open collection window, each with an audit receipt; Fleet stays refused; every other action refused with fixed lines.

## Task
Correctness and fence only, no style. Can any path send a command outside an open window, send an action other than the three, send over Fleet, skip the audit receipt, or leak a token or secret into output or logs? Does any refusal line or the docs claim something the code does not do? Report each defect once with file, line and a concrete failure.

## Output
/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T37/findings.md: verdict approve or changes required, then the findings.
