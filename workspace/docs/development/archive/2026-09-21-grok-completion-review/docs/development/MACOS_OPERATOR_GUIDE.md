# macOS source-run operator guide

**Current retained source-run — 2026-09-20:** the repair LaunchAgent
`com.teslatlas.hub.development.mrrepair20260920` is listening on
`https://127.0.0.1:21444` with `TESLATLAS_HUB_DEVELOPMENT=1` and
`TESLATLAS_HUB_DEVELOPMENT_MODE=edge`. Stable binaries live under
`/Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-mr-repair-20260920-r1/bin`.
The combined pinned-receiver → Edge spool → app-managed Hub proof is
`evidence/mr-f6-receiver-edge-hub.json` (SHA-256
`bb91212755a4b3097b3bb71ec6faddcfe0917e0f7cc3185c0c5bf1a896f0bb13`).
The MR-3 closeout receipt is `evidence/mr3-closeout.json` (SHA-256
`2740d228e5fff8bac906c405ff5a45efd2b71ec86048b480f33a4f6c256436f3`):
packed Node 26.7.0, strict-NSS Firefox, Swift restart comparison and HA
pairing/read/restart against this 1-vehicle current-only edge cohort.
The live Hub config allows CORS origin `http://127.0.0.1:4174`. Catalogue
projection is schema 2.1; a schema-2.2-only client is fail-closed with HTTP
406/503. Teslatlas Hub.app would derive LaunchAgent
`com.teslatlas.hub.development.eaf934d42f143756` from these paths and cannot
address the Python-written `mrrepair20260920` job; Restart of this job is
`launchctl kickstart -k "gui/$(id -u)/com.teslatlas.hub.development.mrrepair20260920"`.
The existing `debian13-arm64` guest is running with guest `127.0.0.1:18443`
forwarded to Mac `21444`. The separate provisional `com.teslatlas.hub`
service on `21443` is still untouched comparison-only. Host free space is
above the 30 GiB floor. Use pinned Node `26.7.0` on `PATH` for TypeScript
commands; the absolute `npm` executable alone follows ambient Node through
its shebang. Independent Sol/high review of this closeout accepted with no P1/P2 on
2026-09-20. Aggregate state is `MACOS_WORKING_PRODUCT_ACCEPTED` for the
current-Mac 1-vehicle edge source-run only; packaging, older platforms and
the F0–F7 ledger remain deferred backlog.

This guide covers the current Apple-silicon MAC-0 through MAC-5 development
setup. It is not an installer, release, production deployment, or older-platform
guide. The latest recorded state and review observations are in
[`MACOS_RUNTIME_MANIFEST.json`](MACOS_RUNTIME_MANIFEST.json).

## Safety boundary

- Do not run anything under `app/` or Viewer.
- Do not use `security`, change the login/System Keychain, look up signing
  identities, or permit Xcode to sign. No remaining step may trigger Touch ID.
- Keep Hub on Mac loopback and HA on the existing ARM64 guest. The accepted bounded
  read-only real-data import is complete and cleaned up; no further real-data access,
  passive collection or production use is authorized by this guide.
- Never disable TLS verification, expose public ingress, access a Tesla account,
  collect real telemetry, or issue a vehicle command from this setup.
- Do not start a heavy build, Xcode build, image pull, or VM installation until
  `df -h /` shows at least 30 GiB available. Only the coordinator acquires the
  shared heavy-build lock and records its PID. Source-run Serve modes are
  `fixture` (historical seeded catalogue), `standalone` (empty/import-only,
  collectors disabled) and `edge` (explicit `collector.edge` only).

## Current retained baseline

The previously retained Hub ran through the unsigned native app as the private
per-user development LaunchAgent
`com.teslatlas.hub.development.mrrepair20260920` on
`https://127.0.0.1:21444`. Inspect it without mutation:

```sh
launchctl print "gui/$(id -u)/com.teslatlas.hub.development.mrrepair20260920"
curl -sS --cacert \
  /Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-mr-repair-20260920-r1/runtime/hub-fixture/hub-server-ca.crt \
  https://127.0.0.1:21444/healthz
```

The separate retained provisional LaunchAgent `com.teslatlas.hub` remains on
port `21443` for comparison only. Its older binary is not current-source
evidence and must not support an acceptance claim.

