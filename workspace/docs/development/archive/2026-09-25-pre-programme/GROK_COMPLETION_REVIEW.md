# Current-Mac completion review — 2026-09-21

Verdict: **MACOS_REVIEW_REOPENED**. Useful repairs are complete, but current source
and the retained setup do not yet satisfy the working Mac product goal. This is a
bounded correctness/source/handoff review, not a new full audit. No implementation,
runtime mutation, publication or native goal activation occurred.

The [follow-up plan](NEXT_PHASE_PLAN.md) and [Sol goal](GOAL_PROMPT.md) are
**DRAFT_NOT_SENT**. The [archive](archive/2026-09-21-grok-completion-review/manifest.json)
preserves all 24 preceding instruction/plan/status documents byte for byte.

## Findings

### GR-F1 — P1: published Hub source is incomplete

Hub `8d8ecfb` adds `DevelopmentHubRuntime.swift` and its tests, but required controller
integration remains dirty. At that commit,
`macos/TeslatlasHubApp/TeslatlasHubApp/AppDelegate.swift:161` still constructs
`HubController()` directly. Committed `HubController.swift` has no
`applicationController`, `developmentConfiguration` or `allowsServiceInstallation`.
Committed `DevelopmentHubRuntimeTests.swift:217,396,430` references these APIs;
`:219` also accesses an installer that is private in the committed controller.
`project.yml` includes both source/test directories. Static inspection establishes
an uncompilable normal test target and an unreachable source-run entry point;
this review did not perform a fresh Xcode build.

The GitHub branch matches the commit. Publication succeeded at the Git level but did
not capture a self-contained implementation. Preserve mixed UI work and reconcile
only the needed controller/entry-point dependencies with its owner before staging.
Do not reset or wholesale commit the redesign.

Related source-binding gap: HA `97dbebf` records acceptance while its tested
pair-validation/reauthentication implementation in
`custom_components/teslatlas_hub/config_flow.py`, strings and tests remains dirty.
A checkout of HEAD lacks that accepted behavior. Save and validate the intended
component source, then bind it to the component actually run in the guest.

### GR-F2 — P2: native Start/Restart can report success before Hub starts

`hub/macos/TeslatlasHubApp/TeslatlasHubApp/DevelopmentHubRuntime.swift:551–570`
returns success when launchctl commands succeed. The dirty controller at
`HubController.swift:3088–3110` immediately relays that result. Ordinary Start/Restart
does not wait for readiness; the migration-only readiness helper is a different path.
A valid config with an occupied port or locked data directory can pass preflight,
then fail repeatedly under KeepAlive while the UI reports success. This is a
source-traced failure case, not a destructive runtime experiment in this review.

Pass requires bounded readiness for the intended owned process/config, useful
failure reporting and recoverable retry. A competing healthy listener must not pass.

### GR-F3 — P2: the retained runtime is not controlled by the native app

Live job: `com.teslatlas.hub.development.mrrepair20260920`. App-derived job:
`com.teslatlas.hub.development.eaf934d42f143756`, which is absent.
`hub/tools/source_run_receiver_edge_hub.py:26,359,416` writes/bootstrap its own
literal label. The closeout receipt and Grok final answer admit that Hub.app cannot
Start/Stop/Restart it. Calling this proof “app-managed” is incorrect.

Receiver→encrypted Edge spool→Hub evidence remains useful. The missing proof is
the actual native control path over the final owned setup. Integrate or migrate the
service identity safely, preserving data/credentials, and exercise the app itself.
Do not touch the unrelated provisional 21443 service.

### GR-F4 — P2: signed-sync gate still accepts a cross-schema pair

`teslatlas-sdk-typescript/scripts/hub-sync-contract-evidence.mjs:47` validates the
no-op marker and selected matching fields but never checks the manifest schema.
The actual runner invokes this helper without another manifest schema validator.
An offline call with a schema-2.1 manifest, nominal schema-2.2 no-op and matching
pack digest returns success; even `"x"` identities pass. The reviewer reproduced
`FALSE_PASS schema=2.1 malformed_ids=true` without networking or file writes.

This is an acceptance-check defect for malformed signed server output, not a claim
that an unsigned attacker can forge responses. Enforce the existing protocol's
manifest/no-op shapes and schema agreement; keep terminal cursors opaque. Add the
cross-schema negative case and preserve signature/HTTP/pack checks.

### GR-F5 — P2: successful live schema-2.2 sync/no-op remains unproven

The retained cohort has one vehicle, zero drives, signed schema-2.1 manifest/pack
success and schema-2.2-only HTTP 406/503. The strict gate correctly rejects those
statuses. Rejection does not establish the required signed HTTP-200 schema-2.2
manifest/no-op and matching pack result. The preceding MR plan and closeout goal
required that result; the owner did not remove it.

