#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

# Checks the bind-mounted files exactly as the Hub's container user (10001:10001)
# sees them, because the Hub refuses a configuration, TLS key or password file
# that user does not own with private modes. The host id that maps to container
# uid 10001 differs on a stock Docker host (10001) and a userns-remap host, so it
# is measured with a throwaway container, never assumed.
#
#   check-host-files.sh [core|history] [--apply]
#
# Without --apply it prints the exact chown/chmod commands for anything wrong.
# With --apply it runs them (through sudo unless already root) and checks again.
# Run it from the repository root after `docker compose build hub`.

profile=core
apply=0
for argument in "$@"; do
    case "$argument" in
        core | history) profile=$argument ;;
        --apply) apply=1 ;;
        *) echo "usage: check-host-files.sh [core|history] [--apply]" >&2; exit 2 ;;
    esac
done

image=tesatlas-hub:local
docker image inspect "$image" >/dev/null 2>&1 || {
    echo "image $image not found: run 'docker compose build hub' first" >&2
    exit 1
}

# kind: cfg = file the Hub may read when owned by 10001 or root, no group/other write
#       key = file owned by 10001 only, no group/other access (TLS key, password)
#       dir = directory owned by 10001 only, no group/other write
if [ "$profile" = core ]; then
    service=hub
    compose="docker compose"
    entries="cfg:config.toml:/etc/tesatlas-hub/config.toml
dir:tls:/etc/tesatlas-hub/tls
cfg:tls/server.pem:/etc/tesatlas-hub/tls/server.pem
key:tls/server-key.pem:/etc/tesatlas-hub/tls/server-key.pem
cfg:tls/ca.pem:/etc/tesatlas-hub/tls/ca.pem"
else
    service=hub-history
    compose="docker compose --profile history"
    config=${TESATLAS_HUB_HISTORY_CONFIG:-./secrets/history-config.toml}
    secret=${TESATLAS_RECORDER_PASSWORD_FILE:-./secrets/recorder-password}
    entries="cfg:$config:/etc/tesatlas-hub/config.toml
key:$secret:/run/secrets/recorder-password"
fi

missing=0
for entry in $entries; do
    host_path=$(printf '%s' "$entry" | cut -d: -f2)
    # A file inside a directory this account can no longer enter (already handed
    # to the container user) is judged by the container's own view below.
    [ -x "$(dirname "$host_path")" ] || continue
    [ -e "$host_path" ] || { echo "missing: $host_path" >&2; missing=1; }
done
[ "$missing" -eq 0 ] || exit 1

probe=$(mktemp -d)
trap 'rm -f "$probe/owner"; rmdir "$probe" 2>/dev/null || true' EXIT HUP INT TERM
chmod 0777 "$probe"
docker run --rm --network none --user 10001:10001 --read-only --cap-drop ALL \
    --security-opt no-new-privileges:true -v "$probe:/probe" \
    --entrypoint /bin/sh "$image" -c ': > /probe/owner'
host_owner=$(stat -c '%u:%g' "$probe/owner" 2>/dev/null || stat -f '%u:%g' "$probe/owner")
echo "container user 10001:10001 is host $host_owner on this Docker host"

check() {
    problems=
    container_paths=$(printf '%s\n' "$entries" | cut -d: -f3)
    # One stat per path: a path inside a directory the container user cannot
    # enter reports "unreadable" instead of stopping the check.
    # shellcheck disable=SC2086
    seen=$($compose run --rm --no-deps -T --entrypoint /bin/sh "$service" -c \
        'for path; do /usr/bin/stat -c "%n %u %a" "$path" 2>/dev/null || echo "$path ? 000"; done' \
        sh $container_paths)
    for entry in $entries; do
        kind=$(printf '%s' "$entry" | cut -d: -f1)
        host_path=$(printf '%s' "$entry" | cut -d: -f2)
        container_path=$(printf '%s' "$entry" | cut -d: -f3)
        line=$(printf '%s\n' "$seen" | grep -F "$container_path " | head -n 1)
        owner=$(printf '%s' "$line" | cut -d' ' -f2)
        mode=$(printf '%s' "$line" | cut -d' ' -f3)
        good=0
        case "$kind" in
            cfg) { [ "$owner" = 10001 ] || [ "$owner" = 0 ]; } && [ $((0$mode & 022)) -eq 0 ] && good=1 ;;
            key) [ "$owner" = 10001 ] && [ $((0$mode & 077)) -eq 0 ] && good=1 ;;
            dir) [ "$owner" = 10001 ] && [ $((0$mode & 022)) -eq 0 ] && good=1 ;;
        esac
        if [ "$good" -eq 1 ]; then
            echo "ok    $host_path (container sees uid $owner mode $mode)"
        else
            echo "BAD   $host_path (container sees uid $owner mode $mode; '?' means missing or unreadable)"
            case "$kind" in
                cfg) fix="chown $host_owner $host_path && chmod 0644 $host_path" ;;
                key) fix="chown $host_owner $host_path && chmod 0600 $host_path" ;;
                dir) fix="chown $host_owner $host_path && chmod 0700 $host_path" ;;
            esac
            problems="$problems
$fix"
        fi
    done
}

check
[ -n "$problems" ] || exit 0
if [ "$apply" -eq 0 ]; then
    echo "fix with (or rerun with --apply):" >&2
    printf '%s\n' "$problems" | while IFS= read -r command; do
        [ -n "$command" ] && echo "  sudo sh -c '$command'" >&2
    done
    exit 1
fi
printf '%s\n' "$problems" | while IFS= read -r command; do
    [ -n "$command" ] || continue
    if [ "$(id -u)" -eq 0 ]; then sh -c "$command"; else sudo sh -c "$command"; fi
done
check
[ -z "$problems" ]
