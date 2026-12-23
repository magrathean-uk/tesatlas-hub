## RESULT STORAGE-T3a
status: done
summary: The test held the publication gate itself and then called reclaim, which takes the gate; it now drops its gate before reclaim and re-acquires it for the freeze step. The product code does not leak a gate. The six needless borrows in physical_v3_admission.rs are removed. Commit d81d2e71.
changes: src/storage/db/physical_v3_admission.rs, src/storage/db/tests/frozen_base.rs
verification: cargo clippy --locked --all-targets -- -D warnings pass; cargo test --locked --lib frozen_base_ pass (14 passed, 0 failed); both ran in one lane entry, job STORAGE-T3a-fix-check-1
risks: none
questions_for_g: none
