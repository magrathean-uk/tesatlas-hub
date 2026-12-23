## RESULT REV-CX-M04-T05
status: done
summary: verdict: changes-required
  reviewed: f0d1703
  Three blocking findings. Earlier findings 2 and 3 remain partly open; 1, 4, 5 and 6 are closed.
changes: .plan/work/REV-CX-M04-T05/findings.md; .plan/work/REV-CX-M04-T05/progress.md
verification: PASS - frozen git show/git grep inspection and output-file checks; no builds, tests, network or Git writes.
risks: Source inspection only; live journeys and S2b measurements remain unverified.
questions_for_g: none
### Findings
1. Blocking: credential startup can begin independent writes after window expiry. Carry window authority through vault initialisation and recheck before each mutation.
2. Blocking: snapshot publication repeats identity/settings transactions after the tick commits. Reuse resolved identities and keep those changes inside the tick transaction.
3. Blocking: final pack-directory sync failure leaves an installed, unretained file before collector cleanup can run. Preserve the ownership receipt and clean up under the publication gate.
4. Non-blocking: Tesla Auth attribution is present and explicitly permitted by DEC-072. Retain it.
Full evidence, path:line references, required fixes and all six closure decisions: .plan/work/REV-CX-M04-T05/findings.md
