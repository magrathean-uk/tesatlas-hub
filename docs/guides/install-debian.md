# Install on Debian

Tesatlas Hub targets Debian 13 on amd64 and ARM64. The amd64 package also built,
installed and ran unchanged on Ubuntu 24.04; every step below is the same there,
and the PostgreSQL note under
[Choose how the Hub reaches the database](#choose-how-the-hub-reaches-the-database)
matters most on both. First
[build a local package](build-from-source.md); no prebuilt releases are provided.
The current `2026.36.2` package ships only `tesatlas-hub`: it has no command
proxy, Fleet Telemetry receiver or other companion service. [Verify the package](../releases/verification.md)
before installing. For an existing deployment, follow
[Upgrade and rollback](../releases/upgrade.md). The historical `2026.36.1`
limits remain in its [release note](../releases/release-notes-2026.36.1.md).

This guide takes a recorder-backed (history-only) Hub from an empty Debian 13
machine to a service that serves one car's history: install, configure, check
the recorder, import, start, check health, and optionally serve a phone on your
private network. A history-only Hub reads your recorder's PostgreSQL database
read-only and signs in to no vehicle account; your recorder keeps collecting.
Collection with account tokens is a separate route, described
[below](#collection-mode-account-tokens).

Run the commands as `root` (for example after `su -`): a minimal Debian has no
`sudo`. The service-user commands use `runuser`, which is part of Debian.

For the verified local development route, see
[Mac to Debian ARM64 builds](build-from-source.md#mac-to-debian-arm64-development-build).
That route produces an unbound executable for an isolated service test; it does
not install the package or its service account and paths described below.

## Select the package

```sh
dpkg --print-architecture
```

## Install

Install with `apt`, not `dpkg -i`: `apt` resolves the package's dependencies.
Run it in the folder that holds the `.deb`:

<!-- journey: install -->
```sh
apt install ./tesatlas-hub_*_"$(dpkg --print-architecture)".deb
```

The package creates:

- service account `tesatlas`;
- configuration `/etc/tesatlas-hub/config.toml` (loopback only, nothing collected);
- data directory `/var/lib/tesatlas-hub`;
- hardened `tesatlas-hub.service`, installed disabled and stopped;
- an example history-only configuration,
  `/usr/share/doc/tesatlas-hub/config.history-only.example.toml`.

An installation that still has the retired command-proxy or Fleet Telemetry
service (a source build that added them) is not upgraded: the package stops
before it changes anything and prints the commands that stop, disable and remove
them and keep a copy of their configuration. See
[Upgrade and rollback](../releases/upgrade.md#installations-with-the-retired-command-proxy-or-fleet-telemetry-services).
Hub data under `/var/lib/tesatlas-hub` is never touched.

## Prepare the recorder's reader role

Do this once, on the recorder's database server, as its database owner. The Hub
needs a role that can only `SELECT` from the twelve history tables it imports.
The example database is called `recorder`; use the name of yours in the
`CONNECT` line. The same script is [`fixtures/history-recorder/reader-role.sql`](../../fixtures/history-recorder/reader-role.sql).

<!-- journey: reader-role -->
```sql
CREATE ROLE tesatlas_reader LOGIN;
GRANT CONNECT ON DATABASE recorder TO tesatlas_reader;
GRANT USAGE ON SCHEMA public TO tesatlas_reader;
GRANT SELECT ON
    public.schema_migrations, public.settings, public.car_settings, public.cars,
    public.addresses, public.geofences, public.states, public.drives, public.positions,
    public.charging_processes, public.charges, public.updates
TO tesatlas_reader;
```

Then set its password at a hidden prompt (`\password tesatlas_reader` in `psql`).
The role must have no other privileges, including none inherited through
`PUBLIC`, and no access to the recorder's credential tables. The Hub refuses a
role that can write. To find the numeric car IDs, run
`SELECT id, name FROM public.cars ORDER BY id;`. The database must be reachable
from this machine on your private network (Getting started shows the Docker
Compose port mapping under [Prepare the PostgreSQL
reader](getting-started.md#prepare-the-postgresql-reader)); never forward it
from the internet.

## Choose the settings

Set these once in the root shell you use for the rest of this guide. Replace the
example values: the recorder's private address and port, its database, the car
to import, and an address of this machine on your network (only the phone step
needs the last one). `hub` runs the Hub as the service user:

<!-- journey: vars -->
```sh
SOURCE_HOST=192.168.1.10
SOURCE_PORT=5432
SOURCE_DB=recorder
CAR_ID=101
LAN_IP=192.168.1.20
SOURCE_URL="postgresql://tesatlas_reader@$SOURCE_HOST:$SOURCE_PORT/$SOURCE_DB"
hub() { runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml "$@"; }
```

The URL carries no password. Hub never sends the password anywhere but the
database, and never retries a failed certificate or TLS handshake without TLS.

## Configure history-only mode

Copy the packaged example over the configuration. It sets
`[import_source] mode = "history-only"`, switches the collector's account
sign-in off (`[collector.legacy_auth] enabled = false`) and binds loopback only.
A history-only Hub refuses to start with any account sign-in enabled:

<!-- journey: history-config -->
```sh
cp /usr/share/doc/tesatlas-hub/config.history-only.example.toml /etc/tesatlas-hub/config.toml
chown root:tesatlas /etc/tesatlas-hub/config.toml
chmod 0640 /etc/tesatlas-hub/config.toml
```

The packaged default stays safe: it binds loopback and collects nothing. The
source URL and selected car are not configuration keys here; you give them to
`migrate` below and the Hub saves them with its data.

## Store the reader password

The password file must belong to the service user and be readable by nobody
else (mode 0600); the Hub refuses a file that is root-owned, shared or
world-readable. Type the password at the hidden prompt:

<!-- journey: password-file -->
```sh
umask 077
[ -n "${SOURCE_PASSWORD:-}" ] || read -r -s -p 'PostgreSQL reader password: ' SOURCE_PASSWORD; echo
printf '%s\n' "$SOURCE_PASSWORD" > /etc/tesatlas-hub/source-password
chown tesatlas:tesatlas /etc/tesatlas-hub/source-password
unset SOURCE_PASSWORD
```

## Choose how the Hub reaches the database

- **Private network, TLS off.** The Hub asks the database server whether it
  offers TLS. If it does, the Hub uses TLS and verifies the certificate; it never
  falls back to a clear connection after a failed certificate check. Only a
  server that answers "no TLS" is read in clear, and only when every address the
  name resolves to is loopback or private (10/8, 172.16/12, 192.168/16, link-local,
  and the IPv6 loopback, unique-local and link-local ranges). Public addresses
  need verified TLS. Loopback is not an exception: a recorder on the same
  machine is probed like any other.

  Someone on the network could fake the answer "no TLS" and obtain the reader
  password, so use this option only on a network you trust, and choose verified
  TLS whenever the server has a certificate this machine trusts. Once the Hub has
  used verified TLS with a recorder, it keeps requiring it: a refusal then shows as
  `source_tls_declined` in `historyFreshness.reason`. If you turned TLS off on
  purpose, import again with the URL without `sslmode`.

  **PostgreSQL from the Debian or Ubuntu packages starts with `ssl = on` and a
  self-signed "snakeoil" certificate**, so a recorder you installed from them
  does offer TLS, and this option fails at `source-check` with
  `source_unavailable` and guidance saying the source's TLS certificate was
  rejected; `migrate` and the refresh log say the same (the PostgreSQL log says
  `could not accept SSL connection: unexpected eof`). For a recorder on a private network that you do
  not want to give a certificate, turn TLS off on the server, then reload it
  (in a `postgresql.conf` or a file below its `conf.d/`; `SHOW ssl;` then
  answers `off`):

  ```conf
  ssl = off
  ```

  A recorder that keeps `ssl = on` needs the next option instead. With TLS off
  and nothing else to do, use `SOURCE_URL` as set above.
- **Verified TLS.** Add `?sslmode=verify-full` to the URL. The Hub checks the
  server's certificate and its name against the system trust store, so a
  private certificate authority (CA) must be installed there first. Copy the CA
  certificate (a `.crt` file; here `recorder-ca.crt`) to this machine and run:

<!-- journey: trust-ca -->
```sh
install -m 0644 recorder-ca.crt /usr/local/share/ca-certificates/recorder-ca.crt
update-ca-certificates
SOURCE_URL="$SOURCE_URL?sslmode=verify-full"
```

  Without the CA, `source-check` fails with a certificate error and the Hub does
  not fall back to a clear connection. The server certificate must name the
  address or host in the URL (an IP address needs an IP subject alternative name).

## Check the source

`source-check` reads the recorder's schema and the selected car without
writing anything:

<!-- journey: source-check -->
```sh
hub source-check --source "$SOURCE_URL" --car-id "$CAR_ID" \
  --postgres-password-file /etc/tesatlas-hub/source-password --accept-schema-evidence
```

The JSON report describes the car you chose with `CAR_ID`. Check its name,
model and history counts. It also shows whether a VIN is present, how many
sessions are open for that car and totals across all cars. Keep the report
private. It includes car and connection details.

If you see `confirmation_required`, check the recorder's running release
against the [supported schemas](../releases/source-schema-compatibility.md)
before retrying with `--accept-schema-evidence`. That option acknowledges
that the schema alone cannot prove which release is running.

## Import the first history

The service must be stopped (it is, until you enable it). `migrate` copies the
selected car's history, and only that car's, into the Hub:

<!-- journey: import -->
```sh
hub migrate --source "$SOURCE_URL" --car-id "$CAR_ID" \
  --postgres-password-file /etc/tesatlas-hub/source-password \
  --online-snapshot --history-only --accept-schema-evidence
```

The import needs free space on the data volume that follows the size of the history.
Before it creates anything, `migrate` counts the car's positions and charge samples in
the recorder and works out what it needs:

- **A first import into a history-only Hub** (no imported history of this car yet):
  1,350 bytes for each row, plus the 512 MiB floor that the import always leaves free
  (`import_source.minimum_free_bytes`), and never less than 1 GiB.
- **A repeat import into a history-only Hub:** it refuses only below 1,000 bytes for
  each row plus the same floor. Below the full figure it logs a warning that names both
  figures, and starts. It builds the new history before it replaces the published one, so a repeat
  that then runs short costs time and keeps the published history. An unchanged repeat
  needs far less than a changed one, and `migrate` cannot tell which it has beforehand.
- **Any import into a Hub that also collects, and the rebuild the service runs itself:**
  the full figure, about 2.75 KiB for each row plus 1 GiB. Such an import records its
  history before it builds the new packs, so it does not start on less, also the first
  time.

| Source rows | First import (history-only) | Least for a repeat (history-only) | Full figure |
|---|---|---|---|
| 1.3 million | About 2.3 GB (2.1 GiB) | About 1.8 GB (1.7 GiB) | About 4.7 GB (4.3 GiB) |
| 12.6 million | About 18 GB (16 GiB) | About 13 GB (12 GiB) | About 36 GB (33 GiB) |

Above about 17 million rows the full figure grows more slowly than the table suggests.

Check `df -h /var/lib/tesatlas-hub` first, and add room for PostgreSQL and backups if
they share the volume. A measured first import of 12.4 million positions peaked at
15.3 GB, the same import again at 14.5 GB, and a repeat with two changed rows at
19.1 GB, all counted with the data folder, temporary files and files held open;
earlier releases needed about 21 GB for the first. The data folder was 2.7 GB after the
first import and 3.3 GB after the changed repeat.

If the initial room check refuses, `migrate` reports `insufficient_free_space` and names
the bytes needed, the bytes free and the folder. It creates no store or key and changes no
history. On a new host the data folder and its lock file can already be there. A later
projection pack space check can also report `insufficient_free_space` and the byte counts.
The code may appear within the error message. By then the store or other import state may
exist. What an interrupted import left in its staging and spool folders counts as free,
because the next import removes it first.
If `migrate` cannot count the car's rows and has only PostgreSQL's estimate for all
cars, it logs a warning and starts. The import checks space again during its work.
A refusal before the history commit leaves earlier published history in place.
A later check can stop publication to the phone after the Hub has saved the history.
In either case leave the staging and recovery files where they are.

A later refresh of the history can also run with less temporary space for changed rows.
If the changes do not fit, the refresh stops and the earlier history stays visible. Make
room, then check that the newest drives and charges appear on the reader.

The time depends on the number of position rows and, above all, on the disk.
As a guide, a history of about 12 million positions from a PostgreSQL on the
same machine took about 25 minutes on 32 vCPUs with fast local storage, using
four copy lanes (the peak and the final size are above). A
small machine whose disk is slow at random reads can need more than an hour for
the same history, and the command prints nothing for most of that time. Run it
where a dropped terminal cannot stop it, such as `tmux`, or as a transient unit
that logs to the journal:

```sh
systemd-run --collect --unit=tesatlas-first-import --uid=tesatlas --property=Nice=10 \
  /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml migrate \
  --source "$SOURCE_URL" --car-id "$CAR_ID" \
  --postgres-password-file /etc/tesatlas-hub/source-password \
  --online-snapshot --history-only --accept-schema-evidence
journalctl -u tesatlas-first-import -f
```

The `--collect` option frees the unit name when the import finishes, even if
it fails. If an earlier attempt ran without `--collect` and the name is still
in use, check `systemctl status tesatlas-first-import.service`. Wait for a
running import to finish. Only if the unit has failed, read its journal and
run `systemctl reset-failed tesatlas-first-import.service` before retrying.

On success the output ends with `"status":"imported"`. On failure, read the
error before retrying. If it says the legacy import committed, the Hub has
saved that history. A failure to publish the schema 2.2 update can still keep
it off the phone. For a space refusal, free room on the data volume and run
the same command again with the same data folder and car.

If the car was charging or driving when the import read the recorder, that
session is still open in the snapshot. The import carries on and does not list
the open session as completed history. A drive that was open is counted in
`skippedOpenDrives`, which also counts old drives the recorder never closed, so
a non-zero number is normal. The history the Hub publishes to the App leaves
that open session out, and when the recorder records its end, the Hub's next
refresh sends it to the App as a new session in place (see
[How it stays current](#how-it-stays-current)), without reading the whole
history again. This applies to the newest drive or charge only, and only while
it started at most seven days before the newest drive, charge, state or update
the recorder holds. Any other open session, such as a drive the recorder never
closed, is published as it stands; if the recorder later closes it, the Hub
reads the whole history again in the background while it keeps serving the
previous one, and `hub status` shows `historyFreshness.importing` as `true`
until that finishes.

## Start and check

<!-- journey: start -->
```sh
systemctl enable --now tesatlas-hub.service
systemctl status tesatlas-hub.service --no-pager
```

Health, readiness and status (the packaged listener is plain HTTP on loopback;
install `curl` with `apt install curl` if it is missing):

<!-- journey: health -->
```sh
curl -fsS http://127.0.0.1:8080/healthz
curl -fsS http://127.0.0.1:8080/readyz
hub status
```

`/healthz` answers while the process is up. `/readyz` answers `ready` once the
Hub can serve, which includes a Hub that has imported nothing yet, so check
`hub status` too: its `vehicles` lists the imported car and `historyFreshness`
reports the last refresh (`outcome` `current` means the Hub matches the source).
Do not send pairing or bearer credentials over this plain loopback listener.

### Read the history on the loopback listener

A Hub that listens on loopback only cannot pair a phone (`control pair` refuses
with `device pairing requires configured TLS`), but you can read it from the
machine itself. The plain listener protects every route except health, readiness
and discovery with a private local bearer: a random token the Hub creates in
`/var/lib/tesatlas-hub/secrets/local-api-token` (mode 0600, owned by `tesatlas`)
the first time it starts on loopback. The request's `Host` header must be exactly
the `bind` address and port, which `curl` sends when you use that address. Send
the token from a pipe rather than a command-line argument, as `root`:

```sh
{ printf 'Authorization: Bearer '; cat /var/lib/tesatlas-hub/secrets/local-api-token; } |
  curl -fsS -H @- http://127.0.0.1:8080/v1/vehicles
```

That lists the imported car. Add its `vehicle_id` to read
`/v1/vehicles/<id>/drives` and `/charges` (see the [API guide](api.md)); the
loopback bearer reads every vehicle and is not a paired device, so never copy it
to another machine or into a script that leaves this one. The token exists only
for the plain listener: once the Hub binds a private address with TLS (next
section) the file is no longer used and phones pair instead.

### How it stays current

The Hub refreshes from the source when the service starts. While it runs it asks
the recorder one cheap question every 15 seconds, so a drive or charge that has
ended appears within about that time, and it compares its whole copy with the
recorder every 6 hours (both are set under `[history]` in the
[configuration guide](configuration.md#history-refresh-of-a-history-only-hub)).
If the source is unreachable it keeps serving the previous history, reports the
outcome in `historyFreshness` and tries again after one minute and then at every
probe, so it catches up by itself when the source returns. A refresh that
ends `needs_attention` is retried every 30 minutes, and `stale` in
`historyFreshness` turns `true` when nothing has succeeded for 30 minutes. To
refresh at once, restart the service: `systemctl restart tesatlas-hub.service`.

A large history needs no manual import. When a change is too large for a
refresh, the Hub reads the whole history again
[in the background](configuration.md#background-full-rebuild) and keeps serving
the previous one until that succeeds. Import by hand only if you set
`full_rebuild = false` or that rebuild keeps failing: stop the service, run the
`migrate` command above again, then start it.

Recreating the recorder's database from a dump of itself (restore, rename or
swap) is not a change: the Hub compares row values, so a restore that gives the
recorder's enumerated types new internal IDs but the same rows leaves the
history as it was, and the next refresh reports it current. Rows that differ are
refreshed as ordinary changes. A change to the recorder's geofences, or to more
rows than a refresh can take in place, makes the Hub read the whole history
again in the background; the previous history stays served and `/readyz` stays
`ready` meanwhile. Older Hub builds treated every restore as a geofence change.

Service controls are also available through:

```sh
/usr/bin/tesatlas-hub service status
/usr/bin/tesatlas-hub service start
/usr/bin/tesatlas-hub service stop
/usr/bin/tesatlas-hub service restart
```

On Linux, these controls report systemd's `ActiveState`; `running` means the unit
is active, not that its listener is ready. Check `/readyz` separately using the
intended certificate trust and hostname. A readiness check should confirm its
`ready` response and match `x-teslatlas-native-config-sha256` to the loaded config
bytes and `x-teslatlas-native-process-id` to the selected unit's `MainPID`.

## Pair a phone over your network

Optional. A history-only Hub serves loopback until you choose one private
address for it (see
[Private LAN listener](configuration.md#private-lan-listener-for-a-history-only-hub)).
`LAN_IP` is the address this machine has on your network, such as `192.168.1.20`.
Make the identity as the service user. The configuration folder belongs to
root, so use `--identity-only`. The packaged service has no extra capabilities,
so choose a port at or above the host's `net.ipv4.ip_unprivileged_port_start`
(1024 by default); `lan-tls` warns when the port is below it:

<!-- journey: lan-identity -->
```sh
LAN_IDENTITY=$(hub lan-tls --listen-ip "$LAN_IP" --identity-only)
echo "$LAN_IDENTITY"
```

It prints `bind`, `publicUrl`, `certificatePath`, `privateKeyPath` and
`tlsPin`. Put the values in the configuration (or edit
`/etc/tesatlas-hub/config.toml` by hand with the printed values):

<!-- journey: lan-config -->
```sh
LAN_CERT=$(printf '%s' "$LAN_IDENTITY" | sed -n 's/.*"certificatePath": *"\([^"]*\)".*/\1/p')
LAN_KEY=$(printf '%s' "$LAN_IDENTITY" | sed -n 's/.*"privateKeyPath": *"\([^"]*\)".*/\1/p')
sed -i "s|^bind = .*|bind = \"$LAN_IP:8443\"|" /etc/tesatlas-hub/config.toml
cat >> /etc/tesatlas-hub/config.toml <<EOF

[tls]
certificate_path = "$LAN_CERT"
private_key_path = "$LAN_KEY"
public_url = "https://$LAN_IP:8443/"
EOF
```

The `tlsPin` is the SHA-256 of the certificate's DER encoding, 64 lowercase hex
digits. To verify it, hash the certificate file the same way and compare it with
the printed pin (on a Mac, `shasum -a 256` replaces `sha256sum`):

```sh
openssl x509 -in "$LAN_CERT" -outform der | sha256sum
```

Restart the Hub and check that it listens on that address alone. Once it is
serving, hashing what the listener presents must give the same digest
(`openssl s_client -connect "$LAN_IP:8443" </dev/null | openssl x509 -outform der
| sha256sum`); a different one means you are not talking to this Hub.

<!-- journey: lan-restart -->
```sh
systemctl restart tesatlas-hub.service
ss -ltn 'sport = :8443'
```

A history-only Hub has exactly one `bind`. Moving it to this address **removes
the loopback listener**: `http://127.0.0.1:8080`, the health examples above and
[the local read](#read-the-history-on-the-loopback-listener) stop answering.
Check health over TLS with the certificate as the trust anchor (its name is the
address), and use `hub status`, which needs no port:

```sh
curl -fsS --cacert "$LAN_CERT" "https://$LAN_IP:8443/healthz"
curl -fsS --cacert "$LAN_CERT" "https://$LAN_IP:8443/readyz"
hub status
```

`/healthz` and `/readyz` need no bearer; every other route needs a paired phone.

### Start after the interface that carries the address

`After=network-online.target` does not wait for a VPN or tunnel interface such as
WireGuard (`wg-quick@wg0.service`). If the bind address is not on the machine
yet when the Hub starts, binding fails, the unit retries every five seconds and
after five starts in five minutes stays `failed`. Order the Hub after the unit
that creates the address, and restart it with that unit:

```sh
systemctl edit tesatlas-hub.service
```

```ini
[Unit]
After=wg-quick@wg0.service
Wants=wg-quick@wg0.service
PartOf=wg-quick@wg0.service
```

`Wants` starts the interface with the Hub, `After` orders them and `PartOf`
restarts the Hub when the interface is restarted or stopped. For an address that
comes from `systemd-networkd` or another source, order after the unit that
configures it, or after
`sys-subsystem-net-devices-<interface>.device`.

Create a single-use pairing link while the Hub runs and open it in the
Tesatlas app on the phone:

<!-- journey: lan-pair -->
```sh
hub control pair --label "My iPhone"
```

The link expires after 15 minutes. It carries the address and the certificate
pin; the phone connects only to a Hub showing that certificate. Options:

- `--expires-in-seconds N`: the lifetime, default 900. Any whole number of
  seconds from 1 to 86400 (24 hours) is accepted; a larger value is refused
  and creates nothing. Keep it short.
- `--label TEXT`: the name you see in the list below, 1 to 128 bytes without
  control characters (default `Tesatlas iPhone`).
- Output: on a terminal the command prints a QR, then the link, the vehicles it
  grants and its lifetime. Piped or redirected, it prints the same text without
  the QR. `--no-qr` prints the link without the QR even on a terminal (use it
  when the terminal is under 70 columns wide); `--qr` prints the QR even when
  piped. `--json`, a hidden flag meant for scripts, prints one line of JSON (`pairingId`, `secret`, `expiresAtMs`,
  `endpoint`, `tlsPin`, `pairingUri`). `--json` cannot be combined
  with `--qr` or `--no-qr`, and `--qr` cannot be combined with `--no-qr`; the
  command then stops with a usage error and creates nothing.
- The link, the QR and the JSON are secrets that grant one pairing until used
  or expired: do not log them or leave them on a shared screen.

A device that has paired can be revoked at once, and an invitation that nobody
has claimed yet can be cancelled. List and revoke with:

```sh
hub control paired-devices
hub control revoke-device <device id>
hub control revoke-pairing <invitation id>
```

`paired-devices` prints one JSON array: first the claimed devices, then every
invitation that can still be claimed, marked `"status":"pending"` with its
`pairing_id`, `label`, `created_at_ms`, `expires_at_ms` and the vehicles it
grants. It never prints an invitation's secret or the link. `revoke-pairing`
takes that `pairing_id`; the invitation can no longer be claimed, and an id that
is not pending (already claimed, expired or revoked) is refused.

Allow TCP 8443 from your network only in any host firewall; never forward it
from the internet.

### Renew the certificate

Renew before the certificate ends (397 days after it was made), or when the
address changes. It works too after the Hub has switched to recording. `hub
status` shows when the certificate ends (`tlsCertificateExpiresAtMs`) and, from
30 days before, carries `tlsCertificateWarning`. `hub doctor` gives the same
warning, but while the service runs it usually cannot read the database, so use
`status`. Every paired phone has to pair again.

As `root`, with `hub` defined as above and one `[tls]` table already in the
configuration. Set `LAN_IP` and `LAN_PORT` to the address and port the Hub is to
serve; `LAN_PORT` is 8443 unless you chose another. Do not do this in the middle
of a [switch to recording](../operations/switch-to-recording.md): the restart
below would start the Hub.

The first block keeps a copy of the configuration, makes a new identity, and
replaces `bind` and the three `[tls]` values in place; do not append a second
`[tls]` table, which stops the Hub from starting. The copy never overwrites an
older one. Move a copy from an earlier renewal aside before you start, but keep
this one when you repeat the block after a mistake. The URL is the one that
`lan-tls` prints, which leaves out port 443.

<!-- journey: lan-renew -->
```sh
[ -e /etc/tesatlas-hub/config.toml.before-renewal ] ||
  cp -p /etc/tesatlas-hub/config.toml /etc/tesatlas-hub/config.toml.before-renewal
LAN_IDENTITY=$(hub lan-tls --listen-ip "$LAN_IP" --port "$LAN_PORT" --renew --identity-only)
LAN_CERT=$(printf '%s' "$LAN_IDENTITY" | sed -n 's/.*"certificatePath": *"\([^"]*\)".*/\1/p')
LAN_KEY=$(printf '%s' "$LAN_IDENTITY" | sed -n 's/.*"privateKeyPath": *"\([^"]*\)".*/\1/p')
LAN_URL=$(printf '%s' "$LAN_IDENTITY" | sed -n 's/.*"publicUrl": *"\([^"]*\)".*/\1/p')
[ -n "$LAN_CERT" ] && [ -n "$LAN_KEY" ] && [ -n "$LAN_URL" ] && sed -i \
  -e "s|^bind *=.*|bind = \"$LAN_IP:$LAN_PORT\"|" \
  -e "s|^certificate_path *=.*|certificate_path = \"$LAN_CERT\"|" \
  -e "s|^private_key_path *=.*|private_key_path = \"$LAN_KEY\"|" \
  -e "s|^public_url *=.*|public_url = \"$LAN_URL\"|" \
  /etc/tesatlas-hub/config.toml
```

Then check and restart. Without `--renew`, `lan-tls` writes nothing: it loads
the configuration, checks that the certificate and key match and that the
certificate names the address, and answers `existing` with the files in use.
The service is restarted only if those are the new ones and this machine has
`LAN_IP`. The block first clears systemd's start limit, so that you can try again
after a failed start, then waits up to a minute for the Hub's own process to
listen:

<!-- journey: lan-renew-restart -->
```sh
LAN_CHECK=$(hub lan-tls --listen-ip "$LAN_IP" --port "$LAN_PORT" --identity-only)
# Whether the Hub's process, not another program, listens there.
lan_listening() {
  ss -ltnp | grep -F " $LAN_IP:$LAN_PORT " |
    grep -qF "pid=$(systemctl show -p MainPID --value tesatlas-hub.service),"
}
case "$LAN_CHECK" in
  *'"status":"existing"'*"\"$LAN_CERT\""*)
    if ip -4 -o addr show | grep -qF -e " inet $LAN_IP/" -e " inet $LAN_IP peer "; then
      systemctl reset-failed tesatlas-hub.service
      systemctl restart tesatlas-hub.service
      for _ in $(seq 60); do
        lan_listening && break
        sleep 1
      done
      if systemctl is-active --quiet tesatlas-hub.service && lan_listening; then
        echo "Restarted: the Hub listens on $LAN_IP:$LAN_PORT."
      else
        echo "The Hub does not listen on $LAN_IP:$LAN_PORT: put the copy back." >&2
      fi
    else
      echo "Not restarted: this machine has no address $LAN_IP." >&2
    fi ;;
  *) echo "Not restarted: correct the configuration, or put the copy back." >&2 ;;
esac
```

If it did not restart, or the Hub does not listen, correct `LAN_IP` or
`LAN_PORT` and run both blocks again, or put the copy back:

<!-- journey: lan-renew-undo -->
```sh
cp -p /etc/tesatlas-hub/config.toml.before-renewal /etc/tesatlas-hub/config.toml
systemctl reset-failed tesatlas-hub.service
systemctl restart tesatlas-hub.service
```

The old identity files are still there for it. If the address has changed, the
old configuration cannot start either: run both blocks again with the new one.

Only once the Hub listens again, pair each phone again, and revoke the
phones you no longer use:

```sh
hub control pair --label "My iPhone"
```

If the Hub switched from mirroring to recording, the saved
`config.history-only.toml` still names the old files.
[Go back](../operations/switch-to-recording.md#go-back) takes the new values
over before it uses that copy; do not put it in place by hand without them.
The old identity files stay in `/var/lib/tesatlas-hub/tls/`; delete them once
the Hub serves the new certificate, and with them
`/etc/tesatlas-hub/config.toml.before-renewal`, which names them. An old copy
left there would be the one that a later renewal puts back.

## Back up, and restore on a new host

`hub backup` writes one encrypted file with the history and the saved source
(the exact commands are in
[Upgrade and rollback](../releases/upgrade.md#upgrade)). It holds no password,
configuration, TLS identity or pairing. To bring a Hub back on a clean Debian 13
host, install the package as above, restore the backup and give the new host the
few things it does not hold (configuration, reader password, recorder CA, TLS
identity, paired phones): follow
[Restore onto a clean host](../operations/backup-and-recovery.md#restore-onto-a-clean-host-debian).

## Collection mode (account tokens)

**Stop here for a history-only install.** Leave the existing recorder running.
Hub reads its database without taking over its login. A history-only Hub
refuses the sign-in and collection commands (`setup`, `setup-fleet`, `window open`).
Pair a phone with `control pair` while it runs.

For a separate collection-capable install, choose the
[collection path](collection-paths.md) and agree which service owns refresh
before signing in. Prevent the previous recorder from restarting. A local
lock cannot stop a second recorder on another host. The default mode requires
an open [collection window](../operations/collection-windows.md#open).
[Always-on Linux](../operations/collection-windows.md#always-on-collection-linux)
can start collecting at service start with a stored login.

The packaged configuration does not record. Continuous recording needs
`mode = "always_on"` and a positive `interval_seconds`, such as 300, under
`[collector]`. A Hub that mirrors a recorder today switches over, and back,
with [Switch from mirroring to recording](../operations/switch-to-recording.md). Once it records, watch it with
[`recording-check`](../operations/runbook.md#check-that-recording-has-not-stopped).
The package includes a timer for it, which you enable yourself once you have a
monitor on another machine:
[Run it every five minutes](../operations/runbook.md#run-it-every-five-minutes).

Inspect the installed interface without signing in:

```sh
hub setup --help
hub setup complete --help
hub setup-fleet --help
hub window status --help
```

- For a Legacy sign-in on this server, first stop any other recorder that uses
  this login, because only one may hold it. Then set the `[collector]` table of
  `/etc/tesatlas-hub/config.toml` as `root`, since the packaged configuration
  leaves collection off: `mode = "always_on"` and `interval_seconds = 300` to
  record continuously. Run `systemctl enable tesatlas-hub.service`, because the
  package leaves the service off at boot, and then
  `systemctl restart tesatlas-hub.service`. Run `hub setup begin`, sign in with any browser at the address it prints, check
  that it is the right Tesla account, then run `hub setup complete` and paste
  the address the browser landed on at its prompt. The exact steps are under
  [Sign in again on a server without a screen](../operations/collection-windows.md#sign-in-again-on-a-server-without-a-screen);
  they serve a first sign-in too.
- With ready-made sign-in material, `hub setup` forwards one bounded JSON object
  with `code`, `codeVerifier` and `redirectUri` from standard input to the
  running service. It accepts no token files. With multiple cars, select
  one with `--vehicle-id ID` or explicitly select `--all-vehicles`.
  See the [sign-in procedure](../operations/collection-windows.md#open)
  for the authorisation flow and how to check the result before retrying.
- For [Fleet polling](fleet-setup.md), use your own registered application.
  `hub setup-fleet begin` starts the sign-in flow. `hub setup-fleet`
  completes the exchange with the `code` and the `state` from the address Tesla
  redirects your browser to. Activation is a separate step after consent. The
  packaged service may read its configuration but not change it, so
  `hub setup-fleet activate` answers `collection_interval_unavailable` while
  `interval_seconds` is 0. Set `interval_seconds = 300` in the `[collector]`
  table of `/etc/tesatlas-hub/config.toml` as `root`, then run
  `systemctl restart tesatlas-hub.service`; activation needs no second run.
  Neither a command proxy nor a telemetry receiver is required or supported.

Keep sign-in material out of shell arguments, logs and command history.
Check `hub window status` and `hub status`. Verify that observations advance
while the car is active and that the next closed session reaches the reader.
A ready service alone cannot tell you that.

### Address lookup

Address lookup is off in the packaged configuration. It gives the drives and
charges that this Hub records their addresses; a history-only Hub looks nothing
up and serves the addresses that its recorder holds. **Switched on, it sends the
exact position of each start and end to the service that you name**, with this
machine's IP address.

To switch it on, replace the `[geocoder]` table in `/etc/tesatlas-hub/config.toml`
with this one, uncommented, and run `systemctl restart tesatlas-hub.service`. The
package installs the same commented lines in
`/usr/share/doc/tesatlas-hub/config.address-lookup.example.toml`:

```toml
# [geocoder]
# enabled = true
# endpoint = "https://nominatim.openstreetmap.org/"
# language = "en"
# timeout_seconds = 30
```

It needs both `enabled = true` and an https `endpoint`: with `enabled = true`
alone the configuration does not load. The address shown is the public
OpenStreetMap service; you can name your own Nominatim-compatible service
instead. The public server's
[usage policy](https://operations.osmfoundation.org/policies/nominatim/) allows at
most one request a second, and the Hub sends it at most one every 15 seconds.
Drives and charges recorded while lookup was off are filled in afterwards.
`hub doctor` shows how many lookups wait, are being retried or were closed without
an address. See
[Geocoding and terrain](configuration.md#geocoding-and-terrain).

### Sign out, or rotate the credential key

Both commands need the service stopped and must run as the service user, because
only that account may use the data folder. Stop the service as `root` first:

```sh
systemctl stop tesatlas-hub.service
hub control sign-out
systemctl start tesatlas-hub.service
```

`sign-out` removes the stored Tesla login. Use `hub control rotate-credential-key`
in its place to keep the login and protect it with a new key. Any other account,
`root` included, is refused before anything is stopped or changed.

## Paths and sandboxing

Keep `data_dir = "/var/lib/tesatlas-hub"` for the packaged unit. TLS keys and
certificates belong below `/etc/tesatlas-hub`, or in the data folder's `tls/`
when `lan-tls` makes them, owned by `tesatlas`; `ProtectHome=true` prevents the
service from reading `/home`, `/root`, or `/run/user`. The unit's start limit is
five starts in five minutes: a Hub that cannot start (for example an older
package over newer data) ends `failed` instead of restarting forever.

To add another writable data path, create it as the service user and add an
administrator-owned systemd override:

```sh
install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub
systemctl edit tesatlas-hub.service
```

Add:

```ini
[Service]
ReadWritePaths=/srv/tesatlas-hub
```

Then run `systemctl daemon-reload`. Do not remove the existing writable
path while data remains there.

## Logs and removal

```sh
journalctl -u tesatlas-hub -n 200 --no-pager
```

Removing the package never deletes your history or the service account. It does
stop and disable the [recording check's timer](../operations/runbook.md#run-it-every-five-minutes).
The monitor file is `/etc/tesatlas-hub/recording-check-monitor.conf`.

| Command | Removes | Keeps |
|---|---|---|
| `apt remove tesatlas-hub` | binary, units | configuration, the recording check's monitor file, data, service user |
| `apt purge tesatlas-hub` | binary, units, `/etc/tesatlas-hub/config.toml`, the recording check's monitor file | **data in `/var/lib/tesatlas-hub`, files you added to `/etc/tesatlas-hub` (passwords, TLS keys), service user and group** |

To remove everything, after back-ups you still need are verified
([Backup and recovery](../operations/backup-and-recovery.md)), purge the package
and delete the configuration folder, the data and the account yourself:

<!-- journey: remove-all -->
```sh
apt purge -y tesatlas-hub
rm -rf /etc/tesatlas-hub
rm -rf /var/lib/tesatlas-hub
deluser --system tesatlas
if getent group tesatlas >/dev/null; then delgroup --system tesatlas; fi
rm -f /usr/local/share/ca-certificates/recorder-ca.crt
update-ca-certificates
```

`dpkg` warns that `/etc/tesatlas-hub` is not empty when it holds files you added, such
as `source-password`, `backup-password` or a TLS key. It leaves them, and the next line
deletes them. The `if` line removes the group only when `deluser` left it. The last two
lines remove a CA you added for verified TLS; skip them if you did not.

Encrypted backups stay in the folder you chose, `/srv/tesatlas-hub-backups` in these
guides. Delete them only when you no longer need the history:

```sh
rm -rf /srv/tesatlas-hub-backups
```
