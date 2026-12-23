# Master plan — finish the working Mac product

Revision: 2026-09-20, post-completion review. **MACOS_REVIEW_REOPENED**.
The implementation task completed MAC-0–MAC-5 and recorded substantial valid
runtime evidence. Independent review found remaining Hub behavior, native-control
integration and acceptance-check gaps. Finish those gaps from the present source;
do not restart development or the broader F0–F7 programme.

[POST_COMPLETION_REVIEW.md](POST_COMPLETION_REVIEW.md) is the current finding record.
[NEXT_PHASE_PLAN.md](NEXT_PHASE_PLAN.md) coordinates the repair; the new
[Sol goal](GOAL_PROMPT.md) is drafted, not sent or started here.

## Product boundary

The current Apple-silicon Mac runs Hub and its own native control UI/CLI, optional
Edge with pinned receiver, and external TypeScript Node/browser and Swift consumers.
Protocol retains its distinct reference/current-Hub/Edge contracts. Home Assistant
uses its supported Container in the existing Mac-hosted ARM64 guest over private
TLS. Hub works independently; all six dependencies must work in supported combinations.

Packaging, distribution, extra OS targets and old-platform floors remain deferred.
The separate app/, Viewer and paused architectures remain excluded. No new frontend,
service framework, public ingress or Tesla-account work is part of this repair.

## What carries forward

Keep the verified read-only real-data import and matching consumers, isolated
backup/restore, strict browser TLS, native UI fixture lifecycle, Edge fault tests
and HA headed lifecycle as bounded observations. The private real-data receipt hash
was rechecked. Do not repeat real-data capture or every historical green suite.
The prior native goal is historically complete; this review does not change it.

| Original milestone | Review disposition |
| --- | --- |
| MAC-0 | Reconcile absent retained runtime, disk and artifact identity |
| MAC-1 | Repair import/live-ID collision, Legacy settings and source-run control |
| MAC-2 | Join receiver/Edge/Hub under the native control path and close runtime cases |
| MAC-3 | Make Swift restart and TS no-op verification reject false positives |
| MAC-4 | Bounded HA result retained; check final affected integration only |
| MAC-5 | Real-data result retained; final combined-product handoff reopened |

## Completion

Close MR-0 through MR-3 in the next-phase plan with focused regression checks,
one coherent current-Mac synthetic integration, accurate artifact/source binding,
an independently reviewed operator handoff and a deliberately retained usable setup.
Only then restore `MACOS_WORKING_PRODUCT_ACCEPTED`. Retain unaffected real-data
proof without pretending it proves live collection. Full F0–F7 remains unaccepted.
