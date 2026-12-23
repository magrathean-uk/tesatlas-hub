## RESULT M05-T07R
status: done
summary: The legal proposal is written (43 lines). Provenance text (lines 33 and 92) and `provenance-manifest.json` line 210 still say Go 1.27.3, while the bridge lock says go1.27.4. The bridge patch SHA-256 on `provenance.md` line 81 is also stale. The three diffs fix those four spots, and a fourth adds a changelog note. No owner-controlled file or lock line changes, so no digests move.
changes: .plan/work/M05-T07R/proposal.md, diffs.txt, diffs0.txt, progress.md, proposed/docs/legal/provenance.md, proposed/provenance-manifest.json, proposed/docs/legal/changelog.md
verification: `test -s proposal.md` pass; `shasum -a 256 -c` on the 10 lock entries at hub 1c7aa56: all OK. The Hub tree was not modified.
risks: The changelog heading carries a date placeholder, so the lead fills in the date when applying. The command-proxy patch digest (93a464c0...) already matches. I did not run the provenance gates, because nothing was applied.
questions_for_g: none
