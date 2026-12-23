## RESULT M09-T13
status: done
summary: `docs/guides/fleet-setup.md` is rewritten for the shipped Fleet flow: prerequisites, public key file, Hub-run registration, cost consent, sign-in, car choice and start, polling only. The manual shell exchange and token paste are gone, and a "Not offered" list covers telemetry push, vehicle commands and external tokens. `docs/guides/collection-paths.md` has a full Path 3 and marks Path 4 and its table row as not offered. The "Fleet stays parked" lines 202 and 304 of `docs/operations/collection-windows.md` do not exist on this main-based branch, so I added one paragraph saying Fleet registration, sign-in and discovery use the same window. Notes are in `.plan/work/M09-T13/notes.md`.
changes: docs/guides/fleet-setup.md, docs/guides/collection-paths.md, docs/operations/collection-windows.md
verification: the verify `rg` over `docs` had no match (pass); `verify-repository-layout.py`, `verify-provenance.py`, `verify-own-code.py` and `verify-name-policy.py --strict` all passed
risks: this branch is cut from main, which has no Fleet code, so the text follows the Fleet line's service contract (M09-T19a `interface.md`, DEC-222, DEC-239). It should land only with or after that line. The guide states no per-request price, because the consent page shows it.
questions_for_g: none
