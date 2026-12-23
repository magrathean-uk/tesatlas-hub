# Independent Hub redesign review — 22 September 2026

Status: **ACCEPTED FOR THE AUTHORIZED CURRENT-MAC SOURCE-RUN SCOPE, WITH A
RECORDED HOME ASSISTANT GUEST-FRESHNESS LIMIT.**

The parent planning task independently reviewed the final source, ran the relevant
native and cross-product checks, inspected source-bound images, exercised the exact
candidate and retained runtime, and made the acceptance decision. Implementation
task conclusions were treated as inputs rather than acceptance.

The longer pre-final review record was preserved at:

`/Users/owner/dev/teslatlas-lab/recovery/hub-onboarding-pre-478a913-activation-20260922T0928Z/planning-pre-final-20260922T0945Z/assessments/hub-redesign-independent-review-2026-09-22.md`

## Accepted identities

| Item | Identity |
| --- | --- |
| Hub branch | `codex/hub-macos-sidebar-redesign` |
| Tested UI code | `478a9139bfe11385bf2c9a3faad947f4419510f6` |
| Tested UI tree | `306511db848c28f8f3c9e06db6b840826e0d241c` |
| Published Hub head | `b86bdf17998ea34cf231fbc12089494f8dbff478` |
| App executable SHA-256 | `c5d80683e802f86ff09a8f81f8372f5c304513440371e9db2018fe8c28a47984` |
| App tree-manifest SHA-256 | `f83e711f940956ae5569adf2e95ffea021c57970c5921448b19264613dcbba7a` |
| Retained backend source | `5a201fbb57c96635398578d2e83d62e1e38b8c93` |
| Retained backend SHA-256 | `203eef628ad14f00721f0dac3f32c54cc56c9ed242de7458f31daa4da3b794df` |
| Launcher SHA-256 | `8458fad0bdc010b8f7378ec6a7bc51fdc84ea17db44d27b5d7581f1c379755e3` |

The published head differs from the tested UI code only by the final Hub plan and
status commit. No binary or release artifact was published.

## Final onboarding correction

The user identified that onboarding changed the title-bar composition, displayed a
generic wizard progress bar, and exposed a structure unrelated to the ready app.
The accepted implementation:

- keeps the normal unified toolbar/title geometry;
- presents a blank onboarding toolbar with no Overview, Vehicles, Activity,
  Settings or service status;
- removes the generic `Step N of 5` label and progress bar;
- keeps real TeslaMate import progress;
- moves Back into the footer with the other actions;
- selects and focuses Overview before revealing the ready app after success;
- prevents late startup refreshes from resetting an advanced onboarding page or
  flashing ready-state tabs for incomplete configuration.

The final patch changes only the native controller, onboarding shell and focused
tests. The backend bytes are unchanged.

## Review findings

Earlier independent review found lifecycle-control loss, cross-page vehicle
selection drift, pending-operation ownership gaps, minimum-size reachability,
launcher environment-boundary matching, diagnostic summary formatting, a current
error-contract mismatch, native popup geometry and production vehicle-data wiring.
Each reproduced source finding was repaired before the final candidate. The final
Sol/high review of `478a913` returned `PASS_NO_P1_P2_P3` after two late startup
race/flash findings were fixed and rechecked.

No open source finding remains in the authorized scope.

## Independent checks

| Check | Result |
| --- | --- |
| Final source review | **PASS_NO_P1_P2_P3** |
| Complete native target after final changes | **PASS** |
| Source-bound visual target | **PASS**, 34 native captures |
| Welcome and Choose live preview | **PASS**, no ready tabs, status, step label or generic progress |
| Completion live preview | **PASS**, Overview selected and focused |
| Exact launcher validation | **PASS**, six scoped values and exact paths |
| Native retained-runtime Restart | **PASS**, PID 37847 replaced by 12415 |
| Strict scoped-CA host health | **PASS**, HTTP 200/ok, version 2026.36.2 |
| Comparison Hub 21443 | **PASS**, PID 904 remained untouched |

The complete native target log is
`/Users/owner/dev/teslatlas-lab/reviews/hub-redesign-20260922/final-5a201fb-r1/onboarding-shell-final2-native-tests.log`,
SHA-256 `d4292ec1dc2412750fb6cdc6bd44c635d223f143696fe30755f9ac7f332fb9c7`.

The final visual result is
`/Users/owner/dev/teslatlas-lab/reviews/hub-redesign-20260922/final-478a913-r1/evidence/visual-snapshots.xcresult`.
Direct inspection confirmed matching title placement, blank onboarding toolbar,
absence of generic progress, usable minimum-size actions and normal ready-state
destinations after completion.

The exact live preview receipt is
`exact-candidate-live-preview.json`, SHA-256
`0e48ca8d21e070f31a8b7c2c5238fe00b67e4ba73675c56a565442181a72bff1`.
The exact runtime receipt is `exact-runtime-restart.json`, SHA-256
`f03f6819bcaf6731e35f5d1a8b2f822452869a4d5fb5ad79a175cb08c5bc709f`.

## Cross-product evidence boundary

The final onboarding correction did not change the retained backend or the five
dependent repositories. Their accepted Protocol, packed TypeScript/Node,
strict-NSS Firefox, Swift current/history, signed schema-2.2 manifest/no-op/pack,
receiver/Edge ACK/spool/restart and prior HA continuity receipts remain applicable
only because the relevant source and bytes are unchanged. They are reused evidence,
not fresh reruns attributed to `478a913`.

The host runtime is freshly verified. The Lima guest reports Running, but a fresh
`limactl shell` attempt exited 255 with `kex_exchange_identification: read:
Connection reset by peer`. Therefore no fresh HA entry, poll, 13-entity census or
restart-continuity claim is made for the final UI-only successor. The precise
limitation is recorded in `guest-reachability.json`, SHA-256
`112a1f6a2dc11ffedb5aa66866110aefc54befe9a1eb50e22f94433c475542bb`.

## Live final state

The exact `478a913` app remains open. The selected LaunchAgent
`com.teslatlas.hub.development.5a10d3339aa24339` runs backend PID 12415 on
127.0.0.1:21444. The UI settled at Service Active after Restart. Config and state
paths were retained, strict TLS health passes, and comparison Hub 21443 remains
listening. Edge `connect_refused` warnings reflect the absent review Edge endpoint;
they do not change Hub health.

## Publication and verdict

Hub code was first published and remote-verified at `478a913`. The reconciled plan
and status successor was then published and remote-verified at `b86bdf1`. The other
five repository remote heads remain the accepted heads recorded in the master plan.
No root Git repair, binary publication, tag, release, CI, package or signing action
was performed.

The native Hub redesign and the coordinated current-Mac product are accepted within
the stated source-run boundary. The inaccessible guest is a recorded freshness
limit. Packaging, distribution, real Tesla use, vehicle actions, public ingress,
Intel, Azure, other platforms, Viewer and the separate `app/` are excluded.
