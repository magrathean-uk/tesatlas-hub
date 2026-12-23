# Orchestrator note for the M00-T17 redispatch (round 2)
Address finding 1 of `.plan/work/REV-M00-T17/result.md` (Codex, changes-required at 53cd68f):
1. Every failure while no child exists releases the lock and exits: the pre-dispatch `InterruptedError`, the single-thread and SIGCHLD check, and any exception from `Popen` that is not an `OSError`. Exit 127 when the command is not found, 126 otherwise. An observed or pending interruption with no child also releases. The retain loop stays only for a child that was started, as today.
2. Add regression coverage for one non-`OSError` failure before a child exists, asserting exit 126 and a free lock afterwards; for example start the wrapper with SIGCHLD ignored (`perl -e '$SIG{CHLD}="IGNORE"; exec @ARGV' <wrapper> true`). If that trigger fails earlier for another reason, pick another deterministic one and say why in the result.
3. Keep every round-1 case passing; the test still uses only its own temporary lock.
