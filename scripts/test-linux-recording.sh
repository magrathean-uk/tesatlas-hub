#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2317,SC2329,SC2016,SC2034,SC2154
# (the checks run through eval and heredocs whose text is meant for the guest shell)
# Linux journey test for the Hub that records: one package as the real service on a fresh Debian 13 guest.
#
#   scripts/vm/vm.sh fetch amd64
#   PREVIOUS_DEB=old.deb scripts/vm/isolated.sh scripts/test-linux-recording.sh <tesatlas-hub_*.deb> <amd64|arm64>
#
# It walks an owner's whole way, with the commands of the guides as written (the blocks marked
# "<!-- journey: NAME -->"):
#   upgrade    an installed PREVIOUS_DEB that mirrors car 101 and still has the import table's earlier name:
#              the upgrade is refused with the old Hub running on, then done after the documented rename; the
#              paired phone keeps its history and the history is rebuilt once
#   switch     docs/operations/switch-to-recording.md step by step, including the wait for the routes
#   record     a drive and a charge, on the phone
#   timer      the packaged recording check reports to an https monitor
#   faults     while the car drives: kill -9, a reboot, a pulled network cable, a full disk
#   login      Tesla refuses the login: alarm, then a new sign-in
#   backup     a scheduled encrypted backup that fails (alarm) and then succeeds
#   stopped    a stopped service: alarm
#   restore    that backup on a second fresh guest, which does not record
#   goback     the way back to mirroring
#   rollback   PREVIOUS_DEB again: in place, and with the backup made before the upgrade
#   removal    remove and purge
#
# Tesla and the monitor are scripts/vm/stand-in.mjs on this host. The package is the shipped one: it has
# no test door, so the guest's /etc/hosts names this host for Tesla's three addresses and the guest trusts
# the test's own certificate authority. The recorder is fixtures/history-recorder. Because a guest that lost
# that hosts file would ask the real Tesla, the script refuses to run where a route to any network exists.
#
# The alarms are waited for in real time, and the guest runs under software emulation unless /dev/kvm
# exists: a whole run takes about two and a half hours.
#
# Needs what scripts/test-linux-history.sh needs, and node 22.
# Env: PREVIOUS_DEB   the older package (required)
#      OLD_IMPORT_TABLE  the earlier name of the configuration table [import_source], which this repository
#                     no longer holds (required; commit 5f715d88 was the last to read it)
#      PREVIOUS_RECORDER=4.5  that package reads the recorder 4.5 schema only; the recorder moves to 4.6
#                     after the upgrade
#      OUT            result directory (default ${TMPDIR:-/tmp}/linux-recording-out/<arch>); it holds pairing
#                     links, journals and backups of synthetic data
#      STEPS          the steps to run, in order (default: all). With KEEP_VM=1 from the run before, a later
#                     run in the same network goes on with the same guest
#      KEEP_VM=1      leave the guest, the recorder and the stand-in up
#      FIXTURE_NATIVE=1  the recorder's PostgreSQL without Docker; isolated.sh needs it
#      VM_*, BOOT_TIMEOUT   passed to scripts/vm/vm.sh
set -uo pipefail

[ "$#" -eq 2 ] || { echo "usage: $0 <tesatlas-hub_*.deb> <amd64|arm64>" >&2; exit 64; }
arch=$2
case $arch in amd64|arm64) ;; *) echo "arch must be amd64 or arm64" >&2; exit 64 ;; esac
[ -f "$1" ] || { echo "no such package: $1" >&2; exit 66; }
[ -f "${PREVIOUS_DEB:-}" ] || { echo "set PREVIOUS_DEB to an older package" >&2; exit 64; }
[ -n "${OLD_IMPORT_TABLE:-}" ] || { echo "set OLD_IMPORT_TABLE to the earlier name of the import table" >&2; exit 64; }
[ -z "$(ip route show default)$(ip -6 route show default)" ] \
    || { echo "this host has a route to other networks: run the test through scripts/vm/isolated.sh" >&2; exit 64; }
deb=$(readlink -f "$1")
previous_deb=$(readlink -f "$PREVIOUS_DEB")
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
vm=$root/scripts/vm/vm.sh
probe=$root/scripts/vm/journey-probe.py
stand_in=$root/scripts/vm/stand-in.mjs
fixture=$root/fixtures/history-recorder/up.sh
install_guide=$root/docs/guides/install-debian.md
upgrade_guide=$root/docs/releases/upgrade.md
recovery_guide=$root/docs/operations/backup-and-recovery.md
switch_guide=$root/docs/operations/switch-to-recording.md
runbook=$root/docs/operations/runbook.md
OUT=${OUT:-${TMPDIR:-/tmp}/linux-recording-out/$arch}
steps=${STEPS:-upgrade switch record timer faults login backup stopped restore goback rollback removal}
mkdir -p "$OUT"
case " $steps " in *" upgrade "*) : > "$OUT/checks.tsv" ;; esac
exec > >(tee -a "$OUT/journey.log") 2>&1

fixture_name=tesatlas-recorder-$arch
fixture_state=${TMPDIR:-/tmp}/tesatlas-recorder-$arch.state
export FIXTURE_NAME=$fixture_name FIXTURE_STATE=$fixture_state
FIXTURE_PORT=${FIXTURE_PORT:-55432}
control=http://127.0.0.1:${CONTROL_PORT:-18099}
a_home=${VM_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/tesatlas-vm}
b_home=$a_home-restore
case $arch in amd64) a_port_default=2201 ;; *) a_port_default=2202 ;; esac
b_port=${VM_SSH_PORT_B:-$(( ${VM_SSH_PORT:-$a_port_default} + 10 ))}
# shellcheck source=vm/journey-lib.sh disable=SC1091
. "$root/scripts/vm/journey-lib.sh"
cleanup() {
    [ "${KEEP_VM:-0}" != 1 ] || return 0
    VM_HOME=$b_home VM_SSH_PORT=$b_port "$vm" down "$arch" >/dev/null 2>&1 || true
    "$vm" down "$arch" >/dev/null 2>&1 || true
    "$fixture" down --name "$FIXTURE_NAME" --state "$FIXTURE_STATE" >/dev/null 2>&1 || true
    [ ! -s "$OUT/stand-in.pid" ] || kill "$(cat "$OUT/stand-in.pid")" 2>/dev/null || true
}
trap cleanup EXIT

