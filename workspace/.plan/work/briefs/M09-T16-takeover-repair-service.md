# Brief M09-T16 - the one repair of the take-over path, service side (Rust)

## Context
- Repository: the Hub. Your worktree is the working directory, on a new branch cut from `task/M09-T04-takeover-verb` at c9d7b32b (tasks M09-T01 to M09-T04).
- The review to address: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-TAKEOVER/findings.md` (GPT-6 Astra; five blocking, three should-fix, five notes). This is the one repair; one yes or no from the reviewer follows. Close every item that is yours, or say exactly why not.
- A second writer repairs the Mac app in parallel on `task/M09-T05-migration-app-path` (Swift: B2, B3, B5 app side, S1, S2, S3). The two of you meet at the interface below. A third writer is finishing M09-T15 (finding the cars after a take-over) on a sibling branch cut from the same commit, in `src/auth/credential_sign_in/discovery.rs`, `src/runtime/operator/channel.rs`, `authority.rs`, `cli.rs`, `src/application/main/dispatch.rs` and the collector start path: stay out of those files except for the smallest edit an item below needs, and list each such edit.
- Export RUSTUP_TOOLCHAIN=1.98.1 in every job script and print `cargo --version`. Heavy commands go through hostload with `--wait 14400`: wait for the slot, never give up on it, never build outside it. Long commands run under run-job.

## The lead's rulings
- B1 is not a code defect. The brief the lead gave the reviewer stated the envelope order wrongly. The module's order (header, 12-byte IV, 16-byte tag, then the ciphertext) is the one the Cloak library documents publicly and it authenticated both columns of the owner's real row (`/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T01/evidence.md`). Do not change the parser. Do add what the reviewer asks for at the end of B1: one fixed vector produced by an implementation other than this crate (for example the Python that M09-T01's proof used), with an obviously synthetic key and token, committed with the script that made it, and a test that decrypts it. Do not open TeslaMate's source code.
- B3, B4 and B5 are accepted as written. B2 is accepted; its service part is yours.

## The interface with the Mac app (write it down first)
Before any code, write `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T16/interface.md`: at most one page, exact JSON keys, values and exit codes. The app writer reads it. It must contain at least:
1. `status` JSON, `legacyCredentials` object (camelCase keys, as today): a new key `refreshProgress` with exactly one of `"none_sent"` (no refresh has been sent for this login since it was stored), `"attempt_recorded"` (a send was recorded and neither a successor nor a refusal is stored yet), `"completed"` (the Hub has stored at least one successor), `"sign_in_required"` (refreshing has stopped: rejected, or sent with an unknown outcome), or JSON null when no login is present. It is derived only from durable facts (the attempt fence, the successor generation, the auth stop), never from a clock comparison.
2. `take-over-source-token` when the owner slot already holds a taken-over login: when the stored login is the same one the source row holds (compare by the stored fingerprint, never by printing or logging a value), exit 0 and print the usual report with `"status":"already_taken_over"` and the current `refreshProgress`; otherwise `slot_occupied` as today. Nothing is written in either case.
3. The route for B2: how a Hub with imported history and no login reaches a working Tesla sign-in (which verbs, in which order, what the service must be doing, what each prints). Design the smallest route that reuses the existing owner sign-in, and say what the app must call.

## Task
1. B1: the independent vector and its test (see the ruling).
2. B3, service side: item 2 of the interface, with tests for: the same login already taken over (exit 0, nothing written), a different login in the slot (`slot_occupied`), and a crash after the vault commit followed by a second run.
3. B4: a start after sign-out, stop, and take-over of a different unspent pair must be admitted. Recognise a proven replacement generation at the take-over or start boundary without clearing unrelated refusals and without weakening the unresolved-refresh fences. Add the regression case the reviewer describes (a store that was signed out, cleared, then taken over, then production start admission).
4. B5, service side: item 1 of the interface, with tests for each of the four values and for null.
5. B2, service side: item 3 of the interface, implemented and tested: a credential-empty Hub with imported history can be brought to the point where the owner signs in, and after sign-in it starts.
6. Keep what the review confirmed (notes N1 to N5): no key or token in arguments, the environment, logs, reports or files; the read-only source connection; one transaction for the pair; every other origin refused.

## Verify
- `cargo check --locked --tests`; `cargo test --locked --lib` filtered to source_takeover, source_token, credential_vault, credential_pairs, credential_sign_in, legacy_auth and launch_agent; `cargo test --locked --test cli_admission`; `cargo test --locked --bin tesatlas-hub source_takeover`; Clippy with `-D warnings`; `python3 scripts/verify-repository-layout.py`; `python3 scripts/verify-name-policy.py --strict`; `python3 scripts/verify-provenance.py`.
- Known and not yours: on this base two auth tests (ct062_data_backup, ct062_admitted_open) fail because of a fixture the rename branch has since repaired. Do not merge the rename branch.

## Constraints
- No Keychain call of any kind on this Mac (never run `security`). No Tesla traffic: tests use the stub. Install nothing; no launchctl for the Hub's labels (the Hub installed here is collecting for the owner).
- Commit after every step that compiles, with conventional messages. Never push, merge or switch branches.
- A small edit in a neighbouring file that an item needs is yours to make without asking; list each one. Do not stop on a file-list question.
- No time estimates. UK English, no em dashes.

## Done when
- `interface.md` exists and matches the code, items 1 to 5 are closed with their tests, the verify list passes, and the RESULT names the head and, per review item, what closed it (path:line).
