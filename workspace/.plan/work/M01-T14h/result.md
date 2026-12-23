## RESULT M01-T14h
status: done
summary: Added the finding 1 and 2 probes to `--self-test` as required failures, then fixed the checker so they fail. Generic names are now caught after copied/ported/adapted/translated/derived from, in any case, bare or quoted in backticks or quotes. The own-project copyright exclusion now blanks only its own notice, so it no longer masks another marker on the same line. Every existing self-test case is kept.
changes: scripts/verify-own-code.py
verification: `verify-own-code.py --self-test` pass (0 failures); `verify-own-code.py` on the tree pass (0 hits); `verify-repository-layout.py` pass; `verify-provenance.py` pass; `verify-name-policy.py --strict` pass (0 errors)
risks: Bare lowercase names are flagged only after the strong verbs (ported, adapted, translated, copied and similar). After "derived" or "taken" only a quoted name of 4 or more characters is flagged, so `derived from otherproject` unquoted still passes. I did this because existing comments like "derived from stored data" would otherwise trip the gate.
questions_for_g: none