# The condition first and the detail after it, so that the detail shows what the condition saw.
try() { if eval "$1"; then tried=PASS; else tried=FAIL; fi; }
tell() { ck "$tried" "$1" "$2"; }

guest_ip=10.0.2.15
backup_password="journey backup password"
encryption_key='synthetic "key" with \ and quotes'
before_drive=
base=$(basename "$deb")
previous_base=$(basename "$previous_deb")

tesla() { curl -fsS "$control/$1"; }                       # the stand-in's control listener
stand_in_has() { # a python expression over the stand-in's state d
    tesla state | python3 -c "import json, sys; d = json.load(sys.stdin); sys.exit(0 if ($1) else 1)"
}
until_true() { # SECONDS COMMAND...: poll until COMMAND succeeds
    local limit=$1 start=$SECONDS; shift
    until "$@"; do
        [ $((SECONDS - start)) -lt "$limit" ] || return 1
        sleep 5
    done
}
# The paired phone's view: {"drives": [...], "charges": [...]} of the one car.
phone() { gr <<'EOF'
python3 /root/pkg/journey-probe.py list /root/pkg/api-state.json
EOF
}
phone_has() { # a python expression over the phone's view d, and b, the view saved as "$OUT/phone-before.json"
    phone 2>>"$OUT/phone-errors.log" | tail -n 1 > "$OUT/phone-now.json"
    python3 - "$1" "$OUT/phone-now.json" "$OUT/phone-before.json" 2> "$OUT/phone-changed.txt" <<'PY'
import json, sys
def load(path):
    try:
        return json.load(open(path))
    except (OSError, ValueError):
        return None
d, b = load(sys.argv[2]), load(sys.argv[3])
if d is None:
    sys.exit(1)
ids = lambda view, kind: {item["id"] for item in view[kind]}
new = lambda kind: [item for item in d[kind] if item["id"] not in ids(b, kind)]
# Every earlier drive and charge is there with every value it had. A newer build may add fields.
changed = lambda: [(kind, item["id"], key, value, match.get(key) if match else "lost")
                   for kind in ("drives", "charges") for item in b[kind]
                   for match in [next((x for x in d[kind] if x["id"] == item["id"]), None)]
                   for key, value in item.items() if not match or match.get(key) != value]
kept = lambda: not changed()
same = lambda: kept() and not new("drives") and not new("charges")
if "kept()" in sys.argv[1] or "same()" in sys.argv[1]:
    print("changed:", changed()[:8], file=sys.stderr)
sys.exit(0 if eval(sys.argv[1]) else 1)
PY
}
phone_saves() { phone | tail -n 1 > "$OUT/phone-before.json"; }
phone_says() { python3 - "$OUT/phone-now.json" "$OUT/phone-before.json" <<'PY'
import json, sys
d, b = (json.load(open(path)) for path in sys.argv[1:3])
for kind in ("drives", "charges"):
    old = {item["id"] for item in b[kind]}
    for item in d[kind]:
        if item["id"] not in old:
            print(kind[:-1], {key: round(item[key], 2) for key in ("distance_km", "duration_min", "positions", "charge_energy_added", "samples") if item.get(key) is not None}, end=" ")
print("drives=%d charges=%d" % (len(d["drives"]), len(d["charges"])))
PY
}
checks() { # a python expression over the recording check's answer d
    local prog b64
    prog="import sys, json; d = json.loads(sys.stdin.read().strip().splitlines()[-1]); sys.exit(0 if ($1) else 1)"
    b64=$(printf '%s' "$prog" | base64 | tr -d '\n')
    gr <<EOF
runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml recording-check 2>/dev/null | python3 -c "\$(echo $b64 | base64 -d)"
EOF
}
check_line() { gr <<'EOF'
runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml recording-check 2>/dev/null | tail -n 1
EOF
}
recorder_has() { # a python expression over the car's recorderProgress entry v and the whole status d
    status_has "[v for v in d[\"recorderProgress\"][\"vehicles\"] if $1]"
}
# A report that was already missing would bring the alarm early, so each fault starts after a good one.
fault_starts() {
    local since; since=$(now_ms)
    try "until_true 700 stand_in_has '(d[\"monitor\"][\"last\"] or 0) > $since and not d[\"monitor\"][\"alarm\"]'"
    [ "$tried" = PASS ] || ck FAIL "the monitor gets a good report before the fault" "$(check_line | cut -c1-300)"
    fault_ms=$(now_ms)
}
alarm_within_15_minutes() { # NAME: an alarm raised since $fault_ms, at most 15 minutes after it
    until_true 900 stand_in_has "d['monitor']['alarm'] and d['monitor']['alarms'][-1]['raised'] > $fault_ms"
    try 'stand_in_has "d[\"monitor\"][\"alarm\"] and $fault_ms < d[\"monitor\"][\"alarms\"][-1][\"raised\"] <= $fault_ms + 900000"'
    tell "$1: the monitor raises the alarm within 15 minutes" "$(tesla state | python3 -c "import json, sys; a = json.load(sys.stdin)['monitor']['alarms']; print('%.1f minutes after the fault' % ((a[-1]['raised'] - $fault_ms) / 60000) if a else 'no alarm')"), check: $(check_line | cut -c1-300)"
}
alarm_clears() { # NAME
    try 'until_true 660 stand_in_has "not d[\"monitor\"][\"alarm\"]"'
    tell "$1: the alarm ends with the next good report" "check: $(check_line | cut -c1-200)"
}
now_ms() { echo $(($(date +%s) * 1000)); }
hub_cmd() { gr <<EOF
runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml $*
EOF
}
https_ready() { wait_ready "https://$guest_ip:8443/readyz" "${1:-300}"; }

