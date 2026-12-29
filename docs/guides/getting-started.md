# Get started with Tesatlas Hub

Your existing recorder keeps collecting. Tesatlas Hub stores a read-only
history copy for one selected car. Choose one of these routes:

- [Install on Debian](install-debian.md): a package that you build yourself, for
  Debian 13 on amd64 or ARM64.
- [Run Hub with Docker Compose](install-docker.md#history-only-hub-for-a-recorder):
  an image that you build yourself.

The native Mac app is retired; a Mac [runs the Hub in Docker](install-macos.md).

## Before you start

- Keep your existing recorder running on its usual host.
- Update the recorder to release 4.6.0, the release whose
  [database schema](../releases/source-schema-compatibility.md#current-contract-schema-20261208120000)
  Hub supports. Hub checks the schema at connection time and refuses an older
  or newer one.
- Check that page again before every later recorder update. Hub keeps the
  history it has but reads nothing new until it supports the new schema.
- [Prepare the PostgreSQL reader](#prepare-the-postgresql-reader). Have the
  database URL, car ID and reader password ready before installing.

## Prepare the PostgreSQL reader

For a stock TeslaMate Docker Compose installation, PostgreSQL is reachable
inside the Compose network but its port is not published to the host. To let a
Hub on another machine on the same home network connect, add this mapping under
the existing `database:` service before starting Compose. Replace the example
address with the Docker host's private LAN IPv4 address.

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
history you want on this Hub.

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
For a Debian Hub on the same machine as PostgreSQL, use `127.0.0.1` as the host.
If your home network already resolves the recorder's existing hostname to its
private LAN address, you can use that hostname instead of the IP; no DNS or
certificate changes are needed for a TLS-disabled database on that private
network.

The guide you follow says where to store the reader password:
[Debian](install-debian.md#store-the-reader-password) or
[Docker](install-docker.md#history-only-hub-for-a-recorder).

## When the source goes offline

Your recorder continues while the Hub is stopped. The Hub updates on start and at
its regular checks (a 15 second probe and a 6 hour full comparison). If the
source is unavailable, the previous history stays readable. `status` shows the
last refresh under `historyFreshness`. Hub keeps checking at its regular probe
and picks the source up again when it returns.

### Large histories

When a change is too large for a quick refresh, Hub rebuilds the history
[in the background](configuration.md#background-full-rebuild) while the previous
one stays readable. Stop Hub and run
[`migrate`](cli.md#migration-and-interoperability) by hand only if you set
`full_rebuild = false` or the rebuild keeps failing.

## Pair your client

Follow the pairing steps of your route:
[Pair a phone over your network](install-debian.md#pair-a-phone-over-your-network)
on Debian, or [Phones on your network](install-docker.md#phones-on-your-network)
with Docker.

## Keep a recovery copy

Keep an [encrypted recovery copy](../operations/backup-and-recovery.md#create-and-verify-a-data-backup).
Before replacing a package or image, read
[Upgrade and rollback](../releases/upgrade.md).
