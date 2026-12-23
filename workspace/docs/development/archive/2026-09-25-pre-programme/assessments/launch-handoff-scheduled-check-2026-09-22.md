# Scheduled launch handoff check — 22 September 2026

Phase 1, performed at approximately 01:32–01:35 Europe/London (00:32–00:35 UTC).
**PASS within this phase's read-only scope. Redesign acceptance remains pending
the separately scheduled 05:00 independent review and testing.**

## Task handoffs

- `01a0c5fc-54a0-7240-8baf-127802ff07de` — **Finish Teslatlas Mac launch handoff**:
  completed and idle. Read the actual final turn
  `01a0c5fc-55fc-7da0-98e6-616821d2e380`, including its final message and evidence
  claims, rather than relying on the goal status alone.
- `01a0c616-d3eb-7f31-b81e-bacda77c29f1` — **Implement Hub redesign faithfully**:
  completed and idle. Its handoff reports 253 native tests and 34 visual captures
  passing. These are implementer results, not independent acceptance from this
  check. Source `77c320a42981d677c009dd8ded2b4e4790d11e90` remains the candidate
  for the morning review.

## Historical launch evidence verified

The original immutable receipt is
`/Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-launch-followup-20260921-r1/evidence/launcher-cold-launch-receipt.json`.
Its SHA-256 matches the manifest. A bounded read-only Luna check independently
confirmed that it records all six development variables absent from the parent,
scoped cold launch, refusal of a mismatched running app, UI Stop/Start/Restart,
fully quit relaunch, strict-CA host/guest health, and unchanged Home Assistant
identity with one entry, 13 entities and zero unavailable. This is recorded
evidence from 21 September; those lifecycle and guest checks were not rerun here.

`MACOS_LAUNCH_FOLLOWUP.md` and `MACOS_OPERATOR_GUIDE.md` describe the scoped helper
and its configuration/environment selection. The operator guide explicitly warns
that plain `open` or Finder does not supply the required environment.
`LAUNCH_MACOS_TASK.md` correctly marks the old directive consumed and completed.

The original receipt identifies the c209eed control app and launcher hash
`c9f5b2d08c5bd4220842b8f1e8d45087666b22db58ea61db0df8a9a177dd9e31`.
The redesign subsequently selected a new UI and changed the helper to retain the
c209eed backend. The historical launcher hash in `launch_followup` must therefore
not be mistaken for the current hash in `hub_redesign`.

## Fresh read-only checks

All SHA-256 comparisons below passed against the current runtime manifest:

| Object | Verified SHA-256 |
| --- | --- |
| Current scoped launcher | `8cb3f50e709f38ae2f3f0aaf9c6db85f53465d520ab9c3f9bf4b3c87ff559ee0` |
| Original launch follow-up receipt | `d7c525c8ca36f1a5ce92e0ed8542278065a652eaaaab4bccdeca65f9689cf18a` |
| Redesigned UI executable | `1a4f200c34d396fa4eac83694c556451b3e4c5bdf403cae911e998a7c3070d60` |
| Redesign build receipt | `5b7877f8e625b6ae0e474c8a1b375507710ead327812b96f304851e4481eca36` |
| Redesign live receipt | `6c6b2ed22bf0b27539a756fa0c0e2e066ab9a41b58838f38376bb85faa7b7d17` |
| Retained c209eed backend | `8e37cbfcca35fd74d4ae0971b5771fb0f8a04803570c14dd90d5a004b8d5e52a` |
| Retained prior UI executable | `2469fee3f70d6f88f795d3a8a7a505e93938cdd60063aaac3cebed5d228b42b6` |

- `zsh -n scripts/dev/launch-accepted-macos-hub.zsh`: exit 0.
- `scripts/dev/launch-accepted-macos-hub.zsh --check`: exit 0, validated selected
  paths, hashes, permissions and manifest inputs without launching anything.
- Hub checkout HEAD and candidate bundle `TeslatlasHubSourceCommit` both equal
  `77c320a42981d677c009dd8ded2b4e4790d11e90`, on
  `codex/hub-macos-sidebar-redesign`.
- Control app PID 32515 resolves to the exact executable under
  `/Users/owner/dev/teslatlas-lab/candidates/hub-redesign-77c320a-r1/artifacts/Teslatlas Hub.app`.
  Process inspection confirmed all six expected scoped environment values;
  no environment contents or credentials were published.
- Development launchd job `com.teslatlas.hub.development.f7bb592cfd8e9ab9` is running
  as PID 33462 using the retained
  `/Users/owner/dev/teslatlas-lab/candidates/mf1-hub-c209eed-r1/artifacts/teslatlas-hub`.
- Fresh `curl --fail --silent --show-error --max-time 10 --cacert` using the
  fixture's `hub-server-ca.crt` against `https://127.0.0.1:21444/healthz` returned
  exit 0 and `{"status":"ok","version":"2026.36.2"}`.

## Limits and next phase

No new lifecycle tests, guest actions, builds, full suites, visual comparisons,
source edits or publication were performed. Comparison Hub 21443 was untouched.
Original receipts and recovery artifacts were preserved. Current hashes, process
selection and host health support this launch handoff check; they do not establish
redesign visual fidelity or complete functional acceptance.

At 05:00 Europe/London on 22 September, this planning task must independently
review the actual redesign handoff and changes, execute the authorized full
current-Mac coverage, compare the candidate with the approved design, coordinate
any fixes with the Sol/high implementation task, and personally recheck them.
The existing two-stage heartbeat remains active for that second run; no continuing
monitor was created.
