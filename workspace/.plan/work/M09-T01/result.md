# M09-T01 result: the real TeslaMate token row decrypts with the Hub module as it was

Date: 16 November 2026. Input: the owner-approved bundle (DEC-174), one row of `private.tokens` (both columns bytea), source TeslaMate 4.4.0. No secret value appears here or in any other file this task wrote. No network call was made with the values.

## Outcome

Both columns (refresh and access) authenticate and decrypt with the Hub's existing layout in `src/auth/source_token_envelope.rs`, unchanged. The takeover works as designed; no module correction was needed.

## The layout that works (as in the module)

- Key: SHA-256 of the exact `ENCRYPTION_KEY` bytes (UTF-8, no trimming), used as an AES-256 key.
- Envelope, in order: type byte `0x01`; tag length byte `0x0a`; tag `AES.GCM.V1` (10 bytes); IV 12 bytes; GCM authentication tag 16 bytes; ciphertext (rest).
- Cipher: AES-256-GCM, associated data the ASCII bytes `AES256GCM`.
- Plaintext: the bare UTF-8 token text (no wrapping, no serialisation).

## Provenance

- Envelope framing: the public Cloak documentation, page `Cloak.Ciphers.AES.GCM` (cloak v1.1.4, https://cloak.hexdocs.pm/Cloak.Ciphers.AES.GCM.html; hexdocs.pm/cloak redirects there). It documents the header as key tag (type, length, value), IV, 16-byte ciphertag, then the ciphertext, and that the IV is random per encryption.
- That page does not state the IV length, the associated data or how the application derives its key; `Cloak.Tags.Encoder` has no published page (404). Those three items (12-byte IV, `AES256GCM`, SHA-256 of the key string) are the module's existing choices, and the real row confirmed them: AES-GCM authentication passes only when all of them are right.
- No TeslaMate source was opened, fetched or adapted. Inputs were the database schema, the bundle and the public Cloak page above.
- Recorded in the module doc comment on branch `task/M09-T01-decrypt-proof`.

## Variants tried

1. The module's layout as it stood (above): refresh decrypt ok, access decrypt ok. No other variant was needed or tried.

## Non-identifying token facts (Python mirror, `proof.py`)

| | refresh | access |
|---|---|---|
| decrypt | ok | ok |
| plaintext length | 991 | 1082 |
| kind | JWT | JWT |
| header | alg RS256, typ JWT | alg RS256, typ JWT |
| `iss` host | auth.tesla.com | auth.tesla.com |
| client (`azp`/`client_id`) | absent | `ownerapi` |
| `aud` | 1 entry, not the owner API | 2 entries, includes `https://owner-api.teslamotors.com/` |
| scopes | `offline_access`, `openid` | `email`, `offline_access`, `openid` |
| `iat` | 2026-11-16 20:01:44 UTC | 2026-11-16 20:01:44 UTC |
| `exp` | 2027-02-14 20:01:44 UTC (90 days) | 2026-11-17 04:01:44 UTC (8 hours) |

`sub`, email, `jti` and token text were never printed.

## Expiry for the Hub

Yes. The access token is a JWT with a numeric `exp` (8 hours after `iat`), which the Hub's existing `parse_jwt` reads; it can serve as the stored expiry as the design says (A.2 step 5). TeslaMate refreshed this pair at 20:01 UTC today, so the pair was fresh when fetched; at takeover time it will usually be older, and the design's "due for refresh immediately" rule covers that.

## Client match

Yes. The access token's `azp` is `ownerapi`, the same name as the Hub's `OWNER_CLIENT_ID` (`src/auth/credential_sign_in/owner_client.rs`), and its audience includes the owner API. The refresh token carries no client claim, which is expected for a Tesla refresh JWT.

## Note for the design

The refresh token is itself a JWT (991 bytes, 90-day `exp`), not an opaque string. It passes the Hub's refresh grammar (VSCHAR) and the 16 KiB cap with room.

## Rust proof

- Branch `task/M09-T01-decrypt-proof` in `/Volumes/4TB/dev/worktrees/hub/M09-T01`; ignored test `real_source_row_decrypts` in the module's tests, reading the bundle path from `TESATLAS_SOURCE_TOKEN_PROOF_BUNDLE`. It asserts decryption, the access token's b64token grammar, JWT form, pinned global issuer and `exp`, and the refresh token's VSCHAR grammar, with fixed assertion messages only.
- Commits: `36b01a50` (test and provenance note), `e5984cb8` (provenance line reworded so the name policy passes: `verify-name-policy.py --strict` exit 0, uncovered 0). Branch head `e5984cb8426127bde3e67dc24912f47e6cb4628e`. Not pushed or merged.
- Job folder: `/Volumes/4TB/dev/jobs/teslatlas-service/hub-M09-T01-proof`. Passed: slot acquired after 1150 s, `.done` exit=0 at 2026-11-16T21:02:25Z, `test result: ok. 10 passed; 0 failed`, including `real_source_row_decrypts` on the real bundle. The only warning is the linker's unrelated `__eh_frame` size notice.
- Deviation from the milestone text: the brief placed the test inside the module (`--lib`), not in `tests/source_token_live_row.rs`, and it reads one bundle file rather than separate key and value files. The milestone's verify command should be updated to the job command above.