The existing `debian13-arm64` guest uses a private remote forward from guest
`127.0.0.1:18443` to the current Mac Hub at `127.0.0.1:21444`. The Hub CA is supplied directly to
the guest/container; it is never installed in macOS trust stores. Detailed HA
steps are in
[`MAC4_RUNTIME_HANDOFF.md`](../../teslatlas-home-assistant/docs/development/MAC4_RUNTIME_HANDOFF.md).

## Build the current native Hub

After the disk and shared-lock gates pass, build only the development binary and
fixture generator:

```sh
cd /Users/owner/dev/source/teslatlas-service
scripts/dev/run.sh hub cargo build --locked --bin teslatlas-hub --example interop_fixture
```

Create a fresh owner-only runtime root; do not overwrite the retained provisional
fixture. Put config at mode `0600` and state/log directories at mode `0700`.
Run the generated fixture once, then use the source binary for all CLI/service
operations:

```sh
CURRENT_HUB=/Users/owner/dev/teslatlas-lab/build/hub/target/debug/teslatlas-hub
CURRENT_FIXTURE=/Users/owner/dev/teslatlas-lab/build/hub/target/debug/examples/interop_fixture
CURRENT_ROOT=/PRIVATE/OWNER/ROOT
CURRENT_CONFIG="$CURRENT_ROOT/config.toml"
umask 077
"$CURRENT_FIXTURE" --output "$CURRENT_ROOT" --port 21444
chmod 600 "$CURRENT_CONFIG"
chmod 700 "$CURRENT_ROOT/hub"
"$CURRENT_HUB" --config "$CURRENT_CONFIG" status
"$CURRENT_HUB" --config "$CURRENT_CONFIG" doctor
TESLATLAS_HUB_DEVELOPMENT=1 \
  "$CURRENT_HUB" --config "$CURRENT_CONFIG" serve
```

The fixture output directory must not already exist. The last command is the
foreground, source-only fallback: stop it with `Ctrl-C` and do not run it at the
same time as the development LaunchAgent. `init` is for a new non-fixture config;
run `"$CURRENT_HUB" --config "$CURRENT_CONFIG" init` only when the selected
config was prepared for that path.

Keep the endpoint on loopback. Private paths, invitations, bearer credentials,
keys, vehicle identifiers, and raw observations do not belong in receipts.

## Run the unsigned native control app

The project declares `CODE_SIGNING_ALLOWED=NO`. Generate and build it without an
identity lookup:

```sh
cd /Users/owner/dev/source/teslatlas-service/hub/macos/TeslatlasHubApp
xcodegen generate
xcodebuild \
  -project TeslatlasHubApp.xcodeproj \
  -scheme TeslatlasHubApp \
  -configuration Debug \
  -derivedDataPath /Users/owner/dev/teslatlas-lab/build/hub/macos-app-current-source-r1 \
  CODE_SIGNING_ALLOWED=NO CODE_SIGN_IDENTITY= build test
```

Run the built executable directly with the five explicit development variables
documented in
[`DEVELOPMENT.md`](../../hub/macos/TeslatlasHubApp/DEVELOPMENT.md). Do not launch
through Finder because it will not inherit them. In development mode, Start,
Status, Stop and Restart control only the source-run development LaunchAgent;
package install/update/uninstall paths are unavailable.

For the retained layout, the complete source-run command is:

```sh
CURRENT_HUB=/Users/owner/dev/teslatlas-lab/build/hub/target/debug/teslatlas-hub
CURRENT_ROOT=/Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-mr-repair-20260920-r1/runtime/hub-fixture
CURRENT_APP="/Users/owner/dev/teslatlas-lab/build/hub/macos-app-current-source-r1/Build/Products/Debug/Teslatlas Hub.app/Contents/MacOS/Teslatlas Hub"
env \
  TESLATLAS_HUB_DEVELOPMENT=1 \
  TESLATLAS_HUB_DEVELOPMENT_BINARY="$CURRENT_HUB" \
  TESLATLAS_HUB_DEVELOPMENT_CONFIG="$CURRENT_ROOT/config.toml" \
  TESLATLAS_HUB_DEVELOPMENT_STATE_DIRECTORY="$CURRENT_ROOT/app-state" \
  TESLATLAS_HUB_DEVELOPMENT_LOG_DIRECTORY="$CURRENT_ROOT/app-logs" \
  "$CURRENT_APP"
```

