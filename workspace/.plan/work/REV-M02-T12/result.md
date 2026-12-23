## RESULT REV-M02-T12
status: done
summary: verdict: changes-required
reviewed: de23ee9
Four blocking findings. The read-only sandbox prevented writing findings.md and progress.md; findings are supplied below.
No copied/adapted-code or attribution markers found in the added diff. TeslaMate source was not opened.
changes: none
verification: PASS - frozen hub diff and source-path inspection using git diff and git show. Auxiliary Python probe could not start because shell temporary-file creation was denied. No builds or tests run.
risks: Replay protection remembers only the last 256 code digests and resets on process restart; runtime behaviour was not independently exercised.
questions_for_g: none

### Findings

1. Blocking - The forwarded setup command rejects the required redirect.
   `src/auth/credential_sign_in/owner_client.rs:22` fixes the redirect to `tesla://auth/callback`, but `src/application/main/dispatch.rs:295` accepts only HTTPS or loopback HTTP. Consequently, the required URI fails before reaching the backend; any URI admitted by that parser is rejected by the new exchange. The new binary tests bypass this parser at `src/application/main/credential_sign_in_exchange_tests.rs:21`.
   Required fix: validate setup input against the shared owner redirect constant and add coverage through the forwarded command's input parser.

2. Blocking - Re-sign-in cannot work while the collector holds the vault.
   `src/application/main/dispatch.rs:478` opens another credential vault. The running collector already holds one through its manager (`src/collection/collector/terrain.rs:167`), and vault admission rejects the second open with `CredentialConnectionTaken` (`src/auth/credential_vault.rs:313`). Setup therefore fails before exchanging the code during an otherwise valid Open window.
   Required fix: coordinate collector quiescence and custody of the single admitted vault, preserving refresh exclusivity and refreshing cached credential state afterwards. Cover setup with an active collector.

3. Blocking - Persistence errors can leave partial sign-in state.
   `src/auth/credential_sign_in/exchange.rs:238` begins a persisted binding, then propagates subsequent failures without cleanup. `begin_sign_in` commits the binding before its fallible barrier (`src/auth/credential_vault.rs:781`); storage can then create a keyring before later failures, or commit the pair before its final barrier fails (`src/auth/credential_vault.rs:824`). Aftercare at exchange line 244 can also return an error after the pair is stored. This contradicts the required failure invariant.
   Required fix: make persistence failure-safe for attempt-created bindings and keys, preserve existing credentials, and distinguish committed success from aftercare failure. Add fault-injection checks at binding, key-publication, commit-barrier and aftercare boundaries.

4. Blocking - The exchange releases its window guard before durable persistence.
   `src/auth/credential_sign_in/exchange.rs:223` drops the permit before validation and storage. If the window closes during the request, the supervisor can then observe no exchange in flight and finish closing (`src/collection/window/supervisor.rs:129`), releasing the host claim while setup still persists credentials. Design section 2.7 requires Closing to cover exchange persistence.
   Required fix: retain the exchange guard through durable persistence or final refusal, respecting the existing grace limit. Add a close-during-exchange test with persistence paused and verify that handback cannot complete prematurely.
