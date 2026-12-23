## RESULT ASTRA-B1-P03
status: done
summary: Second reading of part 03 written to .plan/work/ASTRA-INTAKE/b1/part-03.md (78 lines): verdict and points 1 to 5 for 5 PRs, issue #31, 4 question drafts, and a PROOFS block for #22, #33 and #45.
Severity read lower than claimed for #22 and #33 (critical to high: only the issuer-key holder, or a deliberate same-boot restore, can reach them).
#46 is left out of PROOFS because prove.sh needs a test spec; its check is the three repository gates.
changes: ~/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/part-03.md; .plan/work/ASTRA-B1-P03/progress.md
verification: none (read-only; legacy `git merge-tree` checks only: every PR merges cleanly onto main, and #33 with #39 conflicts only where both add tests at the end of tests/window_resume.rs)
risks: #33 adds a Keychain write (/usr/bin/security, no timeout) at every close; Mac check with the screen and Keychain locked. #33 faults a Hub upgraded while a window is open with an old-format anchor until a newer trust document; upgrade lab Hubs with no window open. #39 held: it could delete Hub rows from the last seconds before a stop.
questions_for_g: none
### Findings
| PR | severity | verdict | reason |
|---|---|---|---|
| #22 | critical -> high | land | Real overflow at grant.rs:63 (release builds wrap, so the 4-hour ceiling can be bypassed); one-line checked subtraction. |
| #33 | critical -> high | land-with-change | Real (controller.rs:1143): restoring a copy of an open window undoes the owner's close. Change: delete the best-effort Keychain write in begin_close (pr/33 controller.rs:864-868); the write in finish_close is enough. |
| #39 | medium -> low | hold | Restart gap from the watermark can delete Hub rows on import (seam.rs:637-645); measure on the Mac, then start the gap one poll after the watermark. |
| #45 | medium | land-with-change | Correct rollback boundary. Change: clamp every handback end at the signed expiry, `Ok(observed.min(grant.body.expires_at))` (pr/45 controller.rs:918); fixes the reboot-after-expiry case. |
| #46 | docs | land-with-change | Accurate tolerance text; an open is refused with `clock_offset`, not `clock_invalid` (controller.rs:521). |
Issue #31: real, medium is right; fix before 1.0, landing now with #45.
Questions: NTP tolerance and the trust-file threat model are already decided (kept as drafted); SignInAttempt::redeem (no production caller) and Tesla-host geocoder are lead rules, backlog.
