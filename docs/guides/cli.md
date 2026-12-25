# CLI reference

The authoritative command list is emitted by the exact binary:

```sh
tesatlas-hub --help
tesatlas-hub COMMAND --help
```

## Platform invocation

`tesatlas-hub` in the reference tables is shorthand, not a promise that every
package adds the binary to `PATH`. Use the installed platform form:

| Platform | Data/config commands | Service commands |
|---|---|---|
| Debian package | `runuser -u tesatlas -- /usr/bin/tesatlas-hub` | `sudo /usr/bin/tesatlas-hub` |
| macOS app | `"/Applications/Tesatlas Hub.app/Contents/Resources/tesatlas-hub"` as the signed-in user; use `~/Applications` if installed there | Start, Stop and Restart in the app |
| Source checkout | `./target/release/tesatlas-hub` | Depends on the operator's supervisor |

Pass `--config ABSOLUTE_PATH` before or after the command. Commands that need
credentials accept private files or bounded standard input; secrets must never
appear in process arguments.

## Setup and service

| Command | Purpose |
|---|---|
| `init` | Initialize or migrate the local Hub database. |
| `bootstrap` | Create the configured packaged Linux store. |
| `setup` | Forward a Legacy authorisation code, PKCE verifier and redirect URI to the running service as bounded JSON on standard input. Token files are refused. `setup begin` and `setup complete` do the Legacy sign-in without that material, on a server without a screen. |
| `setup-fleet` | Set up Fleet polling with your own application. See `setup-fleet --help` for registration, sign-in, discovery and activation. |
| `configure-fleet-telemetry` | Always refused. This release supports Fleet polling only. |
| `lan-tls` | Make the TLS identity that phones pair with. `--host NAME.local` is for a Mac Hub set up with the owner sign-in and refuses a history-only Hub. `--listen-ip IPV4` is for a history-only Hub; see [Private LAN listener](configuration.md#private-lan-listener-for-a-history-only-hub). The Mac app runs the right one for you. |
| `serve` | Run the HTTP service in the foreground. |
| `service status\|start\|stop\|restart` | Control the installed Linux service; Linux only. |

`setup begin` asks the running service for a Legacy sign-in address and prints
it as JSON: `authorizeUrl`, `expiresAt` (Unix seconds, 10 minutes ahead) and
the steps to follow. The service keeps the matching PKCE verifier and state in
its memory only; a newer `begin` or a service restart drops them.
`setup complete` reads one line, at a prompt with echo off or from standard
input: the full address of the page the browser landed on, or a JSON object
with `code` and `state`. Nothing of it is an argument. It takes `--vehicle-id`
and `--all-vehicles` as `setup` does and prints the same report, with
`collectionState`, `collectionCode` and `collectionMessage` added when
`interval_seconds` is 0 and nothing will be recorded. Both need an open
collection window in the default mode. See
[Sign in again on a server without a screen](../operations/collection-windows.md#sign-in-again-on-a-server-without-a-screen).

On macOS, `control sign-out` disables the per-user agent, stops Hub and removes
the persisted Tesla account credentials. It stays stopped across logins until
**Start Hub** in the app enables it again. After a take-over its answer also
says whether the source application's copy of the login may be spent; see
[Going back to a history-only Hub](../releases/migration.md#going-back-to-a-history-only-hub).

On macOS, `control rotate-credential-key` stops a running Hub, rotates the key and
starts the Hub again, also when the rotation fails; its answer names the service
`started` or `stopped`. On Linux, stop the service first, then run
`control sign-out` or `control rotate-credential-key` as the service's own account.
Any other account, root included, is refused before anything is stopped.

## Health and maintenance

| Command | Purpose |
|---|---|
| `status` | Print local state: service readiness (`ready`, `readinessReason`), the one `collectionAttention`, healthy `readinessDetail`, `collectorRunning`, the redacted lease timing and, only while a cadence rule is broken, `collectorCadenceError`. Current location labels, credentials and Tesla's ID of the car are omitted, but the car's name, its Hub IDs and the database path are shown: remove them before you share the output (see the [runbook](../operations/runbook.md#daily-health)). |
| `recording-check` | Say in one JSON line, without identifiers, whether continuous recording works. Exit status 0 means it does; 1 means it does not, or that this cannot be told. Reads only, without the network. Reason codes and scheduling: [runbook](../operations/runbook.md#check-that-recording-has-not-stopped). |
| `doctor` | Check database, credentials, TLS, and collector readiness. Collection attention alone does not fail it; an independent integrity, credential, unresolved Legacy refresh, TLS, stale-lease or stream-recovery fault does. |
| `collector retry\|resume <UUID>\|gaps acknowledge` | Ask the running collector to retry after a refusal, clear one car's collector pause, or mark alert gaps as seen. They record a request the collector applies within seconds; they are not `control pause` and `control resume`. Output shapes: [Collector](configuration.md#when-collection-stops-or-a-car-is-held). |
| `preflight` | Confirm one configured vehicle can be served. |
| `storage-census` | Print what the history packs hold on disk and how much of it nothing needs any more. `--reclaim` deletes that part, as the running service does by itself. Stop the service first. |
| `repair` | Validate integrity, remove orphaned packs and clear ended rotation-grace successors. |
| `observe` | Observe one admitted vehicle for a bounded duration. It refuses at once, with the cadence message, when the collector cadence breaks a rule; unlike `serve` it never waits. |

## Data and recovery

| Command | Purpose |
|---|---|
| `backup` | Create a data-only backup generation. |
| `verify-backup` | Verify one immutable backup without mutation. |
| `restore-data` | Restore data into a new directory without credentials. |
| `generate-backup-password` | Print one new random recovery password for encrypted backups. The Hub saves it nowhere. |
| `export-recovery-credentials` | Export keys into a separately encrypted recovery file. |
| `restore-recovery-credentials` | Restore that key export into a matching data restore. |
| `pair` | Create a short-lived (at most 24 hours), single-use device pairing invitation (stop the Hub first; use `control pair` while it runs). On a terminal it prints a QR of the link above the link itself. `--vehicle UUID` (repeatable) grants only those vehicles, `--all-vehicles` or no flag grants every vehicle active when the invitation is claimed. `--no-qr` prints the link only; `--qr` prints the QR even when output is piped. |

## Migration and interoperability

| Command | Purpose |
|---|---|
| `source-check` | Read-only source application compatibility and inventory check. |
| `migrate` | Import history from a read-only source connection. |
| `take-over-source-token` | [Transfer the stored login](../releases/migration.md#command-line-take-over) after importing history and stopping the source application. |
| `observation-watermark` | Capture a durable cutover watermark. |
| `verify-observation` | Prove a newer observation was committed. |

`take-over-source-token` uses the source application's database role. For a
remote source, use `?sslmode=verify-full` on the `--source` URL or forward
PostgreSQL through SSH and connect to `127.0.0.1`. For this command Hub
requires verified TLS by default except on literal loopback addresses, where it
skips the TLS probe unless you specify `?sslmode=verify-full`. That exception is
for take-over, and for a Hub whose configuration is not history-only. When the
configuration is history-only (the Debian route), `source-check` and `migrate`
read with the restricted history role and always probe, even on `127.0.0.1`. If
the server offers TLS they verify its certificate against the system trust store
and never fall back to a clear connection, so a PostgreSQL started with
`ssl = on` and a self-signed certificate fails with `source_unavailable` (its
guidance says the certificate was rejected) until you turn `ssl` off or trust its certificate; see
[Choose how the Hub reaches the database](install-debian.md#choose-how-the-hub-reaches-the-database).

Only on a trusted private network, `--allow-plaintext-source` permits
unencrypted take-over if PostgreSQL declines TLS and every resolved address
is private or loopback. The flag cannot override `verify-full` or a failed
TLS handshake. [History-only reads](../releases/migration.md#read-only-history-mirror)
use a separate restricted role and do not need this flag.

Import checks read the source schema and report whether this Hub recognises it.
The schema cannot establish the release of the running source application. After
checking the supported-release guidance, pass `--accept-schema-evidence` to
acknowledge that limit; `migrate` requires the flag. The earlier schema flag is
deprecated, remains a hidden alias, emits one warning
on stderr and can be removed in a later version. The earlier verb `teslamate-check`
is handled the same way: it still runs `source-check`, is absent from help, and
warns once on stderr. Both aliases are on the removal list for the next release.
They only map an earlier name to a command that exists; inputs that were removed
on purpose, such as source tokens, stay refused.

The import kind is `source_db`; a first keyless import uses `default`. On an
upgraded catalogue, reuse its stored key with `--source-key` or configure
`import_source.source_key`. A different key is refused unless
`--new-import-source` explicitly permits a second import source. `doctor` reports
an unmatched current-source key; its current-state worker stops while Hub keeps
serving. Old command/configuration names are refused with replacement guidance.

## Vehicle control

`control` manages collection settings, paired devices, geofences and GPX export.
Retired vehicle-action spellings still parse for compatibility. Every recognised
action exits 1 with `vehicle_commands_not_offered` on standard error, including
calls carrying `--confirm` or `--vehicle-id`. The CLI refuses before opening the
configuration or connecting to a resident Hub. Unknown subcommands remain
usage errors (exit 2).

### Paired devices and their vehicles

Every paired device reads only the vehicles it is granted. `control pair`
creates an invitation while the Hub is serving (it takes short SQLite
transactions and no instance lock, like `paired-devices` and `revoke-device`),
and `control paired-devices` lists each device with its granted vehicle ids,
followed by the invitations nobody has claimed yet (marked `"status":"pending"`,
never with their secret). `control revoke-pairing <invitation id>` cancels one
of those, so it can no longer be claimed. `--expires-in-seconds` accepts 1 to
86400 seconds (24 hours); a larger value is refused.

```sh
# One car only; repeat --vehicle for more. Unknown or retired ids are refused.
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml control pair \
  --vehicle 11111111-1111-4111-8111-111111111111
# Every vehicle that is active when the invitation is claimed (the default).
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml control pair --all-vehicles
```

On an interactive terminal `pair` and `control pair` print a QR of the link, then
the link. Point the iPhone Camera at the QR, or open Pairing in the Tesatlas App
and scan it there; pasting the link into the App still works. The QR needs a
terminal at least 70 columns wide (more for a long endpoint name); on a narrower
one use `--no-qr` and paste the link. Piped or redirected output, and `--json`,
stay exactly as before unless you add `--qr`. `--qr` conflicts with `--no-qr`
and with `--json`. Like the link, the QR is a secret: it grants one pairing
until it is used or expires, so do not screenshot, record or share the terminal
while it is showing. The Mac Hub app shows the same QR beside the link in
Service details and removes it when the invitation is claimed, expires, or the
panel is closed.

Use `control pair --vehicle` to scope an invitation. The pairing command
refuses the control-level `--vehicle-id` flag. The terminal output names the scope (names
from the provider have control and invisible formatting characters replaced
with `?`). The invitation link and QR never carry
it, and a vehicle added to the Hub later is never granted to an existing
device. No command changes the vehicles of a device that is already paired: to
withdraw one or add another, use `control revoke-device` and pair the device
again with the `--vehicle` flags you want. A device with no grant sees no
vehicle: every vehicle route answers it as it answers an unknown vehicle, and
`GET /v1/vehicles` is empty.

## Legal and source

```sh
tesatlas-hub legal
tesatlas-hub licence
tesatlas-hub source
```

These commands identify the exact version, licence, notices, and source route
for the running binary. The v1.0.0 build identifies its immutable tagged source;
development builds identify the public repository.