Use the app's **Start Hub**, **Stop Hub** and **Restart Hub** buttons for the
development service. Verify the result and inspect its owner-only logs with:

```sh
launchctl print "gui/$(id -u)/com.teslatlas.hub.development.mrrepair20260920"
tail -n 200 "$CURRENT_ROOT/app-logs/hub.out.log"
tail -n 200 "$CURRENT_ROOT/app-logs/hub.err.log"
```

To create a short-lived invitation, stop this exact development Hub in the app,
redirect the non-interactive JSON presentation to a new owner-only file, then
start the Hub again in the app. The exact terminal equivalent, used only for a
bounded synthetic acceptance handoff, is:

```sh
REPAIR_ROOT=/Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-mr-repair-20260920-r1
CURRENT_HUB="$REPAIR_ROOT/bin/teslatlas-hub"
CURRENT_CONFIG="$REPAIR_ROOT/runtime/hub-fixture/config.toml"
DEVELOPMENT_LABEL=com.teslatlas.hub.development.mrrepair20260920
DEVELOPMENT_PLIST="$REPAIR_ROOT/runtime/app-state/.$DEVELOPMENT_LABEL.plist"
umask 077
launchctl bootout "gui/$(id -u)/$DEVELOPMENT_LABEL"
"$CURRENT_HUB" --config "$CURRENT_CONFIG" pair \
  --label "synthetic acceptance consumer" \
  --expires-in-seconds 900 \
  --json \
  > "$REPAIR_ROOT/runtime/app-state/invitation.json"
chmod 600 "$REPAIR_ROOT/runtime/app-state/invitation.json"
launchctl bootstrap "gui/$(id -u)" "$DEVELOPMENT_PLIST"
# CLI pair/backup/repair/serve cannot run while Serve holds the lifetime lock.
# doctor, status, serve-preflight and control paired-devices can.
"$CURRENT_HUB" --config "$CURRENT_CONFIG" status
"$CURRENT_HUB" --config "$CURRENT_CONFIG" control paired-devices
```

The invitation contains a one-use secret: never print it, copy it into a
receipt, or retain it after the intended consumer has claimed it. Revocation is
an explicit destructive operation; use `control revoke-device` only with the
exact synthetic device UUID selected from `paired-devices`.

Use the canonical binary path under `/Users/owner/dev/teslatlas-lab/build`.
Do not pass the checkout's `target` symlink: development-mode path validation
correctly rejects symbolic path components. The app pre-creates or narrowly
repairs its exact launchd logs as owner-only `0600` files before start/restart.

## Edge, Protocol and SDK consumers

Build native Edge only after the current Hub handoff is ready. The receiver
requires exact Go 1.27.0 from the retained task toolchain, not the host's 1.27.1:

```sh
cd /Users/owner/dev/source/teslatlas-service
scripts/dev/run.sh teslatlas-edge cargo build --locked --release \
  --target-dir /Users/owner/dev/teslatlas-lab/build/teslatlas-edge/mac2-current-source-r1/rust-target
cd teslatlas-edge
RUNNER_TOOL_CACHE=/Users/owner/dev/teslatlas-lab/toolchains \
GO_BINARY=/Users/owner/dev/teslatlas-lab/toolchains/go1.27.0-darwin-arm64/bin/go \
  scripts/build-fleet-telemetry-bridge.sh \
    --target darwin-arm64 \
    --output /Users/owner/dev/teslatlas-lab/build/teslatlas-edge/mac2-current-source-r1/teslatlas-fleet-telemetry
```

Use fresh synthetic Edge state, mTLS material and bearer files. Start the
receiver before Edge, stop it before Edge, and never bind a public/LAN listener
for this milestone. The acceptance matrix must cover pending delivery, lost ACK,
deduplication, conflicting identity, bounded capacity, credential rotation and
separate receiver/Edge/Hub restarts.

