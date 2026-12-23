# Reassessment — 2026-09-20

Current follow-up: [POST_COMPLETION_REVIEW.md](POST_COMPLETION_REVIEW.md) supersedes
this earlier starting-state assessment. The Mac implementation subsequently ran
and completed; the current repair plan is MR-0–MR-3. The history below is retained.

**We have working pieces and accepted narrow journeys, not yet one accepted current
Mac product.** The owner now prioritizes source-run functionality on the current
Mac and defers packaging/distribution. The replacement goal is drafted, not started.

Ten bounded Luna audits covered the six products, catalog/dependencies, environment,
execution history and acceptance gaps. The coordinator wrote the directive. This
was read-only analysis plus documentation edits: no build, test runtime, guest
mutation, implementation or publication was performed.

## Actual starting point

| Repository | HEAD observed before planning edits | Reusable accepted foundation |
| --- | --- | --- |
| Hub | b37064c46d7b4a72ad5540a27d7fdc5171b8ac80 | Historical Mac API/SDK journeys; later Debian storage/pairing recovery and native/container packages |
| Protocol | c8a3ffab9183a428a61a4759c8d72bd405cbd2ca | Exact profiles; native/ARM64 checker; locked seed then cache-backed offline reproduction |
| TypeScript | 983e8c4bbdca6158204a21d936cb4324be8621b3 | Node leaf-pin boundary, external archive consumption and Linux package-only Docker checks |
| Edge | bd632c8f800dbf813cc7c1f69968ab4e61153b17 | Historical one-event durable delivery/dedup/outage/restart; exact source handoff |
| Swift | 8c254d78392b795b16c25142cfd6d2bf670a33a2 | Historical live Mac consumer; four-library Linux build/execute and source handoff |
| Home Assistant | b8747341d8d9384ee0925851de96388c5a30ea63 | Historical synthetic Container API/polling/recovery journey and exact payload handoff |

All six tracked trees were clean before this task's edits. HEADs above are publication
identities, not replacement runtime identities. Root workspace Git indirection remains
unusable; no unrelated Git repair or root commit was attempted.

G0–G7 and bounded HA were accepted; F0 mapped 36 supported claims. Later evidence is
real progress, but its scope must stay explicit. Key receipts:

- [Mac Hub/TS](../../hub/docs/development/active-macos-arm64-hub-typescript-g2-g4-2026-09-18-r1.json)
  and [Swift live Mac](../../teslatlas-sdk-swift/docs/development/g6-macos-arm64-external-consumer-acceptance-2026-09-19-r2.json).
- [Hub storage recovery](../../hub/docs/development/f1-storage-recovery-debian13-arm64-2026-09-19-r1.json)
  and [pairing-authority recovery](../../hub/docs/development/f1-pairing-authority-backup-restore-debian13-arm64-2026-09-20-r1.json).
- [Protocol cache provenance](../../teslatlas-protocol/docs/development/f3-f6-pro04-current-source-cold-cache-offline-reinstall-2026-09-20-r1.json),
  [TS package-only runtime](../../teslatlas-sdk-typescript/docs/development/f6-native-linux-arm64-docker-package-2026-09-20-r1.json)
  and [Swift four-library execution](../../teslatlas-sdk-swift/docs/development/f3-native-linux-arm64-platform-gate-2026-09-20-r1.json).
- [Edge delivery](../../teslatlas-edge/docs/development/g5-debian-arm64-edge-hub-acceptance-2026-09-18-r5.json)
  and [HA historical Container](../../teslatlas-home-assistant/docs/development/ha-debian-arm64-container-lifecycle-acceptance-2026-09-19-r1.json).

The catalog now has one exact five-companion local-unpublished cohort, SHA-256
96ada184b7098c4ab109bc1444271d30354dceaaafd2a8e72ffe7204480be670.
Its source pins remain valid ancestors of metadata HEADs. Local source staging
passed bounded Mac/Debian lifecycle checks; ordinary published admission did not.
That distinction is preserved, and catalog work is now deferred.

## What the Mac product still needs

1. Native Hub control UI/CLI connected to a source-run service, including setup,
   diagnostics and normal operator use. Historical Mac receipts mostly exercise APIs.
2. The full supported Hub read/sync/export/error and recovery paths, including sync
   manifest/no-op and authorized pack streaming, not just current/history.
3. Native current Edge/receiver fault behavior against that same Hub.
4. Current TS Node/real-browser and Swift external consumers, with rich/current-Hub
   contracts separated. Browser pairing must honor the pin-capable transport boundary.
5. HA headed normal UI and lifecycle through a supported Mac-hosted runtime connected
   to the native Mac Hub, preserving registries and unrelated state.
6. One coherent real-data and recovery demonstration with operator instructions.
   Fresh external input is needed for real use; synthetic proof remains labelled.

These define MAC-0–MAC-5. They do not depend on finishing packaging, old-platform
floors or every earlier F1/F3 claim first.

## Interrupted work and live resources

The full-solution goal was sent in archived task
01a0b969-6a20-7f10-b0e2-51780dcc5a83; continuation
01a0bb75-25e3-7072-b0cf-d447bb423d1f ends in an abort at
2026-09-20T06:43:19Z. PRO-04 is its last accepted result. A Protocol PRO-02 worker
was preparing a retained-package remote-wire run; no accepted PRO-02 result or guest
start is established by that coordinator transcript. Do not promote preparation.

Live read-only inspection now reports the Debian guest running, approximately 28
GiB free on the host and no active heavy-lock owner file. This differs from old
stopped-state records. The cause and current runtime ownership are unresolved;
reconcile them before reuse. The unrelated Tart VM is excluded. See
[ENVIRONMENT.md](ENVIRONMENT.md).

## Metadata corrections and evidence limits

The root TS candidate-package record bound its evidence path to the hash of the
separate admission receipt. The package receipt is a4a70d26258fe3aaf670f61c0c99f1da6c213b6d331dc31caa0a461081e0cc84;
the admission receipt is e9625cc82bb76a2f27fe9c1fa830d1f8c3d6362838a89bbecb3883daff60d14c.
Neither file changed after its introduction at 8bcb83b. Correct the coordinator's
path/hash binding while preserving the distinct accepted records.

F0's recorded original acceptance hash is e23878e497e13914418558edbf9add6225e02c6ec4f003ec49c143f988f23a74.
The current ledger hash is e3435075dbcdfe53ca0961031a659e5125f1a077c780e40c1be6ca118dc57378:
later progress annotations changed its bytes. All 36 IDs remain; do not retroactively
claim current bytes equal the original acceptance. This reassessment preserves both
identities and leaves the historical ledger unchanged.

Receipt hash checks verify referenced document identity, not underlying runtime
re-execution. Current source may contain later deltas; test affected behavior on
the Mac. Prior plans, instructions and statuses are preserved in the
[39-file pre-edit archive](archive/2026-09-20-coordinated-reassessment/manifest.json).
