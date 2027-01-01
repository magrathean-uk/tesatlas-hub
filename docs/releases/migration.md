# Import your existing history

For a read-only copy, follow [Get started](../guides/getting-started.md)
with the existing recorder running. The collector migration sections below
document earlier installations.

Tesatlas Hub can import vehicle history from another program's PostgreSQL
database, which this guide calls the source database. Hub does not go by that
program's name: it reads the database's schema and compares it with the schema
sets this release recognises. Run the check first
(`tesatlas-hub source-check`). It only reads
the database, and it tells you whether Hub recognises it before anything is
imported.

Tesatlas Hub is developed independently of the software it imports from.

## Read-only history mirror

Keep the source recorder running. In a Hub profile with
`[import_source] mode = "history-only"`, collection and Legacy authentication
must be disabled. Connect with a database role granted read access to the
supported history relations. The role must have no source write privileges or
access to the private schema. The Hub checks those permissions using catalogue
metadata before reading history. Hub verifies TLS when the source offers it.
If PostgreSQL declines TLS, Hub permits a clear connection only when every
resolved destination is loopback or on a private LAN. Public destinations and
hostnames with any public DNS result require verified TLS. A failed certificate
or TLS handshake never falls back to a clear connection.

Someone on the home network could fake the refusal of TLS, obtain the reader
password and read the history as it is transferred. Whenever the PostgreSQL
server has a certificate this machine trusts, add `?sslmode=verify-full` to the
source URL: Hub then requires verified TLS even on a private address. Hub logs a
warning when it reads a source on the network in clear. Once a source has used
verified TLS, the running Hub no longer accepts a refusal from it, and the
source saved by the import keeps `verify-full` for later refreshes. If you turn
TLS off on the server on purpose, import again with the URL without that option.

