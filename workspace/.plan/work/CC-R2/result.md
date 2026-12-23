## RESULT CC-R2
status: done
summary: P2-5's charge-cursor gate in seed_charge_ledger left the snapshot built from an old pending seed unseeded on a fresh cursor, so ST86 counted from 0 (25.0) instead of the seed's 5.0 (20.0).
Fix: convert_pending_seed now seeds the live ledger from the snapshot it builds; the gate still keeps idle snapshots Empty. ST86 unchanged.
The one-line projection.rs call sits outside the strict list of CC-FIX files but is a charge-continuity file; commit 9b45036b. Notes: .plan/work/CC-R2/notes.md (workspace).
changes: src/runtime/lifecycle/state_and_updates.rs, src/runtime/lifecycle/projection.rs
verification: day-lane CC-R2-check-1: cargo check --locked --all-targets pass, cargo clippy --locked --all-targets -- -D warnings pass; CC-R2-check-2: cargo test --locked --lib -- rev_cx_cc charge_continuity_ cc2_ lifecycle cost_tests geofence migration store_opening upgrade_start_checks handback coverage pass (618 passed, 0 failed, 3 ignored, st86 ok); layout, provenance, own-code, name-policy --strict pass
risks: lane runs were on the uncommitted tree, which matches 9b45036b
questions_for_g: none
