# M02-T01 manager rulings after two review rounds

- Source: REV-M02-T01 round 2 (`.plan/work/REV-M02-T01/result.md`) against design.md at workspace commit b98d85f (sha256 007cd90c98c7f7a799a51713a9b0d07a75c01df6edd93eb033861a8e948bb2aa).
- Effect: these rulings amend design.md and bind M02-T02 to T10. Where they differ from design.md, they win.
- Clean-room: they quote no code.

R1 Grant digest (N1, R18)
- The grant body carries no ledger digest.
- The canonical body is: issuer id, sequence number, host id, start, hard expiry, approver G, reason and trust epoch. The issuer signs its canonical encoding.
- Each ledger entry holds the sequence number, the body digest and the previous entry's digest (a hash chain).
- A Hub accepts a grant only when the signature is valid, the approver is exactly G, the host is its own, the sequence is above its consumption anchor (R3) and the length is within the ceiling.
- Tests: round trip; tampering with each field; a valid body re-signed with a different key.

R2 Issuer atomicity and ledger identity (N2, R23)
- One canonical ledger path, with no path argument: `~/dev/machine/records/teslatlas/hub-evidence/window-issuer/` on the internal drive, mode 0700.
- Issuance holds one exclusive lock from the overlap check through append, fsync, signing and publication.
- After each issuance, the ledger head digest and sequence are pinned in the login keychain. A ledger whose head neither matches nor extends the pin refuses issuance; this is the rollback detection.
- The issuer key stays in 1Password, read through op-cached at issuance (each issuance is a G gate anyway).
- A reservation entry is appended and synced before signing. If publication fails, the reservation keeps blocking overlaps until an explicit void entry.
- Tests: two concurrent issuers; a copied older ledger; a failed publication.

R3 Consumption rollback (R20)
- Each Hub keeps a consumption anchor (the highest consumed sequence and the trust epoch) in the login keychain, outside the data directory and outside every backup.
- A grant at or below the anchor is refused, even after a valid older state-and-ledger pair is restored.
- Test: a valid-prefix rollback of the data directory.

R4 Bounded common clock (flag on ruling 1)
- At window open and every 5 minutes inside a window, the Hub measures its clock offset against an NTP server. No Tesla endpoint is involved.
- It refuses to open, or closes, when the offset exceeds 30 seconds or cannot be measured.
- The issuer keeps at least 10 minutes between grants for different hosts.
- Tests: injected offsets and an unmeasurable offset.

R5 Operator path (R10, N3)
- Tesla code exchange and vehicle discovery run only inside the service that holds the window authority.
- `setup`, sign-in and discovery commands forward bounded code material to the running service over the local control channel. They never take the data-directory lifetime lock themselves.
- With no service running, they refuse before any network access.
- T10 owns this path and its files, and proves it in `tests/cli_admission.rs`.

R6 Compilation between tasks (N4)
- T02 leaves refusal-only shims for the raw-token setup entry points that `dispatch.rs` still calls. T10 removes those shims when it rewires `dispatch.rs`.
- Every task's commit passes `cargo check --locked`.

R7 Mac app task T08 (R31, R35)
- T08 also owns `OnboardingWindowControllerEntryTests.swift` and `OnboardingWindowControllerOwnerTests.swift`.
- Its tests prove that:
  - the Mac app never reads the source key variable, transports it or writes a key file;
  - guided and manual history import complete without the key;
  - sign-in accepts only the code-exchange path.

R8 `window_resume` scope
- M02's `window_resume` proves resume, expiry, clock-rollback and handback-record semantics.
- Row-level catch-up with no gap or duplicate is proven by M03-T04 (`import_seam`), as design.md 2.10 proposes.

R9 Policy (G, 9 November 2026, DEC-036 item 2)
- The strict rule is final: no Tesla traffic outside a G-approved window, including setup discovery, Fleet setup and the Hub's own token refresh. A lapsed own login is renewed inside the next window.
- design.md section 8's alternative (refresh allowed outside windows) is not adopted.