For a stock Docker Compose setup, see
[Get started](../guides/getting-started.md#prepare-the-postgresql-reader) for
the private LAN port mapping and reader-role steps.

Select one source car. A history-only online import uses the PostgreSQL password
and the recognised migration-set evidence. It writes the new history only to
Hub storage and does not open a vehicle account credential vault.
If compatibility fails,
the previous published history remains available. The separate collector
migration below applies to existing collector-capable profiles.

## Which databases Hub recognises

Each Hub release reads exactly one schema set. A schema set is the list of
schema changes the source application has applied to its database, and Hub
identifies it by a SHA-256 digest.
[Source schema compatibility](source-schema-compatibility.md) names the current
set and the source application release it was reviewed for. An older or a newer
set is refused. If the check does not recognise your database, do not import it
with this release.

## Before you start

These steps apply to the earlier collector migration.

1. Back up the source application and keep a recoverable copy. Do not remove the original
   installation after the first successful import.
2. Update the source application to release 4.6.0, start it once, and let its
   database changes finish. A newer release is not automatically supported.
   The check admits only the reviewed set. A 4.5.0 source is refused until it
   is updated. Release 4.5.0 added missing elevation to ended drives and updated
   their ascent and descent, including drives already imported. The next import
   brings those changed values into the Hub.
3. For migration, stop the source application and its dashboards and leave
   it stopped. Keep PostgreSQL running so Hub can read it. Disable any
   automatic restart that would bring the source application back. Stopped means its
   application containers are not running, not merely that its web page is closed
   or collection is paused. Its dashboards and other database clients must also
   disconnect. Hub will take over its
   Tesla login and become its only refresher. For a new installation without
   migration, choose Fleet or Legacy and sign in instead.

## Import, then take over the login

These steps apply to the earlier collector migration.

1. Stop the source application and its dashboards before importing, and leave it
   stopped throughout and afterwards. The Hub does not stop it for you.
2. Import the history first, with `source-check` and then `migrate` (see the
   [CLI reference](../guides/cli.md#migration-and-interoperability)). The import
   sets up the selected car on Hub and reads no credentials.
3. Take over the login with
   [`take-over-source-token`](#command-line-take-over). It reads and decrypts
   the source application's stored access and refresh pair, checks it, and
   stores the pair encrypted in its own credential vault as origin
   `source_token`, with the Hub as refresh owner. On the first run the owner slot
   must be empty. This step sends nothing to Tesla and changes nothing in the
   source application's database. It refuses with
   [`drive_routes_waiting`](#if-the-take-over-cannot-finish) while imported drives
   have no route. Only a history-only Hub fetches routes, so after an import
   without `--history-only` you need `--accept-missing-routes`.
4. Start the Hub. Its first refresh waits for a collection window, or, with
   always-on collection, goes out when the collector starts. The imported car is
   already set up; no new sign-in or later car discovery is needed for take-over.
   Check the selected car, imported journeys and charges, diagnostics and
   subsequent collection. Keep the original data until you are satisfied with
   the result.

### If the take-over cannot finish

A Hub whose data was restored from a backup answers `fresh_sign_in_required`
and stores nothing. Sign in with Tesla instead: start the service again and
[sign in with any browser](../operations/collection-windows.md#sign-in-again-on-a-server-without-a-screen).
This applies even if the Hub never used the source login,
for example after you moved the imported history to another host with a backup.
A new, empty data directory cannot know whether a source login was used
before, by another Hub or an earlier copy of this one. Do not take such a login
over again; sign in with Tesla.

`drive_routes_waiting` means that imported drives have no route yet: their
positions are still only in the source database, and a Hub that records reads no
more from it. The refusal gives their number; nothing is read, used or written.
`migrate` stores no routes. Only a history-only Hub fetches them: it was imported
with `migrate --history-only` and runs with the source database still running,
until `status` shows `importedDriveRoutes.waiting` 0. Step 3 of
[the Debian switch](../operations/switch-to-recording.md#3-import-the-history-a-last-time)
does that. An installation that is not history-only cannot fetch them, so there
every imported drive counts. `--accept-missing-routes` takes over without them,
and those drives then answer `503 service_unavailable` for their positions.
Drives under `tooLarge` or `merged` never cause this refusal. A Hub follows the
car imported last: when several cars were imported, import each again and let its
routes arrive.

A wrong encryption key gives `source_token_key_mismatch`: the key does not
open the stored login. Check the deployment's key and run the command again.
History stays imported. If take-over fails or you decide against it, sign in
with Tesla in the Hub instead. With the imported car and no stored login, Hub
starts with collection off and sends nothing to Tesla while it waits. In
collection windows, sign-in needs an open one. With `interval_seconds` set, Hub
then collects without a restart.

The Hub checks database sessions before reading the token row:
`source_still_running` means another client is connected, which can be a
dashboard or another database tool even if the source application itself is
stopped. Stop those clients and retry. `source_sessions_hidden` means that other
sessions are connected which this database role may not look into, so Hub cannot
tell whether the source application is stopped. Use the source application's own
database role, or one with `pg_read_all_stats`. Keep PostgreSQL running.
`source_token_invalid` means the stored login is not a usable Tesla Owner login;
sign in with Tesla in the Hub instead. Repeating take-over for the same login
reports `already_taken_over` and writes nothing, including when Hub has already
refreshed that login. A different login in the owner slot is refused as
`slot_occupied`; it is never overwritten. These refusals leave the existing
login and the source database untouched.

### Resuming after an interruption

Run `take-over-source-token` again; the history does not need importing again.
Hub checks its stored login after an interrupted attempt, so losing the
completion reply does not mean take-over failed.

### Going back to the source application

`status` shows Hub's stored refresh status as
`legacyCredentials.refreshProgress`. It does not depend on elapsed time:

| Status | What it means and what to do |
| --- | --- |
| `none_sent` | Taken over; first refresh at the next window, or when an always-on collector starts. The source login is untouched. To go back now, sign out in Hub before starting the source application; its stored login has not been spent. |
| `attempt_recorded` | Hub is refreshing the login now. Keep the source application stopped until the outcome is known. A refresh has been recorded but has no settled outcome; do not assume the source copy still works. Returning to it needs a new Tesla sign-in there. |
| `completed` | Hub now holds the login; the source application's copy may stop working (in testing the source application kept refreshing its own copy). To go back, sign out in Hub, start the source application and sign in again there. |
| `sign_in_required` | A refresh may have been sent. Sign in again in Hub; returning to the source application also needs a new sign-in. Sign out in Hub before going back. |

Keep the source application stopped while Hub owns the login, including between
windows. Hub never writes a replacement login into the source database or
exports a token. If refresh progress is unavailable, keep the source stopped
until you can establish the outcome; do not infer that no refresh was sent.

### Going back to a history-only Hub

On Debian, [Switch from mirroring to recording](../operations/switch-to-recording.md)
orders the whole change and the way back. After a take-over you can return the Hub to history-only. Work out how far you
got, then do the steps in this order. `control sign-out` is refused while the
configuration says `[import_source] mode = "history-only"`, so run it before you
change the configuration, or change it back for that one command.

| How far you got | What to do |
| --- | --- |
| Taken over, and always-on recording never started (collection windows included) | If a collection window is open, run `window close` first. Stop the Hub. Run `control sign-out` with the configuration you took the login over with. Make the configuration [history-only](#history-only-settings) and start the Hub. |
| Always-on recording started, and you give the login back to the source application | Stop the Hub. Run `control sign-out` with the always-on configuration. Switch to history-only and start the Hub. The service log says `always-on recording handed back`. |
| Always-on recording started, and the Hub keeps the login for later | Stop the Hub, switch to history-only and start it. No sign-out is needed: the Hub keeps its login and does not use it. Keep the source application stopped. |

Start the source application only after the Hub is history-only or signed out.

For a take-over's login, `control sign-out` answers with `sourceLogin` and the
next step in `next`. `not_refreshed` means that the Hub did not refresh the
source application's stored login. `may_be_spent` means that a refresh may have
been sent: sign in to Tesla again in the source application. Note the answer. It
is given once, and the Hub's status does not keep it. A login that you replaced
by signing in to the Hub gets no `sourceLogin`; treat the source copy by what
`refreshProgress` showed before that sign-in. If sign-out fails after it has
removed the login, its error carries `sourceLogin` and the next step.

#### History-only settings

A history-only start requires all of these:

- `[import_source] mode = "history-only"`, and no `[import_source.current]`;
- `[collector] interval_seconds = 0`;
- no `[collector]` `mode` or `provider`, or `mode = "windows"` and
  `provider = "legacy"`;
- `[collector.legacy_auth] enabled = false`, and no `token_url`;
- no `[collector.fleet_telemetry]`, `fleet_command_proxy_url` or
  `fleet_command_proxy_root_certificate_path`;
- `bind` on loopback without `[tls]`, or on a private IPv4 address with a `[tls]`
  whose `public_url` is that address and port and whose certificate names that
  address (see the
  [private LAN listener](../guides/configuration.md#private-lan-listener-for-a-history-only-hub)).
  The certificate of `lan-tls --host` does not:
  `lan-tls --listen-ip <address> --renew` makes one that does.

If always-on recording never started, a history-only start checks the catalogue
for a login, with or without the credential key file. It accepts the key file
that sign-out leaves, and the files of closed collection windows, once neither
login slot holds anything. Otherwise it refuses:

- **A login is stored, or a token refresh has no known outcome.** Sign out as
  above.
- **A sign-in was started and not finished.** Start again when it has expired,
  10 minutes after it began.
- **A collection window is open or holds a grant.** Start the Hub with a
  configuration that is not history-only, run `window close`, stop the Hub and
  sign out. If it is refused again, the window state cannot be read: install a
  trust document of a newer epoch with `window trust`, then close and sign out.
- **The credential key file cannot be read.** Stop the Hub, move
  `secrets/credential-keys` to another folder without deleting it, and start
  again. If a login is still stored, the next refusal says so; sign out as above.

### Command-line take-over

Use the source application's database role for take-over. Unlike the
[history reader](#read-only-history-mirror), this role may have write access.
For a remote database, use a trusted certificate and add `?sslmode=verify-full`
to the source URL, or use an SSH tunnel and connect to `127.0.0.1`. Hub skips
the PostgreSQL TLS probe on literal loopback addresses such as `127.0.0.1`
and `::1` unless you request `verify-full`.

Other connections require verified TLS by default. If PostgreSQL has TLS
disabled, `--allow-plaintext-source` permits an unencrypted connection only
when every resolved address is private or loopback and PostgreSQL declines
TLS. Use it only on a trusted network. Someone on the network could fake
that refusal and obtain the database password. The flag never overrides
`verify-full`, a certificate error or a failed TLS handshake.

`take-over-source-token --source <password-free PostgreSQL URL>
--accept-source-stopped` is separate from `migrate`. Import history first to
set up the car. With no car, the command refuses with `history_import_required`
and tells you to import history first; it writes nothing. While imported drives
still wait for their route it refuses with `drive_routes_waiting`, unless you add
`--accept-missing-routes` (see
[If the take-over cannot finish](#if-the-take-over-cannot-finish)). Stop the Hub service too;
the window must be Closed with its handback recorded. Standard input takes
one JSON object with exactly `postgresPassword` and `encryptionKey`. Pass it
directly through a protected input pipe, never through shell arguments,
environment variables or a saved JSON file. Do not paste a token.

Find the `ENCRYPTION_KEY` value in your TeslaMate deployment configuration,
such as its Docker Compose environment settings or the environment file
those settings reference. Its public
[TeslaMate Environment Variables documentation](https://docs.teslamate.org/docs/configuration/environment_variables)
identifies `ENCRYPTION_KEY` as the required key used to encrypt its Tesla
API tokens. It is not your Tesla password or a token. A successful run prints
only (`firstRefresh` is `collector_start` with always-on collection):

```json
{"status":"taken_over","origin":"source_token","firstRefresh":"next_window","refreshProgress":"none_sent","sourceSessionsSeen":0,"sourceNeverMutated":true}
```

On a Hub restored from a backup the command refuses with
`fresh_sign_in_required` (see
[If the take-over cannot finish](#if-the-take-over-cannot-finish)).

A repeat for the same login reports `already_taken_over`, with no writes. Its
`firstRefresh` is `next_window` or `collector_start` only while
`refreshProgress` is `none_sent`;
otherwise it is null. A different login in the slot is refused.

The [security model](../architecture/security-model.md#source-login-take-over)
describes the read-only connection and remaining refusals. The
[collection-window guide](../operations/collection-windows.md) covers the first
refresh. For authentication, Docker access or compatibility errors, see
[Troubleshooting](../guides/troubleshooting.md).

## What transfers

An import selects one car and its supported driving, charging, position, state
and update history, with referenced settings, addresses and geofences. It is
not a copy of the entire source deployment. Grafana dashboards, containers,
logs, custom tables and unselected vehicles are not transferred. Credentials
are separate from an ordinary history import. The exact scope follows below.

## Source protection

The importer must:

- use an operator-supplied endpoint and credentials;
- use a read-only transaction and least-privilege source role;
- validate a supported schema/migration set;
- query only reviewed relations;
- never repair, migrate or write to the source;
- fail closed on unknown schema;
- write output only to Hub-owned storage separate from the source;
- verify integrity and counts before cutover;
- preserve rollback.

Only the separate login take-over reads `private.tokens`, through its own
read-only connection. The history importer never reads that relation.

## Operator duties

The operator must have authority, back up and test recovery, update the source application
to a supported release, start it once, wait for its database migrations to finish,
stop concurrent credential refresh during cutover, preserve the source until
validation, and comply with privacy/employment rules.

## Data differences

The importer is a selected-car projection, not a PostgreSQL backup or live
replication service. An operator can repeat a history-only, read-only import
with `--online-snapshot --history-only` while retaining the
Hub's stored Legacy pair. The running source application must use a supported
release, and the database must match a schema set this Hub recognises. Several
application releases can share one schema set, so the schema cannot establish
the running release; the operator must acknowledge that limit explicitly.
Extra tables and columns are allowed, but a missing or changed reviewed column,
enum, relationship, or migration set fails closed. A later source application release
that adds migrations remains blocked until its schema delta is reviewed. The
current contract and each review are in
[Source schema compatibility](source-schema-compatibility.md).

The nullable `car_settings.usable_kwh_new` value affects the history basis and
checkpointing. It is not included in published schema 2.2 rows. A single
position may be referenced by more than one drive or charge boundary.

### Imported records

One import selects one source car. Run a separately reviewed import for each
additional car. A history-only Hub keeps only the car of the last import up to
date. The read-only snapshot captures:

- the selected `cars` row, its referenced `car_settings` row, and the single
  source-wide `settings` row;
- that car's `drives`, `positions`, `charging_processes`, `charges`, `states`,
  and `updates` rows;
- only `addresses` and `geofences` referenced by that car's drives or charging
  processes;
- current open-drive, open-charge, and open-state rows plus their bounded
  position and charge-sample tails.

Login take-over is a separate operation and is not part of this history capture.

Source row IDs and relationships remain represented in the typed import. Hub
also assigns its own source, vehicle, snapshot, and sequence identities. Valid
referenced geofences are materialised for Hub use with their name, geometry,
billing type, cost per unit, and session fee.

### Omitted records

The importer does not copy:

- any unselected car or its telemetry;
- unreferenced address or geofence rows;
- `addresses.raw` JSON, because it can contain unrelated provider data and is
  not used by the app;
- the contents of `schema_migrations` (the ordered versions are checked only as
  source-admission evidence);
- token ciphertext during an ordinary history import;
- source deployment configuration, database users/permissions, containers,
  dashboards, Grafana data, logs, caches, or any unlisted relation;
- custom columns or tables. They may remain in the source, but are not part of
  the fixed projection.

Invalid geofence geometry, an empty name, or a name longer than 256 characters
is retained in the typed source capture where representable but is not
materialised as an active Hub geofence.

### Transformations, time, units, and precision

The schema-2.2 physical import preserves source values before presentation
policy is applied:

- PostgreSQL `timestamp without time zone` bytes remain signed microseconds
  since PostgreSQL's 2000-01-01 epoch, including infinity sentinels. Source
  `timestamp(0)` fields must be whole seconds. The compatibility history view
  treats finite source timestamps as UTC and represents them as Unix epoch
  milliseconds; no local-time-zone conversion is performed.
- Fixed-scale PostgreSQL numerics retain their declared scale and preserve the
  distinction between finite values and `NaN`: coordinates use 6 decimals,
  temperatures and tyre pressures use 1, ranges and energy/cost/session fee use
  2, and geofence cost-per-unit uses 4.
- PostgreSQL `double precision` odometer, distance, start/end kilometre, and
  efficiency values retain their exact IEEE-754 bit patterns in the physical
  import.
- Hub does not convert history according to the source display preferences.
  The source application's unit-of-length, temperature, pressure, and preferred-range labels
  are preserved separately. Fields already defined by the source application as kilometres,
  minutes, energy, power, cost, elevation, speed, or pressure retain those
  source values; no currency or tariff conversion is inferred.
- Exact car/settings text is retained in the physical import. Compatibility
  views may normalise known model/trim labels and trim an update version for
  display; the physical source row remains available in the typed pack.

### Out-of-range readings

A recorder can hold a few impossible readings, and they do not stop an import.
The physical import keeps every value as the source stored it. In the
compatibility history:

- a state of charge outside 0 to 100 and a negative or non-finite distance,
  odometer, rated range, energy, charger power, voltage or current is left
  empty. The same applies to the ideal range of a position or charge sample;
- a position outside the valid coordinates, or at exactly 0, 0, is left out. A
  drive or charge that begins or ends at such a position has no coordinates
  there.

The import report counts both, as `clearedReadings` and
`skippedUnlocatedPositions`.

### Open sessions and deduplication

Completed history and the open tail are first captured from one exported,
repeatable-read snapshot. Immediately before publication, Hub performs a second
bounded open-tail read. Direct publication succeeds only when both reads are
identical; movement, a changed parent, or new child rows aborts that import
generation and requires a retry.

When exactly one drive or charge is open and the recorder can still be writing
it, Hub seeds it and its children as provisional lifecycle state so later native
collection can close it. It counts as live when it has the highest source ID, no
other drive or charge starts after it, and it starts at most seven days before
the newest drive, charge, state or update. Any other open row was never closed:
Hub does not show the car as driving or charging because of it, and keeps the
positions of such a drive as unattached history. If several drives or charges
are open, Hub does not guess which parent is live. The
compatibility projection includes every closed state and the open state with
the highest source ID for that car. The session reader uses the same ID,
even if a clock correction puts its start time before another open row.
Earlier open states still contribute to the source fingerprint and remain
in the immutable physical capture with their original null end times.
When an earlier state closes, the next import includes it in the compatibility
history as well.

Projection revision 4 applied the open-state rule to existing imports.
Revision 5 uses the most recent completed import to identify copied drives
and source deletions when switching between direct and compatibility
imports. Revision 6 uses the same millisecond timestamps for direct and
typed reads of states and software updates. A fractional millisecond
previously rounded up may move back by one millisecond. Physical source
timestamps keep their full precision. The one-time bridge for a legacy
direct import still uses the earlier rounding when checking the old
snapshot fingerprint.

Revision 7 clears Hub terrain coverage when the source copy supplies
a drive's totals. It also checks current geofences when undoing a drive
repair after the original start fence disappears. The source rows and
the stored repair evidence are unchanged.

Revision 8 treats an open drive or charge the recorder never closed as old, as
described above. It clears out-of-range readings ([below](#out-of-range-readings))
in rows already imported. It also matches drives and charges of a minute or less,
and a charge still open in the source, with the Hub's own copy from a collection
window, so that they no longer appear twice. If the recorder never closed that
charge, the Hub's charge takes the samples that only the recorder holds.

Revision 9 rebuilds once to pick up earlier corrections to parked positions.
See [upgrade](upgrade.md#upgrade) for the effect on the Hub's local copy.

The first refresh from another projection revision makes one
full pass even if the source is unchanged. Allow space for the rebuild.
Later refreshes can reuse the new checkpoint.

A direct refresh stores changed rows in a temporary spool before it
selects the publication path. The spool holds 1 KiB of changed row data for
each source row, and at least 256 MiB, or less when the staging budget or the
free disk space leaves less. Its file may take twice that. The error gives the
applicable byte limit, and a background rebuild records `working_file_limit`.
Free pack capacity cannot increase it. Keep the previous history intact if the
refresh stops at this limit.

A compatibility import made by an older release can leave a list of
source IDs newer than the stored row digests. Hub refuses a sparse direct
update in that case. Preserve the existing database and reconcile the
published history with the source before rebasing. A new import cannot
prove that an earlier client received every deletion.

If publication is interrupted, keep the existing history and retry the import
after the Hub restarts. Do not discard the earlier signed history. Check the
result and retain a verified backup before attempting rollback. See
[Upgrade and rollback](upgrade.md).

Source row identity, per-table watermarks, and a content fingerprint make a
retry idempotent. Re-importing an unchanged capture skips a new history
publication while still preserving the reconciled open tail. Changed rows are
published as a complete signed PhysicalV3 successor; when bounded by Protocol
1.4, an immediate predecessor also gets a signed changed set. A client with an
older retained base receives a signed full replacement. Removed rows become
typed tombstones in the compatibility projection only for the
inventoried telemetry entities: drives, positions, charging processes, charge
samples, states, and updates. The selected car identity is never tombstoned;
car settings, geofences, and addresses are represented by the successor
snapshot but are not part of the tombstone inventory. Open-child reconciliation
unions rows by source ID and replaces an older value with the later value rather
than duplicating it.

### Source customisations

Global and per-car source application settings, referenced geofences, and supported
address fields are captured as data; they are not executed as Hub service
configuration. Extra custom tables/columns are ignored. A customisation that
changes a reviewed type, nullability, fixed precision, enum ordering, settings
cardinality, car/settings relationship, or migration history is unsupported and
causes admission to fail. Remove or separately export unsupported custom data;
Hub does not silently coerce it.

## Never writes back to the source

Migration is always read-only and is not live replication. Hub never writes to
the source database: no command, migration step or collection path updates
any table or field of the source database. The former `write-back charge-cost` command was
removed.
