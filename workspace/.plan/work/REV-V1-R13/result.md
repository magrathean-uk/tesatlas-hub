## RESULT REV-V1-R13
status: done
summary: verdict: approve
reviewed: 427a059eb2a0
The retry fails closed. It handles only the exact refusal, on the same held descriptor, at most three times, and the unchanged ACL verify still runs after any attempt that succeeds. Ownership and mode checks are not touched. No production behaviour changes beyond the retry, and the DEC-045 open-once rules are intact. The test at `tests.rs:216` fixes the limit at exactly three attempts and checks the real ACL. Four non-blocking findings in `.plan/work/REV-V1-R13/findings.md`.
changes: .plan/work/REV-V1-R13/findings.md
verification: diff -rq / diff -u of the round-4 and round-5 snapshots, target excluded (6 files, as stated in the brief); I read the code, spec H1/R15/R70 and DEC-045/048/049/050; no builds, as the brief requires
risks: the retry writes nothing to the logs, so if the unexplained refusal keeps happening nobody will see it; the round-5 coordinator gate had only started when I looked, so whether the retry removes the real flake is still to be confirmed from its Legacy runs
questions_for_g: none
### Findings
1. Not blocking. `platform/private_directory.rs:796-803`: the retry logs nothing, so a recovered refusal leaves no trace. Its cause is still unknown, and in production the final error is also dropped at `auth/credential_vault.rs:308-312`. Recommend one log line per recovered refusal with the attempt count and operation, no path.
2. Not blocking. `platform/private_directory.rs:809`: the match depends on macOS chmod's exact wording, so a reworded message would stop the retry without notice. The result would be the old fail-closed refusal, never an unsafe directory accepted.
3. Not blocking. `auth/credential_vault/tests.rs:216-236`: no negative test shows that a different error is returned without a retry. The test hook can only produce the matching error, and the check itself is simple to read.
4. Not blocking. `platform/private_directory.rs:796-804`: the three attempts run back to back with no delay. Only the gate runs show whether this removes the real flake; the unit test simulates the refusal.