Use an existing supported schema-2.2 projection path in the final managed setup.
Keep Edge's supported projection contract distinct; this does not authorize a new
Edge protocol. Diagnose configuration/materialisation before changing code. Prove
non-empty history continuity on a suitable synthetic projection; zero-drive
continuity alone does not exercise history preservation.

### GR-F6 — P2: completion records contradict the source and runtime

Before this review, top-level JSON claimed accepted while MAC-5 remained reopened,
product plans requested already-fixed work, source fields referenced old HEADs,
and the operator guide admitted the app-control and successful-sync gaps. The guide
called the final review Sol/high, but the actual reviewer transcript records
`model_id: grok-4.6-build`, effort xhigh. An independent Grok review occurred; it was
not the requested Sol review. Its ACCEPT narrowed the accepted scope without closing
the ordinary native-control or successful signed-sync gates.

These plans now separate retained evidence from open work. Final closure requires
coherent saved source, exact artifact binding, a repeatable native operator route
and independent Sol/high review of the original requirements.

## Repairs that carry forward

| Earlier finding | Current disposition |
| --- | --- |
| MR-F1 import/live drive-ID collision | Fixed in source; ownership check and rollback regression present |
| MR-F2 Legacy same-VIN/new-EID settings loss | Fixed in source; single/explicit/batch and ambiguity regressions present |
| MR-F3 fixture-only native control | Standalone/edge preflight primitives added; GR-F1–F3 still block closure |
| MR-F4 cached Swift restart proof | Fixed; fresh current/history refetch and same-count lost-data regression present |
| MR-F5 HTTP 406/503 false success | Fixed; cross-schema validation and successful live proof remain GR-F4/F5 |
| MR-F6 combined receiver/Edge/Hub | Combined harness evidence retained; native app management remains GR-F3 |
| MR-F7 handoff/source/status | Reopened as GR-F1/GR-F6 |

Edge loopback admission is explicit opt-in and remains fail-closed in reviewed source.
No new Protocol or HA runtime defect was established. Preserve bounded historical
real-data/import/recovery evidence; do not reopen VPS access or closed credentials.

## Chat, Git and live evidence

Archived Codex task `01a0bf95-c526-7323-8bf5-a410a029e3b7`
(“Execute Teslatlas goal prompt”) ends interrupted. It is distinct from Grok's
continuation, located and read locally:

- Main session `01a0c02d-fc22-7b80-aecd-f1048d3f048c`,
  `chat_history.jsonl:4` scope and `:481` final claim.
- Reviewer sessions `01a0c04d-8b34-7c90-8206-dee6a7038e3d:149` and
  `01a0c077-51a6-7250-880e-32eeb9bd2d77:135` rejected;
  `01a0c082-6f63-77b2-82a4-21875f186cfb:171` accepted.
- Session files remain under
  `/Users/owner/.grok/sessions/%2FUsers%2Fowner%2Fdev%2Fsource%2Fteslatlas-service/`.
  No private transcript was copied into product source.

`git ls-remote` verified Hub `8d8ecfb` on `codex/hub-macos-sidebar-redesign`
(remote main remains `b37064c`), and the five matching main HEADs: Protocol `788cfa2`,
TypeScript `971074c`, Edge `94bb869`, Swift `df1410c`, HA `97dbebf`.
The [source snapshot](archive/2026-09-21-grok-completion-review/review-source-snapshot.json)
records full hashes, branches and dirty paths. No push was performed in this review.

Read-only checks found the owned 21444 job running (PID 75427), strict-CA `/healthz`
HTTP 200 and about 74 GiB host free space. Retained binary SHA-256:
`4385ef8fc7059ec94ab0cb48113464bca694bd9624564416c28228c25f3a20f3`.
Receipt hashes were recomputed unchanged:

- `mr-f6-receiver-edge-hub.json`: `bb91212755a4b3097b3bb71ec6faddcfe0917e0f7cc3185c0c5bf1a896f0bb13`.
- `mr3-closeout.json`: `2740d228e5fff8bac906c405ff5a45efd2b71ec86048b480f33a4f6c256436f3`.

They remain in the owner-only `macos-mr-repair-20260920-r1/evidence` directory under
the lab runtime-fixtures root. Original assertions were not edited. The binary hash
does not prove correspondence to a complete committed source tree. HA guest state
and full consumer journeys were not rerun in this review.

Three bounded agents assisted: two Sol/high source reviewers and one Luna/medium
transcript researcher. Checks included targeted source/diff inspection, JSON parsing,
Node syntax and offline malformed-pair reproduction. No broad build, Keychain access,
TLS bypass, vehicle action or excluded-product work was performed.