The retained accepted source artifacts are the Edge SHA-256
`7177bb4a683938fcb38bf6309a36bee69b0ede12b6f36d59f5c21503de15d848`
and receiver SHA-256
`8abeeb2a4e0655a54f3235ca18e43b8a91ce044955a712af381b7636b4f568d1`.
Recompute both before use; a different digest requires a fresh acceptance run.
The source Edge process has no service-status or stop subcommand. With an
owner-only synthetic config whose receiver and Hub listeners are explicitly
loopback-only, use this exact lifecycle in one shell:

```sh
EDGE_ROOT=/PRIVATE/OWNER/EDGE
EDGE=/Users/owner/dev/teslatlas-lab/build/teslatlas-edge/mac2-current-source-r1/rust-target/release/teslatlas-edge
RECEIVER=/Users/owner/dev/teslatlas-lab/build/teslatlas-edge/mac2-current-source-r1/teslatlas-fleet-telemetry
EDGE_CONFIG="$EDGE_ROOT/config.toml"
RECEIVER_CONFIG="$EDGE_ROOT/fleet-telemetry.json"
mkdir -p "$EDGE_ROOT/logs"
chmod 700 "$EDGE_ROOT" "$EDGE_ROOT/logs"
shasum -a 256 "$EDGE" "$RECEIVER"
"$EDGE" --config "$EDGE_CONFIG" init
"$EDGE" --config "$EDGE_CONFIG" doctor
TESLATLAS_FLEET_TELEMETRY_BEARER_FILE="$EDGE_ROOT/receiver-token" \
  "$RECEIVER" -config="$RECEIVER_CONFIG" \
  >"$EDGE_ROOT/logs/receiver.log" 2>&1 &
RECEIVER_PID=$!
"$EDGE" --config "$EDGE_CONFIG" serve \
  >"$EDGE_ROOT/logs/edge.log" 2>&1 &
EDGE_PID=$!
tail -n 200 "$EDGE_ROOT/logs/receiver.log" "$EDGE_ROOT/logs/edge.log"
kill -TERM "$RECEIVER_PID"
wait "$RECEIVER_PID"
kill -TERM "$EDGE_PID"
wait "$EDGE_PID"
```

The receiver config must bind its vehicle listener and status listener only to
Mac loopback and point its patched Teslatlas dispatcher at Edge loopback; the
example's `0.0.0.0:443` default is not acceptable for this milestone. The stop
order above is receiver first, then Edge. `init`, credential enrol,
credential rotate and receiver-token rotate create or emit secrets; run them
only in a private owner-only root and do not retain their output in evidence.
The installed service helper under `/usr/local/libexec` is not the current
source-run runtime and must not be used to claim this milestone.

Protocol is a reference/conformance dependency rather than a service. Its current
generator, unit, rich-profile and Hub/Edge profile suites must be rerun against
the final source handoffs.

The TypeScript checkout requires retained Node 26.7.0 and npm 11.19.0:

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-sdk-typescript
PATH="/Users/owner/dev/teslatlas-lab/tooling/node-v26.7.0-darwin-arm64/bin:$PATH" npm run verify
```

Run `scripts/test-hub-node.mjs`, `scripts/test-hub-sync-contract.mjs`,
`scripts/test-hub-semantic-node.mjs`, and the real-browser harness only with
fresh owner-only consumer inputs. The semantic Node entry is read-only: its
credential store rejects save and clear, and it performs no claim or rotation.
Browser pairing
must fail before network I/O without a pin-capable transport. Browser reads must
use literal default `fetch`, normal certificate validation and CORS. A macOS
Keychain trust import and a certificate-error bypass are both nonconforming.
The existing Chrome harness therefore cannot be used under the current
no-Keychain policy. The accepted Mac lane uses Homebrew NSS `certutil` to create
a disposable owner-only Firefox SQL NSS database, imports only the current Hub
CA, disables enterprise roots, and launches Playwright Firefox with
`ignoreHTTPSErrors: false`. The profile is removed after the run. Do not
substitute a manual import or certificate bypass.

Build the external Swift consumer after the disk gate passes:

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-sdk-swift/Examples/CurrentHubConsumer
swift run FourLibraryContractConsumer
swift test
swift build -c release
swift run -c release CurrentHubConsumer /PRIVATE/current-hub-consumer.json
```

`CurrentHubConsumer` receives the private CA as its owner-only DER input, so it
does not modify Keychain trust. Its config and invitation files must be regular,
owner-owned mode-`0600` files. Its current MAC-5 config and secure output fields
are documented in the example's
[`README.md`](../../teslatlas-sdk-swift/Examples/CurrentHubConsumer/README.md).

