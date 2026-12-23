## RESULT REV-CX-M06-T11
status: done
summary: verdict: changes-required
  reviewed: 07c87b9
  Independent Codex review of both Claude-authored commits completed; no previous review had occurred.
  Read-only sandbox prevents findings.md and progress.md writes; findings are provided below.
changes: none
verification: PASS frozen HEAD, clean worktree, git diff --check 1e08acf...07c87b9, verify-repository-layout.py, verify-provenance.py, verify-name-policy.py --strict and verify-own-code.py (zero markers). No builds or tests run.
risks: Static review; author-reported failing-first results not independently reproduced.
questions_for_g: none
### Findings

Code paths below are relative to hub/.

1. **Blocking - ownership-free destinations can report success for a replaced publication.** `src/storage/data_recovery/encrypted_backup/retention.rs:425` skips the final integrity/name check for `EncryptionOnly`; line 192 also skips detection of changes during authentication. After the reader opens the genuine final file, another destination writer can replace its directory entry with garbage. Authentication completes against the displaced open file, its manifest and length match, and success records a generation whose published pathname now contains invalid bytes.
   **Required fix:** retain post-read stability and final-name binding checks on these destinations too. Where inode information is unreliable, establish equivalent content-bound evidence or refuse success when that cannot be established. Add replacement-during-read-back and same-length mutation regressions.

2. **Blocking - the staging lock does not protect subsequent pathname operations.** `src/storage/data_recovery/encrypted_backup.rs:1697` changes permissions through the pathname after checking the locked directory. Member creation at line 1781, final publication, and sweeping at line 1722 also resolve pathnames independently. An actor able to rename entries in the restore parent can move the locked staging directory and substitute another directory or a link. Writes and publication can then operate outside the locked object; sweeping can delete a substituted directory without holding its lock. The original plaintext tree can remain behind.
   **Required fix:** bind creation, writes, cleanup and publication to the held parent/staging objects, with protected namespace operations and ownership/access admission. Claim and verify a stale directory before removing it. Test staging-root and ancestor swaps during extraction, before publication and between sweep inspection and removal, including an active concurrent restore.

3. **Blocking - retention can delete the previous good generation before detecting a damaged newest generation.** `src/storage/data_recovery/encrypted_backup/retention.rs:776` checks kept generations before the removal hook and before `remove_candidate` authenticates the entire deletion candidate. With `keep=1`, truncate the newest file at `rotate_remove`: the previous good file still authenticates and is unlinked at line 885. The new final check then returns `invalid_publication`, leaving neither generation usable, while claiming that nothing older was removed.
   **Required fix:** revalidate the kept generations after candidate authentication, immediately before destructive unlink, and preserve the candidate on doubt. Ensure any post-pruning error reports accurately. Add this exact hook regression and assert that the previous generation still verifies.

4. **Blocking - failed interruption cleanup is silently treated as successful cleanup.** `src/storage/data_recovery/encrypted_backup.rs:1708` discards directory-listing errors, skips failed lock/open inspections, and ignores `remove_dir_all` failure at line 1722. An interrupted owned staging tree that cannot be removed remains in plaintext while the next restore can complete successfully. The current test covers only successful removal.
   **Required fix:** return and propagate cleanup failures, distinguish an actively locked restore from an inspection failure, and stop before extracting more plaintext when abandoned staging remains. Test listing, inspection and removal failures, followed by successful recovery.

5. **Blocking - pre-change interrupted encrypted restores are never cleaned.** `src/storage/data_recovery/encrypted_backup.rs:1644` recognises only the new encrypted-restore prefix. Interrupted encrypted restores produced before this change use `.teslatlas-data-recovery-<uuid>.staging`, so every subsequent restore ignores their plaintext residue. The author's notes acknowledge this exception, but the block requires interrupted staging to be cleaned at the next start.
   **Required fix:** provide safe recovery of the older staging namespace, using shared restore exclusion or another reliable way to distinguish abandoned directories from active directory-format restores. Add a legacy-leftover regression and prove that active restores are preserved.

6. **Non-blocking - the added full authentication pass ignores cancellation.** `src/storage/data_recovery/encrypted_backup.rs:1059` passes no cancellation signal into publication authentication. Once publication starts, the added full archive read and key derivation cannot observe the request's cancellation flag. `BackupScheduler::stop` waits for that work through its thread join, potentially delaying shutdown substantially on a large or slow destination.
   **Required fix:** carry cancellation through read-back and check it between chunks/members, before retention. Test cancellation during publication authentication, preservation of the previous generation and release of the scheduler slot.

Other acceptance observations:

- The publication gate and pack pins are released before the new authentication pass. No store transaction spans that pass. The scheduler retains its single-run slot throughout the operation, preventing the next scheduled run from overlapping.
- The changed older tests strengthen the expected failure result and broaden leftover detection; no weakened test was identified. New tests omit the races and cleanup failures above.
- This diff does not worsen the findings recorded in REV-CX-M06-T08, REV-CX-M06-T09 or REV-CX-M06-T12.
- No apparent copied/adapted implementation or new third-party attribution marker was found. No TeslaMate source was opened.
