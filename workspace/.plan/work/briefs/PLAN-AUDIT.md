# Brief PLAN-AUDIT - the true open task list

<task>
Read-only. The task tables in `.plan/milestones/M02-*.md` to `M09-*.md` are stale: for example M09-T22, M06-T21 and M08-T35 to T41 show todo but are on hub main. One outcome: `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-AUDIT/open.md` lists every task that is really still open across M02 to M09 and the BACKLOG sections "Now", "EGRESS-RESPONSE-END", "WINDOW-GRACE-EDGES", "STREAM-STOP-ALLOWANCE" and "FIX-UPGRADE-RO2", one line each: id; one-sentence outcome; files it would touch; depends on; needs G, his phone or the live takeover (yes or no, and why); size; and the evidence that it is open (no commit on hub main, or a work folder without a landed result). Then, for M05, which Definition of Done items remain and the smallest tasks that would close them. Then a short list of milestone rows that are done but still show todo, with the commit that did them.
</task>

<inputs>
`/Users/owner/dev/source/teslatlas-service/.plan/STATE.md`, `.plan/DECISIONS.md` (DEC-240 onward), `.plan/milestones/*.md`, `.plan/BACKLOG.md`, `.plan/work/*/result.md` and `notes.md`, and the hub history read with `git -C /Users/owner/dev/source/teslatlas-service/hub log --oneline main`, `git grep` and `git show` (never check out, switch or build). Already known open, list them without re-deriving: ISS106a, ISS106b, ISS106c (issue #106), M03-T27b to T27e and M03-T28a to T28c, the live takeover M09-T07 and the release (reserved to G).
</inputs>

<rules>
Edit nothing except the output file. You may use up to four Haiku Explore subagents, one per group of milestones. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
The file above. End with the RESULT block, at most 8 lines: the count of open tasks, how many need G, and the five open tasks that need neither G nor the takeover and touch no files of ISS106, M03-T27/T28, EGRESS-RESPONSE-END or FLAKE-TIMING.
</output>