common_overrides() {
    printf '%s\n' "SOURCE_HOST=10.0.2.2" "SOURCE_PORT=$FIXTURE_PORT" "LAN_IP=$guest_ip" \
        "SOURCE_PASSWORD='@@READER_PASSWORD@@'" "BACKUP_PASSWORD='$backup_password'" "BACKUP_FILE=$(cat "$OUT/backup-file" 2>/dev/null)"
}
# The guest's way to the stand-in: three names, one certificate authority.
point_guest_at_stand_in() {
    vmx scp "$arch" "$OUT/tls/ca.crt" :/tmp/journey-ca.crt
    gr <<'EOF'
install -m 0644 /tmp/journey-ca.crt /usr/local/share/ca-certificates/journey-ca.crt
update-ca-certificates >/dev/null 2>&1
echo '10.0.2.2 auth.tesla.com owner-api.teslamotors.com streaming.vn.teslamotors.com monitor.tesatlas.test' >> /etc/hosts
getent hosts auth.tesla.com owner-api.teslamotors.com streaming.vn.teslamotors.com
EOF
}
start_guest() { # boots the guest in use and puts the package and the probe into it
    vmx down "$arch" >/dev/null 2>&1 || true
    vmx up "$arch" || { ck FAIL "guest boots" "vm.sh up failed"; finish; }
    g 'sudo install -d -m 0700 /root/pkg /root/pkg/new'
    vmx scp "$arch" "$deb" "$previous_deb" "$probe" :/tmp/
    g "sudo mv /tmp/$base /root/pkg/new/; sudo mv /tmp/$previous_base /tmp/journey-probe.py /root/pkg/"
    point_guest_at_stand_in
}

start_hosts() {
    mkdir -p "$OUT/tls"
    "$vm" down "$arch" >/dev/null 2>&1 || true
    # shellcheck disable=SC2046  # one option or none
    "$fixture" up $([ "${FIXTURE_NATIVE:-0}" != 1 ] || echo --native) --name "$FIXTURE_NAME" --state "$FIXTURE_STATE" \
        --port "$FIXTURE_PORT" --bind 127.0.0.1 --hub none --host 10.0.2.2 --san 10.0.2.2 || { ck FAIL "recorder fixture starts" "up.sh failed"; finish; }
    reader_password=$(cat "$FIXTURE_STATE/reader-password")
    if [ "${PREVIOUS_RECORDER:-4.6}" = 4.5 ]; then recorder_schema 4.5; fi
    # The fixture's cars have the live stream off; the Hub takes that setting over, and this test wants the stream.
    fixture_owner_sql "UPDATE public.car_settings SET use_streaming_api = true WHERE id = 101"
    node "$stand_in" seal "$encryption_key" | "$fixture" psql || { ck FAIL "the recorder's stored login" "psql failed"; finish; }
    (
        cd "$OUT/tls" || exit 1
        openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 30 -subj "/CN=Tesatlas journey CA" -keyout ca.key -out ca.crt
        openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=stand-in" -keyout server.key -out server.csr
        printf 'subjectAltName=DNS:auth.tesla.com,DNS:owner-api.teslamotors.com,DNS:streaming.vn.teslamotors.com,DNS:monitor.tesatlas.test\nextendedKeyUsage=serverAuth\n' > server.ext
        openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial -days 30 -extfile server.ext -out server.crt
    ) 2>/dev/null
    [ ! -s "$OUT/stand-in.pid" ] || kill "$(cat "$OUT/stand-in.pid")" 2>/dev/null || true
    node "$stand_in" serve "$OUT/tls/server.crt" "$OUT/tls/server.key" 443 "${CONTROL_PORT:-18099}" >> "$OUT/stand-in.log" 2>&1 &
    echo $! > "$OUT/stand-in.pid"
    until_true 20 tesla state >/dev/null || { ck FAIL "the stand-in starts" "see stand-in.log"; finish; }
}

