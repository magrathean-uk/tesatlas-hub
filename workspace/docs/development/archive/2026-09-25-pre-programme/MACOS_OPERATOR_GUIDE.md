# Current-Mac operator guide

Updated 2026-09-22. There is no selected or installed Teslatlas runtime on this Mac.
The prior candidate tree, LaunchAgents, runtime fixtures, logs, scoped test CA and
Teslatlas VM were intentionally removed by the owner.

## Rebuild requirement

Do not use the former launcher as though an accepted artifact still exists. To run
the product again:

1. Verify all six repository `main` heads and clean worktrees.
2. Create a new isolated build/runtime root outside protected source and fixtures.
3. Build the Hub app and backend from the intended published source.
4. Configure only scoped development paths and trust for that new runtime.
5. Run the native, protocol, SDK, browser, Edge and Home Assistant checks required by
   the changed scope.
6. Record fresh source, binary, configuration and receipt identities before calling
   the runtime accepted.

Ports 21443 and 21444, previous LaunchAgent labels and deleted lab paths are not
reserved current resources. Do not restore them from historical documentation
without first defining and reviewing a new runtime plan.
