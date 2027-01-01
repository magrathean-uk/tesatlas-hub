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
| Docker Compose | `docker compose exec hub tesatlas-hub --config /etc/tesatlas-hub/config.toml` while the service runs, `docker compose run --rm hub --config /etc/tesatlas-hub/config.toml` while it is stopped. For the history-only Hub add `--profile history` after `docker compose` and name the service `hub-history` | `docker compose` |
| Source checkout, also on a Mac | `./target/release/tesatlas-hub` | Depends on the operator's supervisor |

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
| `lan-tls` | Make the TLS identity that phones pair with. `--host NAME.local` is for a Mac Hub set up with the owner sign-in and refuses a history-only Hub. `--listen-ip IPV4` is for a history-only Hub and, on Linux, also for a Hub that records; see [Private LAN listener](configuration.md#private-lan-listener-for-a-history-only-hub). |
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

`control sign-out` removes the persisted Tesla account credentials. After a
take-over its answer also says whether the source application's copy of the
login may be spent; see
[Going back to a history-only Hub](../releases/migration.md#going-back-to-a-history-only-hub).

On Linux, stop the service first, then run
`control sign-out` or `control rotate-credential-key` as the service's own account.
Any other account, root included, is refused before anything is stopped. On
macOS there is no service for these commands to stop: stop a running Hub first,
because its lock on the data folder refuses them.

## Health and maintenance

| Command | Purpose |
|---|---|
| `status` | Print service readiness (`ready`, `readinessReason`), the one `collectionAttention`, healthy `readinessDetail`, `collectorRunning`, the redacted lease timing and, only while a cadence rule is broken, `collectorCadenceError`. `version` and `sourceCommit` identify the program you ran. The latter gives the full revision embedded at build time, or `null` if none was set. A running service may still use an earlier build. For each car, `delivery` says whether its newest closed sessions can be fetched and, if not, why and since when (a car with closed drives or charges that was never published is under `unpublishedCars`). For a Hub with `[tls]`, `tlsCertificateExpiresAtMs` says when the certificate ends (`null` if it cannot be read), and `tlsCertificateWarning` is added when it ends within 30 days, has ended or is not yet valid. The warning gives a `lan-tls --listen-ip` command, with the listener address, only for a certificate made that way. For a certificate made with `lan-tls --host`, the warning says that there is no renewal command yet and omits the address. The output is one JSON document. If you set `RUST_LOG`, log lines go to standard error. Current location labels, credentials and Tesla's ID of the car are omitted, but the car's name, its Hub IDs, the database path and any listener address in the warning are shown. Remove them before you share the output (see the [runbook](../operations/runbook.md#daily-health)). |
| `recording-check` | Say in one JSON line, without identifiers, whether continuous recording works (`recording`) and whether what it records can reach a paired device (`delivery`). With scheduled backups on, `backup` says whether they succeed in time (`ok`, `waiting`, `failed`, `overdue` or `unknown`). Exit status 0 means recording works, delivery is neither stalled nor unknown, and `backup`, if present, is `ok` or `waiting`. Otherwise the command exits with 1. `certificateWarning` (`ends_soon`, `ended` or `not_yet_valid`) may be added. This warning changes no other answer, nor the exit status. The check can pass even when an expired certificate stops a phone connecting. Run `status` for renewal instructions. Reads only, without the network. Reason codes and scheduling: [runbook](../operations/runbook.md#check-that-recording-has-not-stopped). |
| `doctor` | Check database, credentials, TLS, and collector readiness. It cannot read a database that a running service has written to since its last checkpoint; stop the service first. From 30 days before the TLS certificate ends, the `tlsIdentity` check carries a warning but still passes. Collection attention alone does not fail it; an independent integrity, credential, unresolved Legacy refresh, TLS, stale-lease or stream-recovery fault does. |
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
| `control export-history --from TIME --to TIME --output NEW_FOLDER` | Write the drives and charges of one period into a new folder of CSV and GPX files. See [Export a period of history](#export-a-period-of-history). |
| `control export-gpx --drive-id N` | Write one completed drive as GPX 1.1 to standard output. Exits 1 when the database does not hold the whole track; see [Tracks of imported drives](#tracks-of-imported-drives). |
| `generate-backup-password` | Print one new random recovery password for encrypted backups. The Hub saves it nowhere. |
| `export-recovery-credentials` | Export keys into a separately encrypted recovery file. |
| `restore-recovery-credentials` | Restore that key export into a matching data restore. |
| `pair` | Create a short-lived (at most 24 hours), single-use device pairing invitation (stop the Hub first; use `control pair` while it runs). On a terminal it prints a QR of the link above the link itself. `--vehicle UUID` (repeatable) grants only those vehicles, `--all-vehicles` or no flag grants every vehicle active when the invitation is claimed. `--no-qr` prints the link only; `--qr` prints the QR even when output is piped. |

### Export a period of history

```sh
tesatlas-hub control export-history --from 2026-01-01T00:00:00+01:00 \
  --to 2026-02-01T00:00:00+01:00 --output ./january
```

The command takes the recorded history of one car out of the Hub as a folder
that you can read without any other program. It reads only, sends nothing over
the network and works while the service runs. With more than one car, put
`--vehicle-id UUID` after `control`. It prints one JSON line of counts.

A time is a date and time with `Z` or an offset. The period includes `--from`
and stops just before `--to`. A drive or charge belongs to the period when it
overlaps it, and is then written whole, with all its positions or samples, also
those before or after the period. A position of a stored drive follows its
drive only. Positions and samples that belong to no drive or charge are
written when their own time is in the period.

| File | Content |
|---|---|
| `drives.csv`, `charges.csv`, `charge_samples.csv` | One row for each stored row, in time order. Times are UTC in ISO 8601, and column names carry the units. `cost`, `cost_per_unit` and `session_fee` are in your own currency. |
| `positions.csv` | One row for each position, drive by drive in the order of `drives.csv` and in time order within a drive, then the positions that belong to no drive, in time order. |
| `drive-N.gpx` | The track of the drive with `drive_id` N: time, position and elevation. |
| `summary.txt` | Counts, kilometres, kilowatt hours, first and last time, and for each drive and charge whether the Hub made it, it came from the source, or it came from the source and the Hub continued it. The totals count whole drives and charges. |
| `manifest.json` | Written last: format version, period, the number of open sessions and of drives without their whole track, row counts and a SHA-256 sum of every other file. A folder without it is incomplete. Delete it and run the command again. |

The files hold every stored field of these rows; the vehicle identification
number is not part of them. Car states, software updates and car settings are
not exported. A few columns need a word:

- An empty cell means that nothing is stored.
- `efficiency` is copied as stored. The Hub gives it no unit.
- `origin` is the same statement as in the summary.
- `track` is `complete`, `partly held` or `not held`; see below.
- `owner_cost_marker` is `1` when you set the cost yourself, `2` when the
  charge is older than that marker, and `0` otherwise.
- `continues_plug_in` is `1` when an earlier charge of the same plug-in already
  took the session fee.
- `elevation_coverage` says whether `ascent_m` and `descent_m` rest on the
  whole route (`complete`) or part of it (`partial`).
- `other_fields_json` holds any stored field that has no column of its own.

CSV files are UTF-8 with commas between the fields. Every text is in double
quotes, so commas, quotes and line ends stay inside their cell. A spreadsheet
can run a text that starts with `=`, `+`, `-` or `@` as a formula. The Hub puts
an apostrophe (`'`) before a text that starts with one of these, with a tab or
return, or with an apostrophe. Remove one leading apostrophe to get the stored
text back. Numbers, such as a negative temperature, are not changed. Import
the files as comma-separated: a spreadsheet that splits at semicolons can read
part of an address as a cell of its own.

A drive or charge that is still open is not exported, and neither are its
positions or samples. `summary.txt` lists it, the other files are written, and
the command exits with status 1. The summary says how to close it; see the
[runbook](../operations/runbook.md#take-a-period-of-history-out).

#### Tracks of imported drives

A drive imported from the recorder's database keeps its positions apart from
those the Hub recorded itself. The Hub fetches them from the source after the
import, a part at a time, and until then holds them only in the packs it sends
to the App. The export and `export-gpx` cannot read packs. `track` says what
the folder has:

- `complete`: the Hub's database holds the track of the drive. It can be empty,
  for example for a drive the Hub recorded without access to the location; its
  GPX file then has no point.
- `partly held`: some positions are written, and others are, or may be,
  missing. This is so for an imported drive whose route is not fetched, for a
  drive that an import merged with another, and for a repaired drive.
- `not held`: the drive has, or may have, positions, but none is written, and
  its GPX file has no point.

`summary.txt` names every drive that is not `complete`, the manifest and the
printed line count them, and the command exits with status 1 after writing the
rest. The Hub may mark a drive `partly held` although nothing is missing,
because it cannot always tell. Keep the recorder's database, or a backup of the
Hub, for as long as you want those tracks. `export-gpx` writes nothing for a
drive that is `not held`. For one that is `partly held` it writes what is there
and says so on standard error. In both cases it exits with status 1. For a
`complete` drive without positions it writes an empty track and exits with
status 0.

Two groups of imported positions are never in the folder: those of a drive
that never closed in the source, and parked positions that arrived since the
last full import. The Hub cannot count them. `summary.txt` says so for a car
with imported history, and this does not change the exit status.

#### Space and failures

The command stops when less than 512 MiB is free on the volume of the output
folder or of the Hub's data, so that recording keeps its room. It looks before
the first file, again every few thousand rows, and before it writes the first
parked position and the first charge sample. When it stops for this or any
other error, it removes the files and the folder that it made. A command that
is interrupted, for example with Ctrl-C, cannot do that: it leaves a folder
without `manifest.json`, which you should delete. The command also fails when
the folder is moved or replaced while it runs, and it never writes or removes
anything through a link put in its place.

The folder is made with mode 0700 and the files with mode 0600. An existing
folder is refused. The files are not encrypted and show where the car has been,
so keep them as you would keep a backup password.

## Migration and interoperability

| Command | Purpose |
|---|---|
| `source-check` | Read-only source application compatibility and inventory check. Prints one JSON document on standard output. Logs are quiet by default. Set `RUST_LOG` to send logs to standard error. |
| `migrate` | Import history from a read-only source connection. |
| `take-over-source-token` | [Transfer the stored login](../releases/migration.md#command-line-take-over) after importing history and stopping the source application. |
| `observation-watermark` | Capture a durable cutover watermark. |
| `verify-observation` | Prove a newer observation was committed. |

When standard output and standard error are combined, requested log lines and
refusal diagnostics share that stream with the `source-check` report.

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

`take-over-source-token` refuses with `drive_routes_waiting` while imported
drives have no route yet, since a Hub that records reads no more from the source.
`--accept-missing-routes` takes over without them; see
[If the take-over cannot finish](../releases/migration.md#if-the-take-over-cannot-finish).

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
on stderr and can be removed in a later version. The earlier name of `source-check`
itself is gone: the Hub refuses it like any other unknown command and names
`source-check`. Inputs that were removed on purpose, such as source tokens, stay
refused too.

The import kind is `source_db`; a first keyless import uses `default`. On an
upgraded catalogue, reuse its stored key with `--source-key` or configure
`import_source.source_key`. A different key is refused unless
`--new-import-source` explicitly permits a second import source. `doctor` reports
an unmatched current-source key; its current-state worker stops while Hub keeps
serving. Old command/configuration names are refused with replacement guidance.

## Count a Fleet Telemetry export

```sh
tesatlas-hub fleet-count < export.ndjson
```

Use a private export with one
[`receiver-v1`](../../protocol/profiles/receiver-v1/1.0.0/) JSON envelope per
line. The command reads standard input and takes no parameters. It needs no
configuration, store, network or running service. It writes no files and sends
nothing to the car.

Lines end with LF or CRLF. The last line may have no line ending. Each envelope
can contain up to 256 KiB, excluding the line ending. Blank lines are invalid.
All envelopes must name the same car, including those the Hub skips. An export
can cover up to 62 distinct UTC days.

After validating the whole input, the command prints one JSON object and a
newline. Its `format` is `tesatlas-fleet-count-v1`. The `supplied` count covers
all envelopes and equals the sum of `skipped`, `connectivity` and `data`.
The `entries` total counts all signal entries, including `unknown_entries`
whose names the Hub does not use.

`days` is in date order and includes the days of skipped envelopes. Each has
`utc_day` (days since 1 January 1970), `date_utc` (`YYYY-MM-DD`, or `null`
outside the calendar dates it can represent), its own `entries` and
`unknown_entries`, and `fields`. For each name the Hub uses, `fields` gives its
`entries` and how many of them had a value the Hub can read (`usable`). Empty
input gives zero totals and no days.

A failure exits with status 1, prints a short fixed message on standard error
and gives no counts. The output holds no values, identifiers, exact times,
unused names or text from the input, but still shows on which days, and how
much, the car reported. The counts cannot establish delivery or a bill, or how
completely a drive is covered.

## Summarise a Fleet Telemetry export

```sh
tesatlas-hub fleet-summary < synthetic.ndjson
```

Use this command to compare the drives, charges and totals that final exports
produce. The example reads a synthetic export. Supply one complete
[`receiver-v1`](../../protocol/profiles/receiver-v1/1.0.0/) export from its start,
with one JSON envelope per line. Lines follow the same rules as for
`fleet-count`. All envelopes must name the same car, including those the Hub
skips.

The command reads standard input and replays it into a database held only in
memory. It reads no configuration or journal, even when you pass `--config`. It
creates no files, including temporary files, and uses no live service or network.
It keeps no history for a later run.

The input can be at most 32 MiB, including line endings, with at most 120,000
envelopes. Each envelope can be at most 256 KiB, excluding the line ending. The
main in-memory SQLite database has a separate ceiling of 512 MiB. By default the
whole export is sorted in memory. The process as a whole can use more than
512 MiB in either mode.

If the export is already in time order, you can use `--ordered`.

```sh
tesatlas-hub fleet-summary --ordered < synthetic.ndjson
```

This processes earlier message groups while reading. The `timestamp_ms` of each
message that the decoder keeps must be the same as or later than that of the one
before. Skipped message headers are not checked for order. Equal times keep the
same stable tie order as the default. The single-car rule and the limits above
still apply. Memory can still grow with the database, heavy bursts of messages
and remembered connection IDs.

The command still needs the full input and prints its answer only at the end. An
error, including a late message out of order, leaves no summary. It does not
listen for live data or save state for resuming. See
[how ordered processing works](../architecture/fleet-telemetry.md#summarising-a-final-export).

On success, the command prints one compact JSON object and a newline. Its
`format` is `tesatlas-fleet-summary-v1`. The other fields are as follows.

| Field | Meaning |
|---|---|
| `supplied` | All valid envelopes, including skipped ones. |
| `observations_inserted` | Observations stored by the replay. |
| `drives_closed`, `charges_closed` | Closed drives and charges. |
| `drive_open`, `charge_open` | Whether a drive or charge is still open. |
| `distance_km` | Distance total in kilometres. |
| `energy_added_kwh`, `energy_used_kwh` | Energy totals in kilowatt hours. |
| `drive_elapsed_ms`, `charge_elapsed_ms` | Elapsed time of closed drives and charges in milliseconds. |

Each distance and energy total has `known` and `sum`. `known` counts the closed
sessions that have a value for that total. `sum` adds those values. It is `null`
when none is known, while `0.0` is a known total of zero. These totals can
therefore leave out closed sessions without a value.

For each closed session the Hub subtracts the start time from the end time.
It adds the elapsed milliseconds separately for drives and charges. A total is
an integer, possibly `0`, or `null` if no session of that kind closed. Time
spent stopped within a drive or paused within a charge counts towards the total.

Open sessions are never included in any total.

The command cannot tell whether an export is complete. Missing messages can
change the result. It cannot show which signals were billed, establish a bill or
set a spending limit.

A failure exits with status 1 and prints one fixed line on standard error. The
line repeats nothing from the input, and no partial summary is printed. A
successful summary holds no identifiers, source values or timestamps. Its counts
and totals still show how the car was used, so keep it private.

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
while it is showing.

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
