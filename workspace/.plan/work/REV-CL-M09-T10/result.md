## RESULT REV-CL-M09-T10
status: done
summary: verdict: changes-required
reviewed: c7e00e1d
2 blocking defects, 8 should-fix items, 5 notes. Full detail with sequences and fixes: .plan/work/REV-CL-M09-T10/findings.md (workspace).
The window gate, domain handling, public PEM format and error redaction hold up. Durability after a crash, backup exclusion and the success mapping do not.
changes: .plan/work/REV-CL-M09-T10/findings.md (workspace); hub/.plan/work/REV-CL-M09-T10/progress.md
verification: none (read-only review: no build, no test, no network; Tesla's documentation was not re-fetched, and statements about its wire answers are marked unverified)
risks: B2, S1 and S3 depend on Tesla's real error and answer shapes, which no recorded source covers; the fix should confirm through Tesla's public_key check rather than guess more shapes
questions_for_g: none
### Findings
B1 src/auth/fleet_keys.rs:57,112-127 - the library creates secrets/ and writes the private key without the Time Machine exclusion that credential_keys.rs:512-523 and :671 and credential_vault.rs:390-399 require before a secret is published. Sequence: a fresh data directory where the vault never opened writable (the T-B5 "Save public key" step comes before sign-in) -> key written -> Time Machine backs it up. The claim at :49-51 is true only of the Hub's own backup.
B2 src/api/fleet_api/partner.rs:311-328 - a 400/409/422 whose code or description contains "domain already registered" returns Ok(AlreadyRegistered) with no proof that the registration belongs to this app or key. The codes and texts are invented. Sequence: the domain is held by another app -> 409 -> reported as success -> every later Fleet call fails as unregistered.
S1 partner.rs:295-307 - a 2xx is accepted on the domain echo alone and the registered key is never compared. Sequence: after a restore the domain still serves the old PEM -> Registered, but the Hub's key is not the one Tesla holds.
S2 fleet_keys.rs:116-121,78,96-110 - the key is created under its final name before it is written, and the reuse path exports with no barrier. A crash leaves an empty or torn file and a permanent fleet_partner_key_invalid; a later power loss can lose a key that was already exported. The c7e00e1d fix is incomplete.
S3 partner.rs:329-339 - the key-not-found and over-limit matches use invented shapes; Tesla's reported "Public key download failed" answer would map to the generic fleet_partner_registration_failed.
S4 partner.rs:152-158 - a token-endpoint 5xx or 408 is reported as fleet_partner_auth_failed, so the user is told their credentials are wrong.
S5 partner.rs:151 - the partner token is asked with the TokenExchange permit, which gets grace time and is not cut at window close (gate.rs:88-93,198-203). Use Request.
S6 tests: fleet_keys.rs:251-266 does not pin the barrier order; partner.rs:372-385 overwrites the URLs, so the per-region endpoints are never tested; the redaction asserts at :537 and :615 cannot fail; no tests for torn keys, a window cut during a send, a refusing exclusion or a key mismatch.
S7 partner.rs:134-148,173,264-277; fleet_keys.rs:105,113 - copies of the secret, token and key are left unwiped (form growth, to_vec body, header, rcgen DER).
S8 fleet_keys.rs:64-66 - a race between two first-time callers on the lock file returns fleet_partner_key_storage instead of Busy.
Notes: the public PEM is SPKI on prime256v1 and the same on every call; every send asks the gate immediately before it goes, the second send asks again, and production fails closed with no retries; the domain only ever goes into an escaped JSON body; the token request form and regional hosts are correct; private key file handling (0600, O_EXCL, NOFOLLOW, never overwritten) is otherwise sound.
