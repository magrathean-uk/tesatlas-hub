#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Runs the Hub's import and refresh tests that need a recorder database: every test under
# src/import/source_db marked #[ignore = "needs the disposable ... PostgreSQL fixture ..."],
# including the golden replay corpus, native imports and physical capture.
#
#   scripts/test-history-postgres.sh [PART_OF_A_TEST_NAME]
#   scripts/test-history-postgres.sh --find-postgres    # print the server tools it would use, and stop
#
# Starts a throwaway PostgreSQL server in a private temporary folder, loads the synthetic fixture of
# fixtures/history-recorder, gives every test a fresh copy of the database it expects, and removes
# everything at the end. Fails unless each marked test ran once and passed. Needs cargo and the
# PostgreSQL server tools (initdb, pg_ctl, psql); it does not run as root, because initdb refuses to.
#
# Env: PG_BIN   folder of the PostgreSQL server tools (default: pg_config, then the usual places)
#      TESATLAS_HUB_CHECKPOINT_TEST_LIMIT_MS   statement limit of the one test that needs a statement
#               to be cut off (default 150); lower it on a machine that finishes within the limit
set +x
set -euo pipefail

root=$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
fixture=$root/fixtures/history-recorder
die() { echo "test-history-postgres: $*" >&2; exit 1; }

find_postgres() {
    local folder
    [ "$(id -u)" != 0 ] || return 1
    for folder in "${PG_BIN:-}" "$(pg_config --bindir 2>/dev/null || true)" \
        /usr/lib/postgresql/*/bin /opt/homebrew/opt/postgresql@*/bin /usr/local/opt/postgresql@*/bin; do
        if [ -n "$folder" ] && [ -x "$folder/initdb" ] && [ -x "$folder/pg_ctl" ] && [ -x "$folder/psql" ]; then
            printf '%s\n' "$folder"
            return 0
        fi
    done
    return 1
}
pg_bin=$(find_postgres) \
    || { echo "test-history-postgres: needs the PostgreSQL server tools (set PG_BIN) and an account other than root" >&2; exit 69; }
if [ "${1:-}" = --find-postgres ]; then printf '%s\n' "$pg_bin"; exit 0; fi
[ "$#" -le 1 ] || die "usage: scripts/test-history-postgres.sh [PART_OF_A_TEST_NAME]"
only=${1:-}

umask 077
work=$(mktemp -d "${TMPDIR:-/tmp}/tesatlas-history-pg.XXXXXX")
work=$(CDPATH='' cd -- "$work" && pwd -P)
cleanup() {
    if [ -s "$work/data/postmaster.pid" ]; then
        "$pg_bin/pg_ctl" -D "$work/data" -m immediate -w stop >/dev/null 2>&1 || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

python3 -IB "$fixture/generate-schema.py" "$root" > "$work/schema.sql" \
    || die "could not regenerate the synthetic schema. Review the reader contract and generator."
cmp -s "$work/schema.sql" "$fixture/schema.sql" \
    || die "schema.sql differs from the reader contract. See fixtures/history-recorder/README.md before regenerating it."

# The marker selects the fixture template for tests that opt in to discovery.
marker='#\[ignore = "needs the disposable .*PostgreSQL fixture'
source_files=$(grep -rlE "$marker" "$root/src/import/source_db") || die "no test is marked for this fixture"
printf '%s\n' "$source_files" | while IFS= read -r file; do
    awk '
        /#\[ignore = "needs the disposable .*PostgreSQL fixture/ {
            kind = "two-car"
            if (/with the scale history/) kind = "scale"
            if (/with the sparse scale history/) kind = "sparse"
            if (/fixture server/) kind = "replay"
            if (/with the empty physical schema/) kind = "physical"
            if (/with the native corpus/) kind = "native"
            if (/with the bounded read schema/) kind = "bounded"
            if (/with a broken drive/) kind = "broken"
            next
        }
        kind != "" && /^[[:space:]]*(pub(\([a-z]+\))? )?(async )?fn / {
            sub(/^.*fn /, ""); sub(/[(<].*$/, "")
            print kind, $0
            kind = ""
        }
    ' "$file"
done > "$work/marked"
marked=$(grep -c . "$work/marked" || true)
[ "$marked" = "$(grep -rhE "$marker" "$root/src/import/source_db" | grep -c .)" ] \
    || die "a marked test has no function this script can read"

cd "$root"
cargo test --locked --lib -- --ignored --list > "$work/listed"
while read -r kind name; do
    case $name in *"$only"*) ;; *) continue ;; esac
    path=$(sed -n "s/^\(.*::$name\): test\$/\1/p" "$work/listed")
    [ "$(printf '%s\n' "$path" | grep -c .)" = 1 ] || die "the build does not list $name exactly once"
    printf '%s %s\n' "$kind" "$path"
