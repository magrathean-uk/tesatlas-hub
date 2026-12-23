# Round 3 final verification evidence

Repository: teslatlas-home-assistant@63c764b plus the six repository changes listed and SHA-256 sealed in notes.md, on task/M07-T03-served-profile. Verification is against the final working tree as dispatch.sh requires. No commit, push, merge, branch switch or .plan link change was performed. The older evidence below is superseded by this section.

## Final required chain

Command: `uv run --locked pytest && uv run --locked --no-default-groups --group floor pytest && uv run --locked ruff check .`

Executed serially in the task worktree with UV_OFFLINE=1 and TESLATLAS_HA_LIVE=0, using its existing isolated .venv. No parent wrapper or nice invocation was used. Combined exit: 0.

- Default locked suite: PASS, 368 passed, 2 skipped.
- Locked floor suite: PASS, 368 passed, 2 skipped.
- Ruff: PASS, All checks passed.
- Raw final output: verify-r3-final.log.
- Earlier round-3 chain: both suites passed with the same counts; Ruff flagged SIM300 in the new checksum assertion. The assertion order was fixed before the final full-chain rerun. Earlier output: verify-r3.log.
- Focused integration, package and documentation checks: PASS, 162 tests.
- git diff --check: PASS.

## Item-10 location audit

- compatibility/hub.json: profile revision 1.3.0; sha256 28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221; existing workspace-relative receipt path .plan/work/M07-T03/evidence.md; status locally_verified.
- custom_components/teslatlas_hub/current_hub_client.py: PROFILE_ID hub-http-v1@1.3.0 and matching PROFILE_SHA256; profile metadata names the served binding. Discovery accepts additive 1.x revisions with minor >= 3, rejects advertised downgrades/other majors/malformed identifiers before bearer dispatch, and keeps historical fixtures without a profile member. Canonical current keys, including null and zero, take precedence over legacy aliases. Claim HTTP 413 maps to HubPairingError. Existing routes, request headers and claim body remain as the served contract defines.
- README.md: current candidate binding names hub-http-v1@1.3.0 and distinguishes synthetic checks from live acceptance.
- docs/reference/product-versioning.md: embedded protocol contract names hub-http-v1@1.3.0 with local verification scope.
- docs/reference/protocol-readiness.md: 1.3.0 bundle link/hash, retired 1.0.0 statement, canonical key precedence and additive discovery policy.

Architecture also now names 1.3.0. The current-docs test requires every current document to name 1.3.0 and full 1.0.0 identifiers to be described as retired. Regression tests cover the review's discovery and alias rules, all pairing error statuses, and the client/compatibility/bundle checksum chain including all per-file sums and the exact file inventory.

## Bundle, receipt and acceptance boundaries

PASS: all 32 bundled 1.3.0 files match git objects at hub@1a5eeb8 byte for byte, with identical path sets. Compatibility hash and each receipt path validate. The retired 1.0.0 bundle remains unchanged.

No running Hub was required. tests/integration/test_current_hub_client.py uses its repository-owned aiohttp_server loopback fixture and synthetic discovery/current helpers. Both skipped tests are opt-in tests/integration/test_live_hub.py cases. No live Hub or Tesla traffic, private fixtures, installed UI or real-data acceptance was used or claimed.

F4 handover: the workspace ignore exception exists, but this checkout reports the evidence receipt as untracked (?? .plan/work/M07-T03/evidence.md). Its file-existence check passes. The dispatcher must include it in its workspace commit; this worker did not alter Git metadata.

## Storage diagnostic

Read-only clean-development doctor was required by the higher-priority session instruction. Runtime 0.6.8 reports external routing and a dead/unverifiable lifecycle-lock owner, plus optional settings and unmanaged-path warnings. Project ownership registration is not assumed. No repair or cleanup was attempted. Unexpected dot-folders reported: ~/.agent-reach, ~/.asc, ~/.asc-web-session-locks, ~/.claude-science, ~/.grokbot, ~/.swiftpm and ~/dev/.claude.

The sandbox denies process enumeration and hardware sysctl access. run-job failed before launch with cannot read this process start time (exit 125), so the exact verification chain ran under supervised foreground tool execution.

---

## Preserved earlier-round evidence

# M07-T03 verification evidence

Repository: teslatlas-home-assistant, task/M07-T03-served-profile.
Final verification target: a99089f7a7e9f3cb3bd7737549f9da0a4b9682a1 plus exactly the three working-tree changes below. The dispatcher owns the subsequent commit and independent review. No commit, push, merge, branch switch or .plan link change was attempted.