# ---------------------------------------------------------------------------------------------
step_upgrade() {
    step "a fresh guest with the previous package, which mirrors car 101 under the import table's earlier name"
    rm -f "$OUT/backup-file"
    start_hosts
    start_guest
    try 'g ". /etc/os-release; test \$VERSION_ID = 13 && ! getent passwd tesatlas" >/dev/null'
    tell "guest is a fresh Debian 13" "$(g 'uname -srm')"
    gr <<EOF 2>&1 | tee "$OUT/previous-install.log"
apt-get install -y /root/pkg/$previous_base; echo "apt rc=\$?"
/usr/bin/tesatlas-hub source
EOF
    try 'grep -qx "apt rc=0" "$OUT/previous-install.log"'
    tell "the previous package installs" "$(tail -n 1 "$OUT/previous-install.log")"
    overrides=$(common_overrides)
    run_blocks previous-config "$install_guide" history-config password-file >/dev/null
    g "sudo sed -i 's/^\[import_source\]/[$OLD_IMPORT_TABLE]/' /etc/tesatlas-hub/config.toml"
    run_blocks previous-import "$install_guide" source-check import start
    try 'grep -q "\"status\": *\"imported\"" "$OUT/previous-import.log" && wait_ready http://127.0.0.1:8080/readyz 300'
    tell "the previous Hub imports and runs with the table's earlier name" "table $OLD_IMPORT_TABLE"
    run_blocks previous-lan "$install_guide" lan-identity lan-config lan-restart >/dev/null
    https_ready
    pair_phone previous-pair
    "$fixture" advance
    try 'until_true 180 phone_has "len(d[\"drives\"]) == 2 and len(d[\"charges\"]) == 2 and all(x[\"positions\"] == 2 for x in d[\"drives\"])"'
    tell "the phone follows the recorder through the previous Hub" "2 drives, 2 charges, routes"
    phone_saves; cp "$OUT/phone-before.json" "$OUT/phone-mirrored.json"
    g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-previous.json"

    step "the upgrade: refused over the earlier table name with nothing lost, then done as the guide says"
    run_blocks pre-upgrade-backup "$upgrade_guide" backup; backup_rc=$?
    try '[ "$backup_rc" = 0 ]'
    tell "the previous build makes and verifies the backup" "rc $backup_rc"
    g 'sudo sh -c "ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1"' | tr -d '\r\n' > "$OUT/backup-file"
    overrides=$(common_overrides)
    g 'sudo systemctl start tesatlas-hub.service'; https_ready
    gr <<'EOF' 2>&1 | tee "$OUT/upgrade-refused.log"
cd /root/pkg/new
apt-get install -y ./tesatlas-hub_*.deb; echo "apt rc=$?"
/usr/bin/tesatlas-hub source
echo "unit=$(systemctl is-active tesatlas-hub) $(systemctl is-enabled tesatlas-hub)"
EOF
    try 'grep -q "^apt rc=[1-9]" "$OUT/upgrade-refused.log"'
    tell "the upgrade fails" "$(grep '^apt rc' "$OUT/upgrade-refused.log")"
    try 'grep -q "Import settings are in \[import_source\]" "$OUT/upgrade-refused.log" && grep -q "the new Hub refuses the configuration" "$OUT/upgrade-refused.log"'
    tell "the message names the configuration as the cause, and the table to use" "$(grep -m1 'refuses the configuration' "$OUT/upgrade-refused.log" | tr -d '\r' | cut -c1-200)"
    try '[ "$(tail -n 2 "$OUT/upgrade-refused.log" | head -n 1)" = "$(tail -n 1 "$OUT/previous-install.log")" ] && grep -qx "unit=active enabled" "$OUT/upgrade-refused.log" && https_ready'
    tell "the previous program is back and runs" "$(grep '^unit=' "$OUT/upgrade-refused.log")"
    try 'until_true 120 phone_has "same()"'
    tell "no data is lost by the refused upgrade" "the phone reads the same drives, charges and routes"
    cursor=$(journal_cursor)
    { echo "sed -i 's/^\[$OLD_IMPORT_TABLE\]/[import_source]/' /etc/tesatlas-hub/config.toml; cd /root/pkg/new"
      need_block "$upgrade_guide" upgrade-again
      cat <<'EOF'
echo "install rc=$?"
systemctl start tesatlas-hub.service
/usr/bin/tesatlas-hub source
echo "unit=$(systemctl is-active tesatlas-hub) $(systemctl is-enabled tesatlas-hub)"
EOF
    } | gr 2>&1 | tee "$OUT/upgrade.log"
    try 'grep -qx "install rc=0" "$OUT/upgrade.log" && grep -qx "unit=active enabled" "$OUT/upgrade.log" && https_ready'
    tell "after the rename the upgrade succeeds and the service runs" "$(grep '^https' "$OUT/upgrade.log")"
    if [ "${PREVIOUS_RECORDER:-4.6}" = 4.5 ]; then
        try 'until_true 180 status_has "d[\"historyFreshness\"][\"reason\"] == \"source_schema_unsupported\""'
        tell "over the earlier recorder release the upgraded Hub says that it cannot refresh" "$(hub_status | python3 -c 'import json, sys; h = json.load(sys.stdin)["historyFreshness"]; print({k: h.get(k) for k in ("outcome", "reason", "stale", "importing")})')"
        try 'until_true 120 phone_has "same()"'
        tell "and goes on serving the history" "$(phone_says)"
        recorder_schema 4.6
        g 'sudo systemctl restart tesatlas-hub.service'; https_ready
    fi
    try 'journal_gets "history rebuild finished" "$cursor" 600'
    tell "the one-time rebuild of the history runs and is published" "$(g "sudo journalctl -u tesatlas-hub --no-pager -o cat --after-cursor='$cursor'" | grep -c 'history rebuild started\|history rebuild finished') rebuild lines"
    try 'until_true 300 status_has "d[\"historyFreshness\"][\"outcome\"] == \"current\""'
    tell "the Hub is current after it" "historyFreshness"
    try 'until_true 300 phone_has "same()"'
    tell "the phone stays paired and reads the same history with its routes" "$(phone_says)"
    g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-upgraded.json"
    ck NOTE "data schema" "$(python3 -c "import json, sys; print(*[json.load(open(p))['user_version'] for p in sys.argv[1:]], sep=' -> ')" "$OUT/db-previous.json" "$OUT/db-upgraded.json")"
}
pair_phone() { # LOGNAME: a pairing link from the Hub in use, claimed by the probe
    run_blocks "$1" "$install_guide" lan-pair > /dev/null
    gr <<EOF
python3 /root/pkg/journey-probe.py pair '$(grep -o 'teslatlas-hub://[^ ]*' "$OUT/$1.log" | head -n 1)' $guest_ip 8443 /root/pkg/api-state.json
EOF
}

