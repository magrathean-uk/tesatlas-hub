## RESULT REV-M02-T11
status: done
summary: verdict: changes-required
  reviewed: 3404020
  Review complete; findings included below because the read-only sandbox prevents writing findings.md.
changes: none
verification: PASS - frozen diff and relevant call paths inspected; git diff --check main...3404020; no builds or tests run
risks: caller authentication gap below
questions_for_g: none
### Findings
1. **Blocking - confirmed purge accepts unauthenticated callers.** `src/runtime/operator/authority.rs:407` dispatches the destructive request through `src/runtime/operator/channel.rs:485`, which reads and handles requests without authenticating the connecting process. Authentication at `channel.rs:271` runs only on the CLI side to identify the service. With the window closed and refused credentials present, any other process running as the owner can connect to `operator/control.sock`, send the purge request with `confirm:true`, and trigger deletion without invoking the owner-side CLI. Socket permissions restrict access by user but do not authenticate the CLI. **Required fix:** authenticate the requesting peer on the service side before dispatch, enforcing the owner UID and authorised Hub executable identity; verify that an unrelated process running as the owner is refused without deletion.

No additional defects found within the requested review lens. No copied/adapted-code indicators or foreign attribution markers found in the reviewed diff.
