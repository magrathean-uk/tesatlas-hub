# Brief REV-CX-EGRESS - Tier A review of the window-end recheck in Fleet egress

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/EGRESS-RESPONSE-END-egr frozen at ef5cf5cc; the change is `git diff a57b78d5..ef5cf5cc` (src/api/fleet_api/egress.rs and its tests). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/EGRESS-RESPONSE-END.md. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/EGRESS-RESPONSE-END/notes.md. The finding it repairs: the egress P1 in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/findings.md.
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure. Answer in particular:
1. Can a body that completes after the signed end, or after the grace end, still reach storage or a caller by any path?
2. The author notes that a token exchange or partner call completing after its deadline is now dropped as well. If the Tesla side rotated a refresh token in that response, does dropping it lose the Hub's own Fleet credential (old token invalidated, new one discarded)? Trace the token exchange and refresh callers and say whether they pass through this recheck, and what happens to the stored grant.
3. Do requests outside a window and normal windows without a grace field behave exactly as before?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-EGRESS/findings.md with verdict approve or changes required.
