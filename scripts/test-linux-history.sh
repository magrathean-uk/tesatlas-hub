#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2317,SC2329,SC2016,SC2034
# (the checks run through eval and heredocs whose text is meant for the guest shell)
# Linux journey test for the recorder-backed (history-only) Hub, on a fresh Debian 13 guest.
#
#   scripts/test-linux-history.sh <tesatlas-hub_*.deb> <amd64|arm64>
#
# Boots a throwaway Debian 13 guest (scripts/vm/vm.sh, QEMU), starts the synthetic recorder
# (fixtures/history-recorder/up.sh: a PostgreSQL container on this host that the guest reaches at
# 10.0.2.2), installs the package with apt only and then runs the guides' own commands: the fenced
# blocks marked "<!-- journey: NAME -->" in docs/guides/install-debian.md and docs/releases/upgrade.md
# are extracted and executed as written, as root, after the guide's settings block. Only the
# documented placeholders (addresses, ports, passwords) are set. It checks:
#   sign-out and key rotation with the packaged configuration (root is refused, the service user is not),
#   TLS-off import of car 101 only, verify-full import, service enable, /readyz, drives and charges
#   through the paired API, a fixture advance appearing once after a refresh, stop and catch-up,
#   kill -9 restart, a true reboot, encrypted backup, verify and restore to scratch (equal IDs,
#   counts and schema hash), a clean-host restore (a second fresh guest, host B, installs the package
#   and restores host A's backup with only the steps of docs/operations/backup-and-recovery.md; its
#   drive and charge IDs, counts and schema hash equal host A's, its refresh is current and a new
#   pairing reads the same IDs), remove and purge hygiene and, with PREVIOUS_DEB, upgrade from the
#   previous build (first refused while a retired command proxy and Fleet Telemetry are planted on it,
#   with the old install intact; then upgraded after the printed commands), the downgrade refusal, the
#   documented downgrade and a clean Hub-only upgrade again.
#
# Needs on this host: docker, qemu (plus qemu-efi-aarch64 for arm64), cloud-image-utils, openssl, ssh,
# python3; see scripts/vm/README.md. The guest runs under software emulation unless /dev/kvm exists,
# so a run takes tens of minutes.
#
# Env: PREVIOUS_DEB   an older package of the same architecture (upgrade and downgrade steps)
#      OUT            result directory (default ${TMPDIR:-/tmp}/linux-history-out/<arch>, outside the repository:
#                     it holds pairing links, journals and a backup; the reader password is never written there)
#      FIXTURE_PORT   host port of the recorder container (default 55432)
#      REUSE_VM=1     use the guest that is already up; KEEP_VM=1 leaves guest and recorder up
#      STOP_AFTER=N   stop after step N (development)
#      VM_SSH_PORT_B  SSH port of host B (default: host A's port + 10; its VM_HOME is host A's plus "-restore")
#      VM_*, BOOT_TIMEOUT   passed to scripts/vm/vm.sh
set -uo pipefail

[ "$#" -eq 2 ] || { echo "usage: $0 <tesatlas-hub_*.deb> <amd64|arm64>" >&2; exit 64; }
arch=$2
case $arch in amd64|arm64) ;; *) echo "arch must be amd64 or arm64" >&2; exit 64 ;; esac
[ -f "$1" ] || { echo "no such package: $1" >&2; exit 66; }
deb=$(readlink -f "$1")
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
vm=$root/scripts/vm/vm.sh
probe=$root/scripts/vm/journey-probe.py
fixture=$root/fixtures/history-recorder/up.sh
install_guide=$root/docs/guides/install-debian.md
upgrade_guide=$root/docs/releases/upgrade.md
recovery_guide=$root/docs/operations/backup-and-recovery.md
previous_deb=${PREVIOUS_DEB:-}
[ -z "$previous_deb" ] || previous_deb=$(readlink -f "$previous_deb")
OUT=${OUT:-${TMPDIR:-/tmp}/linux-history-out/$arch}
FIXTURE_PORT=${FIXTURE_PORT:-55432}
mkdir -p "$OUT"; : > "$OUT/checks.tsv"
exec > >(tee "$OUT/journey.log") 2>&1

fixture_name=tesatlas-history-recorder-$arch
fixture_state=${TMPDIR:-/tmp}/$fixture_name.state
fixture_up=0
fails=0

ck() { # PASS|FAIL|NOTE name detail
    printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$OUT/checks.tsv"
    echo "CHECK $1 | $2 | $3"
    [ "$1" != FAIL ] || fails=$((fails + 1))
}
yes_no() { # name condition detail (the condition is evaluated)
    if eval "$2"; then ck PASS "$1" "$3"; else ck FAIL "$1" "$3"; fi
}
cleanup() {
    if [ "${KEEP_VM:-0}" != 1 ]; then
        if [ "$b_up" = 1 ]; then VM_HOME=$b_home VM_SSH_PORT=$b_port "$vm" down "$arch" >/dev/null 2>&1 || true; fi
        "$vm" down "$arch" >/dev/null 2>&1 || true
        if [ "$fixture_up" = 1 ]; then "$fixture" down --name "$fixture_name" --state "$fixture_state" >/dev/null 2>&1 || true; fi
    fi
}
trap cleanup EXIT
finish() {
    echo; echo "=== SUMMARY $arch: $(grep -c '^PASS' "$OUT/checks.tsv") PASS, $(grep -c '^FAIL' "$OUT/checks.tsv") FAIL, $(grep -c '^NOTE' "$OUT/checks.tsv") NOTE"
    if [ "$fails" -eq 0 ]; then echo "RESULT: PASS"; exit 0; else echo "RESULT: FAIL"; exit 1; fi
}
step_no=0
step() {
    step_no=$((step_no + 1))
    if [ -n "${STOP_AFTER:-}" ] && [ "$step_no" -gt "$STOP_AFTER" ]; then echo "STOP_AFTER=$STOP_AFTER reached"; finish; fi
    echo; echo "=== STEP $step_no: $* ($(date -u +%T))"
}

# Host A is the guest of the whole journey; host B, a second guest, exists only for the clean-host restore.
a_home=${VM_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/tesatlas-vm}
b_home=$a_home-restore
case $arch in amd64) a_port_default=2201 ;; *) a_port_default=2202 ;; esac
b_port=${VM_SSH_PORT_B:-$(( ${VM_SSH_PORT:-$a_port_default} + 10 ))}
on_b=0
b_up=0
vmx() { # vm.sh for the guest in use
    if [ "$on_b" = 1 ]; then VM_HOME=$b_home VM_SSH_PORT=$b_port "$vm" "$@"; else "$vm" "$@"; fi
}
g()  { vmx ssh "$arch" "$@"; }            # a command in the guest, as the sudo-capable user
gr() { vmx ssh "$arch" sudo bash -s; }    # a root script from stdin
# The reader password is never written under $OUT: script files carry the placeholder
# @@READER_PASSWORD@@, and it is filled in on the way to the guest.
with_secrets() { READER_PASSWORD=$reader_password awk '{ while ((i = index($0, "@@READER_PASSWORD@@")) > 0) $0 = substr($0, 1, i - 1) ENVIRON["READER_PASSWORD"] substr($0, i + 19) } 1'; }
gr_file() { with_secrets < "$1" | gr; }   # a saved script, with its secrets, as root

