## RESULT ASTRA-B2-P12
status: done
summary: Four of the five pull requests should land as they are: #88, #93, #104 and #105. #79 should be declined: the reader already refuses a NaN or infinite efficiency before staging (src/import/source_db/reader/v2_rows.rs:54), so the claimed silent NULL cannot happen. Issues #71, #72 and #73 are real but overrated and all go to the backlog. The lead has already answered the three owner questions (replies-given.md, Part 12), so none needs G. None of the five touches a Fleet-branch file or another batch PR's file; all apply cleanly on bc911e27, and the pairs sharing files merge cleanly.
changes: .plan/work/ASTRA-INTAKE/b2/part-12.md (workspace root, 76 lines, ends with the PROOFS block); hub/.plan/work/ASTRA-B2-P12/progress.md
verification: none run (read-only brief): git log/show/diff, git merge-tree pairwise and onto bc911e27 (all clean), gh reads of the part report, PRs, issues and bot reviews
risks: #105 fixes the nearest-position fallback, which goes away once the lead's missing-location rule lands with a contract field; #73 should be folded into the open "unchanged by logical content" debt rather than fixed on its own; Devin raised one flag on #79 that was never posted, and I could not read it
questions_for_g: none
### Findings
| PR | Astra severity | my severity | verdict | reason |
| --- | --- | --- | --- | --- |
| #79 | critical | not reachable | decline | The reader refuses a non-finite efficiency before staging (reader/v2_rows.rs:54, :352-360), so the silent NULL cannot happen; the test skips the reader |
| #88 | medium | low | land | Correct Arc sharing of drive parents; the redundant copies are bounded by about four pages of 10,000 positions |
| #93 | low | low | land | Real: a removed source row the Hub never published still gets a delete sent to the phone (store.rs:683); the one-line fix reuses the seam's own marker check (seam_forms.rs:80) |
| #104 | low | low | land | Real in the pager's contract (store.rs:451); for the one production caller the import fails on the same row either way, and the fix simplifies the code |
| #105 | low | low | land | Real for a -infinity position date (sealed_edit.rs:215); the overflow-free scan keeps both tie-breaks |
Issues: #71 backlog (low; first import onto a window-only Hub; tens of MB); #72 backlog (low; the 1,000,000-row ceiling in src/api/protocol.rs:539 is far above any real state table); #73 backlog (publish_history has only test callers; fold into the open "unchanged by logical content" debt).
Questions: Q1 (charge summary bounds), Q2 (reversed drive interval) and Q3 (Hub-native charge with no local position) are rules the lead can set and has already answered in replies-given.md. Q3 has a privacy edge, but the answer already takes the privacy-preserving side.
