## RESULT M05-T08
status: done
summary: Both sheet addenda are written in the M05-T02 format, at hub eefa1b1, and `INDEX.md` lists them first in M05-T03's order (5, then 12); the five earlier sheets move to rows 3 to 7 with unchanged hashes.
  Sheet 5: C3-T1 gets a new firmware-version value chosen by the clean writer to stated rules, and neutral car names at scrub file lines 680 and 754. C3-12's comment now states the Hub's own stop rule (third rejected generation, or any recorded stop). No current values are stated.
  Sheet 12: C2 is wired in as the rule, with charger type and peak power no longer depending on charger power. C2's page-order mechanism is replaced by an order-independent fold that equals the ordered C2 fold, so all callers agree. The four NULL-column fallbacks are removed under C2 R81 item 2. The R12-3 comment keeps only the unit fact.
  sha256: 5-c3-items.md f29722c26ba5128210d5d59fe88099b6b8c62488c3be821b0d55e0e9133f89c8; 12-charger-type.md c608d57e8a32d3b273df711ff132723cceff33c6266b7a3893be815b0aedea59
changes: LAB/v7/independence/cleanroom/sheets/5-c3-items.md (new), 12-charger-type.md (new), INDEX.md (two rows plus one paragraph); .plan/work/M05-T08/{evidence.md, areas.json, sheetcheck_t08.py, nocode_check_t08.py, nocode-5c3.json, nocode-12.json}
verification: sheetcheck_t08.py on areas.json: PASS, TOTAL 0. nocode_check_t08.py for 5c3 and 12: TOTAL 0, with one informational requirement-ID hit triaged. All first-run hits were reworded; each is listed in evidence.md. Identity-guard patterns over both sheets: 0 hits. Brief verify (`test -s` on both sheets): PASS.
risks: Both checkers pin fdf932b and the M05-T02 areas, so I ran copies changed only in their configuration (the commit, the areas file, and the area and sheet lists); the diff is recorded in evidence.md.
  The findings missed a third caller, the direct import path in `direct.rs` (`write_charges`). Sheet 12 covers it and uses it to justify the order-independent fold.
  Removing the R12-2 fallbacks and switching to evidence-based `is_dc` can change values that a later import serves for closed sessions; no stored row is rewritten.
questions_for_g: none
