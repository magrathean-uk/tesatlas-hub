## RESULT REV-M01-T14h
status: partial
summary: verdict: changes-required
reviewed: 467e0b2
Review complete; read-only sandbox prevented writing findings.md.
changes: none
verification: Frozen worktree clean; self-test, own-code, strict naming, provenance and layout PASS; targeted detection probes FAIL.
risks: Marker detection gaps below; storage doctor reports dead/unverifiable lifecycle-lock owner, no repairs attempted.
questions_for_g: none
### Findings
1. Blocking - `scripts/verify-own-code.py:28`: Generic attribution detection still misses `// copied from otherproject` and `// adapted from `OtherProject``. Both also evade detection when appended to the authorised Tesla Auth text. Required fix: recognise lower-case project names and quoted source names while retaining benign derivation checks; add these probes to `self_test()`.
2. Blocking - `scripts/verify-own-code.py:40`: The own-project exclusion suppresses unrelated copyright markers anywhere earlier on the same line. `// Copyright 2020 OtherProject; Copyright 2026 Magrathean UK` returns no markers, whereas the third-party notice alone is detected. Required fix: restrict the exclusion to the individual own-project notice and add a mixed-notice regression probe.
3. Rule 1 review: No copied or adapted code identified in the reviewed diff. The Tesla Auth attribution is explicitly authorised by DEC-072.
