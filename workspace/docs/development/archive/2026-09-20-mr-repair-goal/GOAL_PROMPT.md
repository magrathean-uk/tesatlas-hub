# Sol goal — repair and finish the Mac product

Prepared after the 2026-09-20 completion review. **DRAFT_NOT_SENT**.
Use GPT-5.6 Sol / High. The earlier Mac task is historically complete; this file
creates no native goal. Send the text below in the implementation task when ready.

~~~text
/goal Close the post-completion review gaps and deliver the usable source-run Teslatlas product on the current Apple-silicon Mac. Start from the substantial existing implementation and accepted evidence; do not restart the project or expand into packaging/distribution/older platforms.

Read WORKSPACE_AUTHORITY.md, AGENTS.md, docs/development/{POST_COMPLETION_REVIEW.md,MASTER_PLAN.md,NEXT_PHASE_PLAN.md,MACOS_RUNTIME_MANIFEST.json}, then each assigned product PLAN/STATUS. Execute MR-0 through MR-3. Preserve the prior completed goal and immutable receipts; current overall acceptance is MACOS_REVIEW_REOPENED.

First reconcile runtime ownership, stable artifact/source paths and disk: the last review found the documented 21444 LaunchAgent/listener absent and about 14 GiB free. The earlier task had verified it running, so do not assume why it disappeared. Reach the existing 30 GiB floor safely before heavy jobs; preserve unique data, evidence and other tasks' processes. Do not touch macOS Keychain, Touch ID, signing identities or global trust.

First fix the successor-import materialisation collision that can overwrite a live-created drive with the same numeric ID. Prove preservation and failure atomicity with a focused synthetic regression; inspect related identities only where affected. Repair Legacy vehicle selection/settings preservation across same-VIN/provider-ID changes, using local emulation. Make the existing Hub Mac control app support ordinary fresh standalone/import-only state and the explicitly configured local Edge composition, with Start/Stop/Restart and useful failures. Its current fixture-only mode rejects all collectors and empty catalogues. Preserve production admission, strict TLS and private ownership; do not bypass those checks or invent fake vehicles to start the product.

Prove the pinned receiver through real encrypted Edge spool into that app-managed Hub as one fresh synthetic runtime path. Close quota/backpressure, credential rotation and status/doctor gaps; reuse valid unchanged ACK/fault evidence. Fix Swift's restart consumer to re-fetch and compare current/history after restart, including a same-vehicles-but-lost-data negative test. Make the TypeScript signed sync/no-op gate fail on missing/no-op 406/503 or invalid signatures; keep partial diagnostics separate from acceptance.

Finish one coherent current-Mac integration with Node, strict-NSS Firefox, all relevant Swift public boundaries and HA in the existing supported Mac-hosted ARM64 guest. Keep Protocol's contracts distinct. Repeat only affected checks. Retain valid real-data import/recovery evidence for unchanged assertions; do not access the VPS, capture new data, reopen closed credentials, access Tesla accounts, expose public ingress or issue vehicle actions without exact additional authority. Missing new input blocks only its dependent claim.

Use a small useful team: Sol medium for routine implementation, Sol high for integration and independent review; Luna low/medium only for bounded extraction. Normally use two workers with fresh briefs, one writer per repository and one shared-runtime owner. No nested delegation, broad repeated audits or receipt-only loops. One heavy job holds the shared lock.

Retain a deliberately usable owned setup with stable verified artifacts, exact source/dirty-file identity, truthful live status and concise repeatable operator commands. Reconcile root and all six product plans/status. Use existing source-only GitHub publication authority for validated source/doc commits and pushes to the six repositories, exclude generated/private material, and verify remote heads. Do not repair the malformed root Git indirection. No CI, releases, tags, binaries, packaging, signing, extra OS targets or older floors. Never inspect/edit/build/test/clean/delegate app/, Viewer or paused architectures.

Obtain independent Sol/high review of the repairs and final handoff, then restore MACOS_WORKING_PRODUCT_ACCEPTED and complete this goal only when MR-0–MR-3 pass. The original planning task is for owner-requested check-ins only: no monitoring automation, scheduled polling or unsolicited cross-task messages. Put progress and required input requests in this implementation task.
~~~
