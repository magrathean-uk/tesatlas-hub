# Configure Tesatlas Hub

Hub reads one TOML file, rejects unknown fields, requires absolute paths, and
caps the file at 1 MiB.

## Minimal local configuration

```toml
data_dir = "/var/lib/tesatlas-hub"
bind = "127.0.0.1:8080"

[geocoder]
enabled = false

[terrain]
enabled = false
```

The plaintext listener must remain on loopback. Every request must use one
matching `Host` header. Protected routes also require the private local bearer.
Health, readiness, and discovery routes do not require that bearer.

## TLS and paired devices

A non-loopback bind requires TLS:

```toml
data_dir = "/var/lib/tesatlas-hub"
bind = "0.0.0.0:8443"

[tls]
certificate_path = "/etc/tesatlas-hub/tls/server.pem"
private_key_path = "/etc/tesatlas-hub/tls/server-key.pem"
public_url = "https://hub.example.net/"
```

TLS-facing sync endpoints require a paired-device bearer. The one-time pairing
claim is the only unauthenticated mutation. Never reuse pairing invitations.

A paired device's bearer slides 30 days on use but never past an absolute maximum
that counts from the claim, 180 days by default. Set another span, 1 to 3650 days,
with:

```toml
[pairing]
device_max_lifetime_days = 365
```

A change applies to devices paired after the Hub restarts; a device keeps the
maximum it was given. From the maximum on the bearer is refused with 401 and the
device must pair again. Until then, once a device's stored expiry has reached
the maximum, rotating its bearer returns the current bearer unchanged with
`"reason": "max_lifetime"` and nothing is issued. A device can revoke itself
with `POST /v1/device/revoke`; clients call it only when discovery advertises
`auth.revoke`, which the Hub does whenever paired-device authentication is on.

## History refresh of a history-only Hub