## Final outcome

The approved inventory repair is complete. CURRENT_MEMBER_PATHS and the independent INSTALLED_MEMBER_PATHS fixture explicitly include the exact 32 added profile files, retaining their sorted, closed inventories. The schema, fixture facts and exact count assertions now require 64 installed members. The retired 1.0.0 bundle remains unchanged.

## Item 10 fixes carried forward from the base commit

- compatibility/hub.json: revision 1.3.0; SHA256SUMS hash 28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221; test_receipt_paths points to this existing workspace-relative file. Local verification status replaces historical runtime claims.
- custom_components/teslatlas_hub/current_hub_client.py: PROFILE_ID names hub-http-v1@1.3.0 and PROFILE_SHA256 matches the bundle; HubInfo reports that profile. The client rejects an unsupported supplied discovery profile before sending a bearer. Canonical current-state keys take precedence over retained aliases, preserving explicit null and zero. Request routes and claim body stay as defined by the served contract; PROFILE_ID is metadata, not an invented wire header.
- README.md: current binding is 1.3.0 and acceptance is identified as local synthetic verification.
- docs/reference/product-versioning.md: embedded profile is 1.3.0 and receipt scope is explicit.
- docs/reference/protocol-readiness.md: 1.3.0 bundle link and hash, alias handling, discovery validation and acceptance boundary are documented.

## Bundle and compatibility validation

Compared every bundled file with git objects at hub@1a5eeb8 under protocol/profiles/hub-http-v1/1.3.0, without changing the Hub checkout. PASS: identical path sets, all 32 files byte-identical, all 31 SHA256SUMS entries valid, compatibility revision/hash correct and every receipt path exists. Receipt paths are relative to the workspace root, following tools/gate.sh.

## Final working-tree verification

The exact required chain ran serially with UV_OFFLINE=1 and TESLATLAS_HA_LIVE=0 in this worktree, without nice or the parent wrapper that redirects execution to main. The existing isolated worktree .venv was used; no shared environment was modified.

- uv run --locked pytest: PASS, 332 passed, 2 skipped.
- uv run --locked --no-default-groups --group floor pytest: PASS, 332 passed, 2 skipped.
- uv run --locked ruff check .: PASS, All checks passed.
- Combined chain exit: 0. Full output: verify-r2.log.
- uv run --locked pytest -c pyproject.toml -q <task-work-dir>/test_served_profile.py: PASS, 15 passed. Output: contract-check-r2.log.
- git diff --check: PASS.

The repository's aiohttp loopback fixtures in tests/integration/test_current_hub_client.py cover transport, credentials, identity, TLS, concurrency and parsing. The task acceptance checks reuse its _endpoint helper and unchanged published discovery, vehicles and current examples; they check canonical keys, aliases, nulls, zero and unsupported-profile rejection. No running Hub was required. The only skipped tests are the two opt-in tests/integration/test_live_hub.py cases. No live Hub, Tesla traffic, real data or installed UI acceptance is claimed.

## Storage diagnostic

Read-only clean-development doctor was required by the session instruction. Runtime 0.6.8 reports active external routing but a dead/unverifiable lifecycle-lock owner, optional settings and unmanaged-path warnings. No repair or cleanup was attempted and project ownership registration is not assumed. Unexpected dot-folders reported: ~/.agent-reach, ~/.asc, ~/.asc-web-session-locks, ~/.claude-science, ~/.grokbot, ~/.swiftpm and ~/dev/.claude.

The sandbox denies process enumeration and hardware sysctl queries. The earlier recorded run-job attempt could not pass its process-start-time check; verification therefore ran through supervised foreground tool execution. The parent command wrapper invokes nice and changes to main, so the task's explicit no-nice and worktree constraints take precedence.

## Round 2 changed-path SHA-256 manifest

```text
929df075208749e9d7b629a692cac35d4e3bb765419c513c0d56a973481d13bd  tests/test_matrix_live.py
e873f72e0eb21e7fc3624af61ef42523966fbf3c0ad8a6663b4ab4e7e00e4fe2  tools/ha-runtime-v1.schema.json
216d5ad60d44cbf4b27fc923490e90c14338df38da8e5718a59851ab12c0255d  tools/matrix_contract.py
```

Round 1 failures in suite.log and floor.log are superseded by verify-r2.log. They were solely the now-repaired inventory mismatch. The dispatcher retains responsibility for independent review and committing the explicit paths.
