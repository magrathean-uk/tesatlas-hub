## RESULT REV2-CL-M09-T19b
status: done
summary: verdict: approve
reviewed: 4734dfa1
B1, B2 and S1 to S8 are all fixed at 4734dfa1. The repair introduced no blocking or should-fix defect. There are five notes.
Findings are in ~/dev/source/teslatlas-service/.plan/work/REV2-CL-M09-T19b/findings.md.
changes: .plan/work/REV2-CL-M09-T19b/findings.md (workspace plan folder), hub .plan/work/REV2-CL-M09-T19b/progress.md
verification: none (read-only review; no build, test, git write or network)
risks: Tesla's 2xx wire shapes were not re-checked offline (any other shape is still refused, never reported as success); hyper/rustls transport copies are not wiped
questions_for_g: none
### Findings
- B1 fixed (src/auth/fleet_keys.rs:108-120). `secrets/` is created and the parent synced, then the exclusion barrier runs (Verified required on macOS, same rule as credential_keys ensure_backup). Only after that come the lock, the sweep and the create or read. A refusal writes no key and exports nothing; test :518 checks this.
- B2 fixed (src/api/fleet_api/partner.rs:417-441). A non-2xx answer is 429 OverLimit or its status class. No provider text is parsed. Ok is returned only after the read-back at :239. AlreadyRegistered is never produced.
- S1 fixed (src/api/fleet_api/partner.rs:392-415). The registered point must equal the Hub's (130-character `04` hex, case-insensitive). Otherwise the result is PublicKeyMismatch or the status class.
- S3 fixed (src/api/fleet_api/partner.rs:332-340, :397-438). Unknown answers on the registration send and the read-back give Response1xx to 5xx. An oversized body also maps to its status class (:278-284).
- S2 fixed (src/auth/fleet_keys.rs:262-281, :139-172, :216-243):
  - New keys: written under a UUID staging name, file barrier, rename, then directory barrier.
  - Crash before the rename: the staging file is swept under the lock on the next run.
  - Crash after the rename: the reuse path syncs the file and the directory before export.
  - Empty, torn, oversized or non-P256 files: refused as fleet_partner_key_invalid and left unchanged.
- S4 fixed (src/api/fleet_api/partner.rs:207-213). Token endpoint: 400/401 auth, 408 and 5xx Transport, 429 OverLimit; a timeout stays Timeout.
- S5 fixed (src/api/fleet_api/partner.rs:206, :225, :238). All three sends use PermitKind::Request; gate.rs:194-202 gives the grace only to TokenExchange.
- S6 fixed. Each named test can fail for its fault:
  - Barrier order: src/auth/fleet_keys.rs:427.
  - Production endpoints for all three regions: src/api/fleet_api/partner.rs:631.
  - Redaction: :663. Key mismatch: :876.
  - Window cut during each send: :934. Under TokenExchange it would end in Timeout, not WindowClosed. Cut between sends: :967.
  - Torn keys, refusing exclusion, failed directory barrier: src/auth/fleet_keys.rs:337, :518, :553.
- S7 fixed:
  - Request side: the form is pre-sized to its worst case and handed over as a wiping-owned body (src/api/fleet_api/partner.rs:180-205); credentials are dropped before the first send.
  - Token and header: token fields borrow the wiping body (:307); the bearer header is exact-sized, wiping and sensitive (:322).
  - Response body: pre-sized to the 16 KiB cap (:371).
  - Key encodings: pre-sized and wiping on both read and create.
  - Leftovers: rcgen's internal copies are documented.
  - The full-size allocation claim holds.
- S8 fixed (src/auth/fleet_keys.rs:125-131). A losing lock create returns Busy; test :614.
- PEM bytes: the markers are assembled with concat! and the bytes on disk are unchanged. Test src/auth/fleet_keys.rs:323 compares the stored file byte for byte with rcgen serialize_pem, which the pre-repair code wrote with.
- fleet_credentials.rs: only the authorised lines changed (mapping arms :283 and :299-303; tests :1310 and :1333-1336).
- N1: a torn key left by an unreleased dev build gets the message "not a P-256 key" with no recovery step.
- N2: AlreadyRegistered, PublicKeyUnreachable, Registration and InvalidResponse are now never produced. The comment at src/auth/fleet_credentials.rs:382 and the mapping at :411 are stale.
- N3: a backslash anywhere in the token answer is refused as response_2xx. This is a refusal, not a leak.
- N4: the transport's unwiped copies are recorded in interface.md but not in the partner.rs module doc.
- N5: Tesla's 2xx answer shapes were not checked offline; any other shape fails with its status class.
