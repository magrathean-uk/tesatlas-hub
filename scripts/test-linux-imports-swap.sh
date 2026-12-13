#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# The package's postinst runs as root inside a folder the service account owns.
# This checks that the account cannot use that to make root change something
# else: the `imports` folder is swapped for a link to a root-owned folder at the
# moment postinst first acts on it, and that folder must come out untouched.
#
#   scripts/test-linux-imports-swap.sh            # runs itself in a Debian 13 container
#
# The checks need root, the real runuser and a throwaway root filesystem, so
# they only run inside the disposable container this script starts (or one that
# sets TESATLAS_SWAP_TEST_DISPOSABLE=1 itself). Needs docker on the host.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)

if [ "${TESATLAS_SWAP_TEST_DISPOSABLE:-}" != 1 ]; then
    command -v docker >/dev/null 2>&1 || { echo "test-linux-imports-swap: docker is required" >&2; exit 69; }
    image=${TESATLAS_SWAP_TEST_IMAGE:-debian:13}
    exec docker run --rm -e TESATLAS_SWAP_TEST_DISPOSABLE=1 -v "$root:/src:ro" "$image" \
        sh /src/scripts/test-linux-imports-swap.sh
fi

fail() {
    echo "test-linux-imports-swap: $*" >&2
    exit 1
}
[ "$(id -u)" = 0 ] || fail 'must run as root in a disposable container'
[ -x /usr/sbin/runuser ] || fail 'runuser is missing'

work=/var/lib/tesatlas-swap-test
data_dir=$work/data
victim=/srv/tesatlas-swap-victim
shim_dir=/opt/tesatlas-swap-shims
real_path=$PATH
postinst=$root/packaging/linux/postinst
[ -f "$postinst" ] || fail "postinst not found at $postinst"

# The service account, as the package leaves it.
if ! getent passwd tesatlas >/dev/null 2>&1; then
    useradd --system --user-group --home-dir /var/lib/tesatlas-hub --no-create-home \
        --shell /usr/sbin/nologin tesatlas
fi
mkdir -p "$work" "$shim_dir"

# Every command postinst could use on `imports` goes through a shim that, once,
# before the real command runs, swaps `imports` for a link to the victim as the
# service account: exactly what that account can do between postinst's check
# and its change.
cat > "$shim_dir/swap" <<'SWAP'
#!/bin/sh
# usage: swap COMMAND ARGS...   (swaps once, when an argument names imports)
command_name=$1
shift
for argument in "$@"; do
    case "$argument" in
        */imports)
            if [ ! -e "$SWAP_DONE" ]; then
                : > "$SWAP_DONE"
                /usr/sbin/runuser -u tesatlas -- sh -c 'rm -rf "$1" && ln -s "$2" "$1"' sh "$argument" "$SWAP_VICTIM"
            fi
            ;;
    esac
done
PATH=$SWAP_REAL_PATH
export PATH
exec "$command_name" "$@"
SWAP
chmod 0755 "$shim_dir/swap"
for command_name in install chown chmod mkdir; do
    printf '%s\n' '#!/bin/sh' "exec $shim_dir/swap $command_name \"\$@\"" > "$shim_dir/$command_name"
    chmod 0755 "$shim_dir/$command_name"
done
printf '%s\n' '#!/bin/sh' "exec $shim_dir/swap /usr/sbin/runuser \"\$@\"" > "$shim_dir/runuser"
chmod 0755 "$shim_dir/runuser"

victim_state() {
    stat -c '%U:%G %a' "$victim"
}

run_postinst() {
    SWAP_DONE=$work/swap-done SWAP_VICTIM=$victim SWAP_REAL_PATH=$real_path \
        PATH="$shim_dir:$real_path" \
        TESATLAS_HUB_RUNUSER="$shim_dir/runuser" \
        TESATLAS_HUB_DATA_DIR="$data_dir" \
        TESATLAS_HUB_CONFIG=$work/no-config.toml \
        sh "$postinst" configure ''
}

for start in tightens-existing creates-missing; do
    rm -rf "$data_dir" "$victim" "$work/swap-done"
    mkdir -p "$victim"
    chown root:root "$victim"
    chmod 0755 "$victim"
    : > "$victim/precious"
    before=$(victim_state)
    [ "$before" = 'root:root 755' ] || fail "victim set-up is $before"
    if [ "$start" = tightens-existing ]; then
        mkdir -p "$data_dir"
        chown tesatlas:tesatlas "$data_dir"
        chmod 0700 "$data_dir"
        /usr/sbin/runuser -u tesatlas -- mkdir -m 0755 "$data_dir/imports"
    fi
    status=0
    run_postinst >"$work/output" 2>&1 || status=$?
    after=$(victim_state)
    [ "$after" = "$before" ] \
        || fail "$start: a swapped link made root change the victim from '$before' to '$after'"
    [ -e "$work/swap-done" ] || fail "$start: the swap never happened, the test proves nothing"
    [ -L "$data_dir/imports" ] || fail "$start: imports is not the swapped link"
    [ "$status" -eq 0 ] || { sed -n '1,20p' "$work/output" >&2; fail "$start: postinst exited $status after a swap"; }
    echo "ok: $start: victim stays $after, postinst exit $status"
done

# Without a swap, postinst still makes the folder private and owned by the account.
rm -rf "$data_dir" "$work/swap-done"
: > "$work/swap-done"
run_postinst >"$work/output" 2>&1 || { sed -n '1,20p' "$work/output" >&2; fail 'plain run failed'; }
[ "$(stat -c '%U:%G %a' "$data_dir/imports")" = 'tesatlas:tesatlas 700' ] \
    || fail "imports is $(stat -c '%U:%G %a' "$data_dir/imports") without a swap"
/usr/sbin/runuser -u tesatlas -- chmod 0755 "$data_dir/imports"
chown root:root "$data_dir/imports"
run_postinst >"$work/output" 2>&1 || fail 'plain rerun failed'
[ "$(stat -c '%U:%G %a' "$data_dir/imports")" = 'tesatlas:tesatlas 700' ] \
    || fail "a root-owned open imports folder became $(stat -c '%U:%G %a' "$data_dir/imports")"
echo 'ok: imports is tesatlas 0700 without a swap, including a root-owned 0755 one'
