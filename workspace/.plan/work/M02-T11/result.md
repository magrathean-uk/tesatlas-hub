## RESULT M02-T11
status: done
summary: Round 2 fixes the blocking finding in REV-M02-T11. channel.rs shares one peer check, verify_peer (owner uid plus the same Hub executable), between the CLI and the service.
  The service runs it in serve_one on every connection before reading the request. Anything else gets peer_unauthenticated and the handler is never called. CLI behaviour is unchanged.
  Commits 16879e7 (fix), 8d48ef7 and b88e2e9 (tests). Evidence: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T11/evidence-round2.md
changes: src/runtime/operator/channel.rs, src/runtime/operator/authority.rs (doc comment only), src/runtime/operator/tests.rs
verification: hub@b88e2e9 under run-job /Volumes/4TB/dev/jobs/hub-M02-T11-r2-verify-c (umask 022, HEAVY_BUILD_SLOT=hub, 1.98.1, 3 jobs, 3 threads): cargo test --locked --lib refused_credential_purge pass (8); cargo test --locked --lib collection_window pass (49); cargo test --locked --test cli_admission pass (8). cargo check --locked --tests pass. No job left running.
risks: No test runs the real serve binary with the real CLI binary against it (needs the keychain and network time); "the real CLI still works" rests on the same client code (channel::forward and connect, as run_forwarded uses) tested in-process, plus cli_admission passing unchanged.
  The new tests start /usr/bin/nc as the unrelated owner process; they need nc -U, which macOS provides.
questions_for_g: none
### Findings
- Unrelated owner process sends purge with confirm (and the listing): refused, nothing removed: refused_credential_purge_an_unrelated_owner_process_is_refused_and_nothing_is_removed
- Same for window verbs (close, status, trust, open, setup): refused, window stays Open, supervisor not woken: collection_window_operator_channel_refuses_an_unrelated_owner_process
- The Hub's own command still works: both tests then purge or close through the same channel; all existing collection_window forwarding tests and cli_admission pass
