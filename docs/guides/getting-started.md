# Get started with Tesatlas Hub on Mac

Your existing recorder keeps collecting. Tesatlas Hub stores a read-only
history copy for one selected car on your Mac. On a Debian 13 machine, follow
[Install on Debian](install-debian.md) instead: it covers the same recorder
reader, import and refresh as a service.

There is no Mac download yet. Until the signed release is published, build the
app from a clone with `./scripts/build-macos-app.sh --history-candidate`. It
needs an Apple-silicon Mac, Rust 1.100.1, Xcode and XcodeGen, and its result is
unsigned; see
[History-only release preparation](build-from-source.md#history-only-release-preparation).
The other Mac build in that guide needs the maintainer's workspace and does not
work from a clone.

## Before you download

- Keep your existing recorder running on its usual host.
- Update the recorder to release 4.5.0, the release whose
  [database schema](../releases/source-schema-compatibility.md#current-contract-schema-20261102130000)
  Hub supports. Hub checks the schema at connection time and refuses an older
  or newer one.
- Check that page again before every later recorder update. Hub keeps the
  history it has but reads nothing new until it supports the new schema.
- Use an Apple-silicon Mac. The app targets macOS 13 or later and the
  unsigned release candidate was tested on macOS 27.2 with PostgreSQL 18.7.
- [Prepare the PostgreSQL reader](#prepare-the-postgresql-reader). Have the
  database URL, car ID and protected password file ready before installing.

## Prepare the PostgreSQL reader

For a stock TeslaMate Docker Compose installation, PostgreSQL is reachable
inside the Compose network but its port is not published to the host. To let a
Hub Mac on the same home network connect, add this mapping under the existing
`database:` service before starting Compose. Replace the example address with
the Docker host's private LAN IPv4 address.

```yaml
database:
  ports:
    - "192.168.1.20:5432:5432"
```

This binds PostgreSQL to that private address. Do not add a router port-forward.
For an existing installation, Docker must recreate the database container to
apply the mapping; keep its existing data volume. Hub connects to the host's
LAN address, not the Compose-only name `database`.

Open a PostgreSQL prompt in the Compose database container:

```sh
docker compose exec -it database psql -U teslamate -d teslamate
```

At the `psql` prompt, create a separate role for Hub. The example uses the
stock database name `teslamate`:

```sql
CREATE ROLE tesatlas_reader LOGIN;
GRANT CONNECT ON DATABASE teslamate TO tesatlas_reader;
GRANT USAGE ON SCHEMA public TO tesatlas_reader;
GRANT SELECT ON
    public.schema_migrations, public.settings, public.car_settings, public.cars,
    public.addresses, public.geofences, public.states, public.drives, public.positions,
    public.charging_processes, public.charges, public.updates
TO tesatlas_reader;
```

Set its password at the hidden prompt:

```text
\password tesatlas_reader
```

Keep this role out of other roles. It needs no privileges on private schemas
or write privileges, including any inherited through `PUBLIC`. Ask the database
administrator to check those grants if Hub refuses the role. To find the
numeric car IDs in this database, run
`SELECT id FROM public.cars ORDER BY id;`. Choose the one for the car whose
history you want on this Mac.

For this Compose setup, use the private LAN address and stock database name,
for example `postgresql://tesatlas_reader@192.168.1.20:5432/teslamate`. The URL
must not contain a password. Hub verifies TLS when the PostgreSQL server offers
it. If the server declines TLS, Hub permits a clear connection only when every
resolved destination is loopback or a private LAN address. Public addresses
and hostnames with any public DNS result require verified TLS. Someone on the
home network could fake that refusal, obtain the reader password and read the
history. If the server has a certificate this machine trusts, add
`?sslmode=verify-full` to the URL, so that Hub requires verified TLS on a private
address too. Hub never retries a failed certificate or TLS handshake without TLS.
For PostgreSQL on the same Mac, use `127.0.0.1` as the host. If your home network
already resolves the recorder's existing hostname to its private LAN address,
you can use that hostname instead of the IP; no DNS or certificate changes
are needed for a TLS-disabled database on that private network.

On the Mac, run the following in Terminal and enter the same reader password
at the hidden prompt. The command creates a new owner-only file in your home
folder and refuses to overwrite an existing file.

```sh
(
    printf 'PostgreSQL reader password: '
    IFS= read -r -s reader_password || exit 1
    printf '\n'
    [ -n "$reader_password" ] || exit 1
    umask 077
    set -C
    printf '%s\n' "$reader_password" > "$HOME/.tesatlas-source-password"
)
```

## Install and open the first history

1. Copy the app you built to Applications and open it. Once the Mac release is
   available, use the signed, notarised download from the Magrathean product
   site instead and check the version and checksum published with it. The
   bundle identifier is `eu.tesatlas.hub.app`.
2. The app opens on **Welcome to Tesatlas Hub**. Click **Get Started**, select
   **Import History…** and click **Continue**. On **Connect history**, enter
   the PostgreSQL URL and car ID. Choose the password file. In the file
   chooser, press Shift-Command-G and enter `~/.tesatlas-source-password` if
   you used the Terminal command. Allow the schema check and click **Connect**. If the source is unreachable,
   check its address and reachability, then click **Retry**.
3. Choose **Import History**. Check the selected car and displayed summary
   after the import completes. Click **Continue**, then **Start Hub**.
4. Compare **Latest completed drive** and **Latest completed charge** on the
   dashboard with records for the same car in your recorder. An open drive or
   charge stays open until the source records its completion.

## When the Mac or source goes offline

Your recorder continues while the Mac sleeps, shuts down or closes the app
window.
The local Hub updates on start, wake and its regular checks (a 15 second probe and a 6 hour full comparison).
If the source is unavailable, the previous history stays readable. Check the
last source observation and the last successful import on the dashboard.
Hub keeps checking at its regular probe and picks the source up again when it returns.
After restoring source access, you can restart Hub from the app.

### Large histories

When a change is too large for a quick refresh, Hub rebuilds the history
[in the background](configuration.md#background-full-rebuild) while the previous
one stays readable. Stop Hub and run
[`migrate`](cli.md#migration-and-interoperability) by hand only if you set
`full_rebuild = false` or the rebuild keeps failing.

## Pair your client

Start the Hub, choose **View > Service Details** and press **Pair a phone…** under
**Paired devices**. The first time, the app gives the Hub a secure address on your
home network and restarts it. A history-only Hub answers on one private IPv4
address of this Mac, so give the Mac a fixed address in your router. If the address
changes, press **Pair a phone…** again and pair every phone again. A Hub set up with
the owner sign-in answers under the name of this Mac instead; see
[Pair a phone](../operations/beta-side-by-side.md#6-pair-a-phone).

## Keep a recovery copy

Keep an [encrypted recovery copy](../operations/backup-and-recovery.md#mac-history-recovery).
Before replacing a bundle, read [Upgrade and rollback](../releases/upgrade.md).
