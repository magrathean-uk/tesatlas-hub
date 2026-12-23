# Workspace authority

Updated 2026-09-20 after the owner's requested completion review.
Immediate scope remains the working six-product solution on the current
Apple-silicon Mac. Packaging/distribution and old-platform floors are deferred.

## Current task and goal history

The Mac implementation goal was sent in task
`01a0bdc0-ff49-7e13-ba92-faeab3dad1e3` on 2026-09-20 at 07:39 UTC and marked
complete at 15:48:45 UTC. Its bounded results and receipts remain historical facts.
This task reviewed that development and transcript, found remaining gaps, and
rewrote the plans. The current aggregate state is **MACOS_REVIEW_REOPENED**.
See [the review](docs/development/POST_COMPLETION_REVIEW.md) and
[repair sequence](docs/development/NEXT_PHASE_PLAN.md).

The replacement [Sol goal](docs/development/GOAL_PROMPT.md) is drafted for the owner
to send. This review starts no implementation/native goal, changes no runtime and
performs no publication. A document edit does not alter another task's native goal.
When sent, the directive authorizes the bounded repairs, local synthetic/emulated
integration and source-only publication described below. Preserve accepted work;
do not restart the earlier full F0–F7 programme.

## Scope and ownership

- Native Hub and hub/macos/ control UI/CLI, native Edge/pinned receiver, Protocol,
  TypeScript Node/browser, Swift and supported HA runtime in the existing Mac-hosted
  ARM64 guest are in scope. Hub works independently; optional compositions must work.
- Never inspect, edit, build, test, clean or delegate app/, its tasks or tooling.
  Viewer is excluded; x86/x86_64/amd64/Intel/Azure remain paused.
- Preserve independent main trees, existing changes, source, private data, original
  receipts and repository-roots/ live Git storage. No reset/clean/stash/force-push,
  replacement checkouts or unrelated root Git repair.
- One writer per product; coordinator owns root plans; Hub owns shared runtimes.
  Reconcile live ownership before acting. Closed cohorts/credentials stay closed.
- Keep all macOS Keychain/Touch ID access, signing identity lookup and Xcode signing
  out of this work. Use scoped explicit trust and disposable Firefox NSS profiles.
  No TLS bypass or global trust mutation.
- Follow AGENTS.md, COORDINATION.md and ENVIRONMENT.md. One heavy job holds the shared
  lab lock; remeasure the 30 GiB working floor first. Review found about 14 GiB free.
- Observe other tasks only when the owner asks. No monitoring automation, scheduled
  polling, unsolicited cross-task messages or reopening archived product queues.

## Data and external actions

The previous task's real-data permission was a bounded read-only TeslaMate capture
with a brief authorized pause, completed and cleaned up. Its accepted receipt may
support unchanged assertions. It does not authorize new remote access/capture,
reopening closed credentials or further real collection. Do independent local
synthetic/emulated work first; request only exact additional input needed if a
changed assertion truly cannot be closed from existing valid evidence.

Tesla accounts, public ingress, passive collection, wake/commands and production
changes require separate explicit authority. Never use a vehicle action as a check.
Do not access excluded old private fixtures.

The owner's earlier explicit authority to commit and push validated current work
across the six repositories persists. The new directive includes selective
source/document publication after fixes and review, with remote-head verification.
GitHub is source storage only: no CI, releases, tags, binaries, signing/notarization,
HACS submission, deployment or packaging campaign. Root planning files stay local
where Git indirection is unusable; record that honestly instead of repairing it.
