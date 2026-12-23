# Brief REV2-CL-M09-T19b - yes or no on the repaired Fleet partner library

## Context
- Repository: the Hub. Your working directory is a detached checkout at the frozen commit `4734dfa1` (branch `task/M09-T19b-fleet-repair-library`). This round covers the repair only: `git diff 55e7a814..4734dfa1` (one commit: `src/api/fleet_api/partner.rs`, `src/auth/fleet_keys.rs`, and ten lines in `src/auth/fleet_credentials.rs`). Read-only: do not edit, build or test.
- You are the independent reviewer of this part: GPT-6.1 (Codex) wrote the library and its repair. The review it answers was written by an earlier Claude reviewer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M09-T10/findings.md` (B1, B2, S1 to S8, five notes).
- What the repair was told to do: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19b-fleet-repair-library.md` and its second run's `M09-T19b-fleet-repair-library-r2.md` beside it. The writer's records: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19b/notes.md` (path:line per item), `interface.md`, `evidence.md`. Claims to be checked, not trusted.
- Another writer is repairing the rest of the Fleet service on a sibling branch; how the library is called is judged there. The lines in `fleet_credentials.rs` are in scope only as the mapping of the library's new refusals.
- Reported executing results at 4734dfa1: `cargo check --locked --all-targets`; library tests fleet_partner 22 of 22 and fleet_keys 12 of 12; `--test cli_admission` 15 of 15; Clippy with -D warnings; layout, strict naming and provenance gates; the commit hook's secrets scan passes.

## Task
1. For each of B1, B2 and S1 to S8: fixed or not at 4734dfa1, with path:line.
2. Look hardest at:
   - B1: the Time Machine exclusion really precedes the first byte of the private key on every path, including a fresh data directory, and a refusing exclusion writes no key and exports nothing;
   - B2, S1, S3: success is reported only after the key Tesla holds for the domain has been read back and equals the Hub's; every answer shape the code does not know becomes a plain failure by status class; no path is left that reports "already registered" or "registered" without that read-back;
   - S2: the staged write, the barriers and the rename; what a crash leaves at each point; how an empty, torn or foreign key file from an earlier build is handled, and that the reuse path cannot export a key that is not durable;
   - S5: the permit kind for the token request and for each later send;
   - S7: the wiping of the form, the request body, the bearer header, the response body and the key's encodings, on success and on every failure, and whether the full-size allocation claim holds;
   - the PEM written to disk: its bytes are unchanged by the reshaping of the marker lines (the hook fix), and a test pins them;
   - S6: the new tests can fail for the fault they are named for.
3. Name a new defect only where the repair itself introduces one.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CL-M09-T19b/findings.md`.

Blocking means: a secret or token can leak, be lost or be used outside its rules; anything reaches Tesla outside a window; the private key can leave the secrets directory or enter a backup; or registration can report success when the domain is not registered with the Hub's key. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, no tests, no git writes, no network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one yes or no for the library. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 4734dfa1`.