# ---------------------------------------------------------------------------------------------
waiting_routes() { hub_status | python3 -c 'import json, sys; print(sum(v["importedDriveRoutes"]["waiting"] for v in json.load(sys.stdin)["vehicles"]))'; }
step_switch() {
    step "the switch, steps 1 to 5: last import, the wait for the routes, the configuration, the take-over"
    run_blocks switch-stop "$switch_guide" +e switch-stop-hub
    try 'grep -qx inactive "$OUT/switch-stop.log" && grep -qx disabled "$OUT/switch-stop.log"'
    tell "step 2: the Hub is inactive and disabled" "as the guide shows"
    "$fixture" advance 2   # the recorder's last drive and charge, before it stops
    clients=$("$fixture" psql -At -c "SELECT usename, application_name, client_addr FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid() AND backend_type = 'client backend'")
    try '[ -z "$clients" ]'
    tell "step 3: no client of the recorder's database is left" "0 rows"
    run_blocks switch-import "$switch_guide" switch-last-import
    try 'grep -q "\"status\": *\"imported\"" "$OUT/switch-import.log"'
    tell "step 3: the last import succeeds" "imported"
    waiting=$(waiting_routes)
    try '[ "$waiting" -gt 0 ]'
    tell "step 3: the status counts the routes that still wait" "waiting $waiting"
    run_blocks switch-fetch "$switch_guide" switch-fetch-routes >/dev/null
    try 'until_true 600 status_has "all(v[\"importedDriveRoutes\"][\"waiting\"] == 0 for v in d[\"vehicles\"]) and d[\"historyFreshness\"][\"outcome\"] == \"current\""'
    tell "step 3: the Hub fetches them and is current" "waiting $(waiting_routes)"
    try 'until_true 120 phone_has "len(d[\"drives\"]) == 3 and len(d[\"charges\"]) == 3 and all(x[\"positions\"] == 2 for x in d[\"drives\"])"'
    tell "the phone has every imported drive with its route" "3 drives, 3 charges"
    phone_saves; cp "$OUT/phone-before.json" "$OUT/phone-imported.json"
    run_blocks switch-stop-2 "$switch_guide" +e switch-stop-again
    try 'grep -qx inactive "$OUT/switch-stop-2.log"'
    tell "step 3: the Hub is stopped again" "inactive"

    run_blocks switch-copy "$switch_guide" switch-copy-config
    try 'grep -qx "mode = \"history-only\"" "$OUT/switch-copy.log"'
    tell "step 4: the copy of the configuration says history-only" "config.history-only.toml"
    gr <<'EOF'
python3 - <<'PY'
import re
path = "/etc/tesatlas-hub/config.toml"
text = open(path).read()
text = text.replace('[import_source]\nmode = "history-only"\n', "").replace("[collector.legacy_auth]\nenabled = false\n", "")
open(path, "w").write(text + '\n[collector]\nmode = "always_on"\ninterval_seconds = 300\n')
PY
EOF
    run_blocks switch-config "$switch_guide" +e switch-check-config
    try 'grep -q "\"recording\":\"failed\"" "$OUT/switch-config.log" && ! grep -q "config_unreadable\|not_always_on\|collection_disabled" "$OUT/switch-config.log"'
    tell "step 4: the check finds no fault in the configuration" "$(tail -n 1 "$OUT/switch-config.log")"

    requests=$(tesla state | python3 -c 'import json, sys; print(sum(json.load(sys.stdin)["count"].values()))')
    "$fixture" psql -c 'SELECT pg_sleep(45)' >/dev/null 2>&1 &   # a dashboard that somebody forgot
    client=$!; sleep 2
    take_over takeover-refused
    try 'grep -q source_still_running "$OUT/takeover-refused.log"'
    tell "step 5: the take-over refuses while a client is connected" "$(tail -n 1 "$OUT/takeover-refused.log" | cut -c1-200)"
    wait "$client"
    take_over takeover
    try 'grep -q "\"status\": *\"taken_over\"" "$OUT/takeover.log" && grep -q "\"refreshProgress\": *\"none_sent\"" "$OUT/takeover.log" && stand_in_has "sum(d[\"count\"].values()) == $requests"'
    tell "step 5: the login is taken over and nothing was sent to Tesla" "$(grep taken_over "$OUT/takeover.log" | cut -c1-200)"

    step "the switch, steps 6 and 7: the recording Hub starts"
    run_blocks switch-start "$switch_guide" +e switch-start >/dev/null
    try 'until_true 180 status_has "d[\"legacyCredentials\"][\"refreshProgress\"] == \"completed\"" && stand_in_has "d[\"count\"][\"token\"] == 1 and d[\"count\"][\"reused_refresh\"] == 0"'
    tell "step 6: the service is active and the login was renewed once" "$(g 'systemctl is-active tesatlas-hub')"
    try 'until_true 420 checks "d[\"recording\"] == \"ok\" and d[\"delivery\"] in (\"ok\", \"waiting\")"'
    tell "step 7: the recording check says ok" "$(check_line)"
    try 'until_true 300 phone_has "same()"'
    tell "the same phone reads the same history" "$(phone_says)"
}
take_over() { # LOGNAME: step 5's command, with the two secrets typed at its prompts
    { settings_script; echo "TAKEOVER=(--source 'postgresql://fixture_owner@10.0.2.2:$FIXTURE_PORT/recorder' --allow-plaintext-source)"; echo 'set +e'; need_block "$switch_guide" switch-take-over; } > "$OUT/script-$1.sh"
    with_secrets < "$OUT/script-$1.sh" | g 'sudo tee /root/pkg/take-over.sh >/dev/null'
    printf '%s\n%s\n' "$(cat "$FIXTURE_STATE/owner-password")" "$encryption_key" | g 'sudo bash /root/pkg/take-over.sh' 2>&1 | tee "$OUT/$1.log"
}

# ---------------------------------------------------------------------------------------------
drive_starts() { tesla 'set?car=driving' >/dev/null; until_true 600 recorder_has 'v.get("openDriveSinceMs")'; }
drive_ends() { # the car parks; wait until the phone has the new drive
    tesla 'set?car=parked' >/dev/null
    until_true "${1:-1500}" phone_has "len(new('drives')) >= 1 and all(x['positions'] > 0 for x in new('drives'))"
}
step_record() {
    step "a recorded drive and a recorded charge"
    phone_saves
    try drive_starts
    tell "the Hub notices that the car drives" "$(check_line)"
    sleep 150
    try 'drive_ends && phone_has "len(d[\"cars\"]) == 1 and kept() and len(new(\"drives\")) == 1"'
    tell "the drive is on the phone, under the same car, beside the imported history" "$(phone_says)"
    try 'stand_in_has "d[\"count\"][\"stream_frames\"] > 100" && phone_has "new(\"drives\")[0][\"positions\"] > 100"'
    tell "the live stream gave the drive its points" "$(tesla state | python3 -c 'import json, sys; c = json.load(sys.stdin)["count"]; print(c["stream_sessions"], "sessions,", c["stream_frames"], "frames")')"
    phone_saves
    tesla 'set?car=charging' >/dev/null
    try 'until_true 900 recorder_has "v.get(\"openChargeSinceMs\")"'
    tell "the Hub notices the charge" "$(check_line)"
    sleep 150
    tesla 'set?car=parked' >/dev/null
    try 'until_true 1500 phone_has "kept() and len(new(\"charges\")) == 1 and new(\"charges\")[0][\"samples\"] > 0"'
    tell "the charge is on the phone" "$(phone_says)"
    try 'stand_in_has "d[\"count\"][\"commands\"] == 0 and d[\"unknown\"] == [] and d[\"count\"][\"reused_refresh\"] == 0"'
    tell "no command and no unknown request was sent to Tesla, and no one-time token twice" "$(tesla state | cut -c1-400)"
}

