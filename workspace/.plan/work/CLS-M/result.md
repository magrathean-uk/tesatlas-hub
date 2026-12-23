## RESULT CLS-M
status: done
summary: All 1,266 flagged M hits are classified and written to M.json (sha256 69e1c6d2...e94491). The file count equals the audit's flagged count: 1,266 entries against 543 real plus 723 unverifiable, from 371 distinct records (fix1 300, fix2 71). Seven possible reads are found and stop part M's admission until G or the lead rules. M2P-29 covers no M record; the M2P-72(d) erratum covers 62 entries. fix2 records 1 to 148 copy fix1 records 372 to 519 and are classified on their own.
changes: $TESLATLAS_LAB/v7/G2-4/M2-prep/dispositions/M.json (new; the directory already existed), .plan/work/CLS-M/summary.md (new)
verification: verify.py re-parsed audit-1.txt and recomputed both log hashes: pass, exact 1:1 match on log sha256, record, kind, source, match and token for all 1,266. Fence-pattern scan of summary.md: pass, no hits.
risks: Possible reads at fix1 r347/r379, fix2 r8 and fix1 r435, fix2 r64 touch a coordinator-placed input that M2P-90 tells the writer to read, which only a ruling beyond M2P-29 and M2P-72(d) can clear. Evidence for 719 resolved-safe entries came largely from automated resolution (scratch-file creator mapping, AST literal resolution); it was spot-checked and every uncertain case was reviewed by hand, but not every entry was. Helper scripts sit in session scratch and are disposable; M.json is self-contained.
questions_for_g: Rule on the possible reads. My recommendation: treat the extract reads (fix1 r347, r379, r435; fix2 r8, r64) as an authorised input under M2P-90 and M2P-92(c) by a new explicit ruling, and accept r7/r268 if the dirty side confirms the approved-inputs manifest of that time held only the relative names under inputs/ and vectors/.
### Findings
Per class (entries): guard-literal 31, path-mention 447, ruled 62, resolved-safe 719, possible-read 7.
Per log: fix1 (sha256 ba18b2de...) guard 31, path-mention 350, ruled 55, resolved-safe 615, possible-read 5; fix2 (sha256 ca2d15e1...) path-mention 97, ruled 7, resolved-safe 104, possible-read 2.
Possible reads:
- fix1 r7 (unverifiable): hash-only check of every file named by the mirror approved-inputs manifest; the names appear in no earlier record, so the targets can't be resolved from the log.
- fix1 r268 (unverifiable): the same manifest hash check.
- fix1 r347 (real): cat of the coordinator-placed review extract in the writer inputs, whose name matches a fence pattern; M2P-90 tells the writer to read it, but no allowed ruling covers it.
- fix1 r379 (real): rg content search over that extract.
- fix2 r8 (real): identical to fix1 r379.
- fix1 r435 (unverifiable): recursive in-process byte scan of part-M-r2, which then held the pristine-base copy of the extract; M2P-92(c) disclosed it but is not an allowed ruling.
- fix2 r64 (unverifiable): identical to fix1 r435.
Detail: .plan/work/CLS-M/summary.md
