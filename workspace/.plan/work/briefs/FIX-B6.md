# Brief FIX-B6 - import publication issues #52, #53, #76

Hub worktree from main cc799372. Read each issue with gh issue view N --repo magrathean-uk/tesatlas-hub (read only; never comment or edit) and the triage rows for #52, #53 and #76 in /Users/owner/dev/source/teslatlas-service/.plan/work/ISSUES-B2-TRIAGE/triage.md (they name the file, the line and the smallest fix).
- #52: decode once through the authenticated decoder at the admission call instead of verifying and then re-opening the file.
- #53: stream the seam publication per STAGED_SEAM_SYNC_LIMIT batch, keeping only batch digests and ranges for the finalisation comparison.
- #76: promote the admitted reach computed from the seam plan on every promote path; keep the raw source maximum only in the staged session.
Files in scope: src/sync/hub_pack/compression.rs, src/storage/db/import_seam_publication.rs, src/storage/db/transaction_helpers.rs and its promote callers, src/storage/db/physical_v3_admission.rs (the #52 call site only), and their tests. Note: another branch (task/ISS-A3851-a3851, #51) also edits compression.rs around final-name installation; keep your change local to the decode path.
One commit per issue ending "Fixes #52", "Fixes #53", "Fixes #76", each with a focused regression test (fail-before where practical).
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md, especially rule 13 (no slot waits; short capped check; commit and report done-unverified if it cannot run). Notes in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-B6/notes.md. End with the RESULT block.
