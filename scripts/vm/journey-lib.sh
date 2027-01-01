#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck shell=bash disable=SC2034,SC2154,SC2016,SC2317,SC2329
# (sourced: the variables belong to the script that sources it, and the heredocs are meant for the guest)
# What the package journeys share: the checks, the guest's shells, the commands taken from the guides
# and the questions to the running Hub. Sourced by scripts/test-linux-history.sh and
# scripts/test-linux-recording.sh, which set OUT, arch, vm, install_guide, b_home, b_port, fixture,
# fixture_name, fixture_state and reader_password.
fails=0
on_b=0
b_up=0

ck() { # PASS|FAIL|NOTE name detail
    printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$OUT/checks.tsv"
    echo "CHECK $1 | $2 | $3"
    [ "$1" != FAIL ] || fails=$((fails + 1))
}
yes_no() { # name condition detail (the condition is evaluated)
    if eval "$2"; then ck PASS "$1" "$3"; else ck FAIL "$1" "$3"; fi
}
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
block() { # a block inside a list is indented; its marker and its lines lose that indent
    awk -v name="$2" '
        { text = $0; sub(/^ */, "", text) }
        text == "<!-- journey: " name " -->" { want = 1; next }
        want && text ~ /^```/ { if (!inside) { inside = 1; indent = length($0) - length(text); next } else { exit } }
        want && inside { line = $0; if (substr(line, 1, indent) ~ /^ *$/) line = substr(line, indent + 1); print line }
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
# The block name +e lets the blocks after it go on after a command that fails, as a reader's shell does:
# "systemctl is-active" of a stopped service is one.
run_blocks() {
    local logname=$1 guide=$2 b; shift 2
    { settings_script; for b in "$@"; do if [ "$b" = +e ]; then echo 'set +e'; else echo "echo '--- guide block: $b'"; need_block "$guide" "$b"; fi; done; } > "$OUT/script-$logname.sh"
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
# recorder_schema 4.5|4.6: give the synthetic recorder the schema of that release. Each Hub build reads one
# schema only, so a previous package from before recorder 4.6 was supported needs the earlier one.
recorder_schema() {
    case $1 in
        4.5) fixture_owner_sql "ALTER TABLE public.car_settings DROP COLUMN usable_kwh_new; DELETE FROM public.schema_migrations WHERE version = 20261208120000" ;;
        4.6) fixture_owner_sql "ALTER TABLE public.car_settings ADD COLUMN usable_kwh_new numeric(5,2) CHECK (usable_kwh_new > 0); INSERT INTO public.schema_migrations VALUES (20261208120000)" ;;
    esac
}
fixture_owner_sql() { FIXTURE_NAME=$fixture_name FIXTURE_STATE=$fixture_state "$fixture" psql -c "$1"; }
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
# cursor_reissue/physical.rs), and adds one fence, so that no sign-in of before the restore is used
# again (src/storage/restored_fence.rs); every other table must match.
extra = set(filter(None, sys.argv[3].split(",")))
skipped = [name for name in live["counts"] if name in extra or any(word in name for word in (
    "pairing", "device", "invitation", "cursor", "credential_legacy_fences", "key", "bearer", "physical_v3_delta_", "prepared_map_"))]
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

probe_unit() { # print owner, listeners and unit state of the running service
    gr <<'EOF'
pid=$(systemctl show -p MainPID --value tesatlas-hub)
echo "owner=$(stat -c %U /proc/$pid)"
echo "listeners=$(ss -H -ltnp | grep "pid=$pid," | awk '{print $4}' | tr '\n' ' ')"
echo "unit=$(systemctl is-enabled tesatlas-hub) $(systemctl is-active tesatlas-hub) restarts=$(systemctl show -p NRestarts --value tesatlas-hub)"
EOF
}

wait_status() { # PYTHON_EXPRESSION SECONDS
    local waited=0
    until status_has "$1"; do
        [ "$waited" -lt "$2" ] || return 1
        sleep 5; waited=$((waited + 5))
    done
}
