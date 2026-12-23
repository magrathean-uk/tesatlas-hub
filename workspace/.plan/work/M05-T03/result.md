## RESULT M05-T03
status: done
summary: Read-only own-code check under DEC-070 rule 1 at hub 4f98f22. Checked areas 11, 13, (d) and (e), plus the exclusion areas 9, 10, 12 and 14. Verdict PASS with one low finding (F1, a comment-only fix in area 12). No marker in the tree credits TeslaMate as a source of code. Area 8 is deferred to M01-T07 as planned. Full report: .plan/work/REV-M05-OWN/result.md; evidence: .plan/work/REV-M05-OWN/evidence.md.
changes: .plan/work/REV-M05-OWN/result.md, .plan/work/REV-M05-OWN/evidence.md (new, not committed). A temporary detached worktree /Volumes/4TB/dev/worktrees/hub/ro-M05-T03 was created and then removed without --force.
verification: `test -s .plan/work/REV-M05-OWN/result.md` pass; `python3 -I scripts/verify-name-policy.py --strict` at 4f98f22 pass (519 matches, 0 uncovered); `scripts/verify-own-code.py` not run (it is absent on 4f98f22, main and the M01-T14h branch). No builds.
risks: The check cannot compare against TeslaMate source, so it rests on markers, schema, documentation and the Tesla API, plus design judgement. 4f98f22 and hub main (fadcafc) have diverged, so the M01-T07 merge should repeat the marker scan on the merged commit. The coming verify-own-code.py will flag TeslaAuthWindowController.swift (Tesla Auth, MIT, already declared in the provenance manifest and notices) unless it is given an allow entry.
questions_for_g: none
### Findings
- F1 (low, area 12): `src/import/source_db/projection.rs:1577-1578`. The comment "Its own UI log multiplies by 1000 for Wh/km" refers to how the source application's UI works. The code is our own: it converts kWh/km to Wh/km. Fix by rewording the comment to state only the units. The next task that holds projection.rs (M03-T04/T05) or the M05-T04 sweep should do it.
- Proposed DEC-070 column for each area:
  - 9: exclusion on schema grounds; the Rust is ours.
  - 10: exclusion as read SQL; it only selects columns and computes nothing.
  - 11: passes, no rewrite.
  - 12: exclusion on schema grounds (it copies stored values); passes apart from F1.
  - 13: passes; `grafana_url` stays because hub-sync-v1@1.4.0 is frozen (BACKLOG).
  - 14: exclusion as documented deployment facts; the Swift is ours.
  - (d) and (e): pass under rule 1; only old names remain, and the tasks that own those files rename them.
- Deferred to M01-T07 (area 8): the token-envelope constants (`AES.GCM.V1`, AAD `AES256GCM`, the key taken as SHA-256 of the key variable) are explained by the stored data format, not by any documented interface. The `private.tokens` reader and the area 14 discovery that reads `ENCRYPTION_KEY` still exist at 4f98f22. These need a ruling together with the rule that no TeslaMate token is imported.
- Informational: <note on a fixture identity, since replaced>