step_timer() {
    step "the packaged timer of the recording check, as the runbook says"
    overrides="$(common_overrides)
nano() { printf 'url = \"https://monitor.tesatlas.test/ping/journey\"\n' > \"\$1\"; }"
    run_blocks monitor "$runbook" check-monitor-file check-once
    try 'until_true 30 stand_in_has "d[\"monitor\"][\"pings\"] == 1"'
    tell "one run by hand reaches the monitor" "$(tail -n 2 "$OUT/monitor.log" | tr '\n' ' ' | cut -c1-300)"
    run_blocks monitor-enable "$runbook" check-enable
    try 'until_true 900 stand_in_has "d[\"monitor\"][\"pings\"] >= 3 and not d[\"monitor\"][\"alarm\"]"'
    tell "the timer goes on reporting by itself" "$(g 'systemctl list-timers tesatlas-recording-check.timer --no-pager' | sed -n 2p)"
    try '! g "sudo journalctl -u tesatlas-recording-check --no-pager" | grep -q "monitor.tesatlas.test"'
    tell "the monitor's address is not in the journal" "journal"
    overrides=$(common_overrides)
}

# ---------------------------------------------------------------------------------------------
recorded_again() { # NAME: after a fault the check is ok again and the drive reaches the phone
    try 'until_true 900 checks "d[\"recording\"] == \"ok\""'
    tell "$1: recording is ok again" "$(check_line)"
    sleep 60
    try 'drive_ends && phone_has "kept()"'
    tell "$1: the drive is on the phone and nothing earlier changed" "$(phone_says)"
    sleep 90   # a second part of the same drive would follow now
    phone_has "True"; ck NOTE "$1: what the fault left" "$(phone_says)"
    phone_saves
}
step_faults() {
    step "kill -9 while the car drives"
    phone_saves
    drive_starts; sleep 60
    old_pid=$(g 'systemctl show -p MainPID --value tesatlas-hub')
    g "sudo kill -9 $old_pid"
    try 'until_true 60 g "systemctl is-active --quiet tesatlas-hub && test \$(systemctl show -p MainPID --value tesatlas-hub) != $old_pid"'
    tell "kill -9: systemd starts a new process" "$(g 'systemctl show -p NRestarts tesatlas-hub')"
    recorded_again "kill -9"

    step "a reboot while the car drives"
    drive_starts; sleep 60
    "$vm" reboot "$arch" | tee "$OUT/reboot.txt"
    try 'grep -q rebooted "$OUT/reboot.txt" && https_ready 600'
    tell "reboot: the service comes back by itself" "$(cut -c1-200 "$OUT/reboot.txt")"
    recorded_again "reboot"
    try 'g "systemctl is-active tesatlas-recording-check.timer" | grep -qx active'
    tell "reboot: the timer comes back by itself" "active"

    step "a pulled network cable while the car drives"
    drive_starts; sleep 60
    "$vm" link "$arch" off; sleep 150; "$vm" link "$arch" on
    try 'until_true 120 g true'
    tell "network: the guest is back" "cable out for 150 s"
    recorded_again "network"

    step "a full disk while the car drives"
    drive_starts; sleep 60
    gr <<'EOF'
fallocate -l "$(df --output=avail -B1 / | tail -n 1)" /var/fill.1 || true
dd if=/dev/zero of=/var/fill.2 bs=1M 2>/dev/null || true
dd if=/dev/zero of=/var/fill.3 bs=4k 2>/dev/null || true
df -h / | tail -n 1
EOF
    try 'until_true 120 checks "d[\"recording\"] != \"ok\""'
    tell "full disk: the check names the disk" "$(check_line)"
    sleep 90
    try 'g "systemctl is-active tesatlas-hub" | grep -qx active'
    tell "full disk: the service is still there" "$(g 'systemctl show -p NRestarts tesatlas-hub; df --output=avail -B1 / | tail -n 1' | tr '\n' ' ')"
    g 'sudo rm -f /var/fill.1 /var/fill.2 /var/fill.3'
    recorded_again "full disk"
    try 'g "sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub" | grep -q "\"integrity\": \"ok\""'
    tell "the database is whole after the faults" "pragma integrity_check"
    try 'stand_in_has "d[\"count\"][\"reused_refresh\"] == 0 and d[\"count\"][\"commands\"] == 0"'
    tell "no one-time token was sent twice" "$(tesla state | cut -c1-300)"
}

# ---------------------------------------------------------------------------------------------
step_login() {
    step "Tesla refuses the login, then the owner signs in again"
    fault_starts
    tesla 'set?login=refused' >/dev/null
    alarm_within_15_minutes "lost login"
    try 'checks "any(\"sign_in_required\" in r or \"auth_terminal\" in r for r in d[\"reasons\"])"'
    tell "lost login: the check asks for a new sign-in" "$(check_line)"
    tokens=$(tesla state | python3 -c 'import json, sys; print(json.load(sys.stdin)["count"]["refused_token"])')
    sleep 60
    try 'stand_in_has "d[\"count\"][\"refused_token\"] == $tokens <= 2"'
    tell "lost login: the Hub does not go on asking for a token" "$tokens refused token requests"
    tesla 'set?login=ok' >/dev/null
    code=$(tesla code)
    hub_cmd setup begin > "$OUT/setup-begin.log" 2>&1
    gr <<EOF 2>&1 | tee "$OUT/setup-complete.log"
state=\$(echo '$(grep -o '"authorizeUrl": *"[^"]*"' "$OUT/setup-begin.log" | sed 's/.*"\(https[^"]*\)"/\1/')' | sed -n 's/.*[?&]state=\([^&]*\).*/\1/p')
printf 'tesla://auth/callback?code=%s&state=%s&issuer=https%%3A%%2F%%2Fauth.tesla.com%%2Foauth2%%2Fv3\n' '$code' "\$state" |
  runuser -u tesatlas -- /usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml setup complete
EOF
    try 'grep -q "\"status\": *\"signed_in\"" "$OUT/setup-complete.log"'
    tell "the new sign-in is accepted" "$(tail -n 1 "$OUT/setup-complete.log" | cut -c1-300)"
    try 'until_true 600 checks "d[\"recording\"] == \"ok\""'
    tell "recording goes on with it" "$(check_line)"
    alarm_clears "lost login"
}

# ---------------------------------------------------------------------------------------------
step_backup() {
    step "a scheduled encrypted backup: one that fails, then a good one"
    fault_starts
    gr <<EOF
set -e
install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-scheduled
install -o tesatlas -g tesatlas -m 0600 /dev/null /etc/tesatlas-hub/backup-password
printf '%s\n' '$backup_password' > /etc/tesatlas-hub/backup-password
cat >> /etc/tesatlas-hub/config.toml <<'TOML'

[backup]
enabled = true
destination = "/srv/tesatlas-hub-scheduled"
interval_hours = 1
keep = 3
password_source = "file"
password_file = "/etc/tesatlas-hub/backup-password"
TOML
install -d /etc/systemd/system/tesatlas-hub.service.d
printf '[Service]\nReadWritePaths=/srv/tesatlas-hub-scheduled\n' > /etc/systemd/system/tesatlas-hub.service.d/backup.conf
systemctl daemon-reload
systemctl restart tesatlas-hub.service
chmod 0000 /etc/tesatlas-hub/backup-password
EOF
    https_ready
    try 'until_true 300 checks "d.get(\"backup\") == \"failed\" and d[\"recording\"] == \"ok\""'
    tell "the first scheduled backup fails without its password" "$(check_line)"
    fault_ms=$(now_ms)
    alarm_within_15_minutes "failed backup"
    g 'sudo chmod 0600 /etc/tesatlas-hub/backup-password'
    try 'until_true 1200 checks "d.get(\"backup\") == \"ok\""'
    tell "the schedule tries again by itself and succeeds" "$(hub_cmd backup-status | tr -d '\n ' | cut -c1-300)"
    alarm_clears "failed backup"
}

step_stopped() {
    step "a stopped collector"
    fault_starts
    g 'sudo systemctl stop tesatlas-hub.service'
    alarm_within_15_minutes "stopped collector"
    g 'sudo systemctl start tesatlas-hub.service'; https_ready
    alarm_clears "stopped collector"
}

# ---------------------------------------------------------------------------------------------
step_restore() {
    step "the scheduled backup on a second fresh guest, which does not record"
    until_true 300 checks 'd.get("backup") == "ok"'
    hub_cmd backup-now | tail -n 3
    sleep 5
    phone_saves; cp "$OUT/phone-before.json" "$OUT/phone-recorded.json"
    g 'sudo systemctl stop tesatlas-hub.service'
    g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-recorded.json"
    file=$(g 'sudo sh -c "ls -t /srv/tesatlas-hub-scheduled/*.tlbk | head -n 1"' | tr -d '\r\n')
    g "sudo install -m 0644 '$file' /tmp/scheduled.tlbk"; vmx scp "$arch" :/tmp/scheduled.tlbk "$OUT/$(basename "$file")"
    try '! grep -q "Fixture 101\|SQLite format" "$OUT/$(basename "$file")"'
    tell "the backup is encrypted: no readable name of the car in it" "$(stat -c %s "$OUT/$(basename "$file")") bytes"
    # The first machine stays stopped, so that every request from now on would be the second one's.
    mkdir -p "$b_home"; ln -sfn "$a_home/cache" "$b_home/cache"
    on_b=1; start_guest; b_up=1
    vmx scp "$arch" "$OUT/$(basename "$file")" :/tmp/
    requests=$(tesla state | python3 -c 'import json, sys; print(sum(json.load(sys.stdin)["count"].values()))')
    g "sudo mv /tmp/$(basename "$file") /root/pkg/new/"
    { settings_script; echo 'cd /root/pkg/new'; need_block "$install_guide" install | sed 's/^apt install/apt-get install -y/'; need_block "$install_guide" history-config; } > "$OUT/script-b-install.sh"
    gr_file "$OUT/script-b-install.sh" > "$OUT/b-install.log" 2>&1
    { settings_script; echo 'cd /root/pkg/new'; need_block "$recovery_guide" clean-restore-stage; need_block "$recovery_guide" clean-restore; } > "$OUT/script-b-restore.sh"
    gr_file "$OUT/script-b-restore.sh" 2>&1 | tee "$OUT/b-restore.log"
    try 'grep -q "\"status\": *\"data_restored\"" "$OUT/b-restore.log"'
    tell "the second machine restores it" "data_restored"
    g 'sudo python3 /root/pkg/journey-probe.py db /var/lib/tesatlas-hub' > "$OUT/db-restored.json"
    python3 - "$OUT/db-recorded.json" "$OUT/db-restored.json" <<'PY' | tee "$OUT/restore-compare.txt"
import json, sys
a, b = (json.load(open(path)) for path in sys.argv[1:3])
print("ids_equal", a["ids"] == b["ids"], {kind: len(ids) for kind, ids in b["ids"].items()})
print("integrity", b["integrity"])
PY
    try 'grep -q "^ids_equal True" "$OUT/restore-compare.txt" && grep -qx "integrity ok" "$OUT/restore-compare.txt"'
    tell "the restored data has the same drives and charges" "$(head -n 1 "$OUT/restore-compare.txt")"
    run_blocks b-start "$install_guide" start lan-identity lan-config lan-restart > /dev/null
    https_ready
    pair_phone b-pair
    try 'until_true 300 phone_has "same()"'
    tell "a newly paired phone reads the same history there, recorded drives and routes included" "$(phone_says)"
    try 'checks "\"not_always_on\" in d[\"reasons\"]" && stand_in_has "sum(d[\"count\"].values()) == $requests"'
    tell "the second machine does not record and sends nothing to Tesla" "$(check_line | cut -c1-200)"
    vmx down "$arch"; on_b=0; b_up=0
    g 'sudo systemctl start tesatlas-hub.service'; https_ready
}

# ---------------------------------------------------------------------------------------------
step_goback() {
    step "the way back to mirroring"
    phone_saves
    g 'sudo systemctl disable --now tesatlas-recording-check.timer'
    run_blocks back-stop "$switch_guide" +e go-back-stop
    try '! g "systemctl is-active --quiet tesatlas-hub"'
    tell "go back 1: the Hub is stopped" "inactive"
    run_blocks back-sign-out "$switch_guide" go-back-sign-out
    try 'grep -q "\"status\": *\"signed_out\"" "$OUT/back-sign-out.log"'
    tell "go back 2: signed out" "$(tail -n 1 "$OUT/back-sign-out.log" | cut -c1-200)"
    run_blocks back-config "$switch_guide" go-back-config
    run_blocks back-start "$switch_guide" +e go-back-start
    try 'g "systemctl is-active tesatlas-hub" | grep -qx active && until_true 180 journal_has "always-on recording handed back"'
    tell "go back 4: the service runs and hands the recording back" "journal"
    try 'https_ready && until_true 300 phone_has "kept()"'
    tell "the phone keeps the recorded and the imported history" "$(phone_says)"
    "$fixture" psql <<'SQL'
INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES (1190, 101, (now() AT TIME ZONE 'utc') - interval '5 minutes', 300.0);
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
    (1390, 101, 1190, (now() AT TIME ZONE 'utc') - interval '5 minutes', -38.100000, -15.003000, 300.0),
    (1391, 101, 1190, (now() AT TIME ZONE 'utc') - interval '1 minute', -38.110000, -15.003000, 302.0);
UPDATE public.drives SET end_date = (now() AT TIME ZONE 'utc') - interval '1 minute', start_position_id = 1390, end_position_id = 1391,
    end_km = 302.0, distance = 2.0, duration_min = 4 WHERE id = 1190;
SQL
    try 'until_true 300 phone_has "kept() and len(new(\"drives\")) == 1" && until_true 120 status_has "d[\"historyFreshness\"][\"outcome\"] == \"current\""'
    tell "go back 5: the recorder's next drive reaches the phone" "$(phone_says)"
    phone_saves
}

step_rollback() {
    step "back to the previous package: in place, then with the backup made before the upgrade"
    gr <<EOF 2>&1 | tee "$OUT/rollback.log"
apt-get install -y --allow-downgrades /root/pkg/$previous_base; echo "apt rc=\$?"
/usr/bin/tesatlas-hub source
echo "unit=\$(systemctl is-active tesatlas-hub)"
EOF
    try 'grep -qx "apt rc=0" "$OUT/rollback.log" && grep -qx "unit=active" "$OUT/rollback.log" && https_ready'
    tell "the previous package installs over the data and runs" "$(tail -n 2 "$OUT/rollback.log" | tr '\n' ' ')"
    try 'until_true 600 phone_has "kept()"'
    tell "the phone reads the same history through it" "$(phone_says)"
    gr <<'EOF' 2>&1 | tee "$OUT/upgrade-after-rollback.log"
cd /root/pkg/new && apt-get install -y ./tesatlas-hub_*.deb; echo "apt rc=$?"
EOF
    try 'grep -qx "apt rc=0" "$OUT/upgrade-after-rollback.log" && https_ready && until_true 600 phone_has "kept()" && until_true 300 status_has "d[\"historyFreshness\"][\"outcome\"] == \"current\""'
    tell "the package under test upgrades it once more, and the phone reads the same history" "$(phone_says)"
    g "sudo apt-get install -y --allow-downgrades /root/pkg/$previous_base" > "$OUT/rollback-2.log" 2>&1
    { settings_script; need_block "$upgrade_guide" downgrade | sed 's/^dpkg --configure tesatlas-hub$/dpkg --configure -a/'; } > "$OUT/script-rollback-backup.sh"
    gr_file "$OUT/script-rollback-backup.sh" 2>&1 | tee "$OUT/rollback-backup.log"
    try 'https_ready && grep -q "data_restored" "$OUT/rollback-backup.log"'
    tell "the previous package restores its own backup and serves it" "data_restored"
    pair_phone rollback-pair
    cp "$OUT/phone-mirrored.json" "$OUT/phone-before.json"
    try 'until_true 300 phone_has "kept()"'
    tell "the phone, paired again, reads at least the history of before the upgrade" "$(phone_says)"
    try 'g "sudo test -s /var/lib/tesatlas-hub.newer/hub.sqlite"'
    tell "the newer data is kept beside it" "/var/lib/tesatlas-hub.newer"
}

step_removal() {
    step "remove and purge, of the package under test"
    gr <<'EOF' 2>&1 | tee "$OUT/removal.log"
cd /root/pkg/new && apt-get install -y ./tesatlas-hub_*.deb >/dev/null 2>&1; echo "install rc=$?"
install -o root -g root -m 0600 /dev/null /etc/tesatlas-hub/recording-check-monitor.conf
echo 'url = "https://monitor.tesatlas.test/ping/journey"' > /etc/tesatlas-hub/recording-check-monitor.conf
systemctl enable --now tesatlas-recording-check.timer
apt-get remove -y tesatlas-hub; echo "remove rc=$?"
echo "timer=$(systemctl is-active tesatlas-recording-check.timer) hub=$(systemctl is-active tesatlas-hub)"
test -s /var/lib/tesatlas-hub/hub.sqlite && test -e /etc/tesatlas-hub/config.toml && getent passwd tesatlas >/dev/null && echo "data, configuration and user kept"
apt-get purge -y tesatlas-hub; echo "purge rc=$?"
test -s /var/lib/tesatlas-hub/hub.sqlite && test ! -e /etc/tesatlas-hub/config.toml && test ! -e /etc/tesatlas-hub/recording-check-monitor.conf && echo "purge kept the data and removed the configuration"
find /etc/systemd /usr/lib/systemd -name 'tesatlas*' -not -name '*.d' -not -path '*.service.d/*'
echo "listed"
EOF
    try 'grep -qx "remove rc=0" "$OUT/removal.log" && grep -qx "timer=inactive hub=inactive" "$OUT/removal.log" && grep -qx "data, configuration and user kept" "$OUT/removal.log"'
    tell "remove stops the service and its timer, and keeps data, configuration and user" "$(grep '^timer=' "$OUT/removal.log")"
    try 'grep -qx "purge rc=0" "$OUT/removal.log" && grep -qx "purge kept the data and removed the configuration" "$OUT/removal.log"'
    tell "purge removes the configuration and the monitor file, and keeps the data" "as the guide's table says"
    try '[ "$(tail -n 2 "$OUT/removal.log" | head -n 1 | grep -c /systemd/)" = 0 ]'
    tell "no unit or link of the package is left" "$(tail -n 2 "$OUT/removal.log" | head -n 1)"
    run_blocks remove-all "$install_guide" +e remove-all >/dev/null   # its purge finds nothing more to do
    try '! g "getent passwd tesatlas || test -e /var/lib/tesatlas-hub || test -e /etc/tesatlas-hub" >/dev/null'
    tell "the guide's last commands remove the rest" "user, data and configuration gone"
}

case " $steps " in *" upgrade "*) reader_password= ;; *) reader_password=$(cat "$FIXTURE_STATE/reader-password") ;; esac
for name in $steps; do
    if [ "$name" != upgrade ]; then overrides=$(common_overrides); fi
    "step_$name"
done
finish
