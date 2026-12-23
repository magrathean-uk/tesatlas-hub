## RESULT FIX-B1
status: done
summary: All three defects were confirmed by reading the code, and each has its own docs-only commit with a `Fixes #N` line. #29: the CORS allowlist table now lists all five omitted history GET routes. #50: the refusal row no longer offers `collector retry`, and the code returns early for that state. #63: the guide now says guided import uses the source app's own database user and password. Requiring a dedicated role was not done, because it is an owner choice. The brief's "focused test" and clippy were not applicable, because no Rust changed (see risks).
changes: docs/guides/configuration.md, docs/guides/collection-paths.md, plus notes at .plan/work/FIX-B1/notes.md
verification: verify-repository-layout.py pass (2526 files); verify-provenance.py pass; verify-own-code.py pass (0 hits); verify-name-policy.py --strict pass (0 errors). Clippy and cargo not run (docs only).
risks: Brief-required focused tests and clippy were skipped because the fixes are prose-only and the brief says no cargo is needed beyond the gates. #63 leaves the guided import's privilege behaviour unchanged and only documents it.
questions_for_g: Should guided import require a dedicated read-only database role (Swift change in SourceDiscovery.swift and SourceServerImporter.swift)? Recommendation: yes, as a separate task.
