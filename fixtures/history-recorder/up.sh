#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Synthetic recorder for Tesatlas Hub history-only imports: one PostgreSQL
# server holding the two-car fixture, a SELECT-only reader role and, on
# request, TLS from a private CA. The server is a Docker container or, with
# --native, a throwaway server of this account with the installed PostgreSQL tools.
#
#   up.sh [up] [options]      start it, load the fixture, print the source-check JSON
#   up.sh advance [1|2]       1: close the open drives and add one charge per car (default);
#                             2: add one more completed drive and charge per car
#   up.sh tls on|off          switch the server's TLS (a configuration reload)
#   up.sh psql [ARG...]       psql as the database owner, for a test that changes the recorder
#   up.sh reader-psql [ARG...]  psql as the reader role
#   up.sh env                 print the connection settings again
#   up.sh down                remove the container and the state directory (only a container
#                             with the fixture label and a state folder with the marker file;
#                             anything else is refused, and so is `up` over it)
#
# Options (up): --name N (default tesatlas-history-recorder), --port P (55432),
#   --bind ADDR (127.0.0.1, the host address the port is published on),
#   --host H (address clients use; default --bind), --san LIST (comma-separated
#   IPs and names for the server certificate; default: --host plus localhost),
#   --scale (also load the 125,849-row scale data), --image I (postgres:16),
#   --native (no Docker, on 127.0.0.1 only; also the default of the other commands for a native
#   state folder), --hub PATH (a tesatlas-hub binary to run source-check; else $HUB, then
#   tesatlas-hub on PATH; "none" skips it), --state DIR.
#
# psql and reader-psql take --name and --state from FIXTURE_NAME and FIXTURE_STATE,
# because everything after them belongs to psql.
#
# Needs openssl, and docker or the PostgreSQL server tools (PG_BIN names their
# folder). Everything is synthetic: no household data.
set -euo pipefail

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
name=${FIXTURE_NAME:-tesatlas-history-recorder}
port=55432
bind=127.0.0.1
host=
san=
image=postgres:16
scale=0
hub=${HUB:-}
state=${FIXTURE_STATE:-}
native=0
db=recorder
owner=fixture_owner
reader=tesatlas_reader
car=101

die() { echo "up.sh: $*" >&2; exit 1; }

cmd=up
if [ "$#" -gt 0 ]; then
    case "$1" in
        up|advance|tls|env|down|psql|reader-psql) cmd=$1; shift ;;
    esac
fi
tls_arg=
advance_step=1
if [ "$cmd" = advance ] && [ "$#" -ge 1 ] && [ "${1#--}" = "$1" ]; then advance_step=$1; shift; fi
if [ "$cmd" = tls ]; then
    [ "$#" -ge 1 ] || die "usage: up.sh tls on|off"
    tls_arg=$1; shift
fi
while [ "$#" -gt 0 ]; do
    case "$cmd" in psql|reader-psql) break ;; esac
    case "$1" in
        --native) native=1; shift ;;
        --name) name=$2; shift 2 ;;
        --port) port=$2; shift 2 ;;
        --bind) bind=$2; shift 2 ;;
        --host) host=$2; shift 2 ;;
        --san) san=$2; shift 2 ;;
        --image) image=$2; shift 2 ;;
        --scale) scale=1; shift ;;
        --hub) hub=$2; shift 2 ;;
        --state) state=$2; shift 2 ;;
        *) die "unknown argument: $1" ;;
    esac
done
[ -n "$host" ] || host=$bind
[ -n "$san" ] || san="$host,localhost"
[ -n "$state" ] || state=${TMPDIR:-/tmp}/$name.state
[ ! -f "$state/native" ] || native=1
if [ "$native" = 1 ]; then
    pg_bin=$("$here/../../scripts/test-history-postgres.sh" --find-postgres)
else
    command -v docker >/dev/null 2>&1 || die "docker is required (or --native with the PostgreSQL server tools)"
fi

# `up` and `down` delete a state folder and remove a container by the names the
# caller gave. They touch only what this script made: a state folder holding the
# marker file, and a container carrying the fixture label.
fixture_marker=.tesatlas-history-recorder-fixture
fixture_label=tesatlas.fixture
fixture_label_value=history-recorder

refuse_foreign_fixture() {
    local label
    if [ "$native" = 0 ] && label=$(docker inspect -f "{{index .Config.Labels \"$fixture_label\"}}" "$name" 2>/dev/null); then
        [ "$label" = "$fixture_label_value" ] \
            || die "refusing to remove container $name: it has no $fixture_label=$fixture_label_value label, so it is not a recorder fixture"
    fi
    if [ -e "$state" ] || [ -L "$state" ]; then
        { [ -d "$state" ] && [ ! -L "$state" ] && [ -f "$state/$fixture_marker" ]; } \
            || die "refusing to delete $state: it has no $fixture_marker file, so it is not a recorder fixture state folder (remove it yourself if it is)"
    fi
}

