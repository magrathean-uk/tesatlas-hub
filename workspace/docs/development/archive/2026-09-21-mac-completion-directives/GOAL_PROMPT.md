# Sol goal — finish the remaining Mac product gaps

Prepared 2026-09-21 after Grok chat, source and live-evidence review.
**GPT-5.6 Sol / High. COMPLETED 2026-09-21.** The owner activated this directive on 2026-09-21
in task `01a0c443-e247-7e13-be57-00b5f7a988de`.
The fenced directive below is retained as history and must not be sent or executed again.
Current authorized redesign follow-up: [next phase](NEXT_PHASE_PLAN.md) and
[independent review](assessments/hub-redesign-independent-review-2026-09-22.md).
The completed historical goal below does not accept the redesigned product.

Previous plans/goal: [archive manifest](archive/2026-09-21-grok-completion-review/manifest.json).

~~~text
/goal Finish the current-Mac Teslatlas product by closing GR-F1–GR-F6 in docs/development/GROK_COMPLETION_REVIEW.md and executing MF-0–MF-3 in docs/development/NEXT_PHASE_PLAN.md. Preserve completed repairs; do not restart MAC-0–MAC-5 or the wider F0–F7 programme.

Use GPT-5.6 Sol/high for coordination and the final independent review, Sol/medium for bounded implementation and Luna for mechanical extraction. Read AGENTS.md, WORKSPACE_AUTHORITY.md, docs/development/{MASTER_PLAN.md,GROK_COMPLETION_REVIEW.md,NEXT_PHASE_PLAN.md,MACOS_RUNTIME_MANIFEST.json,MACOS_OPERATOR_GUIDE.md}, then assigned product PLAN/STATUS. Treat them as one coordinated directive. Current aggregate state is MACOS_REVIEW_REOPENED.

Recheck the starting source: Hub 8d8ecfb on codex/hub-macos-sidebar-redesign; Protocol 788cfa2, TypeScript 971074c, Edge 94bb869, Swift df1410c and HA 97dbebf on main, plus preserved dirt. Hub's committed tests reference APIs present only in dirty controller/entry-point files, and its committed app never selects source-run mode. HA's accepted pair-validation/reauthentication code is also dirty. Reconcile required source hunks with existing ownership, preserve the UI redesign, and save exact source/diff identity before testing. Do not stage unrelated UI wholesale.

The owned Hub was running on https://127.0.0.1:21444 as com.teslatlas.hub.development.mrrepair20260920 in edge mode, binary SHA-256 4385ef8fc7059ec94ab0cb48113464bca694bd9624564416c28228c25f3a20f3 under /Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-mr-repair-20260920-r1/. The app derives a different label and cannot control it. Reconcile/migrate this owned job safely so actual Hub.app manages the same config/state/artifact; never run two jobs on one data directory. Recheck ownership before mutation. Do not touch provisional com.teslatlas.hub on 21443. Retain a usable setup at completion.

Fix ordinary Start/Restart completion: wait for bounded readiness of the intended owned process, not just launchctl success. Surface port/data-lock failure; a competing healthy listener must not count. Prove native app Start/Stop/Restart for final Edge-enabled and ordinary empty/import-only standalone setups. Compile the complete selected native source/test target without hidden dirty prerequisites. Do not redesign the UI.

Fix the TypeScript sync gate to reject a signed schema-2.1 manifest with a nominal 2.2 no-op and validate required existing-contract shapes while keeping terminal cursors opaque. Retain strict signatures, HTTP-200 and pack-byte checks. Diagnose configuration/materialisation first, then prove real signed HTTP-200 schema-2.2 manifest/no-op and matching pack on the final managed Hub using an existing supported projection route. Keep Edge's 2.1 contract distinct; no unsolicited protocol expansion. HTTP 406/503 proves rejection, not successful completion. Pin Node 26.7.0 on PATH.

Carry forward import-collision rollback, Legacy VIN/EID/settings, fresh Swift restart and Edge loopback fixes. Preserve the combined receiver/Edge/Hub receipt bb91212755a4b3097b3bb71ec6faddcfe0917e0f7cc3185c0c5bf1a896f0bb13 and Grok closeout receipt 2740d228e5fff8bac906c405ff5a45efd2b71ec86048b480f33a4f6c256436f3 with their actual limits. The latter has one vehicle, no drives and manual launchctl restart; it is not native-control or successful live 2.2 proof.

Coordinate fresh packed Node, strict-NSS Firefox, Swift and HA reads against the final app-managed setup. Include a suitable non-empty synthetic history projection and one native-app restart with fresh semantic comparison. Use only the existing debian13-arm64 HA guest and private TLS forward; bind its component to complete selected source. Reuse unchanged Protocol/fault/real-data/recovery evidence and repeat only affected checks. Test changed recovery behavior locally with synthetic data. Keep supported profile/data scopes explicit.

Use a small bounded team, one writer per repository and Hub ownership of shared runtime. No nested delegation or persistent product queues. Before heavy work remeasure the 30 GiB floor and hold /Users/owner/dev/teslatlas-lab/locks/heavy-build. No reset, clean, stash, force push, replacement checkout or root Git repair. Preserve repository-roots, private data, receipts and unrelated work.

Never inspect/edit/build/test/delegate app/ or its tasks/tooling. Viewer and x86/x86_64/amd64/Intel/Azure stay excluded. No packaging/distribution, old-platform floors, CI, releases, tags, binaries, Keychain/Touch ID, signing identities, Xcode signing, global trust changes or TLS bypass. No VPS, new TeslaMate capture, real accounts, public ingress, collection, closed credentials or vehicle actions. If a required external input is missing, finish independent work and request only that exact input without declaring completion.

Reconcile active plans/status and the operator guide with exact source/dependency/artifact identities, repeatable commands, live labels, trust, pairing, locks, recovery and retained runtime. Use existing authority in this order: prepare local source-only candidate commits and bind/test their artifacts; obtain independent Sol/high code/runtime review of those exact candidates; push accepted commits; verify remote heads; then save/publish reconciled status/docs as separate metadata commits and verify that tested source is unchanged. Select owned paths/hunks on the six current branches; root plans stay local. Independent Sol/high review must check original product gates and every GR finding, not merely acknowledge documented gaps. Complete the goal and restore MACOS_WORKING_PRODUCT_ACCEPTED only after no P1/P2 remains and every mandatory gate passes. Preserve historical goals and immutable receipts. Progress belongs in the implementation task; planning-task observation happens only when the owner asks, without automation or unsolicited cross-task messages.
~~~

## Completion

MF-0 through MF-3 and GR-F1 through GR-F6 passed. Exact source commits were
published, independent review returned `ACCEPT_NO_P1_P2_P3`, metadata successors
were published separately, and the accepted current-Mac runtime remains available.
The full solution and explicitly excluded scope remain deferred.
