# Run Hub with Docker Compose

Tesatlas Hub can be built locally from this repository and run as a non-root
Compose service. This is a source-build workflow; the project does not publish
an image registry or prebuilt image. Native macOS and Debian service installs
remain separate workflows. Two roles share one Compose file and never share a
data volume:

- **core Hub** (the default service `hub`): the Hub that collects for itself;
- **history-only Hub** (profile `history`, service `hub-history`): imports
  history from an existing recorder's PostgreSQL with a `SELECT`-only reader
  role and serves it read-only. See [History-only Hub for a
  recorder](#history-only-hub-for-a-recorder).

The three official base-image tags are bound to immutable multi-platform index
digests in the Dockerfile. Their resolved index identities and Linux ARM64
child manifests are recorded in `packaging/docker/base-images.json`. The
runtime stage does not contact a package repository: it copies the public CA
root bundle from the digest-pinned `buildpack-deps` image and uses the Hub
binary itself for the private TLS health probe. The digests are fixed, so new CA
roots and Debian fixes arrive only with a [refresh](#refresh-the-base-images)
of the source and a rebuild.

## What is proven

Receipts are in the project records, not this repository. Compose route, built
from source on 7 December 2026 at the commit named in each receipt:

| Platform | Docker | Result |
| --- | --- | --- |
| Linux amd64 | Engine 26.1.4, no user-namespace remap, Compose v2.27.1, Buildx 0.13.1 | core Hub `healthy`, restart count 0; history-only Hub imports and serves one car; restart and `down`/`up` keep data |
| Linux amd64 | Engine 29.1.3 with `userns-remap`, client and Compose as above | same |
| Linux ARM64, native (Debian 13 guest on Apple silicon, rootful) | Engine 26.1.5 (Debian `docker.io`), Compose v2.27.1, Buildx 0.13.1 (Debian `docker-buildx`) | image builds in about four minutes on 4 vCPU; core Hub `healthy`, restart count 0; history-only Hub imports one car over a plain and over a verified-TLS (`sslmode=verify-full`, private CA) connection and serves it to another machine; restart, `down`/`up` and a guest reboot keep data. See [ARM64](#arm64) |
| Linux ARM64, emulated (qemu-user on an amd64 host) | Engine 26.1.4, Compose v2.27.1, Buildx 0.13.1 | image builds; core Hub `healthy`, restart count 0; history-only Hub imports and serves one car. Not native hardware, see [ARM64](#arm64) |

These runs used the base images pinned before 23 December 2026. A build with
the present ones has not been recorded yet.

Not run: rootless Docker, Docker Desktop, macvlan on a real LAN, a phone, and
[backup, upgrade and rollback](#back-up-upgrade-and-go-back).

The reproducible archive wrapper below stays Linux ARM64 only; it validates the
ARM64 base-image digests. The Compose route is not limited by it.

## Requirements

- Docker Engine 26 or later and Compose **v2.27.1** (`docker compose version`).
  Do not mix this with Compose v5, which needs Buildx 0.17 or later; the Buildx
  pinned for the archive wrapper is 0.13.1. Docker Desktop is not tested.
- **On Docker 26 or 27, block direct routing first.** Publishing a port on
  `127.0.0.1` keeps other machines out only on Docker 28 or later, which drops
  traffic that another machine routes straight to a container's bridge address.
  On Docker 26 and 27 a machine on your network that routes the bridge subnet
  through this host can reach port 8443 of either Hub. The paired-device bearer
  and pairing secret still guard `/v1`, but health, discovery and pairing-claim
  requests are answered. Upgrade Docker, or block that route with a
  `DOCKER-USER` firewall rule before you start a Hub. The subnet of the
  history-only Hub is `10.213.77.0/24` unless you change it. Docker chooses the
  core Hub's when Compose first runs it, which in
  [Build and start](#build-and-start) is before `docker compose up`. This prints
  it:

  ```sh
  docker network inspect -f '{{range .IPAM.Config}}{{.Subnet}}{{end}}' tesatlas-hub_default
  ```

- On Debian 13 (amd64 or arm64) the engine and Buildx come from the distribution
  and Compose from its release page. Debian's own `docker-compose` package is
  2.26.1: both Compose files render with it, but the runs above used 2.27.1.

  ```sh
  sudo apt-get install -y docker.io docker-buildx openssl git
  sudo usermod -aG docker "$USER"   # then log in again
  arch=$(uname -m)                  # aarch64 or x86_64
  base=https://github.com/docker/compose/releases/download/v2.27.1
  curl -fsSLO "$base/docker-compose-linux-$arch"
  curl -fsSL "$base/docker-compose-linux-$arch.sha256" | sha256sum -c -
  sudo install -D -m 0755 "docker-compose-linux-$arch" \
    /usr/local/lib/docker/cli-plugins/docker-compose
  docker compose version && docker buildx version
  ```

- `/etc/machine-id` on the Docker host (every systemd distribution has it).
  The Hub derives its host identity from it and the image carries none, so
  Compose mounts the host's file read-only. Without one run
  `sudo systemd-machine-id-setup`, or point `TESATLAS_HUB_MACHINE_ID_FILE` at a
  file that holds a stable 8 or more character id.
- `openssl` for the certificate recipe below, an account in the `docker` group,
  and `sudo` (or root) once, to hand private files to the container user.

## Who owns the mounted files

The container runs as UID/GID `10001:10001`. This user needs permission
to enter `tls/` and read each mounted file. It must own both `server.pem`
and `server-key.pem`, as well as any database password file. Keep the key
and password private (mode `0600`). The configuration and probe CA can
also belong to root if the service can read them. A root-owned configuration
with mode `0600` will prevent startup. Keep group and other write bits
off all these files.

Which host id is container UID 10001 depends on the Docker host: 10001 on a
standard host, 110000 or similar with `userns-remap`. Do not guess. After the
image is built, `packaging/docker/check-host-files.sh` measures the mapping with a
throwaway container, shows every file as the container sees it, and prints (or,
with `--apply`, runs) the exact `chown` and `chmod` commands:

```sh
./packaging/docker/check-host-files.sh core --apply      # or: history --apply
```

Run it again after you replace a file: an editor that writes a new file hands
ownership back to you.

## Prepare a private configuration

Copy the example configuration, then create a certificate for the hostname that
clients will use. A private CA is enough; `tls/ca.pem` is used only by the
container health probe and must validate `server.pem`:

```sh
cp packaging/docker/config.toml.example config.toml
export TESATLAS_HUB_TLS_SERVER_NAME=hub.example.invalid # the DNS name clients and public_url use
sed -i "s#https://hub.example.invalid:8443/#https://$TESATLAS_HUB_TLS_SERVER_NAME:8443/#" config.toml
work=$(mktemp -d)
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 365 \
  -subj "/CN=Tesatlas Hub private CA" -addext basicConstraints=critical,CA:TRUE \
  -addext keyUsage=critical,keyCertSign -keyout "$work/ca-key.pem" -out "$work/ca.pem"
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
  -subj "/CN=$TESATLAS_HUB_TLS_SERVER_NAME" -keyout "$work/server-key.pem" -out "$work/server.csr"
printf 'subjectAltName=DNS:%s\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' \
  "$TESATLAS_HUB_TLS_SERVER_NAME" > "$work/ext.cnf"
openssl x509 -req -in "$work/server.csr" -CA "$work/ca.pem" -CAkey "$work/ca-key.pem" \
  -CAcreateserial -days 90 -extfile "$work/ext.cnf" -out "$work/server.pem"
mkdir -m 700 tls
cp "$work/server.pem" "$work/server-key.pem" "$work/ca.pem" tls/ && chmod 600 tls/server-key.pem
cp "$work/ca.pem" hub-ca.pem   # clients trust this; `tls/` becomes unreadable to you below
```

Keep `$work/ca-key.pem` outside the repository and never in `tls/`; once
`check-host-files.sh` has handed `tls/` to the container user you can no longer
read it, which is why a copy of the CA certificate stays in `hub-ca.pem`. A certificate
from a public CA works the same way; `ca.pem` is then that CA's certificate.
Do not place Tesla or pairing secrets in the image, Compose file, environment,
build arguments, or Git.

## Build and start

Build from the locked Rust source, fix file ownership, initialise the store while
the service is stopped, then start the foreground Hub process:

```sh
export TESATLAS_HUB_TLS_SERVER_NAME=hub.example.invalid # the DNS name in server.pem and public_url
export TESATLAS_HUB_SOURCE_COMMIT=$(git rev-parse HEAD)
export SOURCE_DATE_EPOCH=$(git show -s --format=%ct "$TESATLAS_HUB_SOURCE_COMMIT")
test -z "$(git status --short)"
test "$(git config --get remote.origin.url)" = \
  https://github.com/magrathean-uk/tesatlas-hub.git
test -z "$(git replace -l)"
test ! -e "$(git rev-parse --git-path info/grafts)"
! git config --get-regexp '^url\..*\.insteadof$'
OFFICIAL_MAIN=$(git ls-remote \
  https://github.com/magrathean-uk/tesatlas-hub.git refs/heads/main | awk '{print $1}')
git cat-file -e "${OFFICIAL_MAIN}^{commit}"
GIT_NO_REPLACE_OBJECTS=1 git merge-base --is-ancestor \
  "$TESATLAS_HUB_SOURCE_COMMIT" "$OFFICIAL_MAIN"
docker compose build hub
test "$(docker compose run --rm hub source)" = \
  "https://github.com/magrathean-uk/tesatlas-hub/tree/$TESATLAS_HUB_SOURCE_COMMIT"
./packaging/docker/check-host-files.sh core --apply
./packaging/docker/prepare-volumes.sh
docker compose run --rm hub --config /etc/tesatlas-hub/config.toml bootstrap
docker compose up -d hub
docker inspect -f '{{.State.Health.Status}} {{.RestartCount}}' tesatlas-hub-hub-1
docker compose exec hub tesatlas-hub --config /etc/tesatlas-hub/config.toml status
curl --cacert hub-ca.pem --resolve "$TESATLAS_HUB_TLS_SERVER_NAME:8443:127.0.0.1" \
  "https://$TESATLAS_HUB_TLS_SERVER_NAME:8443/readyz"
docker compose logs --tail 100 hub
```

The container is `healthy` with restart count 0 within about a minute (the probe
starts after 10 s and runs every 30 s). Sign the Hub in to Tesla afterwards by
the route in [Collection paths](collection-paths.md); no credential goes through
this Compose file.

Compose requires that explicit exact pushed commit and its commit timestamp.
The Docker build fails closed when either is absent or malformed; it never
infers source identity from the build directory. The official-remote ancestry
check and `source` readback above are required because the image labels and
binary source route name that repository. Do not treat a successful build alone
as source-provenance evidence. The build context also excludes Git metadata,
local configuration, TLS material and the Cargo target cache; only the
Dockerfile's explicit source and legal `COPY` inputs enter the build. Use the
artifact wrapper, not this live Compose context, for distribution evidence.

The root filesystem is read-only, every capability is dropped, and
`no-new-privileges` is set. Two settings keep that working: `/tmp` is a 256 MiB
tmpfs (start-up needs about 65 MiB; the earlier 64 MiB crash-looped), and
`HOME` is the data volume, because the image user has no home and the Hub
writes there during an import.

The one-shot volume initializer runs only after the image exists. It drops all
capabilities and adds back only `CHOWN`, `FOWNER`, and `DAC_OVERRIDE`, changes
only `/var/lib/tesatlas-hub` in the named volume, and fails unless the result
is exactly UID/GID `10001:10001` with mode `0700`. It atomically publishes an
empty regular `.tesatlas-volume-initialized` sentinel with UID/GID
`10001:10001` and mode `0600`, so Docker does not treat the volume as empty and
replace those root-directory permissions from the image on the next mount. A
pre-existing symlink, non-regular entry, non-empty file, or wrong sentinel
metadata/link count fails without following or rewriting that entry. Compose
completion-orders this initializer before Hub, including a generic
`docker compose up`, so the privileged one-shot service cannot race normal
startup. The normal Hub service still drops every capability and never
recursively changes ownership. Bind-mounted data must already have the private
ownership and modes required by Hub.

## History-only Hub for a recorder

Use this when a recorder already keeps your history in PostgreSQL and you want a
Hub that only imports and serves it: no Tesla sign-in, no collection. It needs a
reader role that can only `SELECT` the recorder's history tables; the Hub reads
with a snapshot and never writes to the recorder. Source schema and role grants
are in [Getting started](getting-started.md#prepare-the-postgresql-reader).

**Network design.** A history-only Hub refuses a wildcard bind and serves on
loopback or on exactly one private IPv4 address with TLS, and its `public_url`,
certificate and pairing link must all name that address
([Private LAN listener](configuration.md#private-lan-listener-for-a-history-only-hub)).
Inside a container the Hub's own address is its bridge address, so this profile
gives the Hub a fixed address on its own network, `tesatlas-hub-api`
(`10.213.77.2` on `10.213.77.0/24`; change `TESATLAS_HUB_API_IP` and
`TESATLAS_HUB_API_SUBNET` if that overlaps your network), and binds it. The Hub
is also attached to the recorder's network, whose name is
`TESATLAS_RECORDER_NETWORK` (default `tesatlas-recorder`; the network must
already exist). Consequences:

- Clients on the same host, and containers on `tesatlas-hub-api`, use
  `https://10.213.77.2:8443/` directly. That is the only name the certificate
  has.
- The port is also published to host loopback (`127.0.0.1:8443`). That is a NAT
  alias to the bridge address: a client using it must still verify the
  certificate as `10.213.77.2` (for example `curl --connect-to
  10.213.77.2:8443:127.0.0.1:8443`), or check the pin.
  `TESATLAS_HUB_HISTORY_PUBLISH_IP` may be set to one RFC1918 host address and
  `TESATLAS_HUB_HISTORY_PUBLISH_PORT` to another port, but a phone that connects
  there will fail the certificate and pairing-link checks, because both name the
  bridge address. **Phones on your network cannot pair with this default.** They
  need the Hub to own the address they dial; see [Phones on your
  network](#phones-on-your-network).
- The core Hub publishes `127.0.0.1:8443` as well, so starting both on one host
  fails with `port is already allocated`. Set `TESATLAS_HUB_HISTORY_PUBLISH_PORT`
  (for example `9443`) before the history profile starts.
- A script on another machine can read the API through
  `TESATLAS_HUB_HISTORY_PUBLISH_IP` set to the Docker host's private address: it
  connects there and accepts the certificate only if its SHA-256 equals
  `tlsPin` (a Mac read a Debian guest at `192.168.64.2:9443` this way). A browser
  or phone cannot, for the reason above.
- On Docker 28 or later the default exposes nothing beyond the host. On Docker
  26 and 27 another machine can still route to `10.213.77.0/24`: see
  [Requirements](#requirements) before you start this profile.

**Steps.** Compose reads the whole file for every command, so export the build
variables from [Build and start](#build-and-start) (`TESATLAS_HUB_SOURCE_COMMIT`
and `SOURCE_DATE_EPOCH`) first, and give `TESATLAS_HUB_TLS_SERVER_NAME` any
lowercase DNS name: only the core Hub's health probe uses it. Create the files
and fix ownership (the reader password is the only secret; Compose mounts it at
`/run/secrets/recorder-password`):

```sh
export TESATLAS_HUB_TLS_SERVER_NAME=${TESATLAS_HUB_TLS_SERVER_NAME:-history.example.invalid}
mkdir -m 700 secrets
cp packaging/docker/config.history.toml.example secrets/history-config.toml
# A hidden prompt: the password stays out of the command line and the shell history.
printf 'PostgreSQL reader password: '; stty -echo; IFS= read -r reader_password; stty echo; echo
(umask 077; printf '%s\n' "$reader_password" > secrets/recorder-password)
unset reader_password
chmod 600 secrets/recorder-password
export TESATLAS_RECORDER_NETWORK=<recorder network>   # default: tesatlas-recorder
docker compose build hub
./packaging/docker/check-host-files.sh history --apply
./packaging/docker/prepare-volumes.sh history
```

Initialise the store and run the first import. The `migrate` command takes the
store lock, so the history Hub must not be running; the `--source` URL carries no
password, and `recorder-db` is the recorder's database host name on its network.
For a recorder that offers TLS add `?sslmode=verify-full` and trust its CA first
([Verified TLS to the recorder](#verified-tls-to-the-recorder)). Without that
option someone on the network could fake a refusal of TLS and obtain the reader
password.

```sh
docker compose --profile history run --rm --no-deps hub-history \
  --config /etc/tesatlas-hub/config.toml init
docker compose --profile history run --rm --no-deps hub-history \
  --config /etc/tesatlas-hub/config.toml migrate \
  --source 'postgresql://<reader>@recorder-db:5432/<database>' --car-id <car id> \
  --postgres-password-file /run/secrets/recorder-password \
  --online-snapshot --history-only --accept-schema-evidence
```

Only the car you name is imported. Then give the Hub its address: make the
certificate (it names `10.213.77.2` only), write the printed `bind` and
`[tls]` values into `secrets/history-config.toml` (a different file from the
core Hub's `config.toml`; `TESATLAS_HUB_HISTORY_CONFIG` names another path), and
start it:

```sh
docker compose --profile history run --rm --no-deps hub-history \
  --config /etc/tesatlas-hub/config.toml lan-tls --listen-ip 10.213.77.2 --identity-only
```

```toml
bind = "10.213.77.2:8443"

[tls]
certificate_path = "<certificatePath>"
private_key_path = "<privateKeyPath>"
public_url = "https://10.213.77.2:8443/"
```

Replace the file's existing `bind = "127.0.0.1:8443"` line with the first line
above and append the `[tls]` table at the end; keep the rest of the file
(`[collector.legacy_auth]`, `[import_source]`, `[geocoder]`, `[terrain]`). The file is owned by the container user, so edit it
with `sudo`; run `check-host-files.sh history --apply` again afterwards, then:

```sh
docker compose --profile history up -d hub-history
docker inspect -f '{{.State.Health.Status}} {{.RestartCount}}' tesatlas-hub-hub-history-1
docker compose --profile history exec hub-history tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml control pair --label "my reader"
```

The certificate ends after 397 days; `status` warns from 30 days before. To
renew it, stop the Hub first. It holds its fixed address while it runs, so the
`run` commands below, including the one inside `check-host-files.sh`, would fail
with `Address already in use`. The Hub is down until the final `up`.

Use a shell with the variables you start it with. If you start it with more than
one Compose file, name them all in `COMPOSE_FILE` instead of `-f`, because
`check-host-files.sh` takes no `-f`: for example
`export COMPOSE_FILE=compose.yaml:packaging/docker/compose.history-lan.yaml` for
[Phones on your network](#phones-on-your-network), with
`:secrets/recorder-ca.compose.yaml` added for a private recorder CA. `<address>`
is the one in `bind`: `10.213.77.2`, or your LAN address with that overlay.

```sh
docker compose --profile history stop hub-history
docker compose --profile history run --rm --no-deps hub-history \
  --config /etc/tesatlas-hub/config.toml lan-tls --listen-ip <address> --identity-only --renew
```

Replace the `certificate_path`, `private_key_path` and `public_url` values of the
existing `[tls]` table with the printed ones (do not add a second table), then:

```sh
./packaging/docker/check-host-files.sh history --apply
docker compose --profile history up -d --force-recreate hub-history
```

Pair every phone again. If `lan-tls` fails, leave the file as it is; the `up`
command starts the Hub again with the old certificate.

The history Hub's health check calls the running service's operator channel
(`control paired-devices`); the stock TLS probe dials `127.0.0.1` with a DNS name
and cannot reach this listener. It proves the service is alive; `/readyz` over
HTTPS reports serving state. The Hub refreshes on start, then follows its 15 second probe and 6 hour full comparison (see [History refresh](configuration.md#history-refresh-of-a-history-only-hub)).
Restarting it, or `docker compose --profile history down` and `up`, keeps the
data and every pairing: the volume `tesatlas-hub-history-data` is only removed by
an explicit `docker volume rm`. Before you rebuild the image, make a backup
([Back up, upgrade and go back](#back-up-upgrade-and-go-back)).

Read the API from a peer on the Hub's network (`tesatlas-hub-api`), pinning the
certificate's SHA-256 that `lan-tls` printed as `tlsPin` (it is also in every
pairing link). `GET /readyz` answers without credentials; everything under
`/v1/` needs the bearer a pairing claim returns. See the [API guide](api.md) for
`/v1/vehicles`, `/v1/vehicles/{id}/drives` and `/v1/vehicles/{id}/charges`.

### Verified TLS to the recorder

The Hub checks the recorder's certificate and its name against the container's
trust store, which holds public CAs only and sits on a read-only root
filesystem. For a recorder with a private CA, mount the CA certificate (PEM) and
point `SSL_CERT_FILE` at it. Keep the overlay under `secrets/`, which Git ignores, so the clean-tree
check in [Build and start](#build-and-start) still passes. The server
certificate must name the host in the URL (`recorder-db` here) as a DNS or IP
subject alternative name.

```sh
cp /path/to/recorder-ca.crt secrets/recorder-ca.pem && chmod 644 secrets/recorder-ca.pem
cat > secrets/recorder-ca.compose.yaml <<'EOF'
services:
  hub-history:
    environment:
      SSL_CERT_FILE: /etc/tesatlas-hub/recorder-ca.pem
    volumes:
      - ./secrets/recorder-ca.pem:/etc/tesatlas-hub/recorder-ca.pem:ro
EOF
export COMPOSE_FILE=compose.yaml:secrets/recorder-ca.compose.yaml  # keep it for later commands
docker compose --profile history run --rm --no-deps hub-history \
  --config /etc/tesatlas-hub/config.toml source-check \
  --source 'postgresql://<reader>@recorder-db:5432/<database>?sslmode=verify-full' \
  --car-id <car id> --postgres-password-file /run/secrets/recorder-password \
  --accept-schema-evidence
```

Do this before the first `migrate` and give `migrate` the same
`?sslmode=verify-full` URL; it stores the source, so the start-up and later
refreshes use the same verified connection. If the Hub is already running,
`docker compose --profile history up -d hub-history` recreates it with the
mount, and `exec hub-history tesatlas-hub ... source-check` replaces `run` (which
fails with `Address already in use` while the Hub holds its fixed address).

A refused connection never falls back to clear text, and the two commands name
it differently: `source-check` prints `"reasonCode":"source_unavailable"` with
`"status":"unavailable"` and, for a rejected certificate, guidance that says so;
`migrate` prints `history source default: error performing TLS handshake`
followed by the same cause. Both are what you get
for an unknown CA, a different CA, a certificate that lacks the host name, and
a plain URL against a server that has turned TLS on, so check those four first.

### Phones on your network

The iPhone app connects only to the address in the pairing link and checks the
certificate for that address, so the Hub must own a private LAN address.
Publishing a port is not enough. Options, with their costs:

- Give the container its own LAN address with a macvlan network (the
  `compose.history-lan.yaml` overlay). Run `lan-tls --listen-ip <that address>`
  and set `bind` and `public_url` to it, then set the overlay's four variables
  and start the Hub with both files:

  ```sh
  export TESATLAS_HUB_LAN_PARENT=<host interface on the LAN>
  export TESATLAS_HUB_LAN_SUBNET=<LAN subnet>    # for example 192.168.1.0/24
  export TESATLAS_HUB_LAN_GATEWAY=<router>       # for example 192.168.1.1
  export TESATLAS_HUB_LAN_IP=<free private address outside the DHCP range>
  docker compose -f compose.yaml -f packaging/docker/compose.history-lan.yaml \
    --profile history up -d hub-history
  ```

  `-f` replaces `COMPOSE_FILE`, so if you trust a private recorder CA add
  `-f secrets/recorder-ca.compose.yaml` as well. The Docker host itself cannot
  reach a macvlan address (a Linux limitation); other LAN devices can.
- Run the Debian package, which binds the host's own address.

## ARM64

The Compose route builds and runs natively on `linux/arm64`. On 8 December 2026,
in a Debian 13 arm64 guest (Apple silicon, 4 vCPU, 6 GiB) with the Docker
versions in [What is proven](#what-is-proven), `docker compose build hub` took
about four minutes (the Rust build 3 min 14 s) and every step above ran
unchanged: core Hub, history-only Hub from a recorder, verified TLS to it,
restart, `down`/`up` and a guest reboot. Image and containers report
`arm64`, UID `10001:10001`, a read-only root filesystem and restart count 0.

On an amd64 host the same image builds under qemu-user emulation with
`docker buildx build --platform linux/arm64 --load -t tesatlas-hub:arm64 .`
and the build arguments from [Build and start](#build-and-start) (about an hour
on a loaded 32-vCPU host with the host's qemu binfmt handlers); then
`docker tag tesatlas-hub:arm64 tesatlas-hub:local` and the same Compose steps.
Rootless Docker and a bare-metal ARM64 board are not covered. Use the archive
wrapper below when you need reproducible ARM64 evidence.

## Back up, upgrade and go back

An upgrade can migrate the stored data, and an older image refuses migrated
data. The way back is the old image together with a backup made before the
upgrade, so keep both. These commands follow the source; the whole sequence has
not yet been run in a container. Try your backup in a new volume before you
depend on it.

Run everything from the repository root, in one shell that has the three
variables from [Build and start](#build-and-start) exported. Both services use
the image `tesatlas-hub:local`, so if you run both, back up both before you
build. For the core Hub set:

```sh
role=core service=hub volume_setting=TESATLAS_HUB_DATA_VOLUME
dc() { docker compose "$@"; }
```

For the history-only Hub set these instead:

```sh
role=history service=hub-history volume_setting=TESATLAS_HUB_HISTORY_DATA_VOLUME
dc() { docker compose --profile history "$@"; }
```

For either, define the command that runs the Hub with the backup folder mounted:

```sh
hub() {
  dc run --rm --no-deps -v /srv/tesatlas-hub-backups:/backup "$service" \
    --config /etc/tesatlas-hub/config.toml "$@"
}
```

### Back up

Give the present image a second tag, named after its source commit. A rebuild
moves `tesatlas-hub:local` to the new image, and the second tag keeps the old
one:

```sh
old_commit=$(docker image inspect \
  -f '{{index .Config.Labels "org.opencontainers.image.revision"}}' tesatlas-hub:local)
docker tag tesatlas-hub:local "tesatlas-hub:$old_commit"
echo "old image: tesatlas-hub:$old_commit"
```

Make a backup folder on the host that belongs to the container user. Its host
id is measured, as in [Who owns the mounted files](#who-owns-the-mounted-files):

```sh
owner=$(./packaging/docker/check-host-files.sh "$role" |
  sed -n 's/^container user 10001:10001 is host \([0-9]*:[0-9]*\) .*/\1/p')
sudo install -d -o "${owner%:*}" -g "${owner#*:}" -m 0700 /srv/tesatlas-hub-backups
```

If the core Hub has a collection window open, close it, and repeat the second
command until it reports `closed`:

```sh
dc exec "$service" tesatlas-hub --config /etc/tesatlas-hub/config.toml window close
dc exec "$service" tesatlas-hub --config /etc/tesatlas-hub/config.toml window status
```

Then stop the Hub, back up and verify. Each command asks for the recovery
password, which has at least 12 characters:

```sh
dc stop "$service"
hub backup --destination /backup
backup_file=$(sudo ls -t /srv/tesatlas-hub-backups | grep '\.tlbk$' | head -n 1)
echo "backup: $backup_file"
hub verify-backup --source "/backup/$backup_file"
```

Run `dc start "$service"` if you wanted only a backup. Copy the file to another
disk as well. The backup holds the history and the catalogue, not the vehicle
sign-in, the pairings or your host files, so also keep a private copy of
`config.toml` and `tls/` (history-only Hub: `secrets/`). [Backup and
recovery](../operations/backup-and-recovery.md) lists what a backup leaves out.

### Upgrade

With the Hub stopped and the backup verified, bring in the new source:

```sh
git fetch origin main
git switch --detach origin/main
```

Repeat the commands in [Build and start](#build-and-start) from
`export TESATLAS_HUB_SOURCE_COMMIT` to the `source` readback, which includes
`docker compose build hub`. Then migrate the data and start the Hub:

```sh
./packaging/docker/check-host-files.sh "$role" --apply
hub bootstrap
dc up -d "$service"
dc exec "$service" tesatlas-hub --config /etc/tesatlas-hub/config.toml status
```

`bootstrap` opens the existing store and migrates it. If it fails, do not start
the service. Check the car, the latest drive and the latest charge in `status`.
Keep the old image and the backup until you are sure.

### Go back to the old image

In a new shell, first repeat the definitions above and set `old_commit` and
`backup_file` to the values you noted. Put the old image back under the name that
Compose uses, and let it read the data. It refuses newer data and changes
nothing:

```sh
dc stop "$service"
docker tag "tesatlas-hub:$old_commit" tesatlas-hub:local
hub status
```

If `status` prints its report, run `dc up -d "$service"`: the upgrade did not
migrate the data. If it is refused, for example with `unsupported hub schema
version`, restore the backup as below. Restore it as well when the old image is
older than source commit `81431078`, for the reason in [Upgrade and
rollback](../releases/upgrade.md#going-back-to-a-build-older-than-commit-81431078-at-the-same-schema).

### Restore into a new volume

The restored data goes into a new volume, so the present one stays as it is.
Compose reads the volume's name from `.env`, which Git ignores. Leave that line
in place for as long as you use the restored data: without it Compose returns to
the earlier volume.

```sh
dc stop "$service"
restored_volume=tesatlas-hub-$role-restored-$(date +%Y%m%d)
printf '%s=%s\n' "$volume_setting" "$restored_volume" >> .env
./packaging/docker/prepare-volumes.sh "$role"
hub restore-data --source "/backup/$backup_file" \
  --destination /var/lib/tesatlas-hub/restored
dc run --rm --no-deps --entrypoint /bin/sh "$service" -c \
  'cd /var/lib/tesatlas-hub && mv restored/* . && rmdir restored'
```

A history-only Hub that serves its bridge address keeps its certificate in the
old volume. Copy it over (name the volume that was in use before, if it was not
the default one):

```sh
docker run --rm --network none --user 10001:10001 \
  -v tesatlas-hub-history-data:/old:ro -v "$restored_volume:/new" \
  --entrypoint /bin/cp tesatlas-hub:local -a /old/tls /new/tls
```

Then start the Hub on the restored data:

```sh
hub bootstrap
dc up -d "$service"
dc exec "$service" tesatlas-hub --config /etc/tesatlas-hub/config.toml status
```

Compare the car, the latest drive and the latest charge with what you expect.
Pair every client again, and sign a collecting Hub in to its vehicle account
again. Never run the old and the restored data at the same time with one
sign-in. When the restored Hub is right, the earlier volume can go:
`docker volume rm tesatlas-hub-data` (history-only Hub:
`tesatlas-hub-history-data`) deletes it for good. Removing containers deletes no
data.

### Data from the project's earlier name

Source builds made before 16 November 2026 were called `teslatlas-hub`, and
their Compose project kept its data in the volume `teslatlas-hub-data`. The
present project does not look for that volume: it starts empty, on the same
default address. Nothing is moved or deleted for you, and
`docker volume ls` shows whether the earlier volume is still there.

This build reads data of schema 78 or later. For older data, import from the
recorder, or see
[Data from before schema 78](../releases/upgrade.md#data-from-before-schema-78).

To carry newer data over, stop the earlier containers and the present Hub, and
copy the data into a new volume. Use the core Hub's definitions from the start
of this section. Never run both Hubs with one vehicle sign-in.

```sh
docker ps -q --filter label=com.docker.compose.project=teslatlas-hub |
  xargs -r docker stop
dc stop hub
moved_volume=tesatlas-hub-core-moved-$(date +%Y%m%d)
printf 'TESATLAS_HUB_DATA_VOLUME=%s\n' "$moved_volume" >> .env
./packaging/docker/prepare-volumes.sh core
docker run --rm --network none --user 10001:10001 \
  -v teslatlas-hub-data:/old:ro -v "$moved_volume:/new" \
  --entrypoint /bin/cp tesatlas-hub:local -a /old/. /new/
dc run --rm --no-deps hub --config /etc/tesatlas-hub/config.toml bootstrap
```

`bootstrap` migrates the copy, or refuses data that is too old. Remove the added
line from `.env` to return to the present Hub's own volume. If it succeeds, run
`dc up -d hub` and check the car, the latest drive and the latest charge. Keep
the earlier volume until they are right.

## Keep the original program for troubleshooting

The program in the image has no symbol table, as in the Debian package, so a
backtrace or a debugger shows addresses without function names. The original,
with its symbols, stays in the `builder` stage. Export it in the shell of
[Build and start](#build-and-start), straight after `docker compose build hub`
and before you prune the build cache:

```sh
docker buildx build --load --target builder \
  --build-arg TESATLAS_HUB_SOURCE_COMMIT --build-arg SOURCE_DATE_EPOCH \
  --tag tesatlas-hub-builder:local .
original=$(docker create tesatlas-hub-builder:local)
mkdir -p dist
docker cp "$original:/build/target/release/tesatlas-hub" \
  "dist/tesatlas-hub-$TESATLAS_HUB_SOURCE_COMMIT.symbols"
docker rm "$original" && docker image rm tesatlas-hub-builder:local
```

With the cache still there nothing is compiled again. The two programs belong
together only if `readelf -n` prints the same build ID for this file and for
`/usr/local/bin/tesatlas-hub`, copied out of the image in the same way. For an
image that the archive wrapper below made, use that image's commit and add
`--platform linux/arm64`.

## Create a reproducibility-candidate local image archive

Run the artifact builder from a tracked-clean checkout whose exact `HEAD` is
contained by the advertised `main` tip of the fixed official GitHub repository.
Docker 26's Buildx CLI component must already be installed and visible as
`docker buildx version`; the wrapper does not install it. The wrapper resolves
its checkout physically and rejects a different origin, URL rewrites, replace
refs, grafts, replace-object configuration, and Git environment that can select
another repository, work tree, object store, index, namespace, shallow file, or
configuration source. It requires the official remote tip locally,
derives `SOURCE_DATE_EPOCH` from `HEAD`, materializes a fresh `git archive`
context, and normalizes every regular, directory and symlink context mtime to
that epoch before Docker sees it. It performs a no-cache Linux ARM64
`docker buildx build --load` and records the content-addressed image ID. This
keeps ignored and untracked checkout files outside every `COPY`. Missing Buildx,
missing BuildKit, or a legacy fallback fails closed.

```sh
mkdir -p dist
./scripts/build-container-image.sh \
  --tag tesatlas-hub:2026.36.2-arm64 \
  --output dist/tesatlas-hub_2026.36.2_linux-arm64.docker.tar
```

The final validator requires the observed hybrid archive shape: exact
`manifest.json` keys including `LayerSources`; content addresses for every
`blobs/sha256` member; one exact OCI index/manifest/config/layer descriptor
graph; the bounded three-record legacy metadata chain; one tagged Linux ARM64
image; exact source/version/title labels and runtime config; and the pinned
Debian base rootfs prefix. The application suffix must be exactly the staged Hub
layer plus the 1024-byte, zero-member canonical WORKDIR layer. Every member of
the staged layer must have the commit mtime. Links, special members, PAX
metadata, duplicates, unsafe paths, extra blobs and an existing output are
refused. The daemon build uses a cryptographically random private cohort tag;
the requested archive tag is never inspected, created, or removed in the
daemon. The validator requires that exact input cohort tag, then deterministically
emits the requested tag in `manifest.json` and `repositories`. The finalizer
writes and fsyncs a private temporary archive, publishes with the platform's
atomic exclusive rename and fsyncs the directory. OCI layout/index/manifest and
the validated legacy metadata blobs are omitted; only blob directories,
unchanged config/layer blobs, `manifest.json`, and `repositories` remain. A
published output is never rolled back or deleted. A pre-publication interruption
can leave a randomized hidden partial beside the requested output; this avoids
any checked-path unlink race and is not a valid artifact. Image config and layer
blob bytes are never rewritten. Cleanup removes the private cohort before
publication and only while it still resolves to the recorded owned image ID; a
foreign replacement is reported and preserved, and no final artifact is
published on cleanup failure.

For reproducibility evidence, repeat the command from a second independent
tracked-clean checkout of the same commit with a fresh output path, then require
both the printed image ID and complete archive SHA-256 to match byte-for-byte.
Load and exercise only the verified archive:

```sh
cmp first/tesatlas-hub.docker.tar second/tesatlas-hub.docker.tar
sha256sum first/tesatlas-hub.docker.tar second/tesatlas-hub.docker.tar
docker image load --input first/tesatlas-hub.docker.tar
```

Only matching bytes establish reproducibility for the recorded toolchain and
inputs. A single candidate archive does not. Matching bytes prove only
deterministic construction from those recorded inputs.
Source readback, Compose health/security/persistence and the remaining upgrade,
rollback, backup/restore, failed-candidate and removal gates still need retained
runtime evidence.

The core Hub's published port defaults to `127.0.0.1:8443`. On Docker 26 and 27
that alone does not keep out a machine that routes to the bridge subnet: see
[Requirements](#requirements). Change the explicit host bind only when the
certificate, `public_url`, firewall and trusted hostname agree.

`/healthz` reports that the process responds. `/readyz` reports the service's
actual serving conditions and may remain unavailable while setup or collection
is incomplete. Neither endpoint proves that a vehicle recently sent telemetry.
The health probe is an exec-form invocation of this image's Hub binary. It
requires the absolute mounted CA path, disables redirects, trusts only that PEM
bundle, and requires `TESATLAS_HUB_TLS_SERVER_NAME` to be the lowercase DNS
name present in `server.pem` and the configured `public_url`. The client
resolves only that validation name to `127.0.0.1:8443` for the private probe,
bounds the response, and requires `status=ok` plus the same Hub product version.
It never disables TLS or hostname verification and does not require curl or a
shell.

Stop the service before a command that takes the exclusive data-store lock, such
as `backup` or `restore-data`. The commands are in
[Back up, upgrade and go back](#back-up-upgrade-and-go-back).

## Refresh the base images

`scripts/build-container-image.sh` and `scripts/test-docker-packaging.sh` refuse a commit whose
runtime or CA-roots image is more than 60 days older than the commit. To
refresh them, look up the current index digest of each tag, then the manifest
digest, configuration digest, creation time and layers of its Linux ARM64 child:

```sh
docker buildx imagetools inspect buildpack-deps:trixie-curl
docker buildx imagetools inspect debian:13-slim
docker buildx imagetools inspect --raw buildpack-deps@<arm64 manifest digest>
docker buildx imagetools inspect --format '{{json .Image}}' \
  buildpack-deps@<arm64 manifest digest>
```

Change the `FROM` lines in `Dockerfile`, every field of the image in
`packaging/docker/base-images.json` with `resolved_at`, and the runtime layer
digest in `scripts/test-docker-packaging.sh` together. The `rust` image changes
only with the pinned Rust release; it compiles the Hub and none of its own files
reach the runtime image.

## Retain runtime evidence before cleanup

The next exact-export runtime must stage only the redacted files required by
`scripts/finalize-container-runtime-evidence.py`. Its `prepare` phase rejects a
missing or extra file, symlink, empty/oversized result, known secret-shaped
content, source mismatch, non-ARM64 image, unequal host/guest source manifest,
manifest digest/member-count mismatch, unsafe manifest path, or Compose model
that does not completion-order `volume-init`. The input must include the exact
uncompressed `source-archive.tar`; the harness reads its PAX commit, derives its
Git tree and file manifest, and compares its actual bytes and SHA-256 with
`source-archive.json`. Host and guest manifests use sorted
`<sha256>  <path>` lines relative to `source/` for every non-directory archive
member (a symlink hashes its link text). It copies only
that allowlist into a new owner-only bundle and records every relative path,
byte count and SHA-256 plus an aggregate manifest hash:

```sh
python3 scripts/finalize-container-runtime-evidence.py prepare \
  --input /absolute/redacted-pre-cleanup \
  --output /absolute/retained-evidence-bundle \
  --source-commit "$TESATLAS_HUB_SOURCE_COMMIT"
jq -e '.state == "READY_FOR_CLEANUP"' \
  /absolute/retained-evidence-bundle/manifest.json
```

The prepare manifest generates an `evidence_run_id` and copies the exact
`source_commit` and `cohort` object from the validated build summary. The cohort
identifies the Compose project, image ID, container names, network, volume, and
guest/host runtime roots through the exact keys `compose_project`, `image_id`,
`container_names`, `network_name`, `volume_name`, `guest_runtime_root`, and
`host_runtime_root`. Do not remove the image, cohort, guest root, or lock
unless the ready check passes. After cleanup, write the separate redacted
`cleanup.json` with the same `evidence_run_id`, `source_commit`, and complete
`cohort` object plus every required resource assertion true. Foreign-cohort or
partial cleanup cannot finalize the bundle. Retain the result with the review
receipt:

```sh
python3 scripts/finalize-container-runtime-evidence.py finalize \
  --bundle /absolute/retained-evidence-bundle \
  --cleanup /absolute/cleanup.json
jq -e '.state == "COMPLETE" and .contains_secrets == false' \
  /absolute/retained-evidence-bundle/manifest.json
```

The allowlist covers the exact source tar and matching host/guest manifests,
build/tooling summary, image inspect, binary/source/version readbacks, rendered
Compose model, volume permissions, process security, TLS positive/negative
results, pre/post-restart health/doctor/status, restart, database hash, and
cleanup. Case-insensitive structured credential keys, token assignments,
Bearer credentials, and private-key PEM headers are rejected. Private keys,
tokens, invitations, private configuration, raw
credentials, and unredacted logs must never enter its input.

## Current acceptance boundary

The checked-in packaging script validates immutable base references, absence of
runtime package-manager inputs, explicit copy/permission steps, mandatory
BuildKit epoch/source binding, the health command, adversarial sentinel
preservation, the rendered Compose dependency/security topology for the core
Hub, the history profile and the LAN overlay, and the file-ownership checker
against a fake Docker, without creating containers.

The Compose runs in [What is proven](#what-is-proven) used synthetic data only
(a two-car synthetic recorder database). They show the container healthy with
UID `10001:10001`, a read-only root filesystem, dropped capabilities and a
loopback publish, a history-only import of one selected car, and data kept
across restart and `down`/`up`. They do not show Fleet telemetry, live Tesla
collection, a phone pairing from a real LAN, upgrade, rollback or backup/restore
inside the container, or reproducible-archive equality. The first exact-export
ARM64 runtime attempt of the archive path was rejected after cleanup because its
raw evidence was not retained for independent inspection and its original
empty-volume handoff was unsafe. Those claims require the isolated runtime,
upgrade, recovery and consumer acceptance records described by the compatibility
plan.