## Home Assistant

Use only the existing `debian13-arm64` guest. Inside its private MAC-4 root,
combine the guest system CA bundle and Hub CA into an owner-only file under
`/config`; point only the HA process at that bundle with both `SSL_CERT_FILE`
and `REQUESTS_CA_BUNDLE`. Home Assistant's managed HTTP connector uses the
latter. Do not alter global guest or Mac trust. After the host disk gate passes,
resolve the pinned official HA image, validate Compose, then start the single
`homeassistant` service.

The retained current runtime uses Home Assistant `2026.8.3` from exact arm64
digest `sha256:14931c6b13756317849f46da1d01b45937a1150db66c081cfe529d48215943fe`.
Its read-only 31-file component payload has manifest SHA-256
`e3ce825c87b4cab40372fe381aa3a39bbc7e7e0b86ede7dc168899b9b052d56f`.
Strict TLS health passes from both the guest and the Container through guest
loopback `18443` to the current Mac Hub on `21444`; global trust remains
untouched. The Container points both `SSL_CERT_FILE` and
`REQUESTS_CA_BUNDLE` at the same config-local combined bundle; the latter is
required by Home Assistant's managed HTTP connector.

The exact retained guest checkout is
`/home/owner.guest/teslatlas-mac4-20260920-r1`. Operate only its single HA
service through strict SSH:

```sh
SSH_CONFIG=<private-path>
GUEST=teslatlas-debian13-arm64
HA_ROOT=/home/owner.guest/teslatlas-mac4-20260920-r1
ssh -F "$SSH_CONFIG" "$GUEST" "cd '$HA_ROOT' && sudo docker compose config --quiet"
ssh -F "$SSH_CONFIG" "$GUEST" "cd '$HA_ROOT' && sudo docker compose ps"
ssh -F "$SSH_CONFIG" "$GUEST" "cd '$HA_ROOT' && sudo docker compose up -d homeassistant"
ssh -F "$SSH_CONFIG" "$GUEST" "cd '$HA_ROOT' && sudo docker compose logs --tail=200 homeassistant"
ssh -F "$SSH_CONFIG" "$GUEST" "cd '$HA_ROOT' && sudo docker compose restart homeassistant"
ssh -F "$SSH_CONFIG" "$GUEST" "cd '$HA_ROOT' && sudo docker compose stop homeassistant"
```

Run these two forwards in separate foreground terminals, and stop each with
`Ctrl-C`:

```sh
ssh -F "$SSH_CONFIG" -N \
  -R 127.0.0.1:18443:127.0.0.1:21444 "$GUEST"
ssh -F "$SSH_CONFIG" -N \
  -L 127.0.0.1:18123:127.0.0.1:8123 "$GUEST"
```

Use the UI only at `http://127.0.0.1:18123/`. Complete setup, two scheduled
refreshes, outage and recovery, dynamic vehicle add/remove, same-entry
reauth/reconfigure, reload, disable/enable, process/container restart,
diagnostics redaction, unload and removal. Preserve unrelated HA state. Never
run `docker compose down -v`; volume deletion is outside this source-run guide.

## Troubleshooting without weakening trust

First establish ownership and process state without changing it:

```sh
df -h /
launchctl print "gui/$(id -u)/com.teslatlas.hub.development.mrrepair20260920"
"$CURRENT_HUB" --config "$CURRENT_ROOT/config.toml" doctor
"$CURRENT_HUB" --config "$CURRENT_ROOT/config.toml" status
ssh -F "$SSH_CONFIG" "$GUEST" "cd '$HA_ROOT' && sudo docker compose ps"
```

If HA cannot reach Hub, keep verification strict and test the exact guest
loopback forward with the config-local CA bundle:

```sh
ssh -F "$SSH_CONFIG" "$GUEST" \
  "openssl s_client -connect 127.0.0.1:18443 -verify_ip 127.0.0.1 -verify_return_error -CAfile '$HA_ROOT/ha-config/teslatlas-private/ca-bundle.pem' </dev/null"
```

