## RESULT M05-T02
status: partial
summary: Round 2 is incomplete; the sheets are not ready for clean-side handover. STOP-13-5 is recorded because the required 2.2 table text is embedded in Hub code and differs from the published profile contract.
changes: Updated sheets d and 11, INDEX.md, evidence.md and fix-log.md; checker output is in .plan/work/M05-T02/.
verification: Directory and INDEX checks pass. The 8-token and fence checks report zero for every sheet. The stricter checker reports 101 raw hits, including untriaged references, so its zero criterion fails.
risks: Unfixed review items remain; the area 13 stored-table contract needs a ruling under DEC-032.
questions_for_g: none
### Findings
- d: `0dfcf469aca19a08b9a9f6c5ea3bbd5dd50dadbfaf612eec31c83294343da586`, 0 shared runs.
- 11: `83ac3778d2c00f910329cd7b9461be0be161177a967fa18f44fcc7171223d85d`, 0 shared runs.
- b: `8d44b7e27bbfeeb4bd7f68bb442126984080235a03689be6d403631b77bb59a8`, 0 shared runs.
- e: `431fbed3941c749cc65cbbe060dc7584ceaf855a2a1fbc565cecf2f62f05dbcd`, 0 shared runs.
- 13: `8e7155cea7178ccf7fd181358d4b29435fb9e5b406a87814fb9284a8c4de6518`, 0 shared runs.
- Proposed order remains d, 11, b, e, 13, subject to completing the fixes and review.
