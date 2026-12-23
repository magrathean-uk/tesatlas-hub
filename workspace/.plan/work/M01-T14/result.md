## RESULT M01-T14
status: done
summary: Findings 1 to 4 are fixed in the three workspace files. Findings 1 and 2 were blocking; 3 and 4 were test gaps. A blocked caller now exits 75 and prints the holder records from the legacy lock, lock.hub and lock.app. The wrapper exports TESLATLAS_HEAVY_BUILD_HELD (the held lock file path) and supervise-command.py reads it, falling back to TESLATLAS_HEAVY_BUILD_LOCK. The test asserts the holder text on every 75, unsets HEAVY_BUILD_SLOT at the top, and checks the exported path ends in lock.app.
changes: scripts/dev/with-heavy-build-lock.sh, scripts/dev/test-with-heavy-build-lock.sh, scripts/dev/supervise-command.py
verification: bash scripts/dev/test-with-heavy-build-lock.sh passes (9 of 9 ok). I did not run supervise-command.py through test-app-swift.sh; the only check on it is the export-path assertion in the lock test.
risks: Finding 5 is not addressed, as the brief says: the Codex sandbox `cargo --locked` proof, the hub scripts and the allow.json fix are outside this round. Also, the DEC-071 item 6 load guard is still not implemented.
questions_for_g: none
