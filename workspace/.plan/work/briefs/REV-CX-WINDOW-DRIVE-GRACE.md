# Brief REV-CX-WINDOW-DRIVE-GRACE - Tier A review of the signed drive grace for collection windows

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/WINDOW-DRIVE-GRACE-wdg frozen at 1da0d422, base main 4173bbbd (one commit). Brief with the lead's decisions: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/WINDOW-DRIVE-GRACE.md. Author notes and design: /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md.
Read with git show, git diff 4173bbbd..1da0d422, git grep. Do not check out, switch branches or build.

The window is the code-enforced authority for live collection: the Hub must never collect outside a window that G's issuer signed. Task: correctness and fence only, no style, one pass; each defect once with file, line and a concrete failure, P1 to P3. What matters most:
1. Bound: can collection continue past `expires_at + drive_grace_seconds`, or past `expires_at` at all with no grace in the grant, a grace of 0, an unreadable drive state, no open drive, a drive that ended, a clock jump or a missed tick? Is the grace covered by the signature, and can a stored or tampered grant claim one it was not signed with?
2. Compatibility: does a grant without the field keep byte-identical canonical JSON and verify exactly as before (grants already issued, including today's grants 21 and 22 at hub main 4173bbbd)? Does an older Hub refuse a grant that carries the field rather than ignore it?
3. Issuer: does the overlap check count the grace for every reservation, old and new, so two windows can never be open or in grace at once?
4. Resume: after a restart or reboot during the grace, or after its end, does the window resume or close exactly as the brief rules (resume only an Open window already in grace, before its end, with the drive still open)?
5. Hand-back: does a window closing from the grace run the same expiry close and hand-back as a normal expiry, with the coverage it actually collected?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WINDOW-DRIVE-GRACE/findings.md with verdict approve or changes required.