A history-only Hub refreshes its history copy from the source database when
the service starts, notices a finished drive or charge within about 15 seconds
and compares the whole copy with the source every 6 hours (both are set under
`[history]`, below). If the source cannot be reached the previous history
stays served, `status` reports the outcome under `historyFreshness`, and the Hub
tries again after one minute and then at every probe. Restarting the service
refreshes at once. A change
that a refresh cannot take in, for example above 250,000 source rows, starts a
[background full rebuild](#background-full-rebuild) while the previous history
stays served. Run `migrate` by hand only with `full_rebuild = false` or when that
rebuild keeps failing.

`[history]` sets how a history-only Hub watches its recorder. Both keys are
optional, and a change applies when the service restarts:

```toml
[history]
probe_interval_seconds = 15
integrity_sweep_minutes = 360
```

- `probe_interval_seconds` (5 to 60, default 15): how often the Hub asks the
  recorder one cheap question over a single long-lived reader session. The
  answer is the recorder's own table counters, the two highest position and
  charge sample IDs and the newest drive and charge of the car; it needs no
  more access than the read-only role already has, and the recorder is never
  written to, listened to or configured. A drive or charge that has ended is
  read into the Hub's history within about one interval plus a second or two.
  Positions of a drive that is still open are not published. The recorder
  reports its table counters up to about ten seconds late, so an edit of an
  existing sample is picked up a little later than an appended drive: the newest
  samples are read again at once, and an edit of an older sample
  waits for the next full comparison.
- `integrity_sweep_minutes` (5 to 10080, default 360): how often the Hub
  compares every stored position and charge sample with the recorder, the full
  checkpoint that used to run every 30 minutes. It finds an edit the counters
  cannot name, and it also runs at once after any edit of a position or charge
  sample that nothing recent explains, after a statistics reset (a recorder
  restart) and when the recorder comes back after an outage. `30` restores the earlier cycle.

While the recorder is unreachable the Hub keeps serving its last history and
probes again every interval; the first answer starts a full comparison, so
nothing that changed in the meantime is missed.

## Private LAN listener for a history-only Hub

A history-only Hub (`[import_source] mode = "history-only"`) listens on loopback
by default. To let phones on your network pair and read history, it can instead
listen on exactly one private IPv4 address, with TLS and the same paired-device
bearer authorisation:

```toml
bind = "192.168.1.20:8443"

[tls]
certificate_path = "/var/lib/tesatlas-hub/tls/lan-tls-<id>-certificate.pem"
private_key_path = "/var/lib/tesatlas-hub/tls/lan-tls-<id>-private-key.pem"
public_url = "https://192.168.1.20:8443/"
```

The Hub refuses to load or start a history-only configuration that:

- binds `0.0.0.0` or `::` (a wildcard listener);
- binds any IPv6 address other than loopback;
- binds an IPv4 address outside 10.0.0.0/8, 172.16.0.0/12 and 192.168.0.0/16,
  including carrier-grade NAT (100.64.0.0/10), link-local and public addresses;
- binds a private address without `[tls]`, or with an `http://` URL;
- has a `public_url` other than `https://<bind address>:<bind port>/`
  (`https://<bind address>/` on port 443); this includes a loopback bind with
  `[tls]`, where `public_url` must be `https://` at exactly the loopback
  address and port, not a hostname;
- has a certificate that does not name the bind address (checked at start).

`lan-tls --listen-ip <address>` makes the identity: a self-signed P-256
certificate valid for 397 days whose only name is that address, with its key in
the data folder's `tls/` (folder 0700, files 0600, owned by the Hub user). It
prints the `bind`, `[tls]` values and `tlsPin`, the certificate's SHA-256 that
every pairing link carries; the key is never printed. Run it as the Hub user.
Add `--port` for a port other than 8443. Without `--identity-only` it also
writes `bind` and `[tls]` into the configuration, which needs a configuration
folder the Hub user can write; with `--identity-only` it writes only the
identity and you copy the printed values into the configuration yourself.
Running it again for the same address answers `existing` and changes nothing.
Restart the Hub after any change. On a Mac you need none of this by hand:
**Pair a phone…** in the app picks a private IPv4 address of the Mac, runs the
command and restarts the Hub, and renews the identity when the Mac no longer has
that address. The other form, `lan-tls --host`, is for a Mac Hub set up with the
owner sign-in and refuses a history-only Hub.

On Linux, `lan-tls --listen-ip` also works for a Hub that records, in either
collector mode, so a Hub that switched from history only to recording can renew
its certificate without switching back. The identity follows the same rules: one
private IPv4 address, `public_url` equal to it and a certificate that names it.
On a Mac, a Hub that records keeps `--host`, and `--listen-ip` refuses it.

The command reads and writes only the configuration and the `tls/` folder. It
does not touch the login, the collector or the database, so it can run while the
service runs. The service loads the certificate when it starts and keeps using
it until you restart it. Pairing reads the certificate from disk, so restart
before you pair again. A renewal that fails leaves the old identity in use.

For any Hub with `[tls]`, `status` shows when the certificate ends
(`tlsCertificateExpiresAtMs`) and, from 30 days before, or while the
certificate is not yet valid, adds `tlsCertificateWarning` with what to do for
this Hub. It can be run while the service runs. `doctor` carries the same
warning without failing, but it reads only a database that no service is
writing to, so on a running Linux Hub it usually needs the service stopped.

To change the address, or to replace a certificate that `lan-tls --listen-ip`
made before it expires, run `lan-tls --listen-ip <address> --renew` (add
`--port` if your port is not 8443). A certificate from anywhere else is renewed
the way you made it: `lan-tls` would replace your listener, `public_url` and
`[tls]`. The new certificate has a new pin, so
every paired phone must pair again; revoke phones you no longer use with
`control revoke-device`. Without `--identity-only` the previous identity files
are removed; with it, delete them yourself once the Hub serves the new one. See
[Install on Debian](install-debian.md#renew-the-certificate) for the packaged
steps.

`lan-tls --host` has no renewal command yet: running it again keeps the
certificate, and `--renew` is refused with `--host`. The same is true of a Mac
Hub that records and still has a `--listen-ip` certificate. For another
certificate, set `bind` back to `"127.0.0.1:8080"` and delete the whole `[tls]`
table from the configuration, run `lan-tls --host NAME.local`, restart the Hub
and pair every phone again. The old files stay in `tls/`.

## Browser clients

Cross-origin browser access is disabled by default. List each permitted browser
client origin explicitly when it is hosted separately from Hub:

```toml
[http]
allowed_origins = ["https://client.example.net", "http://localhost:5173"]
```

Origins must use canonical `http://host[:port]` or `https://host[:port]` syntax,
with no trailing slash, path, credentials, query or fragment. Default ports
are omitted. Duplicate values, wildcards and `null` are rejected. There may
be at most 32 origins, each at most 2048 bytes. The configured Hub public
origin also supports same-origin requests without being listed.

CORS permits the following routes for an admitted origin, with preflights for
the listed method. The common request headers are `Authorization`,
`Content-Type`, `If-None-Match` and `Accept`.

| Routes | Method | Additional request headers |
| --- | --- | --- |
| `/healthz`, `/readyz`, `/.well-known/teslatlas-hub`, `/v1/vehicles` | GET | None |
| `/v1/vehicles/{vehicle_id}/current`, `/v1/vehicles/{vehicle_id}/drives`, `/v1/vehicles/{vehicle_id}/charges`, `/v1/vehicles/{vehicle_id}/drives/{session_id}`, `/v1/vehicles/{vehicle_id}/charges/{session_id}`, `/v1/vehicles/{vehicle_id}/drives/{session_id}/positions`, `/v1/vehicles/{vehicle_id}/charges/{session_id}/samples` | GET | None |
| `/v1/pairings/{pairing_id}/claim`, `/v1/device/rotate`, `/v1/device/revoke` | POST | None |
| `/v1/vehicles/{vehicle_id}/sync/manifest`, `/v1/vehicles/{vehicle_id}/sync/noop` | GET | `X-Teslatlas-Supported-Schemas`, `X-Teslatlas-Sync-Capability`, `X-Teslatlas-Sync-Profile` |
| `/v1/packs/sha256/{object_name}` | GET | `Range`, `If-Range` |

The registered `sync/signing-keys`, `sync/prepared-artefacts/{artifact_id}` and
`sync/changes-since` routes are outside this browser allowlist. Requests carrying
`Origin`, including same-origin requests and preflights, receive 403 on those
routes once they reach CORS admission. An outer queue timeout can first return
503. Requests without `Origin` retain their ordinary native authentication
path. Browser support for those capabilities has not been selected.

Allowed responses vary by origin and expose `ETag`, `X-Request-ID`,
`Accept-Ranges`, `Content-Range`, `Content-Length`,
`Content-Encoding`, `X-Teslatlas-Manifest-Signature` and
`X-Teslatlas-Native-Config-Sha256`.
An allowed-route non-preflight request that reaches the bounded handler/queue timeout
retains CORS metadata on its 503 response. Cookies are not enabled; clients use
dedicated paired-device bearer tokens. An allowed origin does not bypass
authentication or certificate validation. Browsers must trust Hub's TLS
certificate through their normal trust store. Plaintext loopback remains a
development mode with pairing disabled and cannot verify client authentication.

## Import source configuration

Use `[import_source]` for import defaults and `[import_source.current]` for an
optional read-only current-state source. The earlier table name `[teslamate]`
and its `current` sub-table are still read as `[import_source]`, as a hidden
deprecated alias: Hub warns once on stderr, and refuses a file that sets both
names. The alias is on the removal list for the next release. Other unknown
table names are refused with replacement guidance. Keep the key already recorded
in an upgraded Hub; a first keyless import uses `default`.

```toml
[import_source]
source_url = "postgresql://reader@source.example/sourcedb"
source_key = "default"

[import_source.current]
source_url = "postgresql://reader@source.example/sourcedb"
source_key = "default"
vehicle_id = "11111111-1111-4111-8111-111111111111"
car_id = 42
password_file = "/private/source-postgres-password"
```

Use one slash before an ordinary database name. A second leading
slash belongs to the database name, so `//archive` and `/%2Farchive`
both select a database named `/archive`. Older builds stripped extra
leading slashes. Check the intended database before upgrading a URL
that contains them.

For the current view the Hub reads the battery level, usable battery level,
three ranges and odometer from the selected car's latest recorded position.
The reader skips values that are missing or out of range and positions more
than five minutes old. It never searches older positions to fill gaps.
The Hub checks the age when it reads a position. If the recorder stops, the
last accepted values remain. `observed_at_ms` gives
the time of the newest observation in the view, from any source. When a newer
position has no usable battery level, the Hub keeps the last one it accepted
from the same source, at its original time.
The view can still show a value supplied by another source.

`checkpoint_statement_timeout_seconds` under `[import_source]` (default `30`,
from `1` to `3600`) limits each statement of the position checkpoint that a
history import reads to detect changed positions. The checkpoint is read in
windows of at most 262,144 position IDs, so a larger history needs more
statements rather than a longer one. Raise it only for a slow source; a
statement over the limit leaves the import without a checkpoint and the
automatic refresh then reports `no_stored_checkpoint`.

The same limit covers the rest of the checkpoint: charge samples in the same
ID ranges and one digest for each smaller table the history uses, with the
source schema and the Hub version. Each automatic refresh reads this
checkpoint first and compares it with the one stored with the published
history. When they match, the refresh ends `current` having read only the
checkpoint rows, however long the history is; the comparison may take up to
15 minutes, after which the refresh reports `refresh_timed_out` and retries. An edit to an old row also counts as a change.

A history of at most 250,000 source rows normally takes the full path and
republishes everything, including the App's sync packs. For a larger history
or a change beyond the archive's range budget, the Hub can read only the
affected sessions from the same snapshot. It includes sessions in a changed
256-ID range, sessions that refer to a position there and sessions that use
a changed address. The JSON view and checkpoint advance together.

The incremental view admits up to 128 position ranges, 64 charge sample
ranges, 1,024 drives and 1,024 charging processes. After a hand-back, an
unrelated drive or charge can still refresh. A change that touches Hub
recordings, their coverage or a recorded ownership decision needs the full
import. So do a geofence change, a drive repair layer or a change beyond
the limits. The bounded full read reports `history_too_large` above
250,000 source rows. The checkpoint row count measures summaries and does
not give the source row count.

An import keeps the recorder's open drive or charge as the Hub's own open
session, so that recording can continue it. When the incremental view shows
that the recorder has since finished or deleted it, the same update retires it
from the Hub's open session. A charge that is still open takes the newer
samples. A drive that is still open keeps the positions of its import until it
is finished.

When always-on recording starts, the Hub also retires an inherited session
whose finished row its history already holds. That row must have the start that
an import gives the session, and must end no earlier than the newest inherited
position or sample. A collection window does not run this check on a store of an
earlier version. A store that an earlier version refreshed should get a full import
before recording starts: this check cannot see every row that such a refresh left. Neither check retires or rewrites a session that holds rows the
Hub collected. If one car's session cannot be checked at the start, the Hub logs
a warning, leaves that session as it was and goes on with the other cars.

### Background full rebuild

A history-only Hub that the bounded refresh cannot catch up (`history_too_large`,
`too_many_changes`, `no_stored_checkpoint`, `basis_changed` or `refresh_timed_out`) rebuilds its
history in the background through the same pipeline as `migrate --history-only`,
so new drives and charges appear without an operator. The previous history stays
served, and `/readyz` stays ready, until the rebuild succeeds and publishes the
new one atomically with its checkpoint and basis.

Paired Apps using live sync can receive new sessions from the incremental
view without waiting for new packs. The Hub rebuilds for a paired reader
that needs a new physical head, including one that cannot use live sync.
A changed car state, software update, car or setting is not part of live
sync. When every paired App uses live sync, the Hub publishes such changes with
one rebuild a day at most, because a car changes its state many times a day
and live steps wait while a rebuild runs. New drives and charges do not wait for
that rebuild.
If the rebuild is deferred, the Hub checks again when it is due even on
a quiet source. While no App is paired, `historyFreshness.rebuild` shows
`deferred` with `waitingFor` set to `no_paired_app` if the view is ahead.
A refusal such as `history_too_large` rebuilds with or without a paired
device.

An edit or removal of stored positions can also schedule fresh packs, including
positions in a recent drive or charge. Appending positions above an unchanged
stored prefix does not. A late insertion inside a stored ID group may.
Live-only Apps normally keep receiving live steps, including changed drive
elevations and charge coordinates. A change only to the elevation of a charge's
own position can wait for the new head. With only live-only Apps, position
corrections follow the daily limit. A paired head-only App uses the normal
rebuild interval. A rebuild already due can start in the same refresh turn.
It can delay later updates and use substantial disk space.

```toml
[import_source]
full_rebuild = true                   # default; false leaves the manual import
full_rebuild_interval_minutes = 30    # default 30, from 30 to 10080
full_rebuild_parallel_copy_lanes = 2  # default 2, from 1 to 8, never above the import lanes
```

- **Pacing.** At most one rebuild runs at a time, and the next starts no sooner
  than `full_rebuild_interval_minutes` after the last one ended, whether it
  succeeded or failed. The first failure waits one interval. Each further
  failure doubles the wait up to six hours, always respecting a longer
  configured interval. A successful rebuild resets the wait. Deferring a
  rebuild leaves its deadline in place. The exceptions are
  `basis_changed` (and `no_stored_checkpoint`): the first refresh after an upgrade
  to a build with another history projection revision (or after a source schema
  change) finds that the stored basis cannot be compared, reports `basis_changed`
  and rebuilds in the background at once, unless the last rebuild failed or
  crashed, which still waits. A second missing basis immediately after a
  successful rebuild for either of these reasons also waits for the
  interval. This can happen after a downgrade and a second upgrade. It
  prevents an incompatible basis from starting rebuilds in a loop. The last
  published history remains readable during the wait. Refusals that
  arrive while a rebuild runs join it. A rebuild a clean stop interrupted runs again
  at the next start, without waiting. A rebuild found still running at start ended
  without a stop (a kill, an out-of-memory exit, a power loss); the first such end
  also resumes at once, but from the second in a row the interval applies and the
  reason is `rebuild_crashed`, so a rebuild that kills the Hub cannot restart
  itself in a loop. A rebuild record this version cannot read counts as a rebuild
  that just ran: the next attempt waits one interval. The full pipeline took 81 minutes at
  12.2 million positions on a 2-vCPU server; the history is current again only
  when it finishes.
- **Priority (Linux).** The rebuild runs on its own thread with a two-worker
  runtime at nice 19 and I/O priority best-effort level 7 (`ionice -c 2 -n 7`; the
  I/O class applies only when the disk scheduler honours it and `ionice` is
  installed, and the log line "history rebuild running the full import pipeline"
  says which of the two took effect). Memory stays bounded by the import's own
  staging and page limits. Other platforms run it at normal priority.
- **Room.** Before it reads a row the rebuild needs about 2.75 KiB per source row
  plus 1 GiB free on the data volume (the 1 GiB is `minimum_free_bytes`, 512 MiB
  by default, and 512 MiB for the packs in flight). The rows are the car's
  positions and charge samples: the larger of the count in the recorder now and
  the count in the stored checkpoint. If the exact count does not finish in time,
  PostgreSQL's estimate for all cars stands in for it. With neither count, the
  rebuild sizes itself from the data folder: about 72 times its size plus 1 GiB,
  less for a folder over about 600 MB. That is about 4.7 GB (4.3 GiB) at
  1.3 million rows and 36 GB (33 GiB) at 12.6 million, and the pack writers check
  their own room again. Short of it, the rebuild records
  `insufficient_free_space` and waits for the next interval.
  `migrate` checks before it creates a store, from the count in the recorder now.
  Into a Hub that collects it asks the same as the rebuild, also the first time.
  Into a history-only Hub it refuses a first import below 1,350 bytes per row plus
  `minimum_free_bytes` (at least 1 GiB), about 18 GB (16 GiB) at 12.6 million rows,
  and a repeat below 1,000 bytes per row plus the same, about 13 GB (12 GiB); a repeat
  that starts below the rebuild's figure logs a warning.
- **Failure.** A rebuild that stops before it commits leaves the previous
  history in place. If a space check stops publication after history commits,
  the phone can still be waiting for the update. The service records the reason
  (including `insufficient_free_space`, `working_file_limit`, `source_refused`
  or `import_failed`) and waits for the next interval. `working_file_limit`
  means that the changes since the last import did not fit the import's working
  file, although the volume was not full. That file's limit follows
  `maximum_stage_bytes` and the free space when the import started. If the
  source is unreachable, the usual one-minute offline retry still waits until
  that interval has passed.
- **Backups and repairs wait.** The rebuild holds the maintenance turn, so a
  scheduled backup or broken-drive repair waits for it to finish. The one that
  only brings the App's packs up to the JSON view gives way instead: a backup
  that is waiting cancels it. The rebuild ends at its next step before it
  commits, then the backup runs, and the rebuild runs again at once, as
  interrupted, after it. A rebuild that has already committed counts as done and
  is not repeated. A rebuild a refusal started is not cancelled: the backup logs that
  it is waiting, and `backup-status` shows `waitingFor: "rebuild"`.
- **Status.** `status` adds `historyFreshness.rebuild` while a rebuild runs
  (`state` `rebuilding`, its `phase`, `completedRows`, `totalRows`, `startedMs`,
  `updatedMs`) and while one is scheduled or waiting (`state` `deferred`,
  `nextAttemptMs` or `waitingFor`), with `lastResult`, `lastFinishedMs` and `lastReason` of the
  previous one. `outcome` and `reason` keep describing the refresh. Progress
  older than five minutes is not shown, so a stopped Hub does not show a rebuild.
  The log carries one "history rebuild progress" line every 15 seconds and the
  import's once-a-minute finalising lines.
- **Going back to an earlier build.** The `[import_source]` table refuses keys
  it does not know, so a build from before these settings will not start while
  `full_rebuild`, `full_rebuild_interval_minutes` or
  `full_rebuild_parallel_copy_lanes` is in `config.toml`. Remove those keys
  before installing the earlier build. The rebuild record in the data folder
  needs no change.

The current-state key must match an existing `source_db` import identity. On a
mismatch, the worker stops and logs `unmatched_import_source`. The Hub keeps
serving. Run `tesatlas-hub doctor` to see the stored keys and correct the
configured key. An explicit second historical source needs a distinct
`--source-key` and `--new-import-source`.

### History refresh interval

A Hub that serves imported history re-reads the source on its own. It refreshes
once at start, then follows the two `[history]` settings above: a probe every
`probe_interval_seconds` (default 15) that reads an ended drive or charge into
the history within about that time, and a full comparison every
`integrity_sweep_minutes` (default 360). If the source cannot be reached, it
tries again after 60 seconds and then at every probe. A refresh that ends
`needs_attention` is tried again after 30 minutes (sooner while a history rebuild
is waiting for its turn), after a refresh request, on macOS when the Mac wakes
from sleep, or at a restart. Read the last outcome as `historyFreshness.outcome`
in `tesatlas-hub status`; `stale` is `true` when no refresh has succeeded for 30
minutes. The 30-minute figure is the retry and staleness limit, not a refresh
interval, and has no configuration key. After a refresh or rebuild that read the
whole source, `historyFreshness.rowsLeftOut` counts what the history leaves out
because a figure is missing: `positions` without a usable coordinate, `updates`
without an end or a version, and `chargeSamples` that the Hub collected without
charger power, energy added or ideal range. The log gives the same counts when
one is not zero.

## Collector mode

The collector has three modes, and two settings choose one. Only Legacy and Fleet
polling collect in this version.

| Mode | Chosen by | What it uses |
|---|---|---|
| Legacy (default) | `provider = "legacy"` and `owner_api_base_url` at one of Tesla's Owner API origins | The Owner API on Tesla's own host and the legacy stream. Requests are not billed. |
| Provider | `provider = "legacy"` and `owner_api_base_url` at any other origin | Collects nothing yet. It is meant for an Owner-API-compatible service at that URL, but this version has no way to enter or store that service's token, and never sends it a Tesla login. |
| Fleet polling | `provider = "fleet"` | Consented requests to Tesla's Fleet API with your own application. Tesla bills data reads, not the list of your cars. |

The mode follows the origin of `owner_api_base_url`: scheme, host and port. Case, a
trailing dot or slash, the path and an explicit default port (`:443`) do not
matter, so writing out Tesla's default address, with or without a slash, still
means Legacy. Tesla's global and China addresses are both Legacy. A token
endpoint never selects the mode.

### Always-on collection (Linux)

`[collector] mode` decides when the collector may run:

| Value | Platforms | Behaviour |
|---|---|---|
| `"windows"` (default) | all | Only inside an Open collection window opened with a signed grant. |
| `"always_on"` | Linux and other non-macOS builds | From service start, restarted with backoff after a failure, with no window, grant, issuer trust or time probe. |

```toml
[collector]
mode = "always_on"
```

macOS refuses `"always_on"` when it loads the configuration, and a
history-only Hub refuses it with its other collector settings. See
[Always-on collection](../operations/collection-windows.md#always-on-collection-linux)
for what changes in status, readiness, sign-in and take-over.

### Sign-in endpoint and region

Legacy mode renews a sign-in only at Tesla's two login hosts. The access token's own
issuer picks the host and the region. A token without a readable issuer needs the
owner's statement of the region, `stream_region = "global"` or `"china"` under
`[collector]`; the Hub never assumes one. If both are present and disagree, or the
issuer is not one of Tesla's two, the collector starts but sends nothing and says why
in its status; imports, the read API, sync and backups keep running.

The Hub fetches every Legacy login, at sign-in and at each renewal, over HTTP/2 and
TLS 1.3. A connection that cannot do both, such as one through a proxy that inspects
TLS and speaks older protocols, is dropped before anything is sent, so the code or
refresh token is not used up; a renewal is tried again later. The reason: since 12
June 2026, public reports say, Tesla's Owner API answers 403 ("see
https://developer.tesla.com/docs/fleet-api") to an access token that the sign-in
service issued over HTTP/1.1 or an older TLS, although the sign-in service itself
accepted the request. A code is sent once. A refresh token is not sent again when it
is unknown whether Tesla used it; after a complete error answer that leaves it valid,
a later renewal may use it. The same TLS 1.3 minimum holds for the Owner API on Tesla's
own hosts, and for a proxy that `HTTPS_PROXY` names with an `https://` address.

Provider mode collects nothing yet, but its settings load. It has no issuer check
and takes the provider's token endpoint from `token_url`:

```toml
[collector.legacy_auth]
enabled = true
token_url = "https://auth.provider.example/oauth2/token"
```

The value must be an `https` URL with a host and no user name, query or fragment.
Legacy mode refuses the key, so it cannot send a Tesla refresh token to another host.

### Sign-in status

The Hub keeps the state of the Tesla sign-in in its database, so `doctor` and `status`
show it from any process, even while the collector runs elsewhere. Under the Legacy
credentials `doctor` lists `authState`, `authReason`, `retryAt`, `collecting` and
`clockSkew`; none of them carries a token, a URL or a response body. `validForCollection`
is false while the state is `signed_out`, `configuration_error` or `api_refused`.

The state shown is the one in force now, not only the one last written. It follows the
stored pair at the time you ask: a sign-in stop applies only while its generation is the
generation of the stored credentials (new credentials lift it in the display at once), a
refusal applies only to the mode it was set in, and a "sign in again" state whose access
token has stopped being usable is shown as signed out, with the same reason, at the
second the token stops being usable. Reading the state never writes anything, never
contacts Tesla and never hands out a token. The loaded configuration, not the account's
recorded mode, decides whether the sign-in applies: Legacy and Provider show it, Fleet
polling ignores a retained Legacy status and does not read Legacy credential material
for it. Only a read that has no configuration at all falls back on the mode the account
recorded.

What `status`, `doctor` and the Mac app report is in two tiers, and `/readyz` carries
only the first.

- **Service readiness** says whether the Hub is ready. A failure is one of six reasons:
  `catalogue_unavailable`, `lifecycle_quarantined`, `published_content_unservable`,
  `collector_absent`, `collector_stale` and `collector_auth_terminal`. They are checked
  in that order: the catalogue and lifecycle, then published content, then, when
  collection is on, the collector's lease (absent, unreadable, expired or terminal), then
  a sign-in that is, or has become, `signed_out`. A signed-out sign-in is the service
  reason `collector_auth_terminal`.
- **Collection attention** is the one condition you can fix while the service stays up.
  It never makes the Hub not ready, is read whether or not the collector holds a lease,
  and is empty while collection is turned off. When several apply the first of this list
  is shown: `collector_cadence_invalid`; `collector_api_refused` or
  `collector_provider_refused`; a sign-in attention (`collector_auth_waiting`,
  `collector_auth_configuration_error`, `collector_auth_sign_in_required`);
  `collector_fleet_refresh_outcome_unknown`; another account stop
  (`collector_fleet_access_refused`, `collector_billing_suspended`,
  `collector_cap_reached` (a cap of zero counts), `collector_config_error`,
  `collector_account_locked`); then `collector_stream_audit_failed`.

`status` adds `collectionAttention`, `readinessDetail` (healthy states worth showing:
`collector_cap_warning`, `collector_rate_limited`, `collector_vehicle_paused`,
`collector_tesla_unreachable`, `collector_gap_unnotified` and
`collector_inventory_unavailable` (the vehicle list failed three times in a row; one
accepted list clears it), which never repeat the attention), `collectorRunning` and, with the redacted lease timing in `collector`, a
`collectorCadenceError` only while a cadence rule is broken. `collectorRunning` is true
while the collector holds an unexpired lease, including a terminal one; lease times do not
show when a process really stopped. `doctor` reports the same under `collector`
(`collectionAttention`, `readinessDetail`, `running`, `lease`, `cadenceError`) and adds
`attention=<code or none>` to its `collectorReadiness` check and `authState` and
`unresolvedRefresh` to its credential check (a Fleet setup shows `not_applicable` for
both, and never opens a retained Legacy key: that pair shows as present and not valid for
collection). `/readyz` keeps its published body: `{"status":"ready"}` or
`{"status":"not_ready","reason":"<one of the six>"}`, with neither attention nor detail.
`/readyz` answers are cached for a second, but never past the moment a usable sign-in
becomes signed out.

| Attention or reason | Meaning | What ends it |
|---|---|---|
| `collector_auth_waiting` (attention) | Nothing is collected for now: a renewal is being retried after the token expired, a confirmation is paused, an observer has no usable token, or the host clock reads before 2020 | Usually nothing; the Hub retries. For an observer, import or enter a newer token. Fix a wrong clock |
| `collector_auth_configuration_error` (attention) | The Tesla sign-in's own region, issuer or `token_url` setting is refused before anything is sent. This is not the Fleet account's `collector_config_error`, which means Tesla refused the Fleet application's configuration | Correct the setting and restart; no retry command is needed |
| `collector_auth_sign_in_required` (attention) | The renewal token was rejected, or a renewal's outcome is unknown, and the current access token still works: collection continues until it expires | Enter or import new credentials before the token expires; the Hub stays ready meanwhile |
| `collector_auth_terminal` (service reason) | The sign-in must be done again and nothing can be collected | Enter or import new credentials; a restart does not lift it |

The Hub logs a redacted line when a Legacy or Provider sign-in attention begins, changes
or ends, including a sign-in that still collects, so a sign-in that is only about to
expire is not missed. The line carries codes only: no token, generation, URL or response
body.

`authReason` says why the state is what it is. `store_unavailable` is one of the reasons
for a retrying sign-in:

> An `authReason` of `store_unavailable` means the Hub could not reserve a renewal attempt or read or adopt stored credentials. It retries with increasing waits and can continue using its current access token while that token remains usable.

A renewed sign-in that Tesla has sent is kept while the Hub process runs, until it is
stored. If it still cannot be written when a run of the collector ends, the Hub logs
the warning `refreshed_login_not_stored` and the stored status stops saying that it is
collecting, if the store accepts that write. Make room on the disk and leave the Hub
running: stopping it loses the renewed sign-in. The next run writes it before anything
else, and does not start while that write fails: the state stays `persistence_pending`,
and the Hub tries again by itself. A new sign-in, a
take-over or a sign-out in the meantime replaces it.

A renewal can also end without a new sign-in from Tesla while the record of it cannot
be closed: it was never sent, or Tesla answered it with an error. The record is then
closed later, by the same run or the next, and the next run does not start while that
fails. A renewal that was never sent, or that Tesla did not accept for a passing
reason, asks for no new sign-in, unless the Hub lost access to its data folder. A
refresh token that Tesla rejected stays rejected, and once its record is closed the
status asks you to sign in again, also when the answer arrived after its run had
ended.

After a sign-out caused by a rejected access token, `collector retry` records an answer
that is still owed, or cancels a renewal that was never sent, before it lifts the
sign-out. While the record cannot be written, or the store cannot be read, the sign-out
stays: run the command again once the disk and the database work. `collector retry` does not lift a refusal by the sign-in service
(`api_refused`): make a fresh sign-in or change the collection configuration, then
restart. If the store cannot be read while that start lifts the refusal, the start
fails and the Hub tries again by itself. Until a start succeeds, `status` and
`doctor` can still show the sign-in as `ready`. Check the service readiness too.
Once the failed run releases its lease, it reads `collector_absent`. The next
successful start asks you to sign in again if Tesla rejected the refresh token.

While the running Hub still owes the record of a Fleet renewal that was never sent, its
readiness does not show `collector_fleet_refresh_outcome_unknown`. A separate `status`
or `doctor` command cannot see that and may show it until the record is closed.

Neither the renewed sign-in nor the record still to be closed survives the process: if
the Hub stops or crashes first, you must sign in again.

A stopped sign-in lasts until the stored credentials change. After a crash the Hub
also remembers its rejection count and waits at least a minute after any earlier
renewal before it sends another. If the Hub stopped while a renewal was in flight, so
that Tesla's answer is unknown, the sign-in is shown as terminal at the next start and
nothing is sent until new credentials are stored; the collector still starts, and the
service keeps running in every state above except that a signed-out sign-in is not ready.
An unresolved renewal of the Legacy credentials stays a failure for `doctor` and for
starting collection: `doctor` never settles it, and the owner's retry never sends the same
refresh token again.

When Tesla answers a request with 401 the Hub does not count it if the token was
already replaced, has expired or a renewal is under way. A refusal for one car is
checked first with one vehicle-list read: if the list works, only that car's access is
refused and nothing is renewed. A refusal the whole account shares is counted once per
token. The first renews the sign-in at once and sends the request again once; the
second pauses for five minutes, then renews and tries again; the third signs the
account out (`signed_out`, reason `access_token_rejected`). A count is forgotten after
an hour without another, and a successful answer clears it. The Owner API "retry"
control lifts a stop of this kind, because the renewal token is still valid; it cannot
lift a stop whose renewal token was rejected, whose renewal outcome is unknown or whose
answer was unusable, which need new credentials. An observer never renews: a refusal
makes it wait for a newer token, and it looks for one every minute.

Legacy and Provider use the `[collector]` intervals below. Fleet polling uses
`[collector.fleet_polling]`. Every key is optional.

```toml
[collector]
provider = "legacy"
owner_api_base_url = "https://owner-api.teslamotors.com/"
request_timeout_seconds = 15
interval_seconds = 300             # vehicle list when no state check is due; 0 turns collection off
driving_poll_milliseconds = 10000  # driving, no healthy stream
# driving_stream_poll_seconds = 60 # direct always-on Owner default is 15
# charging_poll_seconds = 30       # direct always-on Owner uses 10 or 5, see below
updating_poll_seconds = 120        # software install
# online_poll_seconds = 60         # direct always-on Owner default is 10
suspended_poll_seconds = 30        # state check while the car is left to sleep
sleeping_poll_seconds = 30         # state check while the car is asleep or offline, see below
offline_drive_timeout_seconds = 600
max_backoff_seconds = 300
stream_health_timeout_seconds = 60
```

With a direct Owner login in `always_on` mode, Hub requests a full reading
every 15 seconds while driving with a healthy stream. This refreshes fields
such as temperature and tyre pressure that the stream omits. Allow up to
four scheduled full reads per minute per moving car. Set
`driving_stream_poll_seconds = 60` to keep one per minute. An explicit
interval takes precedence. The default for windowed collection and custom
Owner endpoints stays at 60 seconds. Fleet has its own settings.

For direct Owner collection in `always_on` mode, idle and ordinary
charging reads default to 10 seconds. Explicit values take
precedence independently. To keep the older 60 and 30 seconds, uncomment
both settings above. A parked stream can show zero power through an entire
charge. In a two-car replay with two 14-second connections and a longer
charge per car, the older intervals missed three of six sessions. The
shorter intervals captured all six, with 46 full reads in 222 seconds
instead of 12. Budget up to six scheduled reads per minute per active
car during these phases. A shorter connection or pause can still fall
between reads.

When a reading confirms a fast charger, active charging and positive
power, the same recorder schedules the next read in five seconds. This
allows up to twelve full reads per minute per fast-charging car. Each
reading must confirm all three conditions again. Setting
`charging_poll_seconds = 10` keeps a fixed ten-second interval for all
chargers. Sleep, service holds, rate limits and backoff take precedence.

An idle car normally enters a suspension (`suspend_min`) so it can fall
asleep. If two successive stream connections fail, an always-on recorder
checks the state of a car still reported online at the sleeping state-check
interval. It polls that online car at least every 10 seconds while the stream
is unavailable, subject to service holds, rate limits and request backoff.
A faster configured poll is retained. For a 60-second idle setting this
costs up to six data reads a minute per affected car instead of one.

A connection that returns only an old reading and fails within 60 seconds does
not show that the stream works. Two such short recoveries in a row count as a
sustained failure too, so the checks above also apply. A new reading, or a
connection that lasts 60 seconds, restores the configured cadence. This can
detect the next drive sooner, at the cost of more checks, data reads and car
energy while the car stays parked and online. The Hub judges the 60 seconds
from the stream events it has processed. A connection can close without
reporting it, and events can be delayed, so this is an estimate. An asleep or
offline report stops the fallback reads. A trip entirely between observations
can still go unseen. The Hub sends no wake command.

Once the Hub has seen a software install start it keeps reading the car at
`updating_poll_seconds`, also while the list says offline or a read gets no
answer, until the install ends or goes stale.

What each interval is for:

- Driving: spacing between positions is speed times interval. At 10 s that is
  139 m at 50 km/h and 333 m at 120 km/h. While the stream is healthy it delivers
  positions itself, so reads only refresh the groups the stream lacks.
- Charging: at 30 s one interval is 0.09 kWh at 11 kW AC and 1.25 kWh at 150 kW DC.
- State checks (`suspended_poll_seconds`, `sleeping_poll_seconds`): one list request
  covers every car. Both default to 30 seconds. `sleeping_poll_seconds` is
  for an asleep, offline or unknown car. Fleet polling has its own priced
  intervals.
  Thirty seconds means up to 120 scheduled checks per hour of sleep, five
  seconds up to 720 and two seconds up to 1,800. Tesla publishes no limit
  for this list, and a refused login stops the recording, so lower the value
  with care.
  A drive that begins right after a wake can lose its first 30 seconds, and
  a shorter one can be missed as a whole. In a synthetic replay the
  five-second setting missed a whole four-second drive and the two-second
  setting caught it. List checks ask for state without
  vehicle data. The next successful check must still discover a wake.
  Network delays, backoff and provider state lag add to the interval.
  A direct Owner always-on recorder can read on a fresh wake after a
  confirmed drive or charge. An idle wake normally limits further full
  reads until the suspension ends. Two asleep reports at least the longer
  of the suspended and sleeping intervals apart (30 seconds by default)
  allow a fresh read when the car returns online. This can cost an extra
  full read per confirmed wake, plus the usual watch without a healthy
  stream. Asleep reports alone never request vehicle data.
  If the idle limit still applies or a wake read shows the car driving,
  the direct Owner recorder can start the first stream connection for one
  car per check after up to 100 ms of random delay.
  Normal startup, retries and other cars retain their usual delay.
  There is no sample for motion before the first returned reading.
- `max_backoff_seconds`: the longest wait after repeated failures (exponential with
  jitter, between half and all of the nominal delay).
- `stream_health_timeout_seconds`: how long the stream may stay silent while the car
  is moving before the Hub subscribes again. While the car is not moving, and before
  its first frame, the stream waits a fixed 300 s instead, because a parked car may
  send nothing. A value outside 60 to 300 s is not rejected: it loads moved into that
  range, with one log line at start. The collector's driving cadence does not use this
  key.

### Fleet polling: cadence, cost and cap

Fleet polling uses these keys:

```toml
[collector]
provider = "fleet"

[collector.fleet_polling]
driving_poll_seconds = 30
charging_poll_seconds = 120
updating_poll_seconds = 300
online_poll_seconds = 120
# state_poll_seconds      default 30
# inventory_poll_seconds  default 300
monthly_cap_cents = 1000           # 0 stops all scheduled paid requests
```

Tesla bills a charged request that gets a status below 500, so Fleet polling has a local
monthly cap on its gross cost, `monthly_cap_cents` (default 1,000 cents, equal to
Tesla's monthly discount). The list of your cars, which is also how the Hub checks
whether a car is asleep, is not charged: Tesla's
[vehicle endpoints page](https://developer.tesla.com/docs/fleet-api/endpoints/vehicle-endpoints)
said so on 2026-12-25. Vehicle data reads are charged.

An ordinary month (one hour of driving, two of charging and four parkings a day) is
216 reads a day, about $13.40 gross over 31 days, so the default cap stops collection
around day 24. To cover such a month, set `monthly_cap_cents` to 1,340 or more, for
example 1,500; after Tesla's $10 discount that month costs about $3.40, if nothing else
on your account uses the discount. Otherwise widen the intervals or accept the stop.
The figure is an estimate: each time the Hub sees a car wake it may read its data, so
a car that wakes often costs more.

A state check never wakes a car, so it is made every 30 seconds by default: a wake is
seen within about that time. One list covers every car, so this is two requests a
minute however many cars you have. Shorter checks also see more short wakes than a
long interval would, and each can lead to charged reads; raise `state_poll_seconds` to
see fewer. When the cap is reached the checks stop too.

Tesla's billing limit stays the authoritative cap. Tesla's published rates are 500 data
requests per dollar, 1,000 commands, 50 wakes and 150,000 streamed signals. The Hub
sends no command or wake and uses no Fleet streaming. Requests that an earlier version
counted as billed state checks stay in the counts but no longer add to the cost.

The Hub counts and costs every scheduled request by category (data, state, wake and
command) for each UTC calendar month, in every collector mode, and enforces the cap in
Fleet polling. It keeps the counts, the month's gross and net cost (net is gross less
Tesla's $10 discount, which is never used for the cap), a projection and the date polling
is expected to stop in its own tables, but does not yet show them (see below). A charged
request is sent only when the cap allows it and a reservation for it has been stored, so a
crash can lose at most a block of 20 requests of count (the next start counts a reserved
request as sent and billed, at most $0.04 of over-estimate per category). The list of your
cars is counted without a reservation, and lists go on under a cap of 0 until a charged read
is refused. When the cap is reached, collection stops until the next month, until the cap is raised and the Hub restarted, or until you
retry collection. The cap governs scheduled polling only: set-up requests are never
blocked by it.

In Fleet polling a wrong host clock does not by itself start a new month. The Hub's month
follows the host's clock and counts time asleep, so a host that sleeps at night or is
suspended for days needs nothing. It is different when the host's date moves more than a
minute ahead of the time that has passed: a wrong date, a virtual machine that was paused,
a board without a clock battery that started with an old date, or a date that was behind when
a month began and was corrected afterwards.

- The Hub then changes month later than the host's date says. It catches up at the second
  change of month, and only if the date stayed ahead; a date corrected before then, for
  example by NTP, is not taken.
- A virtual machine that is paused every night stays behind. With eight hours paused each
  night a month can open from two weeks to about a month late, and with twelve hours up to
  about two months late. A restart removes the delay only until new pauses add up, so it has
  to be repeated.
- While the Hub is behind, a stop by the cap can last longer than the calendar month, and
  around the following changes a calendar month can be billed up to two caps. Once the
  date is right, restart the Hub: a start takes the host's date.
- A date that stays wrong from one change of month to the next is taken, and a restart
  takes a wrong date at once.
- If the date was ahead and is then corrected, or a start kept a month ahead of the date, the
  Hub's clock keeps that head start until the next month begins, and until then a second wrong
  date no further ahead than that can open the next month early.
- The month never goes back. If the Hub has sent a request in a month that was ahead of
  the real date, it keeps that month, with its one cap, until the real date reaches the
  end of it. A restart does not change that.

The expected month's cost uses the Hub's month and is never below the cost already
counted.

The counts, the month's cost and the expected stop date are computed by the Hub and kept
in its own tables. Status shows only the 80 % warning (`collector_cap_warning`, a healthy
detail) and, once it has happened, the stop (`collector_cap_reached`, attention); the full
display of holds, cost, projection and expected stop date, and a collection object in the
read API, come later.

Restoring a backup also restores its Fleet request counts and reservations. A same-month restore can undercount requests already billed and allow total spending to exceed the intended local cap. See the Restore section of [Backup and recovery](../operations/backup-and-recovery.md) before restarting Fleet polling.

Validation of the cadence. These rules are applied when the collector starts, not when
the configuration loads, so an old file that now breaks one still loads (`status`,
`doctor`, `control` and every other command keep working, except that the Fleet setup
commands still refuse with the cadence message):

- Every interval is greater than zero. `driving_poll_milliseconds` is at least 1000
  and Fleet `driving_poll_seconds` at least 1, because Tesla allows 60 data requests a
  minute per car and the limit is shared with your phone app.
- For the mode in use, the driving, charging and online intervals and
  `max_backoff_seconds` are each below `offline_drive_timeout_seconds`. Otherwise the
  Hub would close every drive between two polls. A `max_backoff_seconds` at or above the
  timeout, whether you wrote it or it is the default, is moved to one second below the
  timeout for this release (see the owner-visible changes below); only a timeout of one
  second leaves no valid value.
- Both charging intervals, `[collector] charging_poll_seconds` and
  `[collector.fleet_polling] charging_poll_seconds`, are below 600 s in every mode,
  whatever `offline_drive_timeout_seconds` is. Energy is integrated only across
  charging intervals of at most 600 s.
- `request_timeout_seconds` is between 1 and 120 (a zero still refuses to load).

When a rule is broken the Hub names the first one, in a fixed order: zero intervals of
the Fleet table, then of the `[collector]` table, the driving minimum, the timeout range,
the charging bound (the `[collector]` key, then the Fleet key), then the intervals that
must stay below the silence tolerance, then the back-off. The message is
`collector setting <full key> = <value> <rule>`, for example:

```text
collector setting collector.request_timeout_seconds = 121 must be between 1 and 120 seconds inclusive
```

Values are in the key's own unit (milliseconds for `driving_poll_milliseconds`, seconds
for the others).

An otherwise eligible Serve (collection on, a car and credentials present) does not
refuse to start for it. It keeps the service up and **waits**: it takes the collector's
lease and renews it, records the wait as a stop in the collection gaps, hands its listener
the key it needs and logs the message once as an error with the code
`collector_cadence_invalid`. It builds no sign-in, client, scheduler or stream, sends no
request and changes no stored refusal, hold, count or owner action; it is not an ordinary
start, so a mode change that a corrected start would act on (lifting a refusal, clearing a
hold) is deferred until that corrected start. If you change the mode while the Hub waits
and then go back to the original mode before a corrected start, the earlier refusal is
still there. `status` and `doctor` show `collector_cadence_invalid` as attention while the
Hub reads the broken file; `/readyz` stays ready while the wait holds its lease, and still
reports a lease that is absent, expired or terminal, or a sign-in that is signed out.
The remedy is to correct the setting **and restart the service**; the retry command does
not end the wait. A `status` or `doctor` run later reads the file as it is now, so it can
show a corrected setting while a Serve that started before the correction still waits on
the one it loaded; the sign-in state is read afresh at every reading in either case.

A bounded `observe` run does not wait: it refuses at once with the same message, before it
starts a listener, and exits with an error. Collection turned off (`interval_seconds = 0`)
has no cadence to break and shows nothing of this.

Owner-visible changes in this release:

- `idle_suspend_after_seconds` is still read, so old files load, but it is ignored. The
  per-car `suspend_after_idle_min` governs (default 15 minutes), and a non-default
  value logs `config_key_ignored` once at start.
- `stream_health_timeout_seconds` now defaults to 60 and is moved into the range 60 to
  300 seconds. A value outside it still loads and logs `config_value_clamped` once at
  start.
- `max_backoff_seconds` must be below `offline_drive_timeout_seconds` (default 600).
  The previous release's default (900) and its guide's example set it higher, and a file
  that only lowers the timeout leaves this release's default (300) at or above it, so for
  this release a back-off at or above the timeout, written by you or the default, is
  moved to one second below it and logs `config_value_clamped` once at start, instead of
  making Serve wait without collecting. Remove or lower the key, or raise the timeout, to
  stop the notice. A timeout of one second leaves no valid value and is still the cadence
  error.
- The other limits this release now enforces, which the last release accepted, are
  errors, and a collector start that breaks one waits as described above:
  `driving_poll_milliseconds` below 1000, `request_timeout_seconds` above 120, a
  charging interval of 600 seconds or more, and a driving, charging or online interval
  at or above `offline_drive_timeout_seconds`.
- The collector defaults changed, so an owner who relied on them collects at a different
  density: driving reads without a healthy stream every 10 s (was 2.5 s), charging every
  30 s (was 5 s), the vehicle list every 300 s (was 60 s) when no state check is due,
  state checks of a car left to sleep every 30 s (was 21 min), a software update every
  120 s (was 15 s), the request timeout 15 s (was 20 s) and the longest back-off 300 s
  (was 900 s).
- Fleet polling follows `[collector.fleet_polling]` (driving 30 s, charging 120 s,
  updating 300 s, online 120 s, state checks 30 s, list 300 s) with a default monthly
  cap of 1,000 cents. With these defaults a month of ordinary use costs about $13.40
  gross, so collection stops around day 24 of the month, until the next month, a raised
  cap and a restart, or a retry.
- A Legacy token without a readable issuer now needs `stream_region`, and an
  `owner_api_base_url` that is not Tesla's is Provider mode, which collects nothing yet.
  In both cases the collector sends nothing, and with a stored login it shows
  `collector_auth_configuration_error`.
- New commands `collector retry`, `collector resume <vehicle UUID>` and
  `collector gaps acknowledge` (see [When collection stops or a car is held](#when-collection-stops-or-a-car-is-held)
  and the [CLI reference](cli.md)).
- Live cars now start with `suspend_min = 30` and the suspension length is final. Rows
  written by earlier versions that were waiting for a model-based value are given 30
  once. Values set with `control settings` and imported values are never changed.
  Imported cars keep the source database's column defaults for values the source left
  empty.
- `vehicle_data` requests ask for the groups the Hub uses (`charge_state`,
  `climate_state`, `drive_state`, `location_data`, `vehicle_config`, `vehicle_state`).
  Display preferences (`gui_settings`) are no longer requested.

### When collection stops or a car is held

When Tesla or a provider refuses a request that is not a one-off fault, the Hub stops
asking, records the reason and waits for you. Two states also check for themselves,
slowly: a refused Owner API and a suspended billing account. `status` and `doctor` report it as the
collection attention code (`collector_api_refused`, `collector_provider_refused`,
`collector_fleet_access_refused`, `collector_billing_suspended`, `collector_cap_reached`,
`collector_config_error` or `collector_account_locked`), and the Mac app shows it in plain
words; the Hub stays ready and `/readyz` does not change. History, imports and the read API
keep working.

| Account state | What caused it | What ends it |
|---|---|---|
| Owner API refused (Legacy) | A 403 that names the Fleet API, a 403 that repeats after one token refresh and one resend, a 410, or every collected car refused | The Hub asks for the car list 10 minutes after the refusal, again an hour later and then every 6 hours, and resumes on the first answer; `collector retry` asks once at once. A refusal by the sign-in service is not asked again (see below). You can also choose consented Fleet API polling, make a fresh sign-in or change the collection configuration, then restart |
| Provider refused | The provider answered 402, 410 or 403 as above | Resolve it with the provider, then `collector retry`, or change the provider settings |
| Billing suspended (Fleet) | Tesla answered 402 | The Hub asks for the car list every 6 hours and at the start of each month, and resumes on the first answer |
| Fleet access refused | 403 on the car list | Re-consent in Tesla's console, then `collector retry` |
| Configuration error | 412 (partner account not registered) or 421 (wrong region) | Correct the configuration, then `collector retry` |
| Account locked | 423 | Tesla must unlock the account, then `collector retry` |

Changing the mode, the provider URL, the stream URL or the stored credentials also
ends a refusal at the next start.

One known cause of a 403 that names the Fleet API is an access token issued over
HTTP/1.1 or an older TLS (see [Sign-in endpoint and region](#sign-in-endpoint-and-region)).
A login that an older Hub fetched keeps being refused until an updated Hub has renewed
it over HTTP/2 and TLS 1.3, which happens when the renewal next falls due. Collection
then resumes with the next car list, up to 6 hours later, or at once after `collector
retry`. A fresh sign-in replaces the login at once. Such a 403 never starts a renewal
by itself.

A refused Owner API can be a passing fault at Tesla, so the Hub asks again with one
car list: after 10 minutes, then after a further hour, then every 6 hours, with the
plan and its step kept across a restart. A check that fell due while the Hub was
stopped is made when it starts. If the first check goes out 4 hours or more after
the refusal, the next one is 6 hours later. While refused it reads no car and opens no stream; apart from
that list it only renews the sign-in when that falls due. When every collected car had
been refused, their pauses end with the first accepted list. A refusal that returns
within 6 hours of such a recovery waits 6 hours for its first check, also across a
restart. A check that could not be sent, because no token was available, is tried
again after 5 minutes; one that was sent counts, whatever Tesla answered. `collector retry`
asks for the list at once, unless one was asked within the last hour; before the
first check it takes that check's place. None of this
applies when the refusal or the stop came from the sign-in itself (the token
endpoint, or a spent or dead refresh token): sending those again can end your
sign-in, so only you can lift it. When Hub asks you to sign in again while the
access token still works, the checks go on with that token and no renewal is sent;
they end once the account is signed out. A refusal recorded by an earlier
version of the Hub carries no time to ask again and also stays until you act.

A Fleet token renewal whose outcome is unknown, because the Hub stopped or lost the answer
while Tesla may have rotated the refresh token, stops Fleet collection the same way until
you reconnect the Fleet credentials; the attention is
`collector_fleet_refresh_outcome_unknown`. It is shown before the cap, billing and Fleet
access stops, after a cadence fault and an Owner or provider refusal. No collection or
token request of any kind is sent while it stands, and the retry command does not send the
fenced refresh token again. Service start, the Mac app's Start and `preflight` accept this
state when the stored pair is otherwise sound: the Hub then runs with its lease, settings
and owner actions as a stopped Fleet collector, over any cap or billing stop it already
holds, which it keeps unchanged. `doctor` does not fail for it when the stored Fleet pair, its
key, its scopes and its claims are sound, but `validForCollection` and `canStart` stay
false until the credentials are reconnected.

A single car can be held without stopping the others:

- Paused: the car's own requests failed at least 12 times in a row over at least an
  hour, or Tesla answered 451 or `mobile_access_disabled`. Reads stop; the stream and
  its frames continue. While the car is listed online the Hub tries one read an hour
  and resumes on the first success. A 403 on one car's request pauses it without a
  probe, because only you can fix that (share the car, add the application's virtual
  key).
- Service: Tesla refused a read as "in service". Open drives and charges end at their
  last evidence. The Hub checks every 15 minutes and resumes when the car leaves
  service.
- Removed: the car was missing from two car lists, the second at least one inventory
  interval after the first (`inventory_poll_seconds` in Fleet polling, otherwise
  `interval_seconds`; 300 s by default). Lists in between that also leave it out do not
  count, and a list that names it starts again. When a read of the car answers "not
  found", the Hub asks for a list at once, and that list counts however soon it is. A
  list does not count against a car that had a successful read or a stream frame since the
  previous list, unless a read of that car answered "not found". Its history is kept and it
  comes back when a later list names it again.

Three commands act on a running Hub. Each records a request that the collector
applies within a few seconds. A recorded request never contacts Tesla by itself and never
bypasses the collector's own policy (the cap, a refusal that still stands, a fenced
refresh); for a refused Owner API it only brings the next car list forward, as above:

```sh
tesatlas-hub collector retry                 # clear refusals, waits and pauses; check the account once
tesatlas-hub collector resume <vehicle UUID> # clear one car's pause
tesatlas-hub collector gaps acknowledge      # mark alert gaps in collection as seen
```

Each prints one JSON line:

```text
{"status":"requested","action":"retry_collection","actionId":<integer>}
{"status":"requested","action":"resume_vehicle","vehicleId":"<UUID>","actionId":<integer>}
{"status":"acknowledged","gaps":<integer>}
```

An unknown car fails with `the vehicle UUID does not identify a configured car` and records
no action. `collector resume` removes a collector pause hold, which the collector placed
because a car's requests kept failing; it is not your own `control pause` and
`control resume`, which turn Owner API and streaming collection off and on for one car
and are not undone by a collector retry.

### Fleet polling only

Use the `setup-fleet` command for registration, consent and sign-in, as
[Fleet setup](fleet-setup.md) describes. The Mac app does not offer Fleet.
The Hub refuses `[collector.fleet_telemetry]`. Fleet configuration also
refuses `fleet_command_proxy_url` and `fleet_command_proxy_root_certificate_path`.
Remove these settings before starting the service. Leave inbound ports closed.

## Geocoding and terrain

Address lookup (geocoding) is off by default in every build, source builds and the
Mac app alike, and there is no default provider: with no `[geocoder]` table, or
`enabled = false`, no position leaves the machine for address lookup. Turning it on
needs both `enabled = true` and an `endpoint`; `enabled = true` without an endpoint
is refused when the configuration loads.

The Mac app's onboarding offers address lookup on its last step, off unless you
tick it. It names the provider, OpenStreetMap Nominatim at
`https://nominatim.openstreetmap.org/`, and says that positions are sent to it.
Your answer is written to `[geocoder]` (with that endpoint when you turn it on),
and Settings > Address lookup changes it later and restarts a running Hub. The
public service's usage policy applies:
<https://operations.osmfoundation.org/policies/nominatim/>.

```toml
[geocoder]
enabled = true
endpoint = "https://nominatim.openstreetmap.org/"   # or your own Nominatim-compatible service
language = "en"
timeout_seconds = 30
```

- While address lookup is off or paused, drives and charges keep their lookups
  pending and are looked up later. A drive or charge ends without an address only
  when the provider has no result for the point or its answer cannot be used.
- Only drives and charges that the Hub records itself are looked up, and only
  while its collector runs. A history-only Hub looks nothing up: it serves the
  addresses that its recorder holds.
- `doctor` shows under `collector.geocoder.lookups` how many lookups are
  `waiting`, how many are `retrying` after a failure, how many were
  `closedWithoutAddress`, and in `lastError` the kind of the most recent failure
  among those being retried: `timeout`, `transport`, `refused` (403 or 429),
  `httpStatus`, `responseTooLarge`, `responseRead`, `configuration`, `cache`,
  `backingOff` or `other`. `lookups` is `null` when the counts cannot be read.
  None of these shows a position, an address or a car, or changes the overall
  status.
- When a lookup fails for another reason than a refusal, the service logs
  `address_lookup_failing` with that kind, and `address_lookup_working` when the
  provider next answers. Repeats are silent, and there is at most one such pair an
  hour. Both rules hold only since the service started: the Hub keeps neither
  across a restart. After one, a lookup that still fails is logged again, and a
  recovery from a failure that was logged before the restart is not.
- Each lookup is `GET <endpoint path>/reverse` with exactly six query parameters:
  `format=jsonv2`, `lat`, `lon`, `zoom=18` (building level), `addressdetails=1`
  and `accept-language`. It carries three headers: `User-Agent`, which names the
  Hub and its version, `Accept: application/json` and `Accept-Language`.
- The endpoint must use https and must not contain a user name, password, query
  (such as an API key parameter) or fragment. Such an endpoint is refused when the
  configuration loads, so key-based or password-protected providers are not
  supported in this release.
- The endpoint must return Nominatim's `jsonv2` reverse output with `osm_type` and
  `osm_id`. A provider whose answers lack them gives no addresses, and an answer
  that is not a JSON object is retried.
- Lookups are cached by provider, endpoint and language, and never repeated for a
  cached point. A cached answer is reused only for the same endpoint, language and
  coordinates rounded to six decimal places, so changing `endpoint` or `language`
  asks the provider again.
- Limits: at most one request per second to any endpoint and at most 4 per minute
  (one every 15 seconds) to the public host, also across restarts. After a 403 or
  429 the Hub pauses lookups to that endpoint for 1 minute, doubling with each
  further refusal up to 24 hours (longer when the provider's `Retry-After` asks
  for it, still at most 24 hours). The pause survives a restart, cached points are
  still served during it, and `doctor` shows it under `collector.geocoder`
  without changing its overall status.
- To switch, set `endpoint` to another service, or set `enabled = false`, and
  restart the Hub. This is also the switch the usage policy expects if the operator
  of the public service asks.
- The provider's licence text (for the public service, OpenStreetMap data under
  the ODbL) is stored with each lookup and will be served with provenance when the
  API emits it.

Terrain is disabled by default for source builds and packaged macOS and Debian
installations. Enabling it opts into the provider egress and local cache below;
free-space and cache limits remain mandatory:

```toml
[terrain]
enabled = true
cache_dir = "/var/lib/tesatlas-hub/cache/terrain"
min_free_bytes = 134217728
max_cache_bytes = 536870912
connect_timeout_seconds = 15
read_timeout_seconds = 60
```

`read_timeout_seconds` is the longest wait for the next part of a download, not
a limit on the whole download: a slow but steady connection can finish a tile.
A tile that is not complete within five minutes is given up and tried again
later.

On a cache miss, terrain enrichment sends an HTTPS request first to
`https://elevation-tiles-prod.s3.amazonaws.com/` and, if that source is
unusable, to the ESA STEP SRTMGL1 fallback at
`https://step.esa.int/auxdata/dem/SRTMGL1/`. The request path contains the SRTM
tile name derived by flooring latitude and longitude, so either provider learns
the one-degree location tile containing the vehicle position. It does not send
the precise coordinate as a query parameter. The ESA endpoint serves SRTMGL1
elevation data; it is not the separate ESA WorldCover land-cover product.

The cache directory must be an absolute path. The Hub creates it, and any
missing parent directories below an existing one, with mode `0700`. It uses the
directory only if it is not a symbolic link and is owned by the user that runs
the Hub; an existing directory with a wider mode is tightened to `0700`, and on
macOS any extended access-control list on it (including entries inherited from
a parent) is removed. Every existing parent directory must be owned by that user or by root, and may be
writable by its group or by others only when that user owns it (or root owns it
with the sticky bit, as `/tmp` is). When the directory fails these checks,
terrain enrichment stays off for that run and the Hub logs `untrusted_root`;
collection and everything else continue. Move a root-owned or shared cache to a
directory the Hub's user owns, or delete it and let the Hub create it. The
directory's filesystem must also support advisory file locks (`flock`), which the
cache uses to tell a download in progress from a leftover; on one that does not
(some network mounts) terrain enrichment stays off and the Hub logs
`locking_unsupported`. Choose a local directory for `terrain.cache_dir`.

A cached tile is used only when its SHA-256 equals the digest the Hub recorded
in its catalogue when it downloaded that tile. A tile with no record or a
different digest is ignored, deleted and fetched again, so tiles cached by an
earlier version, or copied in by hand, are downloaded once more the next time
they are needed. A tile that the Hub cannot open for a passing reason, such as a
shortage of file descriptors, is kept and tried again later.

To prevent all terrain-provider egress and terrain downloads, set:

```toml
[terrain]
enabled = false
```

Cached tiles remain local until removed under the operator's retention policy.

## Backups

`[backup]` schedules encrypted backups; `backup-now` and the offline `backup`
command use the same scratch settings. `enabled` turns the schedule on,
`destination` names an existing folder outside `data_dir`, `interval_hours`
(1 to 8784, default 24) and `keep` (1 to 1000 generations, default 7) set the
rhythm (on a network share or a disk that ignores ownership no old backup is
removed, whatever `keep` says), and the recovery password's source
(`password_source`, `password_file`) is described in
[Backup and recovery](../operations/backup-and-recovery.md#where-scheduled-encrypted-backups-read-the-recovery-password).
An old backup goes only after the new one has been written and read back, so the
folder needs room for one backup more than `keep`.
Two optional keys control where a large catalogue is copied while a backup
runs:

```toml
[backup]
scratch_budget_bytes = 8000000000
scratch_directory = "/srv/tesatlas-hub-scratch"
```

- `scratch_budget_bytes`: the most scratch space a run may use. A run whose
  catalogue needs more is refused before anything is copied. Absent sets no
  budget; zero is refused.
- `scratch_directory`: where a catalogue above about 192 MiB is copied while the
  backup runs. Absent means `TMPDIR` when it is set, otherwise the Hub's own
  `backup-scratch` folder in `data_dir` on Linux and in the container (the Hub
  creates it, mode 0700) and the user's temporary folder on the Mac. A
  configured folder must be absolute, exist, belong to the service account with
  mode 0700, and lie outside `data_dir` and the destination. On Linux it must
  also be on the same filesystem as `data_dir`, because the working copy there
  is not encrypted. The packaged unit can write only `/var/lib/tesatlas-hub`,
  so leave the key unset there unless a systemd drop-in adds the folder to
  `ReadWritePaths=`. See
  [Scratch space for a large catalogue](../operations/backup-and-recovery.md#scratch-space-for-a-large-catalogue).

## Validate changes

Stop the service before changing credentials or paths, then run:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml doctor
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml preflight
```

These are Debian package commands. On macOS, use the app or the absolute binary
path in [CLI reference](cli.md). Restart only after both commands pass.
