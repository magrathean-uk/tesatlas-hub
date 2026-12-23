## RESULT EXPL-M02-T13-F1
status: done
summary: A late write stays local: it sends nothing to Tesla and cannot race the collector, but no rule bars it. Each of the six points lands as committed-or-nothing for its own mutation, and the next open or sign-in consumes it. The full sheet (41 lines, path:line) is in `.plan/work/EXPL-M02-T13-F1/notes.md`.
changes: none in the repository; notes.md and progress.md written under `.plan/work/EXPL-M02-T13-F1/`
verification: read-only inspection with Grep, Read and 12 shell commands (pass); no builds or tests run
risks: 1) `docs/operations/collection-windows.md:176-178` reads as if an in-flight write ends by the handback, but the test at `src/collection/window/tests/collection_window.rs:426-436` shows it can land afterwards. 2) The Mac app's setup timeout was not read, so "owner believes refused" is unproven. 3) Whether orphan pack files are purged is undetermined.
questions_for_g: Accept (d) leave and document, plus a doc correction, or require (c) a reply at handback? Recommendation: (d) now.
### Findings
- Answer: handback releases the lease, the host claim and the gate (`src/collection/window/controller.rs:618-630`). It does not release vault custody, which `owner_setup` holds until the exchange and discovery return (`src/application/main/dispatch.rs:601-617`). The 60 s bound applies to Tesla traffic and the Closing phase only; no rule covers local writes after handback.
- Tesla send after handback: none. A cancelled permit never revives (`src/api/fleet_api/egress.rs:113-115`, `src/collection/window/gate.rs:88-93`), and the exchange path sends nothing after the pair is stored (`src/auth/credential_sign_in/exchange.rs:353-372`). Inferred edge: a stalled exchange that returns after a NEW window opens would run discovery under that window, never outside one.
- Who may act later: the collector only in a later Open window under a new grant, and another process only through the lifetime lock, lease and host claim (`docs/operations/collection-windows.md:37-40`). A stalled setup keeps the next window's collector stopped (`src/collection/window/supervisor.rs:119-126`), so the cost is liveness, not a race.
- Rules: design sheet 2.7 and section 4 (`.plan/work/M02-T01/design.md:160-167`, `:210-220`), ops doc `:174-187` and M02 `:8-11`, `:134-141` say nothing about local writes after handback. "No late writes after handback" comes only from review finding 1.
- Stall points:
  1. Binding insert is one SQLite transaction. The row expires in 600 s and is purged at the next insert (`src/storage/db/credential_pairs.rs:1500`).
  2. Key publication is a file write then a transaction. The next open validates and reuses the key (`src/auth/credential_vault.rs:363-368`).
  3. Pair commit is one transaction that checks and consumes its binding (`credential_pairs.rs:810-875`). It leaves a complete valid pair, no partial state.
  4. Aftercare `phase_b` is multi-step and resumable. It runs at every vault open (`credential_vault.rs:386`).
  5. Discovery commit is one transaction, fenced only at the commit (`src/collection/collector/fleet_setup.rs:455-457`). It lands all cars or none.
  6. Publication is multi-step (sequence, pack file, finalize) with inner checks. A sequence gap is harmless (`src/storage/db/import_finalization.rs:1526-1530`), and the collector tick republishes (`src/collection/collector/tick.rs:1035`). Orphan pack purge is undetermined.
- Harm: the setup reply waits for the write (`dispatch.rs:686-694`), so it reports signed_in with discovery failed. Cars configured after closure are possible but send nothing. Bindings and keys left behind are inert.
- Feasibility:
  - (a) Fence in transaction: the pair commit already checks its binding row inside the transaction, but discovery has none. It misses a stall inside COMMIT and every file write.
  - (b) Pending then activate: aftercare and publication already have pending flags, but pair and cars have no pending state.
  - (c) Unknown outcome: `sign_in_stored_unconfirmed` (`credential_vault.rs:849`) exists, but the reply blocks on the write.
  - (d) Leave and document: cheapest.
- Unknown: the Mac app timeout (`HubController.swift`), orphan pack purge, same-host back-to-back windows.
