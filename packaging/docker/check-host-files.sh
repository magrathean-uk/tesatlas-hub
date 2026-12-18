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
tab=$(printf '\t')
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
#       leaf = server certificate owned by 10001, no group/other write
#       key = file owned by 10001 only, no group/other access (TLS key, password)
#       dir = directory owned by 10001 only, no group/other write
if [ "$profile" = core ]; then
    service=hub
    compose="docker compose"
    entries="cfg:config.toml:/etc/tesatlas-hub/config.toml
dir:tls:/etc/tesatlas-hub/tls
leaf:tls/server.pem:/etc/tesatlas-hub/tls/server.pem
key:tls/server-key.pem:/etc/tesatlas-hub/tls/server-key.pem
cfg:tls/ca.pem:/etc/tesatlas-hub/tls/ca.pem"
else
    service=hub-history
    compose="docker compose --profile history"
    config=${TESATLAS_HUB_HISTORY_CONFIG:-./secrets/history-config.toml}
    secret=${TESATLAS_RECORDER_PASSWORD_FILE:-./secrets/recorder-password}
    # A path is one field of a colon-separated line, and a line is one entry.
    for operator_path in "$config" "$secret"; do
        if [ "$(printf '%s' "$operator_path" | wc -l)" -ne 0 ]; then
            echo "check-host-files.sh: a path may not contain a newline" >&2
            exit 2
        fi
        case "$operator_path" in
            *:* | *"$tab"*)
                echo "check-host-files.sh: a path may not contain a colon or tab: $operator_path" >&2
                exit 2 ;;
        esac
    done
    # A path that starts with a dash is never read as an option.
    case "$config" in -*) config=./$config ;; esac
    case "$secret" in -*) secret=./$secret ;; esac
    entries="cfg:$config:/etc/tesatlas-hub/config.toml
key:$secret:/run/secrets/recorder-password"
fi

# Quote a path for printing as a shell word, only when it needs it.
shell_quote() {
    case "$1" in
        '' | *[!A-Za-z0-9_./-]*)
            printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")" ;;
        *) printf '%s' "$1" ;;
    esac
}

missing=0
# Entries are read a line at a time, never split on spaces, so a path with
# spaces stays one path.
while IFS= read -r entry; do
    host_path=$(printf '%s' "$entry" | cut -d: -f2)
    # A file inside a directory this account can no longer enter (already handed
    # to the container user) is judged by the container's own view below.
    [ -x "$(dirname "$host_path")" ] || continue
    [ -e "$host_path" ] || { echo "missing: $host_path" >&2; missing=1; }
done <<EOF
$entries
EOF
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
    # Stat can succeed even when the service cannot read a root-owned file.
    # Check access as the service user, including search permission on tls/.
    # shellcheck disable=SC2086
    seen=$($compose run --rm --no-deps -T --entrypoint /bin/sh "$service" -c \
        'for path; do
            access=denied
            if [ "$path" = /etc/tesatlas-hub/tls ]; then
                if [ -d "$path" ] && [ -x "$path" ]; then access=ok; fi
            elif [ -f "$path" ] && [ -r "$path" ]; then
                access=ok
            fi
            /usr/bin/stat -c "%n %u %a $access" "$path" 2>/dev/null || echo "$path ? 000 denied"
        done' \
        sh $container_paths)
    while IFS= read -r entry; do
        kind=$(printf '%s' "$entry" | cut -d: -f1)
        host_path=$(printf '%s' "$entry" | cut -d: -f2)
        container_path=$(printf '%s' "$entry" | cut -d: -f3)
        line=$(printf '%s\n' "$seen" | grep -F "$container_path " | head -n 1)
        owner=$(printf '%s' "$line" | cut -d' ' -f2)
        mode=$(printf '%s' "$line" | cut -d' ' -f3)
        access=$(printf '%s\n' "$line" | cut -d' ' -f4)
        good=0
        case "$kind" in
            cfg) { [ "$owner" = 10001 ] || [ "$owner" = 0 ]; } && [ $((0$mode & 022)) -eq 0 ] && good=1 ;;
            key) [ "$owner" = 10001 ] && [ $((0$mode & 077)) -eq 0 ] && good=1 ;;
            leaf|dir) [ "$owner" = 10001 ] && [ $((0$mode & 022)) -eq 0 ] && good=1 ;;
        esac
        if [ "$good" -eq 1 ] && [ "$access" = ok ]; then
            echo "ok    $host_path (container sees uid $owner mode $mode)"
        else
            echo "BAD   $host_path (container sees uid $owner mode $mode, access ${access:-unknown})"
            case "$kind" in
                leaf) fix_mode=0644 ;;
                cfg|key) fix_mode=0600 ;;
                dir) fix_mode=0700 ;;
            esac
            # One record per path: the mode, a tab, the path.
            problems="$problems$fix_mode$tab$host_path
"
        fi
    done <<EOF
$entries
EOF
}

# Run as root, through sudo unless already root. The path is an argument, never
# part of a command string.
as_root() {
    if [ "$(id -u)" -eq 0 ]; then "$@"; else sudo "$@"; fi
}

check
[ -n "$problems" ] || exit 0
if [ "$apply" -eq 0 ]; then
    echo "fix with (or rerun with --apply):" >&2
    printf '%s' "$problems" | while IFS="$tab" read -r fix_mode fix_path; do
        [ -n "$fix_path" ] || continue
        quoted=$(shell_quote "$fix_path")
        echo "  sudo chown $host_owner $quoted && sudo chmod $fix_mode $quoted" >&2
    done
    exit 1
fi
printf '%s' "$problems" | while IFS="$tab" read -r fix_mode fix_path; do
    [ -n "$fix_path" ] || continue
    as_root chown "$host_owner" "$fix_path"
    as_root chmod "$fix_mode" "$fix_path"
done
check
[ -z "$problems" ]
