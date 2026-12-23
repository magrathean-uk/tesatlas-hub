# Brief REV-CX-WDG-B - Tier A review of the changed drive-grace approach

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/WINDOW-DRIVE-GRACE-wdg frozen at b054e8c4, base main 4173bbbd. Review the whole branch, `git diff 4173bbbd..b054e8c4`. After two review rounds the lead changed the approach (brief /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/WINDOW-DRIVE-GRACE-r3.md); the signed grant field, the canonical JSON and the issuer parts come from the first brief (/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/WINDOW-DRIVE-GRACE.md). Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md. Earlier findings for context only (the approach they target is reverted): /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/findings.md.
Read with git show, git diff, git grep. Do not check out, switch branches or build.

The window is the code-enforced authority for live collection: the Hub must never collect outside a window that G's issuer signed, plus at most the signed grace while the recorded drive stays open. Correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Bound: held request and stream permits keep the deadline they were granted. At the signed end, can anything be permitted before the controller's one fresh reading, or after it when the recorded drive is not open, the reading fails, the grant has no grace or a grace of 0? In the grace, can collection outlast the drive's end by more than one tick, or the grace end at all (clock jump, missed tick, a permit granted in the grace)?
2. Signature and compatibility: is the grace covered by the signature; does a grant without the field keep byte-identical canonical JSON and verify as before (grants 21 and 22 issued at 4173bbbd); does an older Hub refuse a grant carrying it?
3. Issuer: does the overlap check count the grace for every reservation, so two windows can never be open or in grace at once?
4. Journal and restart: is the end journalled before any refusal in every path; after a restart during or after the grace, is the journal adopted before the gap is measured, and does the window resume only as the brief rules?
5. Hand-back: does every close path (drive ended, failed reading, grace end, normal expiry) hand back to the actual close time with the coverage collected?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/findings.md with verdict approve or changes required.
