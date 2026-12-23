# PLAN-v2 revision round 1 (Hub plan)

This is a revision round on your draft (plan commit 8c8165d). Do NOT run scaffold.sh --reset again: the reset commit 20946b6 is already on this branch. Edit the draft in place, keep evidence-backed ticks, and update the existing DEC-001 entry rather than adding a second one. Write one line per item below (item id, what changed, file) to the notes.md in your work directory.

## A. Astra critique
Address every numbered gap, sequencing risk and missing DoD item in `.plan/work/VAL-v2/result.md` (verdict gaps, reviewed 8c8165d). In particular every acceptance block gets `- repo: hub|teslatlas-home-assistant|workspace`, with files and verify commands relative to that root.

## B. G's round-2 answers (`.plan/work/PLAN-v2/answers.md`, items 4 to 7)
1. Tesla access: the Hub uses only its own separate login. TeslaMate's token (the source credentials) stays disabled for the whole plan; remove any path where a quiet-read check or a confirmation can enable it. Live collection with the Hub's own login happens only in short windows G approves in advance, each enforced in code (hard expiry, automatic stop, no silent extension), with a written rollback and restart and resumption tests; outside a window the Hub imports read-only from TeslaMate's database. The guard is implemented, tested and independently reviewed before the first window; each window is a G gate.
2. Beta host: this Mac plus the macOS 13 test guest. Linux and Docker lanes go to BACKLOG. No VPS step in this plan.
3. Accepted defaults (G confirms again at approval): G2-7 enrichment and the G2-5 items the beta does not need go to BACKLOG, G2-10 stays; MASTER_PLAN.md is frozen as the product definition and status moves to .plan/ (the M00 governance task archives it as the product brief says and verifies the new pointer and the kept standing rules).
4. Collection sources: legacy collection on the Hub's own login only; MyTeslaMate, Teslemetry, Tessie and new Fleet polling go to BACKLOG.
5. Deletion approved by G: the untracked, empty workspace folders src/, sites/ and child-local-files/ move to the Trash with a MANIFEST.txt and a row each in .plan/CLEANUP.md. Add one mechanical workspace task for it.

## C. Cross-plan interface
The App plan (/Users/owner/dev/source/teslatlas-service/app/.plan, read-only for you) depends on three Hub deliverables it calls H1 "profile frozen", H2 "Hub serves the profile" and H3 "Hub beta beside TeslaMate". In ARCHITECTURE.md (interfaces) name the Hub milestone and DoD item that delivers each, with the profile name and version. Make Hub M08 carry an external `Review:` DoD item for the App plan's phone acceptance (App M05: App v7 on G's iPhone against this Hub), so 100 percent here means what G's done line says, while App implementation stays in the App plan.
