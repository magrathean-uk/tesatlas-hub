## RESULT M00-T17
status: done
summary: Review item 1 is fixed. Any failure while no child exists now releases the lock and exits 127 (command not found) or 126 (anything else). That covers the pre-dispatch interruption, the single-thread and SIGCHLD check, and non-OSError exceptions from Popen. The retain loop now applies only to a started child. Item 2 is fixed. The new test starts the wrapper with SIGCHLD ignored, which gives exit 126 and a free lock afterwards. Item 3 is met: all round-1 cases still pass, and the test uses only its own temporary lock.
changes: scripts/dev/with-heavy-build-lock.sh, scripts/dev/test-with-heavy-build-lock.sh (commit 198d04e)
verification: `bash scripts/dev/test-with-heavy-build-lock.sh` passed (8 ok, 0 FAIL); `scripts/gate.sh syntax` PASS. Both ran on 198d04e, and `git status --porcelain` is empty.
risks: A signal that arrives with no child is now discarded rather than holding the lock. This matches the review instruction.
questions_for_g: none
