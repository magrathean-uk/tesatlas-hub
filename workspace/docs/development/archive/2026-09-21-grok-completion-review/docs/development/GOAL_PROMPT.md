# Sol goal — close MR-3 and hand off the retained Mac product

Prepared 2026-09-20 after the repair session and independent REJECT.
Use GPT-5.6 Sol / High. The MR-0–MR-2 source repairs and MR-F6 combined
receiver→Edge→Hub path are done; this file does not restart them. Send the
text below when ready. **DRAFT_NOT_SENT**.

Previous repair goal: [archive/2026-09-20-mr-repair-goal/GOAL_PROMPT.md](archive/2026-09-20-mr-repair-goal/GOAL_PROMPT.md).

~~~text
/goal Close MR-3 on the already-retained current-Mac source-run product and restore MACOS_WORKING_PRODUCT_ACCEPTED only after independent review accepts. Do not restart MR-F1–F6 or the broader F0–F7 programme.

Read WORKSPACE_AUTHORITY.md, AGENTS.md, docs/development/{POST_COMPLETION_REVIEW.md,MASTER_PLAN.md,NEXT_PHASE_PLAN.md,MACOS_OPERATOR_GUIDE.md,MACOS_RUNTIME_MANIFEST.json}, then each assigned product PLAN/STATUS. Live overall state is MACOS_REPAIR_RUNTIME_RETAINED_MR3_HANDOFF_PENDING. Preserve immutable receipts and the historical native goal.

Start from the live owned Hub, not a new cohort unless this job is actually dead. Recheck before mutating: LaunchAgent com.teslatlas.hub.development.mrrepair20260920, https://127.0.0.1:21444, TESLATLAS_HUB_DEVELOPMENT=1 MODE=edge, binary SHA-256 4385ef8fc7059ec94ab0cb48113464bca694bd9624564416c28228c25f3a20f3 under /Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-mr-repair-20260920-r1/. Do not touch the comparison LaunchAgent com.teslatlas.hub on 21443. Do not assume why Edge/receiver are stopped; they were stopped after the F6 proof. Host free space was above 30 GiB; remeasure before any heavy job. One heavy job holds /Users/owner/dev/teslatlas-lab/locks/heavy-build. No Keychain, Touch ID, signing identities or global trust.

Reuse valid F1–F6 evidence: successor live-ID collision reject+rollback; Legacy same-VIN/EID settings tests; standalone/edge/fixture serve-preflight and AppKit DevelopmentHubRuntimeTests; Swift lost-data restart unit test; TypeScript 406/503/invalid-signature sync-gate tests on Node 26.7.0; F6 receipt SHA-256 bb91212755a4b3097b3bb71ec6faddcfe0917e0f7cc3185c0c5bf1a896f0bb13 with pinned receiver SHA-256 8abeeb2a4e0655a54f3235ca18e43b8a91ce044955a712af381b7636b4f568d1. Node 26.7.0 already claimed device mr3-node on this Hub and read one vehicle plus current HTTP 200; do not spend that invitation again.

Finish MR-3 against this same 21444 job:
1. Fresh invitations use stop-create-start or the unsigned control app. CLI pair/backup/repair/serve cannot run while Serve holds the lifetime lock; doctor, status, serve-preflight and control paired-devices can.
2. Pair Swift CurrentHubConsumer with explicit CA, re-fetch current/history, and run the repaired restart comparison including the same-count lost-data gate.
3. Pair packed Node and strict-NSS disposable Firefox (no Keychain, no ignoreHTTPSErrors). Run the repaired signed sync/no-op gate as a completion gate, not a partial diagnostic.
4. Start the existing debian13-arm64 guest only; map guest 127.0.0.1:18443 to Mac 127.0.0.1:21444; prove affected HA pairing/read/restart against this Hub. Do not create a new guest.
5. One controlled Hub restart with fresh post-restart consumer reads. Keep Protocol contracts distinct.
6. Prove Teslatlas Hub.app Start/Stop/Restart of this exact binary/config/state/log set in edge mode, or state honestly that the retained job is launchd-equivalent and what the app still cannot do.
7. Reconcile root and all six product PLAN/STATUS, TASKS, COORDINATOR_STATUS, MACOS_RUNTIME_MANIFEST and the operator guide to the live label, paths, hashes, lock rules and what is still unproven. Keep historical MAC-4/MAC-5 text only as bounded prior evidence.

Do not access the VPS, capture new TeslaMate data, reopen closed credentials, use Tesla accounts, expose public ingress or issue vehicle actions. Reuse the accepted real-data receipt only for unchanged assertions. If a code change invalidates one, name that assertion and stop.

Use a small team: Sol medium for routine work, Sol high for integration and one independent review; Luna only for bounded extraction. One writer per repository; Hub owns shared runtimes. No nested delegation. Pin Node 26.7.0 on PATH for every npm/node command.

Retain the usable owned setup. Then source-only commits/pushes to the six existing repositories: select files explicitly, exclude caches/generated/private/credentials, verify remote heads. Hub is on branch codex/hub-macos-sidebar-redesign with mixed sidebar dirt; commit only repair files, not unrelated UI. Root plans stay local; do not repair root Git indirection. No CI, releases, tags, binaries, packaging or signing.

Independent Sol/high review of this closeout is required. Restore MACOS_WORKING_PRODUCT_ACCEPTED and complete this goal only when the review accepts with no P1/P2. Put progress in this implementation task; no monitoring automation or unsolicited cross-task messages.
~~~
