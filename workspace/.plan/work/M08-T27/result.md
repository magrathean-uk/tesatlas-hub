## RESULT M08-T27
status: done
summary: Added the late-reboot test (expiry cap) and the equal-battery test (strict rise), both in test files only. With the expiry cap removed, the new reboot test and the existing `window_resume_after_expiry_stays_stopped_with_one_close_at_the_deadline` failed. With `level > before` made `>=`, the new battery test failed. Both edits were reverted with `git checkout` and the final verify ran on the restored code.
changes: src/collection/window/tests/window_resume.rs, src/runtime/lifecycle/charge_tests.rs (commit 27961ded)
verification:
- `cargo test --locked --lib collection::window`: pass, 72 passed
- `cargo test --locked --lib runtime::lifecycle::charge_tests`: pass, 53 passed
- `window_resume_reboot_seen_after_expiry_hands_back_at_the_signed_expiry`: pass
- `astra_p07_f05_a_battery_back_at_its_earlier_value_does_not_corroborate`: pass
- `cargo clippy --locked --all-targets -- -D warnings`: pass
- Gates (repository-layout, provenance, own-code, name-policy --strict): pass. I ran them directly after the lane entry because my glob in the lane missed the layout script; none of them compile anything.
- The mutation check ran in a separate lane entry that executed both modules together: 125 tests, 3 failed (the two named above plus the new battery test).
risks: none
questions_for_g: none
