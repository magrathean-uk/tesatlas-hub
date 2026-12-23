## RESULT FIX-HANDOVER-TLS
status: done
summary: Fixed the only P2, "exact pinning accepts certificates outside their validity period", in commit bb4665bc. The pinned verifier now reads notBefore and notAfter from the pinned certificate (DER) and refuses NotValidYet or Expired against the handshake time; unreadable dates are refused as BadEncoding. Exact-byte pinning, the hostname check, handshake signatures and the CA-style allowance are unchanged. The new test fails with the date checks disabled and passes with them. Details are in .plan/work/FIX-HANDOVER-TLS/notes.md under "Review repair".
changes: src/auth/crypto.rs
verification: one lane run (rule 13, run-job lane-r1) on the committed content: cargo test --locked --lib the_pinned_certificate_must_be_inside_its_validity_period with the date checks disabled failed as expected (Ok instead of Expired); cargo test --locked --lib crypto 4/4 pass; cargo check --locked --all-targets pass. Not run by me (lead runs at integration): clippy, the layout, provenance and name-policy gates, cargo test --bin tesatlas-hub -- serving_check_tls.
risks: The dates are read by a small hand-written DER parser rather than a library; it is covered by tests for both time formats (UTCTime and post-2050 GeneralizedTime).
questions_for_g: none