# The owner comes in through the server's own socket, the reader over TCP with its password.
psql_owner() {
    if [ "$native" = 1 ]; then
        "$pg_bin/psql" -X -q -v ON_ERROR_STOP=1 -h "$state" -p "$(cat "$state/native")" -U "$owner" -d "$db" "$@"
    else
        docker exec -i "$name" psql -X -q -v ON_ERROR_STOP=1 -U "$owner" -d "$db" "$@"
    fi
}
psql_reader() {
    local password; password=$(cat "$state/reader-password")
    if [ "$native" = 1 ]; then
        PGPASSWORD=$password "$pg_bin/psql" -X -At -h 127.0.0.1 -p "$(cat "$state/native")" -U "$reader" -d "$db" "$@"
    else
        docker exec -i -e PGPASSWORD="$password" "$name" psql -X -At -h 127.0.0.1 -U "$reader" -d "$db" "$@"
    fi
}
stop_server() {
    if [ "$native" = 1 ]; then
        [ ! -s "$state/data/postmaster.pid" ] || "$pg_bin/pg_ctl" -D "$state/data" -m immediate -w stop >/dev/null 2>&1 || true
    else
        docker rm -f "$name" >/dev/null 2>&1 || true
    fi
}

write_env() {
    cat > "$state/connection.env" <<EOF
SOURCE_URL=postgresql://$reader@$host:$port/$db
SOURCE_URL_VERIFY_FULL=postgresql://$reader@$host:$port/$db?sslmode=verify-full
PASSWORD_FILE=$state/reader-password
CA_FILE=$state/ca.crt
CAR_ID=$car
EOF
    cat "$state/connection.env"
}

