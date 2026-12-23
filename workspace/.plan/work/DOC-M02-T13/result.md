## RESULT DOC-M02-T13
status: done
summary: 1946ec8. The close paragraph in docs/operations/collection-windows.md (the sign-in notes, lines 176-178) now says four things.
- New sign-in work is refused from 40 s of the 60 s grace, and the window is handed back by 55 s at the latest. No Tesla traffic follows the handback.
- A local write already under way may finish after the handback. It sends nothing to Tesla and lands whole or not at all.
- The `setup` reply waits for that write and can report discovery as failed.
- A later window, sign-in or credential store open picks up the stored state.
The Stop section's bullet "lets a token exchange already begun finish" now has a pointer to this behaviour.
changes: docs/operations/collection-windows.md
verification: python3 scripts/verify-repository-layout.py pass; python3 scripts/verify-provenance.py pass; python3 scripts/verify-name-policy.py --strict pass
risks: 1) The Mac app's setup timeout was not read, so what the operator sees on a late reply in the app is unconfirmed. 2) Whether orphan pack files from a stalled publication are purged is undetermined, so the doc does not claim it. 3) I did not write a progress.md.
questions_for_g: none