Then inspect the owner-only Hub and HA logs above. Do not work around a failure
with Keychain import, global trust changes, `ignoreHTTPSErrors`, disabled
certificate verification, public binding, or a different historical runtime.

## Backup and recovery

With the current source Hub stopped for restore, create a data-only backup,
verify it, and restore it to a separate fresh directory:

```sh
"$CURRENT_HUB" --config "$CURRENT_CONFIG" backup --destination /PRIVATE/backup-generation
"$CURRENT_HUB" verify-backup --source /PRIVATE/backup-generation
"$CURRENT_HUB" restore-data \
  --source /PRIVATE/backup-generation \
  --destination /PRIVATE/restored-data
umask 077
openssl rand 32 > /PRIVATE/SEPARATE/recovery.key
chmod 600 /PRIVATE/SEPARATE/recovery.key
"$CURRENT_HUB" --config "$CURRENT_CONFIG" export-recovery-credentials \
  --destination /PRIVATE/SEPARATE/recovery-credentials.aes256gcm \
  --recovery-key-file /PRIVATE/SEPARATE/recovery.key
"$CURRENT_HUB" --config /PRIVATE/restored-config.toml restore-recovery-credentials \
  --source /PRIVATE/SEPARATE/recovery-credentials.aes256gcm \
  --recovery-key-file /PRIVATE/SEPARATE/recovery.key
```

A data restore intentionally excludes collector authority, Hub TLS identity,
configuration and service state. Re-pair clients and prove the same synthetic
data/identity semantics after reconstruction; never claim those excluded secrets
were restored. If recovery of the collector decryption and cursor-signing keys is
required, export them separately with `export-recovery-credentials` into an
AES-256-GCM encrypted file stored away from the data backup, and retain its
exact 32-byte recovery key separately again. A data-only restore must fail
closed before those keys are supplied. The current-source acceptance proved
that failure, restored the separate key envelope into a fresh directory, then
freshly paired the packed Node SDK and read the same two vehicles and five
drives with pagination, 304, typed-error and rotation checks.

## Historical acceptance boundary — reopened by review

The prior task recorded MAC-0 through MAC-5 accepted for the current Apple-silicon
Mac source-run product. The review now reopens the aggregate claim; the bounded
real-data observations below remain retained. The owner-only real-data receipt is
`/Users/owner/dev/teslatlas-lab/runtime-fixtures/macos-realdata-20260920/mac5-real-acceptance.private.json`
at SHA-256 `a98bebe3aa828ceed3bde30b381690133b6019f44552d75d7a71b3b150e699db`.
Its 787,728-byte read-only TeslaMate dump has SHA-256
`ff78fefa7396fe2aac356cda702d7a2b55b70cdc112b94cd43ab13762f12cb09`
and contained one car, four drives, 5,278 positions, four states and no charging
rows. TeslaMate was never written and returned healthy within 15 seconds.

Final Hub binary SHA-256
`4749ad918414664d2a55f8bf7c07c23b2cae39ea1789a68e5034b47d752c603e`
produced the same 3,429-byte canonical semantic SHA-256
`621d88a12417871a8b28d33933083b4e1a7376a4b7e9049d9381bdcc699ba8c8`
through Node, strict-NSS Firefox, Swift and restored Node: four vehicles, drive
counts `[4,0,0,0]`, page boundary `[3,1]`. Swift fresh claim, rotation, restart
and revocation passed. Home Assistant 2026.8.3 loaded 52 enabled entities across
Container restart; the primary vehicle was offline with 12 unknown entities,
and removal restored the exact unrelated 7-entry/3-device/17-entity baseline.
Backup, verification and isolated restore reproduced the exact semantic digest
after fresh pairing. Temporary database, role, tunnels and recovery secrets were
removed, and the real-data test runtime was stopped; the synthetic `21444` runtime
remains active. Independent Sol/high review returned `ACCEPT_NO_P1_P2_P3`.

The historical result was `MACOS_WORKING_PRODUCT_ACCEPTED`; the current aggregate
state is `MACOS_REVIEW_REOPENED`, with neither full-solution nor cross-platform acceptance. It does not authorize further Tesla-account access, passive collection,
public ingress, production deployment, vehicle wake/commands, App/Viewer work,
packaging/distribution or old-platform validation. Those remain separately gated
or deferred, and secret material remains outside the repository and receipts.