done < "$work/marked" > "$work/tests"
expected=$(grep -c . "$work/tests" || true)
[ "$expected" -gt 0 ] || die "no marked test name holds: $only"

# The owner is reachable through the socket in this private folder only; the reader, which the
# Hub's code under test uses, comes over loopback TCP with a password.
unset PGHOST PGHOSTADDR PGPORT PGDATABASE PGUSER PGPASSWORD PGPASSFILE PGSERVICE PGSERVICEFILE PGOPTIONS
port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
socket=$work/s
[ "${#socket}" -le 85 ] || die "TMPDIR is too long for a PostgreSQL socket path"
mkdir "$socket"
"$pg_bin/initdb" -D "$work/data" --username=fixture_owner --auth-local=trust --auth-host=reject \
    --encoding=UTF8 --locale=C > "$work/initdb.log" 2>&1 || { cat "$work/initdb.log" >&2; die "initdb failed"; }
cat > "$work/data/pg_hba.conf" <<'HBA'
local all fixture_owner trust
host source_fixture fixture_reader 127.0.0.1/32 scram-sha-256
HBA
"$pg_bin/pg_ctl" -D "$work/data" -l "$work/postgres.log" -w start > /dev/null \
    -o "-h 127.0.0.1 -p $port -k $socket -c unix_socket_permissions=0700 -c timezone=UTC -c fsync=off -c autovacuum=off" \
    || { cat "$work/postgres.log" >&2; die "PostgreSQL did not start"; }
owner() { # DATABASE [psql argument...]
    local database=$1; shift
    PGOPTIONS='-c client_min_messages=warning' "$pg_bin/psql" -X -q -v ON_ERROR_STOP=1 -h "$socket" -p "$port" -U fixture_owner -d "$database" "$@"
}
# The seeds insist on a database called "recorder". The tests know the reader as fixture_reader.
owner postgres -c 'CREATE DATABASE recorder'
owner recorder -f "$fixture/schema.sql"
sed 's/tesatlas_reader/fixture_reader/g' "$fixture/reader-role.sql" | owner recorder
owner recorder <<'SQL'
ALTER ROLE fixture_reader PASSWORD 'fixture-password';
SQL
printf '%s\n' 'fixture-password' > "$work/reader-password"
if grep -q '^bounded ' "$work/tests"; then
    owner postgres -c 'CREATE DATABASE bounded_history TEMPLATE recorder'
fi
if grep -q '^physical ' "$work/tests"; then
    owner postgres -c 'CREATE DATABASE physical TEMPLATE recorder'
    owner physical -c 'TRUNCATE public.schema_migrations'
fi
if grep -qE '^(native|broken) ' "$work/tests"; then
    owner postgres -c 'CREATE DATABASE empty_history TEMPLATE recorder'
    owner recorder -f "$fixture/native-corpus.sql" -c 'VACUUM ANALYZE'
    owner postgres -c 'ALTER DATABASE recorder RENAME TO native_history' \
        -c 'ALTER DATABASE empty_history RENAME TO recorder'
fi
if grep -q '^broken ' "$work/tests"; then
    owner postgres -c 'CREATE DATABASE broken_history TEMPLATE native_history'
    owner broken_history <<'SQL'
INSERT INTO public.drives (id, car_id, start_date, start_km, start_position_id)
VALUES (1103, 1, '2026-12-01 13:10', 130.0, 1304);
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
VALUES (1304, 1, 1103, '2026-12-01 13:10', -38.022, -15.003, 130.0);
VACUUM ANALYZE;
SQL
fi
if grep -qE '^(two-car|replay|scale|sparse) ' "$work/tests"; then
    owner recorder -f "$fixture/two-car.sql" -c 'VACUUM ANALYZE'
    owner postgres -c 'CREATE DATABASE two_car TEMPLATE recorder'
fi
if grep -q '^sparse ' "$work/tests"; then
    owner recorder -v sparse=yes -f "$fixture/scale.sql" -c 'VACUUM ANALYZE'
    owner postgres -c 'ALTER DATABASE recorder RENAME TO sparse_history' \
        -c 'CREATE DATABASE recorder TEMPLATE two_car'
fi
if grep -q '^scale ' "$work/tests"; then
    owner recorder -f "$fixture/scale.sql" -c 'VACUUM ANALYZE'
fi

