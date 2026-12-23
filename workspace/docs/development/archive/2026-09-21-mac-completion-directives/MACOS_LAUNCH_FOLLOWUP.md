# Current-Mac launch follow-up

Created 2026-09-21 for native goal `01a0c5fc-54a0-7240-8baf-127802ff07de`.
Status: **COMPLETE**.

This is a bounded handoff repair after accepted MF-0 through MF-3. It does not
reopen the six-product programme or alter its immutable receipts.

1. Add one manifest-driven launcher for the retained `c209eed` Hub app and the
   existing development runtime on `127.0.0.1:21444`.
2. From a fully quit control app and a parent environment without development
   variables, prove the launcher selects the retained controller, then exercise
   Start, Stop, Restart and relaunch with bounded readiness.
3. Recheck strict-CA Hub health and the existing Home Assistant connection after
   service interruption, leaving the accepted setup healthy.
4. Reconcile only stale current launch/authority/status pointers, then obtain an
   independent Sol/high review of the launcher and cold-launch evidence.

The comparison service `com.teslatlas.hub` on 21443, accepted source and artifacts,
private data, Home Assistant identity, snapshots and deferred scope remain untouched.

## Verification

The manifest-driven launcher passed syntax/input validation and a cold launch with
all six development variables absent from the parent. The retained UI then passed
Stop, Start, Restart and fully-quit relaunch. Strict-CA health passed on Mac 21444
and through guest loopback 18443; Home Assistant retained the same identity, one
entry, 13 current entities and zero unavailable entities. The comparison service
remained loaded on 21443.

Evidence:
`/Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-launch-followup-20260921-r1/evidence/launcher-cold-launch-receipt.json`
(`d7c525c8ca36f1a5ce92e0ed8542278065a652eaaaab4bccdeca65f9689cf18a`).

The required independent Sol/high review rechecked the exact launcher and artifact
hashes, bundle source identity, both LaunchAgents, strict-CA host and guest-forward
health, Home Assistant continuity, and this receipt. Result:
`ACCEPT_NO_P1_P2_P3`.