make_tls() {
    # A private CA and a server certificate whose names are the --san entries.
    local altnames="" entry
    for entry in ${san//,/ }; do
        case "$entry" in
            *[!0-9.]*) altnames="$altnames${altnames:+,}DNS:$entry" ;;
            *) altnames="$altnames${altnames:+,}IP:$entry" ;;
        esac
    done
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 30 \
        -subj "/CN=Tesatlas fixture CA" -keyout "$state/ca.key" -out "$state/ca.crt" 2>/dev/null
    openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
        -subj "/CN=recorder fixture" -keyout "$state/server.key" -out "$state/server.csr" 2>/dev/null
    printf 'subjectAltName=%s\nextendedKeyUsage=serverAuth\n' "$altnames" > "$state/server.ext"
    openssl x509 -req -in "$state/server.csr" -CA "$state/ca.crt" -CAkey "$state/ca.key" \
        -CAcreateserial -days 30 -extfile "$state/server.ext" -out "$state/server.crt" 2>/dev/null
    chmod 0600 "$state"/*.key
    # Only the server's own pair goes into the container.
    mkdir "$state/tls-server"
    cp "$state/server.key" "$state/server.crt" "$state/tls-server/"
}

case "$cmd" in
down)
    refuse_foreign_fixture
    stop_server
    rm -rf "$state"
    echo "up.sh: removed $name and $state"
    exit 0
    ;;
advance)
    case "$advance_step" in
        1) psql_owner < "$here/two-car-advance.sql"
           echo "up.sh: advanced: drive 1102 closed, charge 1202 added (car 202 likewise)" ;;
        2) psql_owner < "$here/two-car-advance-2.sql"
           echo "up.sh: advanced again: drive 1103 and charge 1203 added (car 202 likewise)" ;;
        *) die "usage: up.sh advance [1|2]" ;;
    esac
    exit 0
    ;;
tls)
    case "$tls_arg" in on|off) ;; *) die "usage: up.sh tls on|off" ;; esac
    psql_owner -c "ALTER SYSTEM SET ssl = '$tls_arg'" -c "SELECT pg_reload_conf()" >/dev/null
    for _ in $(seq 20); do
        [ "$(psql_owner -At -c 'SHOW ssl')" = "$tls_arg" ] && { echo "up.sh: TLS $tls_arg"; exit 0; }
        sleep 0.5
    done
    die "the server did not switch TLS $tls_arg"
    ;;
psql) psql_owner "$@"; exit ;;
reader-psql) psql_reader "$@"; exit ;;
env)
    [ -f "$state/connection.env" ] || die "no state in $state; run up.sh first"
    cat "$state/connection.env"
    exit 0
    ;;
esac

command -v openssl >/dev/null 2>&1 || die "openssl is required"
# The server's own access rules admit loopback clients only, so another address would answer nobody.
[ "$native" = 0 ] || [ "$bind" = 127.0.0.1 ] || die "--native serves 127.0.0.1 only, not $bind; use Docker for another address"
refuse_foreign_fixture
stop_server
rm -rf "$state"
(umask 077 && mkdir -p "$state" && : > "$state/$fixture_marker")
make_tls
random_secret() { head -c 24 /dev/urandom | od -An -tx1 | tr -d ' \n'; }
(umask 077 && random_secret > "$state/reader-password" && printf '\n' >> "$state/reader-password")
owner_password=$(random_secret)
(umask 077 && printf '%s\n' "$owner_password" > "$state/owner-password")

# TLS is configured but off (the server default; ssl must not be set on this command
# line, which would override "up.sh tls on"): the server first behaves as a plain private-network
# recorder, and "up.sh tls on" turns on verified TLS without a restart. The key
# is copied into the container, so it belongs to the postgres user whoever runs
# this and whatever the Docker user mapping is.
start_container() {
    docker create --name "$name" --label "$fixture_label=$fixture_label_value" \
    -e POSTGRES_USER="$owner" -e POSTGRES_PASSWORD="$owner_password" -e POSTGRES_DB="$db" \
    -p "$bind:$port:5432" --entrypoint bash "$image" -c '
        install -d -o postgres -g postgres -m 0700 /pgtls &&
        install -o postgres -g postgres -m 0600 /tls-src/server.key /pgtls/server.key &&
        install -o postgres -g postgres -m 0644 /tls-src/server.crt /pgtls/server.crt &&
        exec docker-entrypoint.sh postgres \
            -c ssl_cert_file=/pgtls/server.crt -c ssl_key_file=/pgtls/server.key' >/dev/null
    docker cp "$state/tls-server" "$name:/tls-src"
    docker start "$name" >/dev/null
    trap 'echo "up.sh: failed; the container log follows" >&2; docker logs --tail 20 "$name" >&2 || true' ERR
    for _ in $(seq 120); do
        docker exec "$name" pg_isready -h 127.0.0.1 -U "$owner" -d "$db" >/dev/null 2>&1 && break
        sleep 1
    done
    docker exec "$name" pg_isready -h 127.0.0.1 -U "$owner" -d "$db" >/dev/null 2>&1 || die "PostgreSQL did not come up"
}
# The same server without Docker: TLS set up but off, both roles over TCP with a password.
start_native() {
    [ "${#state}" -le 85 ] || die "the state folder's path is too long for a PostgreSQL socket: $state"
    echo "$port" > "$state/native"
    "$pg_bin/initdb" -D "$state/data" --username="$owner" --auth-local=trust --auth-host=scram-sha-256 \
        --encoding=UTF8 --locale=C --pwfile="$state/owner-password" > "$state/initdb.log" 2>&1 \
        || { cat "$state/initdb.log" >&2; die "initdb failed"; }
    "$pg_bin/pg_ctl" -D "$state/data" -l "$state/postgres.log" -w start >/dev/null \
        -o "-h $bind -p $port -k $state -c unix_socket_permissions=0700 -c timezone=UTC -c fsync=off -c ssl_cert_file=$state/server.crt -c ssl_key_file=$state/server.key" \
        || { cat "$state/postgres.log" >&2; die "PostgreSQL did not start"; }
    "$pg_bin/psql" -X -q -h "$state" -p "$port" -U "$owner" -d postgres -c "CREATE DATABASE $db"
}
if [ "$native" = 1 ]; then start_native; else start_container; fi

psql_owner < "$here/schema.sql"
psql_owner < "$here/two-car.sql"
if [ "$scale" = 1 ]; then psql_owner < "$here/scale.sql"; fi
psql_owner < "$here/reader-role.sql"
reader_password=$(cat "$state/reader-password")
printf "ALTER ROLE %s PASSWORD '%s';\n" "$reader" "$reader_password" | psql_owner
trap - ERR

echo "up.sh: $name is up on $bind:$port (TLS off; \"up.sh tls on\" enables it)"
write_env

if [ -z "$hub" ]; then hub=$(command -v tesatlas-hub || true); fi
if [ -z "$hub" ] || [ ! -x "$hub" ]; then
    echo "up.sh: no tesatlas-hub binary given (--hub PATH or HUB=PATH); skipping source-check" >&2
    exit 0
fi
# source-check reads no configuration of its own to write; a throwaway
# history-only one keeps the run off the host's real files.
config=$state/source-check-config.toml
cat > "$config" <<EOF
data_dir = "$state/hub-data"
bind = "127.0.0.1:18080"

[collector.legacy_auth]
enabled = false

[import_source]
mode = "history-only"
EOF
# The guest may reach the host through a guest-only gateway address.
# Probe the local listener from here and leave the guest URL unchanged.
check_host=$host
if [ "$bind" = 127.0.0.1 ]; then check_host=$bind; fi
echo "up.sh: source-check for car $car:"
"$hub" --config "$config" source-check \
    --source "postgresql://$reader@$check_host:$port/$db" --car-id "$car" \
    --postgres-password-file "$state/reader-password" --accept-schema-evidence
