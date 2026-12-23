## RESULT REV-M02-T10
status: done
summary: verdict: changes-required
reviewed: aac92c4
Review complete. The read-only sandbox rejected saving findings.md; findings are supplied inline under the brief’s fallback.
changes: none
verification: PASS frozen commit/base and clean worktree checks; PASS git diff --check main...aac92c4. No builds or tests. Required clean-development doctor reported a dead/unverifiable lifecycle-lock owner; no repairs attempted.
risks: Findings are static code traces, not executed reproductions.
questions_for_g: none

### Findings

1. **Blocking - subsequent collector runs cannot reopen credentials.** [macos_service.rs:708](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/application/main/macos_service.rs:708) constructs the credential runtime again for each window or restart, sharing the original store and admission. Their credential-taken flags reset only under `cfg(test)` in `hub_user_process.rs:20` and `credential_pairs.rs:454`. After the first run exits, subsequent runs fail `CredentialConnectionTaken`, even with a valid new grant. Recovery also consumes this admission. **Fix:** retain and share one service-lifetime vault, or safely release and reacquire both production capabilities after closure.

2. **Blocking - service-only recovery conflicts with TLS startup.** [dispatch.rs:470](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/application/main/dispatch.rs:470) requires a running service for credential recovery. TLS startup generates a new cursor key when a data-only restore lacks one (`api/server.rs:1099`). Recovering the original key then fails `SecretsAlreadyExist` (`credential_recovery.rs:849`). **Fix:** provide a recovery service state that restores keys before generating keys or signing/publishing data, then initialise the API with the recovered key.

3. **Blocking - a local process can replace the issuer and authorise collection.** [authority.rs:215](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/runtime/operator/authority.rs:215) accepts an unsigned replacement trust document through the socket without operation authentication. Any process under the Hub user’s UID can install its own key with a newer epoch while Closed, then submit its own signed grant with a sequence above the anchor. G’s issuer key is unnecessary. Directory permissions only separate accounts. **Fix:** require owner-authorised bootstrap and authenticated issuer rotation, such as a rotation signed by the pinned issuer. Peer UID checks alone do not address this scenario.

4. **Blocking - restore admission races window opening.** [admission.rs:150](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/runtime/operator/admission.rs:150) checks Closed before acquiring the shared lock. Pause restore after that check, complete `window open`, then resume restore: the opener has released its exclusive lock, so restore acquires its shared lock and proceeds while Open. An absent window directory returns without any lock. **Fix:** acquire a stable shared lock before inspecting state and retain it throughout the operation, including first-use cases.

5. **Blocking - observation bypasses periodic window supervision.** [dispatch.rs:1111](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/application/main/dispatch.rs:1111) runs observation directly after resuming the authority; its next `tick()` occurs only after observation ends. A long observation therefore continues after NTP becomes unavailable or the clock becomes invalid, until the gate’s expiry bound. **Fix:** supervise observation throughout its lifetime, perform periodic clock checks, and complete Closing and handback after releasing the collector lease.

6. **Blocking - slow requests obstruct early close and shutdown.** [channel.rs:254](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/runtime/operator/channel.rs:254) applies an idle timeout while reading to EOF on the sole channel thread. A client sending small fragments before each timeout can occupy it for hours, blocking `window close`. Shutdown synchronously joins that thread at line 348. A raw recovery request can also pass `recovery_key_file: "-"`, reaching the service’s stdin reader. **Fix:** enforce an absolute request deadline, interrupt active requests during shutdown, and reject stdin sentinels and relative recovery paths in the service. Hard expiry still bounds Tesla traffic.

7. **Blocking - an impostor listener defeats admission before secret reads.** [channel.rs:177](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/runtime/operator/channel.rs:177) treats a successful connection as proof the service runs. With serve stopped, another process under the same UID can bind the expected socket. The CLI then reads setup stdin (`dispatch.rs:348`) and forwards the authorisation code and PKCE verifier to that listener through a second connection. **Fix:** authenticate the admitted resident service before reading input, then exchange material over that authenticated connection.

8. **Blocking - missing configuration bypasses the restore fence.** [dispatch.rs:414](/Volumes/4TB/dev/worktrees/hub/M02-T10/src/application/main/dispatch.rs:414) skips admission when the selected configuration is absent. While the real service has an Open window, `--config ABSENT_PATH restore-data --source VALID_BACKUP --destination NEW_DIRECTORY` proceeds. Selecting a Closed configuration for another directory similarly checks a different authority. **Fix:** bind restore admission to the active host collection authority; permit configuration-free recovery only after proving no active collection claim exists.

Rule 1: no suspicious copied/adapted code or external-project attribution markers were identified in the additions. Standard SPDX headers remain. TeslaMate source was not opened.