# block FILE NAME: the fenced block that follows "<!-- journey: NAME -->".
block() {
    awk -v name="$2" '
        $0 == "<!-- journey: " name " -->" { want = 1; next }
        want && /^```/ { if (!inside) { inside = 1; next } else { exit } }
        want && inside { print }
    ' "$1"
}
need_block() { # FILE NAME
    local text; text=$(block "$1" "$2")
    if [ -z "$text" ]; then ck FAIL "guide block $2 exists" "$1"; finish; fi
    printf '%s\n' "$text"
}
# The guide's settings block, then this test's own values for its placeholders.
overrides=
verified_tls=0
settings_script() {
    printf 'set -euo pipefail\ncd /root/pkg\n'
    need_block "$install_guide" vars
    printf '%s\n' "$overrides"
    printf 'SOURCE_URL="postgresql://tesatlas_reader@$SOURCE_HOST:$SOURCE_PORT/$SOURCE_DB"\n'
    if [ "$verified_tls" = 1 ]; then printf 'SOURCE_URL="$SOURCE_URL?sslmode=verify-full"\n'; fi
}
# run_blocks LOGNAME GUIDE BLOCK...: the settings, then the named guide blocks, as root in the guest.
run_blocks() {
    local logname=$1 guide=$2 b; shift 2
    { settings_script; for b in "$@"; do echo "echo '--- guide block: $b'"; need_block "$guide" "$b"; done; } > "$OUT/script-$logname.sh"
    gr_file "$OUT/script-$logname.sh" 2>&1 | tee "$OUT/$logname.log"
    return "${PIPESTATUS[0]}"
}
# run_script LOGNAME: the settings, then stdin, as root in the guest (steps that are not guide blocks).
run_script() {
    local logname=$1
    { settings_script; cat; } > "$OUT/script-$logname.sh"
    gr_file "$OUT/script-$logname.sh" 2>&1 | tee "$OUT/$logname.log"
    return "${PIPESTATUS[0]}"
}
wait_ready() { # [url] [seconds]
    local url=${1:-http://127.0.0.1:8080/readyz} limit=${2:-300}
    gr <<EOF
for i in \$(seq $((limit / 2))); do
  code=\$(curl -sk -m 5 -o /dev/null -w '%{http_code}' $url 2>/dev/null || true)
  [ "\$code" = 200 ] && { echo "ready after ~\$((i * 2)) s"; exit 0; }
  sleep 2
done
echo "not ready after $limit s"; exit 1
EOF
}
hub_status() { # print the Hub's status JSON
    gr <<'EOF'
runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml status
EOF
}
status_has() { # a python expression over the status document d; true when it holds
    local prog b64
    prog="import sys, json; d = json.load(sys.stdin); sys.exit(0 if ($1) else 1)"
    b64=$(printf '%s' "$prog" | base64 | tr -d '\n')
    gr <<EOF
runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml status | python3 -c "\$(echo $b64 | base64 -d)"
EOF
}
snapshot() { gr <<'EOF'
python3 /root/pkg/journey-probe.py snap /root/pkg/api-state.json
EOF
}
want_snapshot() { # EXPECTED_JSON SECONDS NAME: poll the paired API until it equals EXPECTED_JSON
    local expected=$1 limit=$2 name=$3 got='' waited=0
    while :; do
        got=$(snapshot 2>>"$OUT/snapshot-errors.log" | tail -n 1) || true
        [ "$got" != "$expected" ] || break
        [ "$waited" -lt "$limit" ] || break
        sleep 10; waited=$((waited + 10))
    done
    yes_no "$name" '[ "$got" = "$expected" ]' "got $got"
}
journal_cursor() { # print the position after the unit's newest journal line
    g 'sudo journalctl -u tesatlas-hub --no-pager -o cat -n 0 --show-cursor' | sed -n 's/^-- cursor: //p' | tr -d '\r'
}
journal_has() { # PATTERN [CURSOR]: pattern in the unit's journal, only after CURSOR when one is given
    local after=
    if [ "$#" -gt 1 ]; then
        [ -n "$2" ] || return 1
        after="--after-cursor='$2'"
    fi
    g "sudo journalctl -u tesatlas-hub --no-pager -o cat $after | grep -q -E '$1'"
}
journal_gets() { # PATTERN CURSOR SECONDS: wait for a line newer than CURSOR
    local waited=0
    until journal_has "$1" "$2"; do
        [ "$waited" -lt "$3" ] || return 1
        sleep 5; waited=$((waited + 5))
    done
}
restart_with_new_invocation() { # restart the active unit and print its new InvocationID
    gr <<'EOF'
set -eu
unit=tesatlas-hub.service
valid_id() { [[ $1 =~ ^[0-9a-f]{32}$ && $1 != 00000000000000000000000000000000 ]]; }
systemctl is-active --quiet "$unit"
old=$(systemctl show -p InvocationID --value "$unit")
valid_id "$old"
systemctl restart "$unit"
systemctl is-active --quiet "$unit"
new=$(systemctl show -p InvocationID --value "$unit")
valid_id "$new"
[ "$new" != "$old" ]
printf '%s\n' "$new"
EOF
}
journal_current_invocation_gets() { # INVOCATION_ID SECONDS: wait for this active invocation's refresh
    local id=$1 limit=$2
    [[ $id =~ ^[0-9a-f]{32}$ && $id != 00000000000000000000000000000000 ]] || return 1
    gr <<EOF
set -eu
unit=tesatlas-hub.service
expected='$id'
for ((waited=0; ; waited+=5)); do
  systemctl is-active --quiet "\$unit"
  [ "\$(systemctl show -p InvocationID --value "\$unit")" = "\$expected" ]
  entries=\$(journalctl --no-pager -o cat _SYSTEMD_UNIT="\$unit" _SYSTEMD_INVOCATION_ID="\$expected")
  systemctl is-active --quiet "\$unit"
  [ "\$(systemctl show -p InvocationID --value "\$unit")" = "\$expected" ]
  if grep -q -E 'history refresh finished.*outcome=Current' <<< "\$entries"; then exit 0; fi
  [ "\$waited" -lt $limit ] || exit 1
  sleep 5
done
EOF
}

# db_compare LIVE RESTORED [TABLE,TABLE...]: print how two journey-probe "db" summaries differ (the
# tables listed may differ in row count); the last line is EQUAL or DIFFERENT.
db_compare() {
python3 - "$1" "$2" "${3:-}" <<'PY'
import json, sys
live, restored = (json.load(open(path)) for path in sys.argv[1:3])
# The backup drops pairing state and signing keys on purpose, and restore-data reissues the sync
# cursors, which clears the delta-pack chain and the prepared maps (src/storage/data_recovery/
# cursor_reissue/physical.rs); every other table must match.
extra = set(filter(None, sys.argv[3].split(",")))
skipped = [name for name in live["counts"] if name in extra or any(word in name for word in (
    "pairing", "device", "invitation", "cursor", "key", "bearer", "physical_v3_delta_", "prepared_map_"))]
differing = {name: [live["counts"][name], restored["counts"].get(name)] for name in live["counts"]
             if name not in skipped and live["counts"][name] != restored["counts"].get(name)}
print("user_version", live["user_version"], restored["user_version"])
print("schema_sha256", live["schema_sha256"] == restored["schema_sha256"], live["schema_sha256"][:16])
print("integrity", live["integrity"], restored["integrity"])
print("tables", live["tables"], restored["tables"], "skipped", sorted(skipped))
print("ids_equal", live["ids"] == restored["ids"], json.dumps(live["ids"]))
print("count_differences", json.dumps(differing, sort_keys=True))
ok = (live["user_version"] == restored["user_version"] and live["schema_sha256"] == restored["schema_sha256"]
      and live["ids"] == restored["ids"] and live["ids"] and not differing)
print("EQUAL" if ok else "DIFFERENT")
PY
}

fixture_expected='{"vehicles": [{"charges": [1201], "drives": [1101], "name": "Fixture 101", "positions": [[1301, 1302]], "samples": [[1401, 1402]]}]}'
expected_1='{"vehicles": [{"charges": [1201, 1202], "drives": [1101, 1102], "name": "Fixture 101", "positions": [[1301, 1302], [1303, 1304]], "samples": [[1401, 1402], [1403, 1404]]}]}'
expected_2='{"vehicles": [{"charges": [1201, 1202, 1203], "drives": [1101, 1102, 1103], "name": "Fixture 101", "positions": [[1301, 1302], [1303, 1304], [1305, 1306]], "samples": [[1401, 1402], [1403, 1404], [1405, 1406]]}]}'
probe_unit() { # print owner, listeners and unit state of the running service
    gr <<'EOF'
pid=$(systemctl show -p MainPID --value tesatlas-hub)
echo "owner=$(stat -c %U /proc/$pid)"
echo "listeners=$(ss -H -ltnp | grep "pid=$pid," | awk '{print $4}' | tr '\n' ' ')"
echo "unit=$(systemctl is-enabled tesatlas-hub) $(systemctl is-active tesatlas-hub) restarts=$(systemctl show -p NRestarts --value tesatlas-hub)"
EOF
}

# ---------------------------------------------------------------------------------------------
step "fresh guest and synthetic recorder"
if [ "${REUSE_VM:-0}" = 1 ] && "$vm" status "$arch" | grep ': up' >/dev/null; then
    echo "reusing the running $arch guest"
else
    "$vm" down "$arch" >/dev/null 2>&1 || true
    "$vm" up "$arch" || { ck FAIL "guest boots" "vm.sh up failed"; finish; }
fi
ck PASS "guest boots" "$(g 'uname -srm; . /etc/os-release; echo "$PRETTY_NAME"' | tr '\n' ' ')"
yes_no "guest is Debian 13" 'g ". /etc/os-release; echo \$VERSION_ID" | grep -qx 13' "VERSION_ID 13"
yes_no "no tesatlas account yet" '! g "getent passwd tesatlas" >/dev/null' "fresh guest"
"$fixture" up --name "$fixture_name" --state "$fixture_state" --port "$FIXTURE_PORT" --bind 127.0.0.1 \
    --host 10.0.2.2 --san 10.0.2.2 || { ck FAIL "recorder fixture starts" "up.sh failed"; finish; }
fixture_up=1
ck PASS "recorder fixture starts" "$fixture_name on 127.0.0.1:$FIXTURE_PORT, seen from the guest as 10.0.2.2"
reader_password_file=$fixture_state/reader-password
reader_psql() { docker exec -i -e PGPASSWORD="$(cat "$reader_password_file")" "$fixture_name" psql -X -At -h 127.0.0.1 -U tesatlas_reader -d recorder "$@"; }
yes_no "the reader role reads history" '[ "$(reader_psql -c "select count(*) from public.cars")" = 2 ]' "2 cars"
yes_no "the reader role cannot write" '! reader_psql -c "update public.drives set end_date = null where false" >/dev/null 2>&1' "UPDATE refused"
yes_no "the reader role cannot read the credential-table sentinel" '! reader_psql -c "select * from private.tokens" >/dev/null 2>&1' "private.tokens refused"
guest_ip=$(g 'ip -4 -o route get 10.0.2.2 | sed -n "s/.* src \([0-9.]*\).*/\1/p"')
echo "guest address: $guest_ip"
reader_password=$(cat "$reader_password_file")   # in memory only: see with_secrets
backup_password="journey backup password"
overrides="SOURCE_HOST=10.0.2.2
SOURCE_PORT=$FIXTURE_PORT
LAN_IP=$guest_ip
SOURCE_PASSWORD='@@READER_PASSWORD@@'
BACKUP_PASSWORD='$backup_password'"

# ---------------------------------------------------------------------------------------------
step "install the package with apt only"
g 'sudo rm -rf /root/pkg; sudo mkdir -p /root/pkg; sudo chmod 0700 /root/pkg'
base=$(basename "$deb")
"$vm" scp "$arch" "$deb" "$probe" :/tmp/
g "sudo mv /tmp/$base /tmp/journey-probe.py /root/pkg/"
gr <<'EOF'
dpkg-query -W -f='${binary:Package}\n' | sort > /root/pkgs.before
EOF
run_blocks install "$install_guide" install; install_rc=$?
yes_no "apt install of the .deb succeeds" '[ "$install_rc" = 0 ]' "rc $install_rc"
gr <<'EOF' | tee "$OUT/install-facts.txt"
dpkg-query -W -f='${binary:Package}\n' | sort > /root/pkgs.after
echo "added packages: $(comm -13 /root/pkgs.before /root/pkgs.after | tr '\n' ' ')"
dpkg -s tesatlas-hub | grep -E '^(Version|Depends):'
stat -c 'binary bytes %s' /usr/bin/tesatlas-hub
grep -q '\.symtab' /usr/bin/tesatlas-hub && echo "symbols: present" || echo "symbols: stripped"
ls /usr/lib/systemd/system/tesatlas-hub.service /usr/share/doc/tesatlas-hub/config.history-only.example.toml
echo "enabled=$(systemctl is-enabled tesatlas-hub 2>&1) active=$(systemctl is-active tesatlas-hub 2>&1)"
stat -c '%U:%G %a %n' /var/lib/tesatlas-hub /etc/tesatlas-hub /etc/tesatlas-hub/config.toml
EOF
yes_no "apt added only the package itself" '[ "$(grep "^added packages:" "$OUT/install-facts.txt" | sed "s/^added packages: *//" | tr -d " ")" = tesatlas-hub ]' "$(grep '^added packages:' "$OUT/install-facts.txt")"
yes_no "no python3 dependency" '! grep "^Depends:" "$OUT/install-facts.txt" | grep -q python3' "$(grep '^Depends:' "$OUT/install-facts.txt")"
yes_no "the packaged binary is stripped" 'grep -q "^symbols: stripped" "$OUT/install-facts.txt"' "$(grep '^binary bytes' "$OUT/install-facts.txt")"
yes_no "the unit is installed under /usr/lib/systemd/system" 'grep -q "^/usr/lib/systemd/system/tesatlas-hub.service" "$OUT/install-facts.txt"' "path"
yes_no "the service is installed disabled and stopped" 'grep -q "^enabled=disabled active=inactive" "$OUT/install-facts.txt"' "as documented"

# ---------------------------------------------------------------------------------------------
step "sign-out and key rotation, which the history-only configuration refuses, with the packaged one"
# Every line ends up in the log and the checks read them there. Whatever the answers are, the data
# folder is put back as the package left it, and the service is stopped, for the steps that follow.
gr <<'EOF' 2>&1 | tee "$OUT/credential-control.log"
program=/usr/bin/tesatlas-hub
config=/etc/tesatlas-hub/config.toml
unit=tesatlas-hub.service
hub() { runuser -u tesatlas -- "$program" --config "$config" "$@" </dev/null; }
cp -a /var/lib/tesatlas-hub /root/data.installed
hub bootstrap
systemctl start "$unit"
for _ in $(seq 60); do
  curl -s -m 5 -o /dev/null http://127.0.0.1:8080/healthz && { echo "the service answers"; break; }
  sleep 2
done
before=$(systemctl show -p MainPID --value "$unit")
"$program" --config "$config" control sign-out </dev/null; echo "root sign-out rc=$?"
echo "after root: $(systemctl is-active "$unit") pid=$([ "$(systemctl show -p MainPID --value "$unit")" = "$before" ] && echo same || echo changed)"
systemctl stop "$unit"
hub control sign-out; echo "sign-out rc=$?"
hub control rotate-credential-key; echo "rotation rc=$?"
echo "at the end: $(systemctl is-active "$unit")"
systemctl reset-failed "$unit" 2>/dev/null
find /var/lib/tesatlas-hub -mindepth 1 -delete
cp -a /root/data.installed/. /var/lib/tesatlas-hub/
rm -rf /root/data.installed
EOF
yes_no "root is refused and the running service goes on" 'grep -qx "the service answers" "$OUT/credential-control.log" && grep -qx "root sign-out rc=1" "$OUT/credential-control.log" && grep -qx "after root: active pid=same" "$OUT/credential-control.log"' "$(grep -E '^(root sign-out|after root)' "$OUT/credential-control.log" | tr '\n' ' ')"
yes_no "the service user signs a stopped Hub out" 'grep -q "\"status\":\"signed_out\"" "$OUT/credential-control.log" && grep -qx "sign-out rc=0" "$OUT/credential-control.log"' "$(grep '^sign-out rc' "$OUT/credential-control.log")"
yes_no "the service user's key rotation reaches the key store of a stopped Hub, which has no key without a login" 'grep -q "keyring_missing: " "$OUT/credential-control.log" && grep -qx "rotation rc=1" "$OUT/credential-control.log" && grep -qx "at the end: inactive" "$OUT/credential-control.log"' "$(grep -E '^(rotation rc|at the end)' "$OUT/credential-control.log" | tr '\n' ' ')"

# ---------------------------------------------------------------------------------------------
step "history-only configuration, reader password, TLS off: source-check and first import"
run_blocks config "$install_guide" history-config
run_blocks password "$install_guide" password-file
run_blocks check "$install_guide" source-check; check_rc=$?
yes_no "source-check succeeds with TLS off on the private network" '[ "$check_rc" = 0 ]' "rc $check_rc"
# Exercise the same disposable copy without a namespace named private.
# Restore the denial sentinel before importing or advancing the fixture.
fixture_sql() {
    docker exec -i "$fixture_name" psql -X -q -v ON_ERROR_STOP=1 -U fixture_owner -d recorder -c "$1"
}
if fixture_sql 'ALTER SCHEMA private RENAME TO fixture_private'; then
    run_blocks check-public-only "$install_guide" source-check; public_rc=$?
    fixture_sql 'ALTER SCHEMA fixture_private RENAME TO private' || { ck FAIL "restore the denial sentinel" "fixture schema rename failed"; finish; }
    yes_no "a public-only copy has a read-only witness without private access" \
        '[ "$public_rc" = 0 ] && grep -q "\"privateSchemaUsage\": *false" "$OUT/check-public-only.log" && grep -q "\"transactionReadOnly\": *true" "$OUT/check-public-only.log"' "rc $public_rc"
else
    ck FAIL "prepare the public-only copy" "fixture schema rename failed"
fi
if fixture_sql 'GRANT USAGE ON SCHEMA private TO tesatlas_reader'; then
    run_blocks check-private-access "$install_guide" source-check; private_rc=$?
    fixture_sql 'REVOKE USAGE ON SCHEMA private FROM tesatlas_reader' || { ck FAIL "restore the reader role" "fixture revoke failed"; finish; }
    yes_no "source-check still rejects a reader with private access" \
        '[ "$private_rc" != 0 ] && grep -q "source_role_not_read_only" "$OUT/check-private-access.log"' "rc $private_rc"
else
    ck FAIL "prepare the excessive reader role" "fixture grant failed"
fi
run_blocks import "$install_guide" import; import_rc=$?
yes_no "the first import succeeds" '[ "$import_rc" = 0 ] && grep -q "\"status\": *\"imported\"" "$OUT/import.log"' "rc $import_rc"
yes_no "car 101 only is in the Hub" 'status_has "[v[\"displayName\"] for v in d[\"vehicles\"]] == [\"Fixture 101\"]"' "status vehicles"

# ---------------------------------------------------------------------------------------------
step "enable the service, health, readiness"
run_blocks start "$install_guide" start; start_rc=$?
yes_no "systemctl enable --now succeeds" '[ "$start_rc" = 0 ]' "rc $start_rc"
yes_no "/readyz answers ready" 'wait_ready http://127.0.0.1:8080/readyz 300' "plain loopback"
run_blocks health "$install_guide" health; health_rc=$?
yes_no "the guide's health commands pass" '[ "$health_rc" = 0 ] && grep -q "\"status\": *\"ready\"" "$OUT/health.log"' "rc $health_rc"
probe_unit > "$OUT/probe-start.txt"
yes_no "the Hub runs as tesatlas" 'grep -q "^owner=tesatlas" "$OUT/probe-start.txt"' "$(grep '^owner' "$OUT/probe-start.txt")"
yes_no "the Hub listens on loopback only" 'grep "^listeners=" "$OUT/probe-start.txt" | grep -q "127.0.0.1:8080" && ! grep "^listeners=" "$OUT/probe-start.txt" | sed "s/^listeners=//" | tr " " "\n" | grep -v -E "^(127\.0\.0\.1|\[::1\]):|^$"' "$(grep '^listeners' "$OUT/probe-start.txt")"
yes_no "the first refresh is current" 'status_has "d[\"historyFreshness\"][\"outcome\"] == \"current\""' "historyFreshness.outcome"

# ---------------------------------------------------------------------------------------------
step "serve a phone on the private network, then read drives and charges through the API"
run_blocks lan "$install_guide" lan-identity lan-config lan-restart; lan_rc=$?
yes_no "the guide's LAN steps succeed" '[ "$lan_rc" = 0 ]' "rc $lan_rc"
yes_no "/readyz answers over TLS on the LAN address" 'wait_ready "https://$guest_ip:8443/readyz" 300' "https://$guest_ip:8443/readyz"
probe_unit > "$OUT/probe-lan.txt"
yes_no "the Hub listens on the LAN address alone" '[ "$(grep "^listeners=" "$OUT/probe-lan.txt" | sed "s/^listeners=//" | tr -d " ")" = "$guest_ip:8443" ]' "$(grep '^listeners' "$OUT/probe-lan.txt")"
run_blocks pair "$install_guide" lan-pair; pair_rc=$?
pairing_uri=$(grep -o 'teslatlas-hub://[^ ]*' "$OUT/pair.log" | head -n 1)
yes_no "control pair prints a pairing link" '[ "$pair_rc" = 0 ] && [ -n "$pairing_uri" ]' "rc $pair_rc"
gr <<EOF
python3 /root/pkg/journey-probe.py pair '$pairing_uri' $guest_ip 8443 /root/pkg/api-state.json
EOF
want_snapshot "$fixture_expected" 0 "API: car 101 only, completed drive 1101 with positions and charge 1201 with samples (open drive 1102 and car 202 absent)"

# ---------------------------------------------------------------------------------------------
step "the recorder moves on while the Hub runs: a refresh, each new ID once"
"$fixture" advance --name "$fixture_name" --state "$fixture_state"
restart_invocation=$(restart_with_new_invocation) || restart_invocation=
wait_ready "https://$guest_ip:8443/readyz" 300
want_snapshot "$expected_1" 180 "API after the refresh at restart: drives 1101 and 1102, charges 1201 and 1202, each once, car 202 absent"
yes_no "the refresh logged a current outcome" 'journal_current_invocation_gets "$restart_invocation" 180' "journal for the restarted invocation"

step "stop the Hub, let the recorder move on, start: catch-up"
g 'sudo systemctl stop tesatlas-hub.service'
"$fixture" advance 2 --name "$fixture_name" --state "$fixture_state"
g 'sudo systemctl start tesatlas-hub.service'
wait_ready "https://$guest_ip:8443/readyz" 300
want_snapshot "$expected_2" 180 "API after catch-up: drives 1101 to 1103, charges 1201 to 1203, each once"

# ---------------------------------------------------------------------------------------------
step "kill -9 the service"
old_pid=$(g 'systemctl show -p MainPID --value tesatlas-hub')
g "sudo kill -9 $old_pid"
sleep 12
yes_no "systemd restarted it with a new process" '[ "$(g "systemctl show -p MainPID --value tesatlas-hub")" != "$old_pid" ] && [ "$(g "systemctl show -p NRestarts --value tesatlas-hub")" -ge 1 ]' "MainPID $old_pid replaced"
wait_ready "https://$guest_ip:8443/readyz" 300
want_snapshot "$expected_2" 60 "API after kill -9: the same IDs"

step "true reboot of the guest"
"$vm" reboot "$arch" | tee "$OUT/reboot.txt"
yes_no "the guest rebooted with a new boot id" 'grep -q "rebooted" "$OUT/reboot.txt"' "$(cat "$OUT/reboot.txt")"
yes_no "the enabled service came back by itself" 'wait_ready https://$guest_ip:8443/readyz 600' "/readyz after reboot"
probe_unit > "$OUT/probe-reboot.txt"
yes_no "the unit is enabled and active with no restarts since boot" 'grep -q "^unit=enabled active restarts=0" "$OUT/probe-reboot.txt"' "$(grep '^unit' "$OUT/probe-reboot.txt")"
want_snapshot "$expected_2" 120 "API after the reboot: the same IDs"

# ---------------------------------------------------------------------------------------------
step "verified TLS: the recorder switches TLS on, the Hub trusts its private CA and imports with verify-full"
"$fixture" tls on --name "$fixture_name" --state "$fixture_state"
"$vm" scp "$arch" "$fixture_state/ca.crt" :/tmp/recorder-ca.crt
g 'sudo mv /tmp/recorder-ca.crt /root/pkg/recorder-ca.crt'
g 'sudo systemctl stop tesatlas-hub.service'
verified_tls=1
run_blocks check-untrusted "$install_guide" source-check; untrusted_rc=$?
yes_no "verify-full fails while the private CA is not trusted, and does not fall back to a clear connection" '[ "$untrusted_rc" != 0 ] && ! grep -q "\"status\": *\"imported\"" "$OUT/check-untrusted.log"' "rc $untrusted_rc: $(tail -n 2 "$OUT/check-untrusted.log" | tr '\n' ' ' | cut -c1-200)"
run_blocks trust "$install_guide" trust-ca; trust_rc=$?
yes_no "the guide's CA step succeeds" '[ "$trust_rc" = 0 ]' "rc $trust_rc"
run_blocks check-verified "$install_guide" source-check; verified_rc=$?
yes_no "source-check succeeds with sslmode=verify-full" '[ "$verified_rc" = 0 ]' "rc $verified_rc"
run_blocks import-verified "$install_guide" import; import_verified_rc=$?
yes_no "the verify-full import succeeds" '[ "$import_verified_rc" = 0 ] && grep -q "\"status\": *\"imported\"" "$OUT/import-verified.log"' "rc $import_verified_rc: $(tail -n 1 "$OUT/import-verified.log" | cut -c1-200)"
before_tls_start=$(journal_cursor)   # the refreshes before the switch to TLS logged the same line
g 'sudo systemctl start tesatlas-hub.service'
yes_no "/readyz after the verified-TLS import" 'wait_ready "https://$guest_ip:8443/readyz" 300' "ready"
want_snapshot "$expected_2" 120 "API after the verify-full import: the same IDs"
yes_no "the saved source refreshes over verified TLS" 'journal_gets "history refresh finished.*outcome=Current" "$before_tls_start" 180' "journal since the start with verify-full"

# ---------------------------------------------------------------------------------------------
step "encrypted backup, verify, restore to scratch"
run_blocks backup "$upgrade_guide" backup; backup_rc=$?
yes_no "the guide's backup and verify-backup succeed" '[ "$backup_rc" = 0 ]' "rc $backup_rc"
gr <<'EOF' | tee "$OUT/restore.log"
set -eu
hub() { runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml "$@"; }
BACKUP_FILE=$(ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1)
install -d -o tesatlas -g tesatlas -m 0700 /srv/restore-scratch
printf '%s\n' 'journey backup password' | hub restore-data --source "$BACKUP_FILE" --destination /srv/restore-scratch/data
echo "--- wrong password is refused"
if printf '%s\n' 'not the right password' | hub verify-backup --source "$BACKUP_FILE"; then echo "WRONG-PASSWORD-ACCEPTED"; fi
echo "--- live and restored databases"
python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub > /root/pkg/db-live.json
python3 /root/pkg/journey-probe.py db /srv/restore-scratch/data > /root/pkg/db-restored.json
cat /root/pkg/db-live.json | cut -c1-300; cat /root/pkg/db-restored.json | cut -c1-300
EOF
yes_no "restore-data into a new directory succeeds" 'grep -q "data_restored" "$OUT/restore.log"' "data_restored"
yes_no "a wrong backup password is refused" '! grep -q WRONG-PASSWORD-ACCEPTED "$OUT/restore.log"' "refused"
g 'sudo cat /root/pkg/db-live.json' > "$OUT/db-live.json"; g 'sudo cat /root/pkg/db-restored.json' > "$OUT/db-restored.json"
db_compare "$OUT/db-live.json" "$OUT/db-restored.json" > "$OUT/db-compare.txt"
cat "$OUT/db-compare.txt"
yes_no "the restored copy has equal drive and charge IDs, counts and schema hash" 'grep -qx EQUAL "$OUT/db-compare.txt"' "$(grep -E '^(ids_equal|schema_sha256|count_differences)' "$OUT/db-compare.txt" | tr '\n' ' ')"
g 'sudo systemctl start tesatlas-hub.service'
wait_ready "https://$guest_ip:8443/readyz" 300

# ---------------------------------------------------------------------------------------------
step "host B: a second fresh guest restores host A's backup with only the documented steps"
# Host A's backup file is the one the guide's backup block made above; db-live.json is host A's data
# as it stood for that backup. The documented clean-host restore is docs/operations/backup-and-recovery.md.
overrides_a=$overrides; verified_tls_a=$verified_tls
g 'sudo systemctl stop tesatlas-hub.service'
a_backup=$(g 'sudo sh -c "ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1"' | tr -d '\r\n')
a_backup_name=$(basename "$a_backup")
g "sudo cp '$a_backup' /tmp/$a_backup_name && sudo chmod 0644 /tmp/$a_backup_name"
vmx scp "$arch" ":/tmp/$a_backup_name" "$OUT/$a_backup_name"
mkdir -p "$b_home"; ln -sfn "$a_home/cache" "$b_home/cache"
VM_HOME=$b_home VM_SSH_PORT=$b_port "$vm" down "$arch" >/dev/null 2>&1 || true
if VM_HOME=$b_home VM_SSH_PORT=$b_port "$vm" up "$arch"; then b_up=1; else ck FAIL "host B boots" "vm.sh up failed"; finish; fi
on_b=1
ck PASS "host B boots" "$(g 'uname -srm; . /etc/os-release; echo "$PRETTY_NAME"' | tr '\n' ' ')"
yes_no "host B is a fresh guest: no tesatlas account, no Hub files" '! g "getent passwd tesatlas >/dev/null || test -e /var/lib/tesatlas-hub || test -e /etc/tesatlas-hub" >/dev/null 2>&1' "nothing installed"
guest_ip_b=$(g 'ip -4 -o route get 10.0.2.2 | sed -n "s/.* src \([0-9.]*\).*/\1/p"')
overrides="SOURCE_HOST=10.0.2.2
SOURCE_PORT=$FIXTURE_PORT
LAN_IP=$guest_ip_b
SOURCE_PASSWORD='@@READER_PASSWORD@@'
BACKUP_PASSWORD='$backup_password'"
verified_tls=1   # host A's saved source says sslmode=verify-full
g 'sudo rm -rf /root/pkg; sudo mkdir -p /root/pkg; sudo chmod 0700 /root/pkg'
vmx scp "$arch" "$deb" "$probe" "$OUT/$a_backup_name" "$fixture_state/ca.crt" :/tmp/
g "sudo mv /tmp/$base /tmp/journey-probe.py /tmp/$a_backup_name /root/pkg/ && sudo mv /tmp/ca.crt /root/pkg/recorder-ca.crt"
run_blocks b-install "$install_guide" install; b_install_rc=$?
yes_no "host B: apt install of the .deb succeeds" '[ "$b_install_rc" = 0 ]' "rc $b_install_rc"
run_blocks b-config "$install_guide" history-config; b_config_rc=$?
yes_no "host B: the guide's history-only configuration step succeeds" '[ "$b_config_rc" = 0 ]' "rc $b_config_rc"

# Refusals that name the problem and its repair, before the real restore.
run_script b-refusals <<'EOF' 2>&1
set +e
# The package pre-creates a private, empty imports area. Verify it both
# before and after each refusal, including hidden files and symlinks.
check_empty_home() {
    local home=/var/lib/tesatlas-hub extra
    [ -d "$home/imports" ] && [ ! -L "$home/imports" ] &&
        [ "$(stat -c '%U:%G:%a' "$home/imports")" = tesatlas:tesatlas:700 ] || return 1
    extra=$(find "$home" -mindepth 1 -maxdepth 1 ! -name imports ! -name window \
        ! -name operator ! -name .hub-instance.lock ! -name .local -print -quit) || return 1
    [ -z "$extra" ] || return 1
    extra=$(find "$home/imports" -mindepth 1 -print -quit) || return 1
    [ -z "$extra" ] || return 1
    echo "no data in the live folder"
}
check_empty_home
pw() { printf '%s\n' "$BACKUP_PASSWORD"; }
install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-backups
install -o tesatlas -g tesatlas -m 0600 teslatlas-hub-backup-*.tlbk /srv/tesatlas-hub-backups/
BACKUP_FILE=$(ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1)
echo '--- home owned by root'
chown root:root /var/lib/tesatlas-hub
pw | hub restore-data --source "$BACKUP_FILE" --destination /srv/none/data; echo "rc=$?"
check_empty_home
chown tesatlas:tesatlas /var/lib/tesatlas-hub
echo '--- destination parent missing'
pw | hub restore-data --source "$BACKUP_FILE" --destination /srv/does-not-exist/data; echo "rc=$?"
check_empty_home
echo '--- destination is the live data folder'
pw | hub restore-data --source "$BACKUP_FILE" --destination /var/lib/tesatlas-hub; echo "rc=$?"
check_empty_home
echo '--- destination parent owned by root'
install -d -o root -g root -m 0755 /srv/rootowned
pw | hub restore-data --source "$BACKUP_FILE" --destination /srv/rootowned/data; echo "rc=$?"
check_empty_home
rmdir /srv/rootowned

EOF
yes_no "restore-data names a home folder owned by another account, with the install -d and no chown of it" 'grep -q "home_not_owned" "$OUT/b-refusals.log" && grep -q "install -d -o tesatlas -g tesatlas -m 0700" "$OUT/b-refusals.log" && ! grep "chown -R" "$OUT/b-refusals.log" | grep -q ".local/state" && ! grep -q "window_io" "$OUT/b-refusals.log"' "$(grep -m1 home_not_owned "$OUT/b-refusals.log" | cut -c1-200)"
yes_no "restore-data names a missing destination parent, with the install -d" 'grep -q "destination_parent_missing" "$OUT/b-refusals.log" && grep -q "install -d -o tesatlas" "$OUT/b-refusals.log"' "$(grep -m1 destination_parent_missing "$OUT/b-refusals.log" | cut -c1-200)"
yes_no "restore-data names an existing destination and the way round it" 'grep -q "destination_exists" "$OUT/b-refusals.log"' "$(grep -m1 destination_exists "$OUT/b-refusals.log" | cut -c1-200)"
yes_no "restore-data names a destination parent owned by root" 'grep -q "destination_not_owned" "$OUT/b-refusals.log"' "$(grep -m1 destination_not_owned "$OUT/b-refusals.log" | cut -c1-200)"
yes_no "no refusal left data behind" '[ "$(grep -c "^no data in the live folder$" "$OUT/b-refusals.log")" = 5 ]' "empty before and after all four attempts"

# The documented restore.
run_blocks b-restore "$recovery_guide" clean-restore-stage clean-restore; b_restore_rc=$?
yes_no "the guide's clean-host restore block succeeds" '[ "$b_restore_rc" = 0 ]' "rc $b_restore_rc"
yes_no "restore-data reports data_restored" 'grep -q "\"status\":\"data_restored\"" "$OUT/b-restore.log"' "data_restored"
a_generation=$(grep -o '"generation":"[^"]*"' "$OUT/backup.log" | head -n 1)
a_installation=$(grep -o '"installationId":"[^"]*"' "$OUT/backup.log" | head -n 1)
yes_no "restore on host B reports host A's backup generation and installation ID" '[ -n "$a_generation" ] && grep -q "$a_generation" "$OUT/b-restore.log" && grep -q "$a_installation" "$OUT/b-restore.log"' "$a_generation $a_installation"
yes_no "restore-data names the saved source and the password-file path the guide uses" 'grep -q "\"savedHistorySource\":{\"sourceUrl\":\"postgresql://tesatlas_reader@10.0.2.2:$FIXTURE_PORT/recorder?sslmode=verify-full\",\"passwordFile\":\"/etc/tesatlas-hub/source-password\"}" "$OUT/b-restore.log"' "$(grep -o '"savedHistorySource":{[^}]*}' "$OUT/b-restore.log" | head -n 1)"
yes_no "restore-data says what the operator must provide" 'grep -q "\"hostInputsNotice\":\"The restored data holds the history" "$OUT/b-restore.log"' "hostInputsNotice"
yes_no "the saved source holds no password" '! grep -q -F "$reader_password" "$OUT/b-restore.log"' "reader password absent from the report"
g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-b-restored.json"
db_compare "$OUT/db-live.json" "$OUT/db-b-restored.json" > "$OUT/db-b-restored-compare.txt"
cat "$OUT/db-b-restored-compare.txt"
yes_no "host B's restored data has host A's drive and charge IDs, counts and schema hash" 'grep -qx EQUAL "$OUT/db-b-restored-compare.txt"' "$(grep -E '^(ids_equal|schema_sha256|count_differences)' "$OUT/db-b-restored-compare.txt" | tr '\n' ' ')"

# Without the operator's reader password the restored Hub serves its history and says why it cannot refresh.
wait_status() { # PYTHON_EXPRESSION SECONDS
    local waited=0
    until status_has "$1"; do
        [ "$waited" -lt "$2" ] || return 1
        sleep 5; waited=$((waited + 5))
    done
}
g 'sudo systemctl start tesatlas-hub.service'
wait_ready http://127.0.0.1:8080/readyz 300
yes_no "host B without the reader password: history served, refresh says password_unreadable" 'wait_status "d[\"historyFreshness\"][\"reason\"] == \"password_unreadable\" and [v[\"displayName\"] for v in d[\"vehicles\"]] == [\"Fixture 101\"]" 120' "historyFreshness.reason"
g 'sudo systemctl stop tesatlas-hub.service'

# The operator steps, as the guide gives them.
run_blocks b-password "$install_guide" password-file; b_password_rc=$?
run_blocks b-trust "$install_guide" trust-ca; b_trust_rc=$?
run_blocks b-check "$install_guide" source-check; b_check_rc=$?
yes_no "host B: reader password, recorder CA and source-check succeed with the restored settings" '[ "$b_password_rc$b_trust_rc$b_check_rc" = 000 ]' "rc $b_password_rc $b_trust_rc $b_check_rc"
run_blocks b-start "$install_guide" start; b_start_rc=$?
yes_no "host B: systemctl enable --now succeeds" '[ "$b_start_rc" = 0 ]' "rc $b_start_rc"
yes_no "host B: /readyz answers ready" 'wait_ready http://127.0.0.1:8080/readyz 300' "plain loopback"
run_blocks b-health "$install_guide" health; b_health_rc=$?
yes_no "host B: the guide's health commands pass" '[ "$b_health_rc" = 0 ] && grep -q "\"status\": *\"ready\"" "$OUT/b-health.log"' "rc $b_health_rc"
yes_no "host B: the refresh reaches the recorder and is current" 'wait_status "d[\"historyFreshness\"][\"outcome\"] == \"current\" and d[\"historyFreshness\"][\"reason\"] is None" 180 && journal_has "history refresh finished.*outcome=Current"' "journal and status"
yes_no "host B: the saved source refreshed over verified TLS from the restored settings" 'journal_has "history refresh finished.*outcome=Current"' "journal"

# The refresh moved nothing but its own bookkeeping.
g 'sudo systemctl stop tesatlas-hub.service'
g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-b-refreshed.json"
db_compare "$OUT/db-live.json" "$OUT/db-b-refreshed.json" drive_repair_index_heads > "$OUT/db-b-refreshed-compare.txt"
cat "$OUT/db-b-refreshed-compare.txt"
yes_no "host B after its refresh still has host A's drive and charge IDs, counts and schema hash" 'grep -qx EQUAL "$OUT/db-b-refreshed-compare.txt"' "$(grep -E '^(ids_equal|schema_sha256|count_differences)' "$OUT/db-b-refreshed-compare.txt" | tr '\n' ' ') (drive_repair_index_heads, the refresh's own row, is not compared)"
g 'sudo systemctl start tesatlas-hub.service'
wait_ready http://127.0.0.1:8080/readyz 300

# Phones pair again with a new identity.
run_blocks b-lan "$install_guide" lan-identity lan-config lan-restart; b_lan_rc=$?
yes_no "host B: the guide's LAN steps succeed" '[ "$b_lan_rc" = 0 ]' "rc $b_lan_rc"
yes_no "host B: /readyz answers over TLS on its address" 'wait_ready "https://$guest_ip_b:8443/readyz" 300' "https://$guest_ip_b:8443/readyz"
run_blocks b-pair "$install_guide" lan-pair; b_pair_rc=$?
pairing_uri_b=$(grep -o 'teslatlas-hub://[^ ]*' "$OUT/b-pair.log" | head -n 1)
yes_no "host B: control pair prints a pairing link" '[ "$b_pair_rc" = 0 ] && [ -n "$pairing_uri_b" ]' "rc $b_pair_rc"
gr <<EOF
python3 /root/pkg/journey-probe.py pair '$pairing_uri_b' $guest_ip_b 8443 /root/pkg/api-state.json
EOF
want_snapshot "$expected_2" 120 "host B API after pairing again: drives 1101 to 1103, charges 1201 to 1203, car 202 absent (host A's IDs)"

# Back to host A.
on_b=0
VM_HOME=$b_home VM_SSH_PORT=$b_port "$vm" down "$arch" >/dev/null 2>&1 || true; b_up=0
overrides=$overrides_a; verified_tls=$verified_tls_a

# ---------------------------------------------------------------------------------------------
step "remove and purge leave no noise, and the documented commands remove the rest"
g 'sudo systemctl stop tesatlas-hub.service'
gr <<'EOF' 2>&1 | tee "$OUT/remove.log"
apt-get remove -y tesatlas-hub; echo "remove rc=$?"
dpkg -l tesatlas-hub | tail -n 1
test -d /var/lib/tesatlas-hub && echo "data kept" ; getent passwd tesatlas > /dev/null && echo "user kept"
EOF
yes_no "apt remove prints no Failed to stop or unit-not-loaded noise" '! grep -i -E "failed to stop|not loaded" "$OUT/remove.log"' "remove.log"
yes_no "apt remove keeps the data and the service user" 'grep -q "data kept" "$OUT/remove.log" && grep -q "user kept" "$OUT/remove.log"' "as documented"
# Files an owner adds as the guides say; the package does not know them.
gr <<'EOF'
install -d -m 0750 /etc/tesatlas-hub/tls
printf 'synthetic key\n' > /etc/tesatlas-hub/tls/hub.key
printf 'synthetic backup password\n' > /etc/tesatlas-hub/backup-password
EOF
verified_tls=1
run_blocks purge "$install_guide" remove-all; purge_rc=$?
yes_no "the guide's purge and delete commands succeed" '[ "$purge_rc" = 0 ]' "rc $purge_rc"
yes_no "purge prints no Failed to stop noise and no warning but the documented one about /etc/tesatlas-hub" '! grep -v "/etc/tesatlas-hub.* not empty so not removed" "$OUT/purge.log" | grep -i -E "failed to stop|not loaded|not empty so not removed|dpkg: warning|does not exist"' "purge.log"
gr <<'EOF' | tee "$OUT/after-purge.txt"
echo "dpkg: $(dpkg -l tesatlas-hub 2>&1 | tail -n 1)"
echo "data dir: $(test -e /var/lib/tesatlas-hub && echo present || echo gone)"
echo "config dir: $(test -e /etc/tesatlas-hub && echo present || echo gone)"
echo "user: $(getent passwd tesatlas || echo gone)"
echo "group: $(getent group tesatlas || echo gone)"
echo "left: $(find / -xdev -iname '*tesatlas*' -not -path '/proc/*' -not -path '/root/*' -not -path '/tmp/*' -not -path '/srv/*' -not -path '/var/cache/*' -not -path '/var/log/*' -not -path '/var/lib/dpkg/*' -not -path '/var/lib/apt/*' 2>/dev/null | tr '\n' ' ')"
EOF
yes_no "after the documented commands the keys and passwords, the data, the user and the group are gone" 'grep -q "^config dir: gone" "$OUT/after-purge.txt" && grep -q "^data dir: gone" "$OUT/after-purge.txt" && grep -q "^user: gone" "$OUT/after-purge.txt" && grep -q "^group: gone" "$OUT/after-purge.txt"' "$(tr '\n' ' ' < "$OUT/after-purge.txt" | cut -c1-300)"
yes_no "no stray Library directory was left anywhere" '! g "sudo find / -xdev -type d -name Library -not -path \"/proc/*\" 2>/dev/null" | grep -q .' "none"

# ---------------------------------------------------------------------------------------------
if [ -z "$previous_deb" ]; then
    ck NOTE "upgrade and downgrade steps" "skipped: set PREVIOUS_DEB to an older package of this architecture"
    finish
fi
step "install the previous build, import, back up, then upgrade to this build"
verified_tls=0
"$fixture" tls off --name "$fixture_name" --state "$fixture_state"
previous_base=$(basename "$previous_deb")
"$vm" scp "$arch" "$previous_deb" :/tmp/
g "sudo mv /tmp/$previous_base /root/pkg/previous.deb"
gr <<'EOF'
set -eu
cd /root/pkg
mkdir -p unpack && dpkg --fsys-tarfile "$(ls tesatlas-hub_*_*.deb | head -n 1)" | tar -x -C unpack ./usr/share/doc/tesatlas-hub/config.history-only.example.toml
mkdir -p /root/pkg/new && mv tesatlas-hub_*.deb /root/pkg/new/
mv previous.deb tesatlas-hub-previous.deb
apt-get install -y ./tesatlas-hub-previous.deb 2>&1 | tail -n 3
mkdir -p /usr/share/doc/tesatlas-hub
install -m 0644 unpack/usr/share/doc/tesatlas-hub/config.history-only.example.toml /usr/share/doc/tesatlas-hub/config.history-only.example.toml
dpkg -s tesatlas-hub | grep -E '^Version:'
/usr/bin/tesatlas-hub --version
EOF
run_blocks prev-config "$install_guide" history-config password-file source-check import; prev_rc=$?
yes_no "the previous build installs and imports" '[ "$prev_rc" = 0 ]' "rc $prev_rc"
run_script prev-start <<'EOF'
systemctl enable --now tesatlas-hub.service
EOF
{ settings_script; echo 'wait_for() { for i in $(seq 120); do curl -fsS -m 5 http://127.0.0.1:8080/readyz >/dev/null 2>&1 && return 0; sleep 2; done; return 1; }'; echo wait_for; } > "$OUT/script-prev-ready.sh"
yes_no "the previous build serves and is ready (plain loopback)" 'gr_file "$OUT/script-prev-ready.sh" >/dev/null 2>&1' "readyz"
gr <<'EOF'
python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub > /root/pkg/db-previous.json 2>/dev/null || true
EOF
previous_schema=$(g 'sudo python3 -c "import json; print(json.load(open(\"/root/pkg/db-previous.json\"))[\"user_version\"])"' 2>/dev/null || echo unknown)
echo "previous schema: $previous_schema"
run_blocks pre-upgrade-backup "$upgrade_guide" backup; pre_rc=$?
yes_no "the pre-upgrade backup is made and verified by the previous build" '[ "$pre_rc" = 0 ]' "rc $pre_rc"
g 'sudo sh -c "ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1"' > "$OUT/pre-upgrade-backup-name.txt"
backup_file=$(tr -d '\r\n' < "$OUT/pre-upgrade-backup-name.txt")
overrides="$overrides
BACKUP_FILE=$backup_file"
gr <<'EOF'
cp /var/lib/tesatlas-hub/hub.sqlite /root/pkg/hub.sqlite.previous
EOF
# The upgrade block as written: each build carries its own Debian version, so no --reinstall.
{ settings_script; echo 'cd /root/pkg/new'; need_block "$upgrade_guide" upgrade; } > "$OUT/script-upgrade.sh"

step "retired command proxy and Fleet Telemetry on the previous build: the upgrade is refused with the install intact, the printed commands clear them"
# Plant what a source build that added the two services leaves: programs, units, owner-edited 0600
# configuration files, both enabled and running (stand-in daemons that only sleep).
gr <<'EOF'
set -eu
install -d -m 0755 /usr/lib/tesatlas-hub
for program in tesla-http-proxy fleet-telemetry; do
  printf '#!/bin/sh\nexec sleep 100000\n' > /usr/lib/tesatlas-hub/$program
  chmod 0755 /usr/lib/tesatlas-hub/$program
done
for unit in tesatlas-command-proxy:tesla-http-proxy tesatlas-fleet-telemetry:fleet-telemetry; do
  cat > /usr/lib/systemd/system/${unit%%:*}.service <<UNIT
[Unit]
Description=Retired sidecar stand-in
[Service]
ExecStart=/usr/lib/tesatlas-hub/${unit##*:}
[Install]
WantedBy=multi-user.target
UNIT
done
printf 'TESLA_PROXY=owner-edited\n' > /etc/tesatlas-hub/command-proxy.env
printf '{"owner":"edited"}\n' > /etc/tesatlas-hub/fleet-telemetry.json
chmod 0600 /etc/tesatlas-hub/command-proxy.env /etc/tesatlas-hub/fleet-telemetry.json
systemctl daemon-reload
systemctl enable --now tesatlas-command-proxy.service tesatlas-fleet-telemetry.service
EOF
sidecar_facts() { gr <<'EOF'
for u in tesatlas-hub tesatlas-command-proxy tesatlas-fleet-telemetry; do
  echo "$u pid=$(systemctl show -p MainPID --value $u) $(systemctl is-active $u) $(systemctl is-enabled $u 2>&1)"
done
sha256sum /usr/bin/tesatlas-hub /usr/lib/systemd/system/tesatlas-hub.service /usr/lib/systemd/system/tesatlas-command-proxy.service \
  /usr/lib/systemd/system/tesatlas-fleet-telemetry.service /usr/lib/tesatlas-hub/tesla-http-proxy /usr/lib/tesatlas-hub/fleet-telemetry \
  /etc/tesatlas-hub/command-proxy.env /etc/tesatlas-hub/fleet-telemetry.json /etc/tesatlas-hub/config.toml
stat -c '%a %n' /etc/tesatlas-hub/command-proxy.env /etc/tesatlas-hub/fleet-telemetry.json
dpkg -s tesatlas-hub | grep '^Status:'
EOF
}
sidecar_facts > "$OUT/sidecar-before.txt"
yes_no "the planted sidecars are running and enabled beside the Hub" 'grep -q "^tesatlas-command-proxy pid=[1-9][0-9]* active enabled" "$OUT/sidecar-before.txt" && grep -q "^tesatlas-fleet-telemetry pid=[1-9][0-9]* active enabled" "$OUT/sidecar-before.txt"' "$(grep -c active "$OUT/sidecar-before.txt") units active"
gr_file "$OUT/script-upgrade.sh" 2>&1 | tee "$OUT/upgrade-refused.log"; refused_rc=${PIPESTATUS[0]}
yes_no "the upgrade over the sidecars fails" '[ "$refused_rc" != 0 ]' "rc $refused_rc"
yes_no "the message says the retired services are why, and that nothing was changed" 'grep -q "Tesatlas Hub cannot be upgraded" "$OUT/upgrade-refused.log" && grep -q "Nothing was changed. Run this one command as root, then upgrade again:" "$OUT/upgrade-refused.log"' "$(grep -m1 'cannot be upgraded' "$OUT/upgrade-refused.log" | cut -c1-120)"
yes_no "the message lists the services, programs and configuration files" 'grep -q "tesatlas-command-proxy.service: active" "$OUT/upgrade-refused.log" && grep -q "/usr/lib/tesatlas-hub/tesla-http-proxy" "$OUT/upgrade-refused.log" && grep -q "/etc/tesatlas-hub/fleet-telemetry.json" "$OUT/upgrade-refused.log"' "traces named"
sidecar_facts > "$OUT/sidecar-after-refusal.txt"
yes_no "the old installation is intact: same processes, files, modes and package state" 'cmp -s "$OUT/sidecar-before.txt" "$OUT/sidecar-after-refusal.txt"' "$(grep '^tesatlas-hub ' "$OUT/sidecar-after-refusal.txt")"
yes_no "the Hub's unit state is the same after the refused upgrade" '[ "$(grep "^tesatlas-hub " "$OUT/sidecar-before.txt")" = "$(grep "^tesatlas-hub " "$OUT/sidecar-after-refusal.txt")" ]' "$(grep '^tesatlas-hub ' "$OUT/sidecar-after-refusal.txt")"
yes_no "the refused upgrade left no backup or state behind" '! g "test -e /run/tesatlas-hub-package-upgrade || test -e /run/tesatlas-hub-maintainer.state"' "none in /run"
# The commands as printed (four-space lines of the message), run as root.
tr -d '\r' < "$OUT/upgrade-refused.log" | sed -n 's/^    \(.*\)$/\1/p' > "$OUT/script-retire.sh"
yes_no "the message prints commands" '[ -s "$OUT/script-retire.sh" ] && grep -q "^systemctl stop \"tesatlas-command-proxy.service\"" "$OUT/script-retire.sh" && grep -q "^cp -p " "$OUT/script-retire.sh"' "$(wc -l < "$OUT/script-retire.sh") lines"
gr_file "$OUT/script-retire.sh" 2>&1 | tee "$OUT/retire.log"; retire_rc=${PIPESTATUS[0]}
yes_no "the printed commands run" '[ "$retire_rc" = 0 ]' "rc $retire_rc"
gr <<'EOF' | tee "$OUT/sidecar-cleared.txt"
for u in tesatlas-command-proxy tesatlas-fleet-telemetry; do
  echo "$u load=$(systemctl show -p LoadState --value $u) active=$(systemctl is-active $u 2>&1) enabled=$(systemctl is-enabled $u 2>&1 | head -n 1)"
done
echo "files: $(find /usr/lib/tesatlas-hub /usr/lib/systemd/system/tesatlas-command-proxy.service /usr/lib/systemd/system/tesatlas-fleet-telemetry.service /etc/tesatlas-hub/command-proxy.env /etc/tesatlas-hub/fleet-telemetry.json -type f 2>/dev/null | tr '\n' ' ')"
echo "links: $(find /etc/systemd/system -name 'tesatlas-command-proxy*' -o -name 'tesatlas-fleet-telemetry*' | tr '\n' ' ')"
stat -c 'kept %a %n' /root/tesatlas-hub-retired-sidecars /root/tesatlas-hub-retired-sidecars/*
cat /root/tesatlas-hub-retired-sidecars/command-proxy.env
echo "hub: $(systemctl is-active tesatlas-hub) $(systemctl is-enabled tesatlas-hub) pid=$(systemctl show -p MainPID --value tesatlas-hub)"
EOF
yes_no "systemd no longer knows either service" 'grep -q "^tesatlas-command-proxy load=not-found active=inactive" "$OUT/sidecar-cleared.txt" && grep -q "^tesatlas-fleet-telemetry load=not-found active=inactive" "$OUT/sidecar-cleared.txt"' "load=not-found"
yes_no "their programs, unit files, links and configuration files are gone" 'grep -q "^files: *$" "$OUT/sidecar-cleared.txt" && grep -q "^links: *$" "$OUT/sidecar-cleared.txt"' "none left"
yes_no "the old configuration is kept in a private directory with its 0600 modes" 'grep -q "^kept 700 /root/tesatlas-hub-retired-sidecars$" "$OUT/sidecar-cleared.txt" && grep -q "^kept 600 .*command-proxy.env" "$OUT/sidecar-cleared.txt" && grep -q "^kept 600 .*fleet-telemetry.json" "$OUT/sidecar-cleared.txt" && grep -q "^TESLA_PROXY=owner-edited" "$OUT/sidecar-cleared.txt"' "copies"
before_hub_pid=$(sed -n 's/^tesatlas-hub pid=\([0-9]*\) .*/\1/p' "$OUT/sidecar-before.txt")
before_hub_state=$(sed -n 's/^tesatlas-hub pid=[0-9]* \(.*\)$/\1/p' "$OUT/sidecar-before.txt")
yes_no "the printed commands left the Hub's process and unit state alone" 'grep -q "^hub: $before_hub_state pid=$before_hub_pid$" "$OUT/sidecar-cleared.txt"' "$before_hub_state pid $before_hub_pid"

gr_file "$OUT/script-upgrade.sh" 2>&1 | tee "$OUT/upgrade.log"; upgrade_rc=${PIPESTATUS[0]}
yes_no "the upgrade block succeeds" '[ "$upgrade_rc" = 0 ]' "rc $upgrade_rc"
yes_no "after the printed commands the upgrade leaves no retired service, file or link" '[ -z "$(g "find /usr/lib/tesatlas-hub /usr/lib/systemd/system/tesatlas-command-proxy.service /usr/lib/systemd/system/tesatlas-fleet-telemetry.service /etc/tesatlas-hub/command-proxy.env /etc/tesatlas-hub/fleet-telemetry.json -type f 2>/dev/null")" ] && [ "$(g "systemctl show -p LoadState --value tesatlas-command-proxy; systemctl show -p LoadState --value tesatlas-fleet-telemetry" | tr "\n" " ")" = "not-found not-found " ]' "none"
yes_no "the upgrade kept the Hub enabled and left no state or backup in /run" 'g "systemctl is-enabled --quiet tesatlas-hub" && ! g "test -e /run/tesatlas-hub-package-upgrade || test -e /run/tesatlas-hub-maintainer.state"' "enabled"
yes_no "this build serves after the upgrade" 'wait_ready http://127.0.0.1:8080/readyz 300' "readyz"
g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-upgraded.json"
upgraded_schema=$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['user_version'])" "$OUT/db-upgraded.json")
yes_no "the data was migrated forward by the upgrade" '[ "$upgraded_schema" != "$previous_schema" ]' "schema $previous_schema -> $upgraded_schema"
yes_no "the upgraded Hub keeps car 101 only" 'status_has "[v[\"displayName\"] for v in d[\"vehicles\"]] == [\"Fixture 101\"]"' "status"

step "this build over data a newer build wrote: refused with a plain message, data untouched, no endless restart"
g 'sudo systemctl stop tesatlas-hub.service'
# Stand in for a newer build: raise the data's schema version by one. The refusal path is the real one.
g 'sudo python3 -c "import sqlite3; c = sqlite3.connect(\"/var/lib/tesatlas-hub/hub.sqlite\"); c.execute(\"pragma user_version = 86\"); c.commit(); c.close()"'
before_hash=$(g 'sudo sha256sum /var/lib/tesatlas-hub/hub.sqlite' | cut -d' ' -f1)
gr <<'EOF' 2>&1 | tee "$OUT/downgrade-refused.log"
cd /root/pkg/new
apt-get install -y --reinstall ./tesatlas-hub_*_"$(dpkg --print-architecture)".deb; echo "apt rc=$?"
echo "dpkg status: $(dpkg -s tesatlas-hub | grep '^Status:')"
EOF
yes_no "installing this build over newer data fails" 'grep -q "apt rc=[1-9]" "$OUT/downgrade-refused.log"' "apt rc"
yes_no "the message says the data is newer" 'grep -q "TESATLAS_DATA_NEWER_THAN_BUILD" "$OUT/downgrade-refused.log" && grep -q "newer than" "$OUT/downgrade-refused.log"' "$(grep -m1 TESATLAS_DATA_NEWER "$OUT/downgrade-refused.log" | cut -c1-160)"
yes_no "the message points to restoring a pre-upgrade backup" 'grep -q "restore a pre-upgrade backup" "$OUT/downgrade-refused.log" && grep -q "docs/releases/upgrade.md" "$OUT/downgrade-refused.log"' "backup route named"
yes_no "the message does not call it a failed migration" '! grep -q "schema migration failed" "$OUT/downgrade-refused.log"' "wording"
after_hash=$(g 'sudo sha256sum /var/lib/tesatlas-hub/hub.sqlite' | cut -d' ' -f1)
yes_no "the data file is byte-identical after the refusal" '[ "$before_hash" = "$after_hash" ]' "$before_hash"
yes_no "the service was left stopped" '! g "systemctl is-active --quiet tesatlas-hub"' "inactive"
g 'sudo systemctl reset-failed tesatlas-hub.service; sudo systemctl start --no-block tesatlas-hub.service'
unit_result=
for _ in $(seq 40); do
    unit_result=$(g 'systemctl show -p ActiveState -p Result -p NRestarts tesatlas-hub | tr "\n" " "')
    case $unit_result in *ActiveState=failed*) break ;; esac
    sleep 5
done
unit_restarts=$(printf '%s' "$unit_result" | sed -n 's/.*NRestarts=\([0-9]*\).*/\1/p')
yes_no "the unit ends failed after its start limit instead of restarting forever" 'case "$unit_result" in *ActiveState=failed*) [ "${unit_restarts:-99}" -le 10 ] ;; *) false ;; esac' "$unit_result"
yes_no "the journal says the data is newer and names the backup route" 'journal_has "the data is newer than this build" && journal_has "restore a pre-upgrade backup"' "journal"
yes_no "the data file is still byte-identical after the failed starts" '[ "$(g "sudo sha256sum /var/lib/tesatlas-hub/hub.sqlite" | cut -d" " -f1)" = "$before_hash" ]' "unchanged"
# Put the version back: the package finishes configuring and the Hub serves again.
g 'sudo systemctl stop tesatlas-hub.service; sudo systemctl reset-failed tesatlas-hub.service; sudo python3 -c "import sqlite3; c = sqlite3.connect(\"/var/lib/tesatlas-hub/hub.sqlite\"); c.execute(\"pragma user_version = 85\"); c.commit(); c.close()"'
gr <<'EOF' 2>&1 | tee "$OUT/configure-after-refusal.log"
dpkg --configure -a; echo "configure rc=$?"
systemctl start tesatlas-hub.service
EOF
yes_no "with the data version restored the package configures and the Hub serves" 'grep -q "configure rc=0" "$OUT/configure-after-refusal.log" && wait_ready http://127.0.0.1:8080/readyz 300' "readyz"

step "restore-data without the Hub home folder names the problem (this build)"
gr <<'EOF' 2>&1 | tee "$OUT/restore-nohome.log"
mv /var/lib/tesatlas-hub /var/lib/tesatlas-hub.away
install -d -o tesatlas -g tesatlas -m 0700 /srv/nohome
printf '%s\n' 'journey backup password' | runuser -u tesatlas -- /usr/bin/tesatlas-hub restore-data \
  --source "$(ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1)" --destination /srv/nohome/data; echo "rc=$?"
mv /var/lib/tesatlas-hub.away /var/lib/tesatlas-hub
rm -rf /srv/nohome
EOF
yes_no "restore-data into a missing Hub home gives a named error" 'grep -q "home_missing" "$OUT/restore-nohome.log" && grep -q "/var/lib/tesatlas-hub" "$OUT/restore-nohome.log" && ! grep -q "window_io" "$OUT/restore-nohome.log"' "$(grep -m1 home_missing "$OUT/restore-nohome.log" | cut -c1-200)"

step "an older package over newer data: refused, data untouched (older builds print the older wording)"
g 'sudo systemctl stop tesatlas-hub.service'
older_before=$(g 'sudo sha256sum /var/lib/tesatlas-hub/hub.sqlite' | cut -d' ' -f1)
gr <<'EOF' 2>&1 | tee "$OUT/older-over-newer.log"
cd /root/pkg
apt-get install -y --allow-downgrades ./tesatlas-hub-previous.deb; echo "apt rc=$?"
echo "dpkg status: $(dpkg -s tesatlas-hub | grep '^Status:')"
EOF
yes_no "installing the older package over newer data fails" 'grep -q "apt rc=[1-9]" "$OUT/older-over-newer.log"' "apt rc"
yes_no "the data file is byte-identical after the older build's refusal" '[ "$(g "sudo sha256sum /var/lib/tesatlas-hub/hub.sqlite" | cut -d" " -f1)" = "$older_before" ]' "$older_before"
ck NOTE "older builds keep their older wording" "their scripts and binary predate the plain message: $(grep -m1 -i "unsupported hub schema\|schema migration failed" "$OUT/older-over-newer.log" | cut -c1-160)"

step "the documented downgrade: back to the older build with the pre-upgrade backup"
run_blocks downgrade "$upgrade_guide" downgrade; downgrade_rc=$?
yes_no "the documented downgrade block succeeds" '[ "$downgrade_rc" = 0 ]' "rc $downgrade_rc"
yes_no "the older build serves the restored data" 'wait_ready http://127.0.0.1:8080/readyz 300' "readyz"
g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-downgraded.json"
downgraded_schema=$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['user_version'])" "$OUT/db-downgraded.json")
yes_no "the restored data is back at the previous schema" '[ "$downgraded_schema" = "$previous_schema" ]' "schema $downgraded_schema"
yes_no "the restored Hub shows car 101 only" 'status_has "[v[\"displayName\"] for v in d[\"vehicles\"]] == [\"Fixture 101\"]"' "status"
gr_file "$OUT/script-upgrade.sh" 2>&1 | tee "$OUT/upgrade-again.log" > /dev/null; again_rc=${PIPESTATUS[0]}
yes_no "upgrading again over the restored data works (a clean Hub-only upgrade: no retired service to clear)" '[ "$again_rc" = 0 ] && wait_ready http://127.0.0.1:8080/readyz 300' "rc $again_rc"
yes_no "the clean upgrade did not mention the retired services" '! grep -qi "cannot be upgraded\|retired" "$OUT/upgrade-again.log"' "no refusal"

finish
