# Workspace authority

Updated 2026-09-20. The latest owner direction is: “focus … a working product on
macos first … all should be working on mac … don't worry of packaging … act like
a software architect.” This supersedes the earlier immediate F0–F7 execution order.

## Current task and outcome

This task refreshes agent guidance, reassesses current evidence, and writes one
coordinated macOS-first plan and replacement /goal for the owner to send. It does
not start the replacement goal or implementation. The earlier full-solution goal
was sent on 2026-09-19 and did execute; describing all development as “not started”
is incorrect. Its accepted results and archived task history remain retained.
Rewriting documents does not change another task's native goal state.

The immediate milestone is a working source-run product on the current
Apple-silicon Mac: native Hub and its Mac control UI/CLI, native Edge and necessary
pinned receiver/proxy, Protocol, TypeScript Node/browser, Swift, and Home Assistant
in a supported runtime hosted on this Mac. Hub works independently; companions
remain optional to a user, but all six products must work for this milestone.

Packaging, installers, release/distribution work, catalog publication, package
reproducibility, predecessor package upgrade/rollback, additional OS targets and old
platform floors are deferred. They are recorded backlog, not prerequisites for
making the Mac product work. The wider F0 ledger remains a requirements record,
not the current execution queue.

## Boundaries and ownership

- Never inspect, edit, build, test, clean or delegate app/, its tasks or tools.
  The native Hub control app under hub/macos/ is a separate, in-scope component.
- Viewer is deferred. x86/x86_64/amd64/Intel/Azure remain paused. SDK iOS and older
  macOS floors are later platform work; current macOS is the immediate target.
- Preserve independent main trees, existing changes, original receipts, private
  data and repository-roots/ live Git storage. No reset, clean, stash, force push
  or unrelated Git repair. Do not create replacement checkouts routinely.
- Coordinator owns root plans and acceptance; one writer per product. Hub owns
  shared runtimes. Reconcile interrupted-run ownership before changing a live
  service, guest, runtime root or lock. Archived cohorts/credentials stay closed.
- Follow root AGENTS.md and COORDINATION.md for Sol-first delegation and checks.
  One heavy build/VM installation at a time; follow ENVIRONMENT.md disk limits.
  Keep automation paused and legacy task queues closed.

## Execution and external actions

When sent, the draft goal authorizes source implementation, focused tests and
isolated local Mac integration. Reuse existing tools/runtimes; no new packaging
campaign or extra guest is implied. Continue reversible authorized work without
repeated approval. This reassessment performs no implementation or runtime changes.

The earlier sent goal authorized validated source-only GitHub commits/pushes to
the six existing repositories. The replacement prompt retains that authority for
completed source fixes; publishing is not an acceptance prerequisite. No CI,
releases, tags, binary assets, signing/notarization, HACS submission or production
deployment is authorized. This reassessment performs no publication.

Real Tesla accounts, public ingress, collection and vehicle actions still need
separate explicit authority. Prepare collector behavior with local emulation and
fresh synthetic data. Use fresh owner-supplied read-only data for real-data checks;
never reuse excluded old private fixtures or use a wake/command as a health check.
Missing input blocks only the dependent claim while ready local work continues.