export TESATLAS_HUB_W07_TEST_SOURCE="postgresql://fixture_reader@127.0.0.1:$port/source_fixture"
export TESATLAS_HUB_W07_TEST_SOCKET="$socket"
export TESATLAS_HUB_TEST_POSTGRES_URL="$TESATLAS_HUB_W07_TEST_SOURCE"
export TESATLAS_HUB_TEST_POSTGRES_PASSWORD_FILE="$work/reader-password"
unset TESATLAS_HUB_TEST_POSTGRES_CREDENTIALS_DIRECTORY
echo "test-history-postgres: $expected of $marked marked tests"
passed=0
failed=
while read -r kind path <&3; do
    case $kind in scale) template=recorder ;; sparse) template=sparse_history ;; physical) template=physical ;; native) template=native_history ;; broken) template=broken_history ;; bounded) template=bounded_history ;; *) template=two_car ;; esac
    owner postgres -c 'DROP DATABASE IF EXISTS source_fixture WITH (FORCE)' \
        -c "CREATE DATABASE source_fixture TEMPLATE $template"
    status=0
    if [ "$kind" = physical ]; then
        TESATLAS_HUB_PHYSICAL_CAPTURE_TEST_POSTGRES_URL="$TESATLAS_HUB_W07_TEST_SOURCE" \
        TESATLAS_HUB_PHYSICAL_CAPTURE_TEST_POSTGRES_ADMIN_URL="postgresql://fixture_owner@/source_fixture?host=$socket&port=$port" \
            cargo test --locked --lib -- --ignored --exact "$path" > "$work/test.log" 2>&1 || status=$?
    elif [ "$kind" = bounded ]; then
        TESATLAS_HUB_BOUNDED_READ_TEST_POSTGRES_URL="postgresql://fixture_reader:fixture-password@127.0.0.1:$port/source_fixture" \
            cargo test --locked --lib -- --ignored --exact "$path" > "$work/test.log" 2>&1 || status=$?
    elif [ "$kind" = broken ]; then
        TESATLAS_HUB_TEST_EXPECTED_POSITIONS=4 TESATLAS_HUB_TEST_EXPECTED_BROKEN_DRIVES=2 \
        TESATLAS_HUB_TEST_EXPECTED_COMPLETED_DRIVES=1 \
            cargo test --locked --lib -- --ignored --exact "$path" > "$work/test.log" 2>&1 || status=$?
    else
        cargo test --locked --lib -- --ignored --exact "$path" > "$work/test.log" 2>&1 || status=$?
    fi
    # A filter that matches nothing also exits 0, so the counts decide.
    if [ "$status" = 0 ] && grep -qx 'running 1 test' "$work/test.log" \
        && grep -q '^test result: ok\. 1 passed; 0 failed; 0 ignored;' "$work/test.log"; then
        passed=$((passed + 1))
        echo "PASS $path"
    else
        failed="$failed $path"
        if [ "$kind" = bounded ]; then
            # Panic lines can include paths and arbitrary values. Match only, then print fixed text.
            if grep -Fq 'the live test passed its 60s limit' "$work/test.log"; then
                echo 'The bounded read test exceeded its 60 second limit. Investigate a stalled read or database connection.'
            fi
            if grep -Fq 'connecting to the throwaway PostgreSQL server timed out' "$work/test.log"; then
                echo 'The connection to the throwaway PostgreSQL server timed out. Check the fixture server.'
            fi
            if grep -Fq 'connect to the throwaway PostgreSQL server' "$work/test.log"; then
                echo 'The connection to the throwaway PostgreSQL server failed. Check the fixture server and reader access.'
            fi
            if grep -Fq 'the server is still producing rows after the read went over its budget' "$work/test.log"; then
                echo 'The server was still producing rows after the read exceeded its budget. Check cancellation.'
            fi
            if grep -Fq 'the series cannot end inside a ten row budget' "$work/test.log"; then
                echo 'The series ended within the ten row budget. Check budget enforcement and the fixture.'
            fi
            if grep -Fq "the refused read's backend did not exit" "$work/test.log"; then
                echo 'The refused read backend did not exit. Check connection cleanup.'
            fi
            if ! grep -qx 'running 1 test' "$work/test.log"; then
                echo 'The command did not report running one test. Check compilation and test discovery.'
            fi
            echo "The bounded test command exited with status $status. Check the fixture and test assertions if no specific cause is reported."
            echo "Test output withheld because it may contain the private fixture URL."
        else
            cat "$work/test.log"
        fi
        echo "FAIL $path"
    fi
done 3< "$work/tests"
echo "test-history-postgres: $passed of $expected passed"
if [ -n "$failed" ] || [ "$passed" != "$expected" ]; then
    printf 'failed: %s\n' $failed
    exit 1
fi
