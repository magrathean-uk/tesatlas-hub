#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
test_root=$(mktemp -d "${TMPDIR:-/tmp}/tesatlas-hub-package-test.XXXXXX")
trap 'find "$test_root" -depth -delete' EXIT HUP INT TERM
maintainer_bin="$test_root/maintainer-bin"
elf_bin="$test_root/elf-bin"
systemd_dir="$test_root/systemd"
systemctl_log="$test_root/systemctl.log"
hub_status_log="$test_root/hub-status.log"
maintainer_state="$test_root/maintainer.state"
upgrade_backup="$test_root/upgrade-backup"
config_file="$test_root/config.toml"
installed_binary="$test_root/tesatlas-hub"
installed_unit="$test_root/tesatlas-hub.service"
installed_terminal_failure_target="$test_root/tesatlas-hub-terminal-failure.target"
schema_upgraded="$test_root/schema-upgraded"
maintscript_log="$test_root/maintscript.log"
captured_control="$test_root/control"
mkdir -p "$maintainer_bin" "$elf_bin" "$systemd_dir"
export TESATLAS_HUB_MAINTAINER_STATE_FILE="$maintainer_state"
export TESATLAS_HUB_HEALTH_ATTEMPTS=2
export TESATLAS_HUB_HEALTH_DELAY_SECONDS=0
export TESATLAS_HUB_SETTLE_SECONDS=0
# The Hub's earlier name, kept out of the real filesystem.
export TESATLAS_HUB_FORMER_DATA_DIR="$test_root/former-data"
export TESATLAS_HUB_FORMER_BINARY="$test_root/former-binary"
export TESATLAS_HUB_HEALTH_TIMEOUT_SECONDS=1
export TESATLAS_HUB_RUNUSER="$maintainer_bin/runuser"
export TESATLAS_HUB_TIMEOUT="$maintainer_bin/timeout"
export TESATLAS_HUB_UPGRADE_BACKUP_DIR="$upgrade_backup"
export TESATLAS_HUB_CONFIG="$config_file"
export TESATLAS_HUB_BINARY="$installed_binary"
export TESATLAS_HUB_UNIT_FILE="$installed_unit"
export TESATLAS_HUB_TERMINAL_FAILURE_TARGET_FILE="$installed_terminal_failure_target"
export HUB_SCHEMA_UPGRADED_FILE="$schema_upgraded"
export TESATLAS_HUB_DATA_DIR="$test_root/data"
# The retired sidecars of a predecessor that shipped them, kept out of the real filesystem.
sidecar_dir="$test_root/sidecars"
export TESATLAS_COMMAND_PROXY_BINARY="$sidecar_dir/lib/tesla-http-proxy"
export TESATLAS_FLEET_TELEMETRY_BINARY="$sidecar_dir/lib/fleet-telemetry"
export TESATLAS_COMMAND_PROXY_UNIT_FILE="$sidecar_dir/unit/tesatlas-command-proxy.service"
export TESATLAS_FLEET_TELEMETRY_UNIT_FILE="$sidecar_dir/unit/tesatlas-fleet-telemetry.service"
export TESATLAS_COMMAND_PROXY_CONFIG="$sidecar_dir/etc/command-proxy.env"
export TESATLAS_FLEET_TELEMETRY_CONFIG="$sidecar_dir/etc/fleet-telemetry.json"
export TESATLAS_HUB_SYSTEMD_ADMIN_DIR="$test_root/etc-systemd"
retired_keep_dir="$test_root/retired-keep"
export TESATLAS_HUB_RETIRED_KEEP_DIR="$retired_keep_dir"
# The recording-check timer's receipt and the owner's monitor file.
timer_state="$test_root/timer.state"
monitor_file="$test_root/recording-check-monitor.conf"
export TESATLAS_HUB_TIMER_STATE_FILE="$timer_state"
export TESATLAS_HUB_MONITOR_FILE="$monitor_file"
check_service_unit="$root/packaging/linux/tesatlas-recording-check.service"
check_timer_unit="$root/packaging/linux/tesatlas-recording-check.timer"

grep -Fqx 'StateDirectoryMode=0700' "$root/packaging/linux/tesatlas-hub.service" || {
    echo 'test-linux-packaging: systemd state directory is not private' >&2
    exit 1
}
grep -Fqx 'StartLimitIntervalSec=300' "$root/packaging/linux/tesatlas-hub.service" \
    || { echo 'test-linux-packaging: missing service restart interval limit' >&2; exit 1; }
grep -Fqx 'StartLimitBurst=5' "$root/packaging/linux/tesatlas-hub.service" \
    || { echo 'test-linux-packaging: missing service restart burst limit' >&2; exit 1; }
for setting in \
    'UMask=0077' \
    'LimitCORE=0' \
    'CapabilityBoundingSet=' \
    'NoNewPrivileges=true' \
    'PrivateDevices=true' \
    'PrivateTmp=true' \
    'ProtectControlGroups=true' \
    'ProtectHome=true' \
    'ProtectKernelModules=true' \
    'ProtectKernelTunables=true' \
    'ProtectSystem=strict' \
    'RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6' \
    'RestrictSUIDSGID=true' \
    'ReadWritePaths=/var/lib/tesatlas-hub' \
    'SystemCallArchitectures=native'; do
    for hardened_unit in "$root/packaging/linux/tesatlas-hub.service" "$check_service_unit"; do
        grep -Fqx "$setting" "$hardened_unit" \
            || { echo "test-linux-packaging: missing hardening in ${hardened_unit##*/}: $setting" >&2; exit 1; }
    done
done
fail() {
    echo "test-linux-packaging: $*" >&2
    if [ -f "$test_root/package-output" ]; then
        sed -n '1,20p' "$test_root/package-output" >&2
    fi
    exit 1
}

require_log() {
    grep -Fqx "$1" "$systemctl_log" || fail "missing systemctl call: $1"
}

test_sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    else
        shasum -a 256 "$1" | awk '{print $1}'
    fi
}

# The Linux package ships only tesatlas-hub: the retired command proxy and Fleet
# Telemetry sidecars have no unit, conffile, lock, binary or reference left.
[ "$(cd "$root/packaging/linux" && find . -type f | LC_ALL=C sort | tr '\n' ' ')" = \
    './config.address-lookup.example.toml ./config.history-only.example.toml ./config.toml ./control.in ./postinst ./postrm ./preinst ./prerm ./tesatlas-hub.service ./tesatlas-recording-check.service ./tesatlas-recording-check.timer ' ] \
    || fail 'packaging/linux holds files other than the Hub package payload'
grep -Fqx 'Wants=network-online.target' "$root/packaging/linux/tesatlas-hub.service" \
    || fail 'Hub unit wants more than the network target'
for retired in command-proxy fleet-telemetry terminal-failure; do
    if grep -Fiq "$retired" "$root/packaging/linux/tesatlas-hub.service" \
        "$root/packaging/linux/control.in" "$root/packaging/linux/config.toml"; then
        fail "Hub unit, control or config still mention $retired"
    fi
done
if grep -Fq python3 "$root/packaging/linux/control.in"; then
    fail 'package still depends on python3, which no maintainer script uses'
fi
for script in preinst postinst prerm postrm; do
    if grep -Eiq 'python' "$root/packaging/linux/$script"; then
        fail "maintainer script uses python: $script"
    fi
done
# No sidecar migration, backup, restore or conffile helper is left in the scripts:
# only preinst names the sidecars, to refuse an upgrade over them.
for script in postinst postrm prerm; do
    if grep -Eiq 'proxy|telemetry|sidecar|conffile|maintscript' "$root/packaging/linux/$script"; then
        fail "maintainer script still mentions the retired sidecars: $script"
    fi
done
if grep -Eq 'rm_conffile|maintscript|restore_sidecar|retire_sidecar|\.enabled|systemctl (enable|start|stop|disable) .*(proxy|telemetry)|backup_optional_file .*(proxy|telemetry)' \
    "$root/packaging/linux/preinst"; then
    fail 'preinst still migrates, backs up or restores a retired sidecar'
fi
grep -Fq 'sidecar' "$root/packaging/linux/preinst" || fail 'preinst does not refuse over the retired sidecars'
grep -Fqx 'Restart=always' "$root/packaging/linux/tesatlas-hub.service" \
    || fail 'Hub does not self-heal after an unexpected clean exit'
grep -Fqx 'RestartMode=direct' "$root/packaging/linux/tesatlas-hub.service" \
    || fail 'Hub unit does not restart directly'
for setting in \
    'Type=oneshot' \
    'User=tesatlas' \
    'Group=tesatlas' \
    'LoadCredential=monitor:/etc/tesatlas-hub/recording-check-monitor.conf' \
    'ExecStart=/usr/bin/tesatlas-hub --config /etc/tesatlas-hub/config.toml recording-check' \
    'ExecStartPost=/usr/bin/curl -q --silent --config %d/monitor --proto =https --fail --output /dev/null --max-time 20' \
    'TimeoutStartSec=2min'; do
    grep -Fqx "$setting" "$check_service_unit" || fail "recording-check service lacks: $setting"
done
for setting in 'OnBootSec=5min' 'OnUnitActiveSec=5min' 'AccuracySec=30s' '[Install]' 'WantedBy=timers.target'; do
    grep -Fqx "$setting" "$check_timer_unit" || fail "recording-check timer lacks: $setting"
done
if grep -Fqx '[Install]' "$check_service_unit"; then
    fail 'the recording-check service can be enabled by itself'
fi
if grep -Eq '^(Assert|Condition)' "$check_service_unit" "$check_timer_unit"; then
    fail 'a recording-check unit has a condition that can leave its timer waiting'
fi
# The package never creates or changes the owner's file; only purge names it.
if grep -Fq recording-check-monitor "$root/packaging/linux/preinst" \
    "$root/packaging/linux/postinst" "$root/packaging/linux/prerm" "$root/scripts/build-deb.sh"; then
    fail 'something other than postrm names the monitor file'
fi
# The unit's own curl command refuses an address without TLS, before it connects,
# and writes nothing that the journal would keep.
post_command=$(sed -n 's/^ExecStartPost=//p' "$check_service_unit")
if [ -x "${post_command%% *}" ]; then
    mkdir "$test_root/credentials"
    printf '%s\n' 'url = "http://127.0.0.1:9/ping/test"' > "$test_root/credentials/monitor"
    post_command=$(printf '%s' "$post_command" | sed "s|%d|$test_root/credentials|")
    curl_status=0
    (
        set -f
        # shellcheck disable=SC2086
        set -- $post_command
        "$@"
    ) > "$test_root/curl-output" 2>&1 || curl_status=$?
    # 1 is "unsupported protocol"; a connection that was tried would end with 7.
    if [ "$curl_status" -ne 1 ] || [ -s "$test_root/curl-output" ]; then
        fail "curl did not refuse an http address quietly (exit $curl_status): $(cat "$test_root/curl-output")"
    fi
fi


for utility in getent adduser chown chmod; do
    printf '%s\n' '#!/bin/sh' 'exit 0' > "$maintainer_bin/$utility"
    chmod 0755 "$maintainer_bin/$utility"
done
printf '%s\n' \
    '#!/bin/sh' \
    'printf "%s\n" "$*" >> "$MAINTSCRIPT_LOG"' > "$maintainer_bin/dpkg-maintscript-helper"
chmod 0755 "$maintainer_bin/dpkg-maintscript-helper"
export MAINTSCRIPT_LOG="$maintscript_log"
export TEST_ROOT="$test_root"
export TEST_REAL_PATH="$PATH"
: > "$maintscript_log"
printf '%s\n' \
    '#!/bin/sh' \
    'set -eu' \
    'case " $* " in' \
    '  *" -d "*)' \
    '    for dir_argument; do :; done' \
    '    printf "%s\\n" "$*" >> "$TEST_ROOT/install-dirs.log"' \
    '    case "$dir_argument" in "$TEST_ROOT"/*) mkdir -p "$dir_argument" ;; esac' \
    '    install_mode=' \
    '    previous_argument=' \
    '    for mode_argument; do [ "$previous_argument" = -m ] && install_mode=$mode_argument; previous_argument=$mode_argument; done' \
    '    case "$dir_argument" in "$TEST_ROOT"/*) [ -z "$install_mode" ] || chmod "$install_mode" "$dir_argument" ;; esac' \
    '    exit 0' \
    '    ;;' \
    'esac' \
    'previous=' \
    'last=' \
    'for value in "$@"; do previous=$last; last=$value; done' \
    'if [ "$previous" = /dev/null ]; then' \
    '  mkdir -p "$(dirname -- "$last")"' \
    '  : > "$last"' \
    'elif [ -f "$previous" ]; then' \
    '  mkdir -p "$(dirname -- "$last")"' \
    '  cp "$previous" "$last"' \
    'fi' > "$maintainer_bin/install"
chmod 0755 "$maintainer_bin/install"
printf '%s\n' \
    '#!/bin/sh' \
    'shift' \
    'exec "$@"' > "$maintainer_bin/timeout"
chmod 0755 "$maintainer_bin/timeout"
printf '%s\n' \
    '#!/bin/sh' \
    '# The folder commands the package runs as the service account run for real.' \
    'case "${4:-}" in mkdir|chmod) shift 3; PATH=$TEST_REAL_PATH; export PATH; exec "$@" ;; esac' \
    'printf "%s\\n" "$*" >> "$HUB_STATUS_LOG"' \
    'case " $* " in' \
    '  *" source "*)' \
    '    # The program of the package under test, or the one a rollback put back.' \
    '    if grep -Fqx old-binary "$TESATLAS_HUB_BINARY"; then echo "https://hub.example/tree/older"' \
    '    else echo "https://hub.example/tree/$HUB_PACKAGE_COMMIT"; fi' \
    '    exit 0' \
    '    ;;' \
    '  *" config-data-directory "*)' \
    '    [ "${HUB_CONFIG_REFUSED:-0}" = 1 ] || exit 0' \
    '    echo "tesatlas-hub: synthetic refusal of public_url" >&2; exit 1' \
    '    ;;' \
    '  *" init "*)' \
    '    [ "${HUB_MIGRATION_READY:-1}" = 1 ] || { echo "tesatlas-hub: synthetic full disk" >&2; exit 1; }' \
    '    : > "$HUB_SCHEMA_UPGRADED_FILE"; exit 0' \
    '    ;;' \
    '  *" preflight "*)' \
    '    # Like the real Hub: an older supported schema passes, and every answer' \
    '    # carries the versions, a history-only one on standard error.' \
    '    stored=${HUB_STORED_SCHEMA:-85}' \
    '    [ ! -f "$HUB_SCHEMA_UPGRADED_FILE" ] || stored=85' \
    '    [ "${HUB_DATA_NEWER:-0}" != 1 ] || stored=99' \
    '    versions="schema stored=$stored supported=85"' \
    '    if [ "$stored" = 99 ]; then' \
    '      echo "tesatlas-hub: unsupported hub schema version 99: the data is newer than this build ($versions)" >&2; exit 1' \
    '    fi' \
    '    if [ "${HUB_PREFLIGHT_READY:-1}" != 1 ]; then' \
    '      echo "tesatlas-hub: synthetic preflight refusal ($versions)" >&2; exit 1' \
    '    fi' \
    '    if [ "${HUB_HISTORY_ONLY:-0}" = 1 ]; then' \
    '      echo "$versions" >&2; echo "{\"state\":\"history_only\",\"status\":\"ready\"}"; exit 0' \
    '    fi' \
    '    echo "{\"status\":\"ready\",\"storedSchemaVersion\":$stored,\"supportedSchemaVersion\":85,\"version\":\"1\"}"' \
    '    exit 0' \
    '    ;;' \
    '  *" doctor "*) [ "${HUB_DOCTOR_READY:-1}" = 1 ]; exit ;;' \
    'esac' \
    '# Only a running Hub fills in the setting that status asks it for.' \
    'answered="\"effectiveAddressLookupEnabled\":false,"' \
    '[ "${HUB_PROCESS_SILENT:-0}" != 1 ] || answered=' \
    'if [ "${HUB_UNCONFIGURED:-0}" = 1 ]; then' \
    '  printf "%s\n" "{$answered\"ready\":false,\"vehicles\":[]}"' \
    '  exit 0' \
    'fi' \
    'if [ "${HUB_READY:-1}" = 1 ]; then' \
    '  printf "%s\n" "{$answered\"ready\":true}"' \
    'else' \
    '  printf "%s\n" "{\"collectionMode\":\"${HUB_MODE:-windows}\",$answered\"readinessReason\":\"${HUB_REASON:-catalogue_unavailable}\",\"ready\":false}"' \
    'fi' > "$maintainer_bin/runuser"
chmod 0755 "$maintainer_bin/runuser"
printf '%s\n' \
    '#!/bin/sh' \
    'printf "%s\\n" "$*" >> "$SYSTEMCTL_LOG"' \
    'service_name=${3:-${2:-}}' \
    'if [ "$1" = show ]; then for service_name; do :; done; fi' \
    'case "$service_name" in' \
    '  tesatlas-hub.service)' \
    '    present=${SYSTEMCTL_HUB_PRESENT:-1}' \
    '    active=${SYSTEMCTL_HUB_ACTIVE:-${SYSTEMCTL_ACTIVE:-0}}' \
    '    enabled=${SYSTEMCTL_HUB_ENABLED:-${SYSTEMCTL_ENABLED:-0}}' \
    '    failed=${SYSTEMCTL_HUB_FAILED:-0}' \
    '    ;;' \
    '  tesatlas-command-proxy.service)' \
    '    present=${SYSTEMCTL_PROXY_PRESENT:-0}' \
    '    active=${SYSTEMCTL_PROXY_ACTIVE:-0}' \
    '    enabled=${SYSTEMCTL_PROXY_ENABLED:-0}' \
    '    failed=${SYSTEMCTL_PROXY_FAILED:-0}' \
    '    ;;' \
    '  tesatlas-fleet-telemetry.service)' \
    '    present=${SYSTEMCTL_TELEMETRY_PRESENT:-0}' \
    '    active=${SYSTEMCTL_TELEMETRY_ACTIVE:-0}' \
    '    enabled=${SYSTEMCTL_TELEMETRY_ENABLED:-0}' \
    '    failed=${SYSTEMCTL_TELEMETRY_FAILED:-0}' \
    '    ;;' \
    '  tesatlas-recording-check.timer)' \
    '    present=${SYSTEMCTL_TIMER_PRESENT:-0}' \
    '    active=${SYSTEMCTL_TIMER_ACTIVE:-0}' \
    '    enabled=${SYSTEMCTL_TIMER_ENABLED:-0}' \
    '    failed=0' \
    '    ;;' \
    '  tesatlas-recording-check.service)' \
    '    present=${SYSTEMCTL_TIMER_PRESENT:-0}; active=0; enabled=0; failed=0' \
    '    ;;' \
    '  *) present=0; active=0; enabled=0; failed=0 ;;' \
    'esac' \
    'case "$service_name" in' \
    '  tesatlas-command-proxy.service|tesatlas-fleet-telemetry.service)' \
    '    while IFS= read -r logged; do' \
    '      case "$logged" in' \
    '        "stop $service_name") [ "${SYSTEMCTL_FAIL_STOP_SERVICE:-}" = "$service_name" ] || active=0 ;;' \
    '        "start $service_name") active=1 ;;' \
    '        "disable $service_name") [ "${SYSTEMCTL_FAIL_DISABLE_SERVICE:-}" = "$service_name" ] || enabled=0 ;;' \
    '        "enable $service_name") enabled=1 ;;' \
    '      esac' \
    '    done < "$SYSTEMCTL_LOG"' \
    '    ;;' \
    'esac' \
    'case "$1" in' \
    '  cat) [ "$present" = 1 ] ;;' \
    '  show)' \
    '    if [ "$*" = "show -p MainPID --value $service_name" ]; then' \
    '      # A Hub that exits and is started again has another process each time.' \
    '      if [ "${SYSTEMCTL_PID_CHANGES:-0}" = 1 ]; then grep -c "" "$SYSTEMCTL_LOG"; else echo 4242; fi' \
    '      exit 0' \
    '    fi' \
    '    [ "${SYSTEMCTL_SHOW_FAIL:-0}" != 1 ] || exit 1' \
    '    [ "${SYSTEMCTL_SHOW_EMPTY:-0}" != 1 ] || exit 0' \
    '    if [ "$present" = 1 ]; then load=loaded; else load=not-found; fi' \
    '    if [ "$active" = 1 ]; then state=active; elif [ "$failed" = 1 ]; then state=failed; else state=inactive; fi' \
    '    if [ "$enabled" = 1 ]; then unitfile=enabled; elif [ "$present" = 1 ]; then unitfile=disabled; else unitfile=; fi' \
    '    printf "LoadState=%s\nActiveState=%s\nUnitFileState=%s\n" "$load" "$state" "$unitfile"' \
    '    ;;' \
    '  is-active)' \
    '    if [ "${SYSTEMCTL_ACTIVE_AFTER_START:-0}" = 1 ]; then grep -Fqx "start $service_name" "$SYSTEMCTL_LOG"; exit; fi' \
    '    if [ "${SYSTEMCTL_FAIL_AFTER_START:-0}" = 1 ] && grep -Fq "start tesatlas-hub.service" "$SYSTEMCTL_LOG"; then exit 1; fi' \
    '    if [ "$active" = 1 ]; then state=active; else state=inactive; fi' \
    '    [ "${2:-}" = --quiet ] || echo "$state"' \
    '    [ "$state" = active ]' \
    '    ;;' \
    '  is-enabled)' \
    '    if [ "$enabled" = 1 ]; then state=enabled; else state=disabled; fi' \
    '    [ "${2:-}" = --quiet ] || echo "$state"' \
    '    [ "$state" = enabled ]' \
    '    ;;' \
    '  is-failed) [ "$failed" = 1 ] ;;' \
    '  reset-failed) [ "${SYSTEMCTL_UNLOADED:-0}" != 1 ] ;;' \
    '  start)' \
    '    [ "${SYSTEMCTL_FAIL_START_SERVICE:-}" != "$service_name" ] || exit 1' \
    '    if [ "${SYSTEMCTL_START_LIMIT_HIT:-0}" = 1 ] && ! grep -Fqx "reset-failed $service_name" "$SYSTEMCTL_LOG"; then exit 1; fi' \
    '    ;;' \
    '  stop) [ "${SYSTEMCTL_FAIL_STOP_SERVICE:-}" != "$service_name" ] ;;' \
    '  disable) [ "${SYSTEMCTL_FAIL_DISABLE_SERVICE:-}" != "$service_name" ] ;;' \
    '  enable) [ "${SYSTEMCTL_FAIL_ENABLE_SERVICE:-}" != "$service_name" ] ;;' \
    '  *) exit 0 ;;' \
    'esac' > "$maintainer_bin/systemctl"
chmod 0755 "$maintainer_bin/systemctl"

HUB_PACKAGE_COMMIT=0123456789abcdef0123456789abcdef01234567
export HUB_PACKAGE_COMMIT
for script in preinst postinst prerm postrm; do
    sed -e "s|/run/systemd/system|$systemd_dir|g" -e "s|@SOURCE_COMMIT@|$HUB_PACKAGE_COMMIT|" "$root/packaging/linux/$script" > "$test_root/$script"
    chmod 0755 "$test_root/$script"
    # The same script on a host where systemd is not running.
    sed -e "s|/run/systemd/system|$test_root/no-systemd|g" -e "s|@SOURCE_COMMIT@|$HUB_PACKAGE_COMMIT|" "$root/packaging/linux/$script" \
        > "$test_root/offline-$script"
    chmod 0755 "$test_root/offline-$script"
done

# A predecessor that shipped the sidecars: payload, units and conffiles as it
# left them, and what dpkg does to them while it unpacks the new package.
seed_sidecars() {
    mkdir -p "$sidecar_dir/lib" "$sidecar_dir/unit" "$sidecar_dir/etc"
    printf '%s\n' proxy-binary > "$TESATLAS_COMMAND_PROXY_BINARY"
    printf '%s\n' telemetry-binary > "$TESATLAS_FLEET_TELEMETRY_BINARY"
    printf '%s\n' proxy-unit > "$TESATLAS_COMMAND_PROXY_UNIT_FILE"
    printf '%s\n' telemetry-unit > "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE"
    printf '%s\n' proxy-config-edited-by-the-owner > "$TESATLAS_COMMAND_PROXY_CONFIG"
    printf '%s\n' telemetry-config > "$TESATLAS_FLEET_TELEMETRY_CONFIG"
}
assert_file_is() {
    [ "$(cat "$1" 2>/dev/null)" = "$2" ] || fail "$3: $1 is not $2"
}
assert_sidecars_present() {
    assert_file_is "$TESATLAS_COMMAND_PROXY_BINARY" proxy-binary "$1"
    assert_file_is "$TESATLAS_FLEET_TELEMETRY_BINARY" telemetry-binary "$1"
    assert_file_is "$TESATLAS_COMMAND_PROXY_UNIT_FILE" proxy-unit "$1"
    assert_file_is "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" telemetry-unit "$1"
    assert_file_is "$TESATLAS_COMMAND_PROXY_CONFIG" proxy-config-edited-by-the-owner "$1"
    assert_file_is "$TESATLAS_FLEET_TELEMETRY_CONFIG" telemetry-config "$1"
}
assert_sidecars_absent() {
    for sidecar_file in "$TESATLAS_COMMAND_PROXY_BINARY" "$TESATLAS_FLEET_TELEMETRY_BINARY" \
        "$TESATLAS_COMMAND_PROXY_UNIT_FILE" "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" \
        "$TESATLAS_COMMAND_PROXY_CONFIG" "$TESATLAS_FLEET_TELEMETRY_CONFIG"; do
        [ ! -e "$sidecar_file" ] || fail "$1: $sidecar_file is still there"
    done
}
printf '%s\n' 'data_dir = "/var/lib/tesatlas-hub"' 'bind = "127.0.0.1:8080"' > "$config_file"
cp "$config_file" "$test_root/minimal-config"

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" configure ''
require_log 'daemon-reload'
if grep -Fqx 'restart tesatlas-hub.service' "$systemctl_log"; then
    fail 'inactive initial install restarted service'
fi
# The imports folder: root never runs a command that follows a link inside the
# service account's folder. A fresh install makes it as tesatlas, 0700.
imports_mode() {
    ls -ld "$test_root/data/imports" | cut -c1-10
}
if grep -Fq imports "$test_root/install-dirs.log"; then
    fail 'postinst ran install on the imports folder as root'
fi
[ -d "$test_root/data/imports" ] && [ ! -L "$test_root/data/imports" ] \
    || fail 'a fresh install did not create the imports folder'
[ "$(imports_mode)" = drwx------ ] || fail "a fresh install made imports $(imports_mode), expected 0700"
# An existing folder that is too open is tightened to 0700.
chmod 0755 "$test_root/data/imports"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" configure ''
[ "$(imports_mode)" = drwx------ ] \
    || fail "an existing imports folder was left $(imports_mode), expected 0700"
# A link (or a file) in its place is warned about and left alone: the package
# still configures, so a stopped Hub is not left stopped half way through an upgrade.
mkdir -p "$test_root/imports-elsewhere"
chmod 0755 "$test_root/imports-elsewhere"
rm -rf "$test_root/data/imports"
ln -s "$test_root/imports-elsewhere" "$test_root/data/imports"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" configure '' >"$test_root/imports-link-output" 2>&1 \
    || fail 'an imports link made the install fail'
grep -Fq 'imports folder is not a plain directory' "$test_root/imports-link-output" \
    || fail 'an imports link has no stable warning'
[ -L "$test_root/data/imports" ] || fail 'the imports link was replaced'
[ "$(ls -ld "$test_root/imports-elsewhere" | cut -c1-10)" = drwxr-xr-x ] \
    || fail 'postinst changed the mode of the folder a link pointed at'
rm -f "$test_root/data/imports"
: > "$test_root/data/imports"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" configure '' >"$test_root/imports-file-output" 2>&1 \
    || fail 'a file at imports made the install fail'
grep -Fq 'imports folder is not a plain directory' "$test_root/imports-file-output" \
    || fail 'a file at imports has no stable warning'
rm -f "$test_root/data/imports"
cmp "$test_root/minimal-config" "$config_file" || fail 'configure changed the minimal config'

# Fresh installations still ship both explicit offline defaults. Configurations
# that omit them are checked with the real Hub parser in the config tests.
awk '
    /^\[geocoder\]$/ { section = "geocoder"; next }
    /^\[terrain\]$/ { section = "terrain"; next }
    /^\[/ { section = "" }
    section == "geocoder" && /^enabled = false$/ { geocoder++ }
    section == "terrain" && /^enabled = false$/ { terrain++ }
    END { exit !(geocoder == 1 && terrain == 1) }
' "$root/packaging/linux/config.toml" || fail 'fresh config lacks explicit offline defaults'

# Repeated configuration preserves even settings that a line filter
# cannot reliably recognise, and never adds a duplicate key.
for form in partial quoted dotted; do
    {
        cat "$test_root/minimal-config"
        case "$form" in
            partial) printf '%s\n' '[geocoder]' 'language = "en"' '[terrain]' 'enabled = true' ;;
            quoted) printf '%s\n' '[geocoder]' '"enabled" = false # local' '[terrain]' "'enabled' = true" ;;
            dotted) printf '%s\n' 'geocoder.enabled = false' 'terrain = { enabled = true }' ;;
        esac
    } > "$test_root/local-settings"
    cp "$test_root/local-settings" "$config_file"
    for attempt in 1 2; do
        PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
            sh "$test_root/postinst" configure ''
        cmp "$test_root/local-settings" "$config_file" \
            || fail "configure rewrote $form settings on attempt $attempt"
    done
done

: > "$systemctl_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
printf '%s\n' old-terminal-failure-target > "$installed_terminal_failure_target"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    SYSTEMCTL_UNLOADED=1 SYSTEMCTL_FAIL_STOP_SERVICE=tesatlas-hub.service \
    sh "$test_root/preinst" upgrade 1.0.0; then
    fail 'failed service stop was accepted during upgrade preparation'
fi
require_log 'start tesatlas-hub.service'
[ ! -e "$maintainer_state" ] || fail 'recovered preinst failure retained service state'
[ ! -e "$upgrade_backup" ] || fail 'recovered preinst failure retained payload backup'

: > "$systemctl_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=0 SYSTEMCTL_ENABLED=1 SYSTEMCTL_HUB_FAILED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
[ "$(cat "$maintainer_state")" = '1 1 1 0 0 0 0 0 0' ] \
    || fail 'upgrade did not retain the run intent of an enabled failed Hub'
require_log 'is-failed --quiet tesatlas-hub.service'
require_log 'stop tesatlas-hub.service'
printf '%s\n' recovered-binary > "$installed_binary"
printf '%s\n' recovered-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 SYSTEMCTL_START_LIMIT_HIT=1 HUB_READY=1 \
    sh "$test_root/postinst" configure 1.0.0
require_log 'reset-failed tesatlas-hub.service'
require_log 'start tesatlas-hub.service'
[ ! -e "$upgrade_backup" ] || fail 'failed-service recovery retained old payload'

# Debian 13 can unload an active but disabled service after preinst stops
# it. reset-failed then exits nonzero even though start would load the unit.
: > "$systemctl_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=0 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' new-binary > "$installed_binary"
printf '%s\n' new-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=0 SYSTEMCTL_UNLOADED=1 HUB_READY=1 \
    sh "$test_root/postinst" configure 1.0.0 \
    || fail 'an unloaded active unit prevented the upgrade'
require_log 'start tesatlas-hub.service'
assert_file_is "$installed_binary" new-binary 'upgrade unexpectedly rolled back'
[ ! -e "$maintainer_state" ] || fail 'upgrade retained service state'
[ ! -e "$upgrade_backup" ] || fail 'upgrade retained backup'
if grep -Fqx 'enable tesatlas-hub.service' "$systemctl_log"; then
    fail 'an active but disabled service became enabled'
fi

# A link at imports during an upgrade: preinst stopped the Hub and dpkg unpacked
# the new build, so postinst must warn, finish configuring and start the Hub
# again as it was recorded, not exit half configured with the service down.
: > "$systemctl_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' new-binary > "$installed_binary"
printf '%s\n' new-unit > "$installed_unit"
rm -rf "$test_root/data/imports"
ln -s "$test_root/imports-elsewhere" "$test_root/data/imports"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_READY=1 \
    sh "$test_root/postinst" configure 1.0.0 >"$test_root/imports-link-upgrade-output" 2>&1 \
    || fail 'an imports link failed the upgrade'
grep -Fq 'imports folder is not a plain directory' "$test_root/imports-link-upgrade-output" \
    || fail 'an imports link in an upgrade has no warning'
require_log 'start tesatlas-hub.service'
[ -L "$test_root/data/imports" ] || fail 'the imports link was replaced during the upgrade'
[ ! -e "$upgrade_backup" ] || fail 'an imports link left the upgrade backup behind'
[ ! -e "$maintainer_state" ] || fail 'an imports link left the recorded service state behind'
assert_file_is "$installed_binary" new-binary 'an imports link rolled the new build back'
rm -f "$test_root/data/imports"

# The retired sidecars: no published package ever shipped them, so an upgrade
# does not migrate or restore them. preinst refuses before it changes anything
# when it finds any trace of one, and the commands it prints clear the traces.
hub_install_old() {
    : > "$systemctl_log"
    : > "$maintscript_log"
    rm -rf "$sidecar_dir" "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR" "$retired_keep_dir"
    printf '%s\n' old-binary > "$installed_binary"
    printf '%s\n' old-unit > "$installed_unit"
    printf '%s\n' old-terminal-failure-target > "$installed_terminal_failure_target"
    chmod 0750 "$installed_binary"
    chmod 0640 "$installed_unit"
    chmod 0600 "$installed_terminal_failure_target"
}
file_mode() {
    ls -ld "$1" | cut -c1-10
}
# The old Hub's files, with their original modes, and no helper calls.
assert_old_hub_files() {
    assert_file_is "$installed_binary" old-binary "$1"
    assert_file_is "$installed_unit" old-unit "$1"
    assert_file_is "$installed_terminal_failure_target" old-terminal-failure-target "$1"
    [ "$(file_mode "$installed_binary")" = -rwxr-x--- ] || fail "$1: the Hub binary mode changed"
    [ "$(file_mode "$installed_unit")" = -rw-r----- ] || fail "$1: the Hub unit mode changed"
    [ "$(file_mode "$installed_terminal_failure_target")" = -rw------- ] \
        || fail "$1: the Hub terminal failure target mode changed"
    [ ! -s "$maintscript_log" ] || fail "$1: called dpkg-maintscript-helper"
}
# The same, with no service state, backup or systemctl change left behind.
assert_old_hub_intact() {
    assert_old_hub_files "$1"
    [ ! -e "$maintainer_state" ] || fail "$1: left service state"
    [ ! -e "$upgrade_backup" ] || fail "$1: left a payload backup"
    if grep -Eq '^(stop|start|restart|enable|disable|reset-failed|daemon-reload)( |$)' "$systemctl_log"; then
        fail "$1: changed service state"
    fi
}
# expect_refusal LABEL SCRIPT PATTERN [VAR=VALUE...]: preinst upgrade must fail
# with PATTERN in its message and leave the installation untouched.
expect_refusal() {
    refusal_label=$1
    refusal_script=$2
    refusal_pattern=$3
    shift 3
    if env "$@" PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
        SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
        sh "$test_root/$refusal_script" upgrade 2026.36.1 2> "$test_root/refusal-output"; then
        fail "upgrade went on over a retired sidecar: $refusal_label"
    fi
    grep -Fq -- "$refusal_pattern" "$test_root/refusal-output" \
        || fail "refusal ($refusal_label) does not name what it found: $refusal_pattern"
    grep -Fq 'Nothing was changed. Run this one command as root, then upgrade again:' "$test_root/refusal-output" \
        || fail "refusal ($refusal_label) does not give the manual commands"
    assert_old_hub_intact "refusal ($refusal_label)"
}
admin_wants_dir="$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/multi-user.target.wants"

hub_install_old
seed_sidecars
expect_refusal 'unit file only' preinst "$TESATLAS_COMMAND_PROXY_UNIT_FILE"
rm -rf "$sidecar_dir"

hub_install_old
expect_refusal 'loaded in systemd without a unit file' preinst \
    'tesatlas-command-proxy.service: loaded in systemd' SYSTEMCTL_PROXY_PRESENT=1
require_log 'show -p LoadState -p ActiveState -p UnitFileState tesatlas-command-proxy.service'

hub_install_old
expect_refusal 'Fleet Telemetry loaded in systemd' preinst \
    'tesatlas-fleet-telemetry.service: loaded in systemd' SYSTEMCTL_TELEMETRY_PRESENT=1

# A unit whose file is already gone can still be running; the answer comes from systemd.
hub_install_old
expect_refusal 'running with no unit file' preinst \
    'tesatlas-fleet-telemetry.service: active' SYSTEMCTL_TELEMETRY_ACTIVE=1
hub_install_old
expect_refusal 'failed with no unit file' preinst \
    'tesatlas-command-proxy.service: failed' SYSTEMCTL_PROXY_FAILED=1
hub_install_old
expect_refusal 'enabled' preinst \
    'tesatlas-command-proxy.service: enabled' SYSTEMCTL_PROXY_PRESENT=1 SYSTEMCTL_PROXY_ENABLED=1
hub_install_old
expect_refusal 'active' preinst \
    'tesatlas-command-proxy.service: active' SYSTEMCTL_PROXY_PRESENT=1 SYSTEMCTL_PROXY_ACTIVE=1
# If systemd cannot say what a unit is, the answer is no, not "clean".
hub_install_old
expect_refusal 'systemd cannot report' preinst \
    'systemd could not report its state' SYSTEMCTL_SHOW_FAIL=1
hub_install_old
expect_refusal 'systemd reports nothing' preinst \
    'systemd did not report a load state' SYSTEMCTL_SHOW_EMPTY=1

hub_install_old
seed_sidecars
rm -f "$TESATLAS_COMMAND_PROXY_UNIT_FILE" "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" \
    "$TESATLAS_FLEET_TELEMETRY_BINARY" "$TESATLAS_COMMAND_PROXY_CONFIG" "$TESATLAS_FLEET_TELEMETRY_CONFIG"
expect_refusal 'command proxy program only' preinst "$TESATLAS_COMMAND_PROXY_BINARY"
hub_install_old
seed_sidecars
rm -f "$TESATLAS_COMMAND_PROXY_UNIT_FILE" "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" \
    "$TESATLAS_COMMAND_PROXY_BINARY" "$TESATLAS_COMMAND_PROXY_CONFIG" "$TESATLAS_FLEET_TELEMETRY_CONFIG"
expect_refusal 'Fleet Telemetry program only' preinst "$TESATLAS_FLEET_TELEMETRY_BINARY"
hub_install_old
seed_sidecars
rm -f "$TESATLAS_COMMAND_PROXY_UNIT_FILE" "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" \
    "$TESATLAS_COMMAND_PROXY_BINARY" "$TESATLAS_FLEET_TELEMETRY_BINARY" "$TESATLAS_FLEET_TELEMETRY_CONFIG"
expect_refusal 'command proxy conffile only' preinst "$TESATLAS_COMMAND_PROXY_CONFIG"
grep -Fq "cp -p \"$TESATLAS_COMMAND_PROXY_CONFIG\" \"$retired_keep_dir/\"" "$test_root/refusal-output" \
    || fail 'refusal does not tell the owner to keep a copy of the old conffile'
hub_install_old
seed_sidecars
rm -f "$TESATLAS_COMMAND_PROXY_UNIT_FILE" "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" \
    "$TESATLAS_COMMAND_PROXY_BINARY" "$TESATLAS_FLEET_TELEMETRY_BINARY" "$TESATLAS_COMMAND_PROXY_CONFIG"
expect_refusal 'Fleet Telemetry conffile only' preinst "$TESATLAS_FLEET_TELEMETRY_CONFIG"

# Without a running systemd the links and files are all there is to read.
hub_install_old
mkdir -p "$admin_wants_dir"
ln -s "$sidecar_dir/unit/tesatlas-command-proxy.service" "$admin_wants_dir/tesatlas-command-proxy.service"
expect_refusal 'offline enablement link' offline-preinst \
    "$admin_wants_dir/tesatlas-command-proxy.service"
hub_install_old
mkdir -p "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/sockets.target.requires"
ln -s "$sidecar_dir/unit/tesatlas-fleet-telemetry.service" \
    "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/sockets.target.requires/tesatlas-fleet-telemetry.service"
expect_refusal 'offline requires link' offline-preinst \
    "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/sockets.target.requires/tesatlas-fleet-telemetry.service"
hub_install_old
mkdir -p "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR"
printf '%s\n' admin-copy > "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/tesatlas-fleet-telemetry.service"
expect_refusal 'offline administrator copy of a unit' offline-preinst \
    "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/tesatlas-fleet-telemetry.service"
hub_install_old
mkdir -p "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/tesatlas-command-proxy.service.d"
expect_refusal 'offline drop-in directory' offline-preinst \
    "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/tesatlas-command-proxy.service.d"
hub_install_old
seed_sidecars
expect_refusal 'offline unit file' offline-preinst "$TESATLAS_COMMAND_PROXY_UNIT_FILE"
rm -rf "$sidecar_dir" "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR"

# A full sidecar installation: refused with the installation intact, then the
# printed commands (and nothing else) clear every trace, an owner's 0600 file
# keeps its mode in the copy, and the upgrade goes through.
hub_install_old
seed_sidecars
chmod 0600 "$TESATLAS_COMMAND_PROXY_CONFIG"
mkdir -p "$admin_wants_dir" "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/tesatlas-command-proxy.service.d"
ln -s "$TESATLAS_COMMAND_PROXY_UNIT_FILE" "$admin_wants_dir/tesatlas-command-proxy.service"
ln -s "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" "$admin_wants_dir/tesatlas-fleet-telemetry.service"
sidecar_env="SYSTEMCTL_PROXY_PRESENT=1 SYSTEMCTL_PROXY_ACTIVE=1 SYSTEMCTL_PROXY_ENABLED=1 SYSTEMCTL_TELEMETRY_PRESENT=1 SYSTEMCTL_TELEMETRY_ACTIVE=1 SYSTEMCTL_TELEMETRY_ENABLED=1"
# shellcheck disable=SC2086
expect_refusal 'a full sidecar installation' preinst \
    'tesatlas-command-proxy.service: enabled' $sidecar_env
for found in "$TESATLAS_COMMAND_PROXY_BINARY" "$TESATLAS_FLEET_TELEMETRY_BINARY" \
    "$TESATLAS_COMMAND_PROXY_UNIT_FILE" "$TESATLAS_FLEET_TELEMETRY_UNIT_FILE" \
    "$TESATLAS_COMMAND_PROXY_CONFIG" "$TESATLAS_FLEET_TELEMETRY_CONFIG" \
    "$admin_wants_dir/tesatlas-command-proxy.service" \
    "$admin_wants_dir/tesatlas-fleet-telemetry.service" \
    'tesatlas-fleet-telemetry.service: active'; do
    grep -Fq -- "$found" "$test_root/refusal-output" || fail "the refusal does not list $found"
done
assert_sidecars_present 'the refusal changed the sidecar installation'
# Run the commands as printed, root-less, with only the fake systemctl in front.
manual_bin="$test_root/manual-bin"
mkdir -p "$manual_bin"
cp "$maintainer_bin/systemctl" "$manual_bin/systemctl"
sed -n 's/^    \(.*\)$/\1/p' "$test_root/refusal-output" > "$test_root/manual-commands.sh"
[ -s "$test_root/manual-commands.sh" ] || fail 'the refusal printed no commands'
awk '!/^(sh -e -c .$|.$|install -d -m 0700 "|cp -p "|systemctl (stop|disable|reset-failed) "|systemctl daemon-reload$|rm -f "|rm -rf ")/ { bad = 1 } /[*?]/ { bad = 1 } END { exit bad }' \
    "$test_root/manual-commands.sh" || fail 'the printed commands are broader than the traces'
# One command, safe to paste: a single `sh -e -c '...'` whose shell is its own.
[ "$(sed -n 1p "$test_root/manual-commands.sh")" = "sh -e -c '" ] \
    || fail 'the printed commands are not one sh -e -c command'
[ "$(tail -n 1 "$test_root/manual-commands.sh")" = "'" ] || fail 'the printed command does not end its quote'
[ "$(grep -c "'" "$test_root/manual-commands.sh")" = 2 ] || fail 'the printed command contains another quote'
if grep -Eq '(^|[^a-z-])exit( |$)' "$test_root/manual-commands.sh"; then
    fail 'the printed commands contain an exit that could close the operator session'
fi
# Pasted into a shell that stays open, a failed copy stops the command before
# anything is removed or stopped, and the outer shell goes on.
failing_cp_bin="$test_root/failing-cp-bin"
mkdir -p "$failing_cp_bin"
printf '#!/bin/sh\nexit 1\n' > "$failing_cp_bin/cp"
chmod 0755 "$failing_cp_bin/cp"
: > "$systemctl_log"
PATH="$failing_cp_bin:$manual_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    sh -c '. "$1" > /dev/null 2>&1; echo outer-shell-alive' sh "$test_root/manual-commands.sh" \
    > "$test_root/failed-copy-output" 2>&1
grep -Fxq outer-shell-alive "$test_root/failed-copy-output" || fail 'a failed copy closed the outer shell'
assert_sidecars_present 'a failed copy in the printed command'
[ ! -s "$systemctl_log" ] || fail 'a failed copy did not stop the printed command before it touched services'
: > "$systemctl_log"
PATH="$manual_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" sh "$test_root/manual-commands.sh" \
    > "$test_root/manual-output" 2>&1 || fail 'the printed commands failed'
for retired_service in tesatlas-command-proxy.service tesatlas-fleet-telemetry.service; do
    require_log "stop $retired_service"
    require_log "disable $retired_service"
    require_log "reset-failed $retired_service"
done
require_log 'daemon-reload'
assert_sidecars_absent 'the printed commands'
[ ! -e "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR/tesatlas-command-proxy.service.d" ] \
    || fail 'the printed commands left the drop-in directory'
for retired_service in tesatlas-command-proxy.service tesatlas-fleet-telemetry.service; do
    if [ -L "$admin_wants_dir/$retired_service" ]; then
        fail "the printed commands left the enablement link of $retired_service"
    fi
done
assert_file_is "$retired_keep_dir/command-proxy.env" proxy-config-edited-by-the-owner \
    'the kept copy of the owner-edited conffile'
assert_file_is "$retired_keep_dir/fleet-telemetry.json" telemetry-config 'the kept copy of the conffile'
[ "$(file_mode "$retired_keep_dir")" = drwx------ ] || fail 'the keep directory is not private'
[ "$(file_mode "$retired_keep_dir/command-proxy.env")" = -rw------- ] \
    || fail 'the kept copy widened the owner mode of the conffile'
assert_old_hub_files 'the printed commands'
# Retry: the sidecars are gone, so the upgrade goes through.
: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 2026.36.1 \
    || fail 'the upgrade was refused after the printed commands had cleared the traces'
[ "$(cat "$maintainer_state")" = '1 1 1 0 0 0 0 0 0' ] \
    || fail 'the retried upgrade did not record the Hub state'
require_log 'stop tesatlas-hub.service'
printf '%s\n' new-binary > "$installed_binary"
printf '%s\n' new-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_READY=1 SYSTEMCTL_START_LIMIT_HIT=1 \
    sh "$test_root/postinst" configure 2026.36.1
require_log 'start tesatlas-hub.service'
for retired_service in tesatlas-command-proxy.service tesatlas-fleet-telemetry.service; do
    if grep -Eq "^(start|enable) $retired_service" "$systemctl_log"; then
        fail "the upgrade started or enabled retired $retired_service"
    fi
done
[ ! -e "$upgrade_backup" ] || fail 'the retried upgrade retained the old payload'
[ ! -e "$maintainer_state" ] || fail 'the retried upgrade retained service state'
[ ! -s "$maintscript_log" ] || fail 'the retried upgrade called dpkg-maintscript-helper'
rm -rf "$sidecar_dir" "$TESATLAS_HUB_SYSTEMD_ADMIN_DIR" "$retired_keep_dir"

# A Hub-only upgrade whose new Hub is unhealthy is rolled back with the data, the
# unit state and every file mode as they were: nothing is widened.
hub_install_old
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 2026.36.1
[ "$(cat "$maintainer_state")" = '1 1 1 0 0 0 0 0 0' ] || fail 'Hub-only upgrade did not record the Hub state'
printf '%s\n' new-binary > "$installed_binary"
printf '%s\n' new-unit > "$installed_unit"
printf '%s\n' new-terminal-failure-target > "$installed_terminal_failure_target"
chmod 0755 "$installed_binary"
chmod 0644 "$installed_unit" "$installed_terminal_failure_target"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_UNLOADED=1 SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_READY=0 \
    sh "$test_root/postinst" configure 2026.36.1; then
    fail 'an unhealthy Hub was accepted after a Hub-only upgrade'
fi
assert_old_hub_files 'health-check rollback of a Hub-only upgrade'
[ ! -e "$maintainer_state" ] || fail 'rollback kept service state'
[ ! -e "$upgrade_backup" ] || fail 'rollback kept the backup'
require_log 'start tesatlas-hub.service'
# dpkg still holds the new version as unpacked: finishing it now would record a
# version whose program is not installed.
: > "$systemctl_log"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_READY=1 \
    sh "$test_root/postinst" configure 2026.36.1 2> "$test_root/after-rollback-output"; then
    fail 'configure after a rollback registered the new version over the old program'
fi
grep -Fq 'TESATLAS_PROGRAM_NOT_FROM_PACKAGE' "$test_root/after-rollback-output" \
    || fail 'configure after a rollback does not say that the program is not the package one'
# apt refuses to reinstall a file whose version dpkg holds as unconfigured ("No file name for ...").
grep -Fqx '  dpkg -i ./tesatlas-hub_<version>_<arch>.deb' "$test_root/after-rollback-output" \
    || fail 'configure after a rollback does not name the command that installs the package file again'
assert_old_hub_files 'configure after a rollback'
[ ! -s "$systemctl_log" ] || fail 'configure after a rollback touched the running old Hub'

# A rollback whose copy fails is not a rollback: the backup and the state stay,
# the failure is said, and nothing after the failed copy hides it.
failcp_bin="$test_root/failcp-bin"
mkdir -p "$failcp_bin"
printf '%s\n' \
    '#!/bin/sh' \
    'for argument in "$@"; do' \
    '  case "$argument" in *"$CP_FAIL_MATCH"*) [ -z "$CP_FAIL_MATCH" ] || exit 1 ;; esac' \
    'done' \
    'exec "$REAL_CP" "$@"' > "$failcp_bin/cp"
chmod 0755 "$failcp_bin/cp"
REAL_CP=$(command -v cp)
export REAL_CP
export CP_FAIL_MATCH=
hub_install_old
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 2026.36.1
printf '%s\n' new-binary > "$installed_binary"
printf '%s\n' new-unit > "$installed_unit"
if PATH="$failcp_bin:$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    CP_FAIL_MATCH=tesatlas-hub.service.tesatlas-restore \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_READY=0 \
    sh "$test_root/postinst" configure 2026.36.1 2> "$test_root/failed-rollback-output"; then
    fail 'a rollback with a failed copy was accepted'
fi
grep -Fq 'automatic rollback failed, retained' "$test_root/failed-rollback-output" \
    || fail 'a failed rollback copy is not reported'
[ -d "$upgrade_backup" ] || fail 'a failed rollback copy dropped the backup'
[ -f "$maintainer_state" ] || fail 'a failed rollback copy dropped the service state'
assert_file_is "$upgrade_backup/tesatlas-hub.service" old-unit 'the retained backup'
# The same failure while dpkg aborts the unpack.
if PATH="$failcp_bin:$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    CP_FAIL_MATCH=tesatlas-hub.service.tesatlas-restore \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/postrm" abort-upgrade 2> "$test_root/failed-abort-output"; then
    fail 'an aborted unpack with a failed restore copy was accepted'
fi
grep -Fq 'could not be put back' "$test_root/failed-abort-output" \
    || fail 'a failed restore copy during an aborted unpack is not reported'
[ -d "$upgrade_backup" ] || fail 'a failed restore copy during an aborted unpack dropped the backup'
# With the copy working again the retained backup restores everything, with the old modes.
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_UNLOADED=1 SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/postrm" abort-upgrade
assert_old_hub_files 'aborted unpack of a Hub-only upgrade'
[ ! -e "$maintainer_state" ] || fail 'aborted unpack kept service state'
[ ! -e "$upgrade_backup" ] || fail 'aborted unpack kept the backup'
: > "$systemctl_log"
: > "$maintscript_log"

: > "$systemctl_log"
: > "$hub_status_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' same-schema-unhealthy > "$installed_binary"
printf '%s\n' same-schema-unit > "$installed_unit"
printf '%s\n' new-terminal-failure-target > "$installed_terminal_failure_target"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_READY=0 \
    sh "$test_root/postinst" configure 1.0.0; then
    fail 'same-schema unhealthy Hub was accepted'
fi
grep -Fqx old-binary "$installed_binary" \
    || fail 'same-schema health failure did not restore old binary'
grep -Fqx old-terminal-failure-target "$installed_terminal_failure_target" \
    || fail 'same-schema health failure did not restore terminal failure target'

: > "$systemctl_log"
: > "$hub_status_log"
rm -f "$installed_terminal_failure_target"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' new-binary > "$installed_binary"
printf '%s\n' new-unit > "$installed_unit"
printf '%s\n' newly-unpacked > "$installed_terminal_failure_target"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_READY=0 \
    sh "$test_root/postinst" configure 1.0.0; then
    fail 'same-schema unhealthy Hub with a new terminal failure target was accepted'
fi
[ ! -e "$installed_terminal_failure_target" ] \
    || fail 'rollback retained a newly introduced terminal failure target'

: > "$systemctl_log"
: > "$hub_status_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' migrated-binary > "$installed_binary"
printf '%s\n' migrated-unit > "$installed_unit"
rm -f "$schema_upgraded"
printf '%s\n' \
    'data_dir = "/srv/tesatlas-custom"' \
    '[geocoder]' \
    'enabled = false' \
    '[terrain]' \
    'enabled = false' > "$config_file"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_STORED_SCHEMA=84 HUB_READY=1 \
    sh "$test_root/postinst" configure 1.0.0
grep -Fqx -- "-u tesatlas -- $installed_binary --config $config_file init" \
    "$hub_status_log" || fail 'schema-changing upgrade did not run the bounded migration'
grep -Fqx migrated-binary "$installed_binary" || fail 'successful schema upgrade restored old binary'
[ ! -e "$upgrade_backup" ] || fail 'successful schema upgrade retained old payload'

: > "$systemctl_log"
: > "$hub_status_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=0 SYSTEMCTL_ENABLED=0 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' unconfigured-binary > "$installed_binary"
printf '%s\n' unconfigured-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=0 SYSTEMCTL_ENABLED=0 HUB_PREFLIGHT_READY=0 \
    HUB_UNCONFIGURED=1 HUB_DOCTOR_READY=1 \
    sh "$test_root/postinst" configure 1.0.0
if grep -Fq ' init' "$hub_status_log"; then
    fail 'an upgrade that keeps the schema ran a migration'
fi
grep -Fq ' doctor' "$hub_status_log" \
    || fail 'unconfigured upgrade did not validate the catalogue'
grep -Fqx unconfigured-binary "$installed_binary" \
    || fail 'unconfigured upgrade restored the old binary'
[ ! -e "$upgrade_backup" ] || fail 'unconfigured upgrade retained old payload'
require_log 'stop tesatlas-hub.service'

: > "$systemctl_log"
: > "$hub_status_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' unconfigured-active-binary > "$installed_binary"
printf '%s\n' unconfigured-active-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_PREFLIGHT_READY=1 \
    HUB_UNCONFIGURED=1 HUB_DOCTOR_READY=0 \
    sh "$test_root/postinst" configure 1.0.0
require_log 'start tesatlas-hub.service'
grep -Fqx unconfigured-active-binary "$installed_binary" \
    || fail 'active unconfigured upgrade restored the old binary'
[ ! -e "$upgrade_backup" ] || fail 'active unconfigured upgrade retained old payload'

: > "$systemctl_log"
: > "$hub_status_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' migration-failed-binary > "$installed_binary"
printf '%s\n' migration-failed-unit > "$installed_unit"
rm -f "$schema_upgraded"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_STORED_SCHEMA=84 HUB_MIGRATION_READY=0 \
    sh "$test_root/postinst" configure 1.0.0 2> "$test_root/migration-failed-output"; then
    fail 'failed schema migration was accepted'
fi
grep -Fqx migration-failed-binary "$installed_binary" \
    || fail 'failed schema migration restored incompatible old binary'
[ ! -e "$upgrade_backup" ] || fail 'failed schema migration retained old payload backup'
require_log 'stop tesatlas-hub.service'
grep -Fq 'synthetic full disk' "$test_root/migration-failed-output" \
    || fail 'failed schema migration hides what the Hub printed'
[ "$(cat "$maintainer_state")" = '1 1 1 0 0 0 0 0 0' ] \
    || fail 'failed schema migration forgot that the Hub was running'
# A newer package may replace the failed one, and still knows that the Hub ran.
: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0 || fail 'preinst refused the state of a failed migration'
[ "$(cat "$maintainer_state")" = '1 1 1 0 0 0 0 0 0' ] \
    || fail 'preinst forgot that the Hub ran before the failed migration'
find "$upgrade_backup" -depth -delete
# The cause is cleared and dpkg finishes the package: the Hub, stopped by the
# failure, runs again.
: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE_AFTER_START=1 SYSTEMCTL_ENABLED=1 HUB_STORED_SCHEMA=84 HUB_READY=1 \
    sh "$test_root/postinst" configure 1.0.0 || fail 'configure did not finish after the cause was cleared'
require_log 'start tesatlas-hub.service'
[ ! -e "$maintainer_state" ] || fail 'a finished retry kept the service state'

# An older build over newer data: the message says the data is newer and names
# the backup route, the service stays stopped, and nothing is started.
: > "$systemctl_log"
: > "$hub_status_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' older-than-data-binary > "$installed_binary"
printf '%s\n' older-than-data-unit > "$installed_unit"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_DATA_NEWER=1 HUB_HISTORY_ONLY=1 \
    sh "$test_root/postinst" configure 1.0.0 2> "$test_root/data-newer-output"; then
    fail 'an older build was accepted over newer data'
fi
grep -Fq 'TESATLAS_DATA_NEWER_THAN_BUILD' "$test_root/data-newer-output" \
    || fail 'older build over newer data does not say the data is newer'
grep -Fq 'unsupported hub schema version 99' "$test_root/data-newer-output" \
    || fail 'older build over newer data hides the schema version'
grep -Fq 'restore a pre-upgrade backup' "$test_root/data-newer-output" \
    || fail 'older build over newer data does not point to the backup route'
grep -Fq 'docs/releases/upgrade.md' "$test_root/data-newer-output" \
    || fail 'older build over newer data does not name the downgrade procedure'
if grep -Fq 'schema migration failed' "$test_root/data-newer-output"; then
    fail 'older build over newer data is reported as a failed migration'
fi
# The message says exactly what changed (configuration, folder owner and mode,
# rollback files), never that nothing did.
grep -Fq 'The data itself was not changed' "$test_root/data-newer-output" \
    || fail 'older build over newer data does not say the data itself is untouched'
grep -Fq 'What did change:' "$test_root/data-newer-output" \
    || fail 'older build over newer data does not say what did change'
grep -Fq "$config_file ownership and mode were set to root:tesatlas and 0640" "$test_root/data-newer-output" \
    || fail 'older build over newer data does not name the configuration permissions'
if grep -Fq 'rewritten with offline defaults' "$test_root/data-newer-output"; then
    fail 'downgrade warning still claims configuration changes'
fi
if grep -Fiq 'nothing was changed' "$test_root/data-newer-output"; then
    fail 'older build over newer data claims that nothing was changed'
fi
if grep -Fqx 'start tesatlas-hub.service' "$systemctl_log"; then
    fail 'older build over newer data started the service'
fi
require_log 'stop tesatlas-hub.service'
[ ! -e "$upgrade_backup" ] || fail 'older build over newer data retained a payload backup'
[ -f "$maintainer_state" ] || fail 'older build over newer data forgot that the Hub was running'
rm -f "$maintainer_state"

# Earlier Linux builds left a macOS-style Library folder holding only the host
# claim lock in the data directory; the package removes that and nothing else.
mkdir -p "$TESATLAS_HUB_DATA_DIR/Library/Application Support/Tesatlas Hub Window"
: > "$TESATLAS_HUB_DATA_DIR/Library/Application Support/Tesatlas Hub Window/host-claim.lock"
: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" configure ''
[ ! -e "$TESATLAS_HUB_DATA_DIR/Library" ] || fail 'the stray Library folder with only the claim lock was kept'
mkdir -p "$TESATLAS_HUB_DATA_DIR/Library/Application Support/Tesatlas Hub"
: > "$TESATLAS_HUB_DATA_DIR/Library/Application Support/Tesatlas Hub/user-file"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" configure ''
[ -f "$TESATLAS_HUB_DATA_DIR/Library/Application Support/Tesatlas Hub/user-file" ] \
    || fail 'a Library folder holding other files was removed'
rm -rf "$TESATLAS_HUB_DATA_DIR"

: > "$systemctl_log"
mkdir -p "$upgrade_backup"
printf '%s\n' old-binary > "$upgrade_backup/tesatlas-hub"
printf '%s\n' old-unit > "$upgrade_backup/tesatlas-hub.service"
: > "$upgrade_backup/forward-only"
printf '%s\n' '1 1' > "$maintainer_state"
printf '%s\n' forward-only-new > "$installed_binary"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    sh "$test_root/postrm" failed-upgrade
grep -Fqx forward-only-new "$installed_binary" \
    || fail 'dpkg failed-upgrade restored old payload after migration boundary'
[ ! -e "$upgrade_backup" ] || fail 'dpkg failed-upgrade retained forward-only backup'
[ ! -e "$maintainer_state" ] || fail 'dpkg failed-upgrade retained forward-only state'
require_log 'stop tesatlas-hub.service'

: > "$systemctl_log"
: > "$hub_status_log"
printf '%s\n' old-binary > "$installed_binary"
printf '%s\n' old-unit > "$installed_unit"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0
printf '%s\n' unhealthy-binary > "$installed_binary"
rm -f "$schema_upgraded"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 HUB_STORED_SCHEMA=84 HUB_READY=0 \
    sh "$test_root/postinst" configure 1.0.0; then
    fail 'active but unready Hub was accepted'
fi
grep -Fqx unhealthy-binary "$installed_binary" \
    || fail 'post-migration health failure restored incompatible old binary'
[ ! -e "$upgrade_backup" ] || fail 'post-migration health failure retained old payload backup'
rm -f "$maintainer_state"

# begin_upgrade: a running Hub, prepared by preinst, with the new files unpacked.
begin_upgrade() {
    : > "$systemctl_log"
    : > "$hub_status_log"
    rm -f "$schema_upgraded" "$maintainer_state"
    printf '%s\n' old-binary > "$installed_binary"
    printf '%s\n' old-unit > "$installed_unit"
    PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
        sh "$test_root/preinst" upgrade 1.0.0
    printf '%s\n' new-binary > "$installed_binary"
    printf '%s\n' new-unit > "$installed_unit"
}
# configure_upgrade [VAR=VALUE...]: postinst with the output kept.
configure_upgrade() {
    env "$@" PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
        SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
        sh "$test_root/postinst" configure 1.0.0 > "$test_root/upgrade-output" 2>&1
}

# A history-only Hub at an older schema passes preflight as well: the migration
# still runs first, and an unready new Hub is not replaced by the old program.
begin_upgrade
if configure_upgrade HUB_HISTORY_ONLY=1 HUB_STORED_SCHEMA=83 HUB_READY=0; then
    fail 'an unready history-only Hub was accepted after its migration'
fi
grep -Fq ' init' "$hub_status_log" || fail 'a history-only upgrade did not migrate the older schema'
assert_file_is "$installed_binary" new-binary 'an old program was put over migrated history-only data'

# The sign-in has ended or was never made: the Hub serves its history, so the
# upgrade succeeds and says what needs attention.
for reason in collector_absent collector_auth_terminal; do
    begin_upgrade
    configure_upgrade HUB_PREFLIGHT_READY=0 HUB_READY=0 HUB_MODE=always_on "HUB_REASON=$reason" \
        || fail "a sign-in that needs attention failed the upgrade: $reason"
    assert_file_is "$installed_binary" new-binary "a sign-in that needs attention rolled back: $reason"
    require_log 'start tesatlas-hub.service'
    grep -Fq 'synthetic preflight refusal' "$test_root/upgrade-output" \
        || fail "the upgrade does not say what needs attention: $reason"
done

# A history pack is missing: the migrated Hub runs and serves the rest, so it is
# not stopped, and the upgrade says what to do.
begin_upgrade
configure_upgrade HUB_STORED_SCHEMA=84 HUB_READY=0 HUB_MODE=always_on HUB_REASON=published_content_unservable \
    || fail 'a missing history pack failed the upgrade'
assert_file_is "$installed_binary" new-binary 'a missing history pack'
grep -Fq ' init' "$hub_status_log" || fail 'an upgrade with a missing history pack did not migrate'
if tail -n 1 "$systemctl_log" | grep -Fq 'stop tesatlas-hub.service'; then
    fail 'a missing history pack left the Hub stopped'
fi
[ ! -e "$maintainer_state" ] || fail 'a missing history pack left the upgrade unfinished'
grep -Fq 'a stored history pack is missing or damaged' "$test_root/upgrade-output" \
    || fail 'the upgrade does not name the missing history pack'

# The configuration is refused before the data is looked at: the old Hub comes
# back with the timer that an earlier deconfigure turned off, and the owner reads
# why.
begin_upgrade
printf '%s\n' '1 1' > "$timer_state"
if configure_upgrade HUB_CONFIG_REFUSED=1 HUB_STORED_SCHEMA=84; then
    fail 'a refused configuration was accepted'
fi
assert_file_is "$installed_binary" old-binary 'a refused configuration'
require_log 'start tesatlas-hub.service'
require_log 'enable tesatlas-recording-check.timer'
require_log 'start tesatlas-recording-check.timer'
[ ! -e "$timer_state" ] || fail 'a rollback kept the timer receipt'
grep -Fq 'synthetic refusal of public_url' "$test_root/upgrade-output" \
    || fail 'a refused configuration hides the reason'
if grep -Fq ' init' "$hub_status_log"; then
    fail 'a refused configuration still migrated the data'
fi

# A schema that cannot be read: the new program stays, stopped, and a second
# configure can finish.
begin_upgrade
if configure_upgrade HUB_PREFLIGHT_READY=0 HUB_STORED_SCHEMA=unknown; then
    fail 'an unreadable schema was accepted'
fi
assert_file_is "$installed_binary" new-binary 'an unreadable schema'
[ -f "$maintainer_state" ] || fail 'an unreadable schema dropped the service state'
if grep -Fqx 'start tesatlas-hub.service' "$systemctl_log"; then
    fail 'the Hub was started over data with an unreadable schema'
fi

# Between two collection windows no collector runs; that is a healthy Hub, also
# when its last collector left its lease. In always-on collection the same answer
# is not.
for reason in collector_absent collector_stale; do
    begin_upgrade
    configure_upgrade HUB_READY=0 "HUB_REASON=$reason" HUB_MODE=windows \
        || fail "an upgrade between two collection windows was refused: $reason"
    assert_file_is "$installed_binary" new-binary "an upgrade between two collection windows: $reason"
    begin_upgrade
    if configure_upgrade HUB_READY=0 "HUB_REASON=$reason" HUB_MODE=always_on; then
        fail "an always-on Hub without its collector was accepted: $reason"
    fi
    assert_file_is "$installed_binary" old-binary "an always-on Hub without its collector: $reason"
done

# An upgrade killed in its migration, then a package installed over it: the older
# program never comes back, and the Hub that was running runs again.
begin_upgrade
: > "$upgrade_backup/forward-only"
: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/preinst" upgrade 1.0.0 \
    || fail 'a package could not replace an interrupted migration'
[ "$(cat "$maintainer_state")" = '1 1 1 0 0 0 0 0 0' ] \
    || fail 'an interrupted migration lost the service state'
[ ! -e "$upgrade_backup/forward-only" ] || fail 'the interrupted backup was kept'
assert_file_is "$upgrade_backup/tesatlas-hub" new-binary 'the program that began the migration'
printf '%s\n' next-binary > "$installed_binary"
configure_upgrade HUB_STORED_SCHEMA=83 \
    || fail 'the package after an interrupted migration was not configured'
assert_file_is "$installed_binary" next-binary 'a package after an interrupted migration'
grep -Fq ' init' "$hub_status_log" || fail 'the interrupted migration was not finished'
require_log 'start tesatlas-hub.service'

# The stored data is ready, but the new process does not answer, or exits and is
# started again: the old program comes back.
for broken in HUB_PROCESS_SILENT=1 SYSTEMCTL_PID_CHANGES=1; do
    begin_upgrade
    if configure_upgrade HUB_HISTORY_ONLY=1 HUB_READY=1 "$broken"; then
        fail "ready data hid a new Hub that does not serve: $broken"
    fi
    assert_file_is "$installed_binary" old-binary "a new Hub that does not serve: $broken"
done
rm -f "$maintainer_state"

# A Hub under the earlier name is named and left alone.
mkdir -p "$TESATLAS_HUB_FORMER_DATA_DIR"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" configure '' > "$test_root/former-name-output" 2>&1 \
    || fail 'data under the earlier name failed the install'
grep -Fq "$TESATLAS_HUB_FORMER_DATA_DIR" "$test_root/former-name-output" \
    || fail 'data under the earlier name is not mentioned'
[ -d "$TESATLAS_HUB_FORMER_DATA_DIR" ] || fail 'data under the earlier name was moved'
rmdir "$TESATLAS_HUB_FORMER_DATA_DIR"

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    SYSTEMCTL_PROXY_PRESENT=1 SYSTEMCTL_PROXY_ACTIVE=1 SYSTEMCTL_PROXY_ENABLED=1 \
    SYSTEMCTL_TELEMETRY_PRESENT=1 SYSTEMCTL_TELEMETRY_ACTIVE=1 \
    SYSTEMCTL_TELEMETRY_ENABLED=1 \
    sh "$test_root/prerm" remove
require_log 'is-active --quiet tesatlas-hub.service'
require_log 'is-enabled --quiet tesatlas-hub.service'
require_log 'stop tesatlas-hub.service'
require_log 'disable tesatlas-hub.service'
for retired_service in tesatlas-command-proxy.service tesatlas-fleet-telemetry.service; do
    if grep -Fq "$retired_service" "$systemctl_log"; then
        fail "remove still tracks retired $retired_service"
    fi
done
[ "$(cat "$maintainer_state")" = '1 1 1 0 0 0 0 0 0' ] \
    || fail 'remove did not preserve active/enabled Hub state'

# A retry needs today's presence even when the first attempt saved a
# different active/enabled state for a later abort-remove.
cp "$maintainer_state" "$test_root/first-removal"
for action in remove deconfigure; do
    : > "$systemctl_log"
    PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
        SYSTEMCTL_HUB_PRESENT=1 SYSTEMCTL_ACTIVE=0 SYSTEMCTL_ENABLED=0 \
        sh "$test_root/prerm" "$action"
    require_log 'stop tesatlas-hub.service'
    require_log 'disable tesatlas-hub.service'
    cmp "$maintainer_state" "$test_root/first-removal" \
        || fail "$action replaced the recovery receipt"

    : > "$systemctl_log"
    PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
        SYSTEMCTL_HUB_PRESENT=0 sh "$test_root/prerm" "$action"
    require_log 'cat tesatlas-hub.service'
    if grep -Eq '^(stop|disable) ' "$systemctl_log"; then
        fail "$action acted on a unit that has since disappeared"
    fi
    cmp "$maintainer_state" "$test_root/first-removal" \
        || fail "$action lost the original receipt after removal"
done

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/postinst" abort-remove
require_log 'daemon-reload'
require_log 'enable tesatlas-hub.service'
require_log 'start tesatlas-hub.service'
[ ! -e "$maintainer_state" ] || fail 'successful abort-remove retained rollback state'

# A state file written by the previous package, which tracked both sidecars,
# still parses. A sidecar whose unit is gone is never enabled or started again.
printf '%s\n' '1 1 1 1 1 1 1 1 1' > "$maintainer_state"
: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 \
    sh "$test_root/postinst" abort-remove \
    || fail 'nine-field state from the previous package was rejected'
require_log 'enable tesatlas-hub.service'
require_log 'start tesatlas-hub.service'
for retired_service in tesatlas-command-proxy.service tesatlas-fleet-telemetry.service; do
    if grep -Eq "^(enable|disable|start|stop|reset-failed) $retired_service$" "$systemctl_log"; then
        fail "previous-package state restored retired $retired_service"
    fi
done
[ ! -e "$maintainer_state" ] || fail 'nine-field state retained after a successful restore'

for bad_state in '1 1 1 1 1 1 1 1 2' '1 1 1' '1 1 1 1 1 1 1 1 1 1' 'a b'; do
    printf '%s\n' "$bad_state" > "$maintainer_state"
    : > "$systemctl_log"
    if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=1 \
        sh "$test_root/postinst" abort-remove; then
        fail "invalid service state accepted: $bad_state"
    fi
done
rm -f "$maintainer_state"

printf '%s\n' '1 1 1 1 1 1 1 1 1' > "$maintainer_state"
: > "$systemctl_log"
if PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=0 \
    sh "$test_root/postinst" abort-remove; then
    fail 'inactive Hub passed bounded restore health checks'
fi
[ "$(grep -Fc 'is-active --quiet tesatlas-hub.service' "$systemctl_log")" -eq 2 ] \
    || fail 'Hub restore health check was not bounded'
[ -f "$maintainer_state" ] || fail 'failed Hub restore discarded rollback state'
rm -f "$maintainer_state"
: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=0 SYSTEMCTL_ENABLED=1 \
    sh "$test_root/prerm" deconfigure
[ "$(cat "$maintainer_state")" = '1 0 1 0 0 0 0 0 0' ] \
    || fail 'deconfigure did not preserve inactive/enabled state'

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    sh "$test_root/postinst" abort-deconfigure
require_log 'enable tesatlas-hub.service'
require_log 'stop tesatlas-hub.service'
[ ! -e "$maintainer_state" ] || fail 'successful abort-deconfigure retained rollback state'

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=0 \
    sh "$test_root/prerm" remove
[ "$(cat "$maintainer_state")" = '1 1 0 0 0 0 0 0 0' ] \
    || fail 'remove did not preserve active/disabled state'

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=0 \
    sh "$test_root/postrm" abort-upgrade
require_log 'disable tesatlas-hub.service'
require_log 'start tesatlas-hub.service'
[ ! -e "$maintainer_state" ] || fail 'successful abort-upgrade retained rollback state'

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    sh "$test_root/postinst" abort-upgrade
require_log 'daemon-reload'

for action in abort-install abort-upgrade failed-upgrade; do
    : > "$systemctl_log"
    PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
        sh "$test_root/postrm" "$action"
    require_log 'daemon-reload'
    # dpkg runs the new postrm after a failed preinst, which has already put the
    # services back and removed its backup: nothing is left to stop.
    if grep -Fqx 'stop tesatlas-hub.service' "$systemctl_log"; then
        fail "$action stopped the Hub although no upgrade backup exists"
    fi
done

: > "$systemctl_log"
PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
    sh "$test_root/prerm" upgrade
[ ! -s "$systemctl_log" ] || fail 'upgrade prerm changed service state'

: > "$maintscript_log"
for action in remove purge; do
    # The unit file is already gone: nothing is stopped, so systemctl cannot
    # print "Failed to stop ... not loaded".
    printf '%s\n' '1 1' > "$maintainer_state"
    : > "$systemctl_log"
    PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_HUB_PRESENT=0 \
        sh "$test_root/postrm" "$action"
    require_log 'daemon-reload'
    if grep -Fqx 'stop tesatlas-hub.service' "$systemctl_log"; then
        fail "$action stopped a unit that is no longer loaded"
    fi
    # While the unit is still loaded it is stopped.
    printf '%s\n' '1 1' > "$maintainer_state"
    : > "$systemctl_log"
    PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" \
        sh "$test_root/postrm" "$action"
    require_log 'daemon-reload'
    require_log 'stop tesatlas-hub.service'
    if grep -Fq -e command-proxy -e fleet-telemetry "$systemctl_log"; then
        fail "$action still manages a retired sidecar"
    fi
    if grep -Fqx 'disable tesatlas-hub.service' "$systemctl_log"; then
        fail "$action tried to disable an already removed unit"
    fi
    [ ! -e "$maintainer_state" ] || fail "$action retained rollback state"
    [ ! -s "$maintscript_log" ] || fail "$action called dpkg-maintscript-helper"
done

# The recording-check timer. The package never turns it on: not on a first
# install, not on an upgrade, whether the owner has enabled it or not.
rm -f "$maintainer_state" "$timer_state"
[ ! -e "$upgrade_backup" ] || find "$upgrade_backup" -depth -delete
printf '%s\n' 'url = "https://monitor.example/ping/YOUR-CHECK"' > "$monitor_file"
/bin/chmod 0600 "$monitor_file"
cp "$monitor_file" "$test_root/monitor-original"
assert_monitor_unchanged() {
    cmp "$monitor_file" "$test_root/monitor-original" || fail "$1 changed the monitor file"
    [ "$(file_mode "$monitor_file")" = -rw------- ] || fail "$1 changed the monitor file mode"
}
# The state-changing systemctl calls that name the timer or its service.
timer_calls() {
    grep -F tesatlas-recording-check "$systemctl_log" \
        | grep -Ev '^(cat|is-active|is-enabled) ' | tr '\n' ';' || true
}
# run_maintainer SCRIPT ARGUMENT [VAR=VALUE...], with a running, enabled Hub.
run_maintainer() {
    maintainer_script=$1
    maintainer_argument=$2
    shift 2
    env SYSTEMCTL_ACTIVE=1 SYSTEMCTL_ENABLED=1 SYSTEMCTL_TIMER_PRESENT=1 HUB_READY=1 "$@" \
        PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" HUB_STATUS_LOG="$hub_status_log" \
        sh "$test_root/$maintainer_script" "$maintainer_argument" 1.0.0 > "$test_root/timer-output" 2>&1
}
for timer_on in 0 1; do
    : > "$systemctl_log"
    env SYSTEMCTL_TIMER_PRESENT=1 SYSTEMCTL_TIMER_ACTIVE=$timer_on SYSTEMCTL_TIMER_ENABLED=$timer_on \
        PATH="$maintainer_bin:$PATH" SYSTEMCTL_LOG="$systemctl_log" SYSTEMCTL_ACTIVE=0 \
        sh "$test_root/postinst" configure '' || fail 'first install with a timer unit failed'
    printf '%s\n' old-binary > "$installed_binary"
    printf '%s\n' old-unit > "$installed_unit"
    for step in 'prerm upgrade' 'preinst upgrade' 'postinst configure'; do
        if [ "$step" = 'postinst configure' ]; then
            printf '%s\n' new-binary > "$installed_binary"
            printf '%s\n' new-unit > "$installed_unit"
        fi
        run_maintainer "${step% *}" "${step#* }" \
            SYSTEMCTL_TIMER_ACTIVE=$timer_on SYSTEMCTL_TIMER_ENABLED=$timer_on \
            || fail "$step with a timer unit failed"
    done
    [ -z "$(timer_calls)" ] || fail "install or upgrade touched the timer (on=$timer_on): $(timer_calls)"
    [ ! -e "$timer_state" ] || fail 'an upgrade wrote a timer receipt'
    assert_monitor_unchanged 'an upgrade'
done

retired_calls='stop tesatlas-recording-check.timer;disable tesatlas-recording-check.timer;stop tesatlas-recording-check.service;'
# Each case is "active enabled" and what puts it back.
for timer_case in \
    '1 1:enable tesatlas-recording-check.timer;start tesatlas-recording-check.timer;' \
    '0 1:enable tesatlas-recording-check.timer;' \
    '1 0:start tesatlas-recording-check.timer;' \
    '0 0:'; do
    recorded=${timer_case%%:*}
    restored_calls=${timer_case#*:}
    for way_back in abort-remove abort-deconfigure configure; do
        case $way_back in abort-remove) removal=remove ;; *) removal=deconfigure ;; esac
        rm -f "$maintainer_state"
        : > "$systemctl_log"
        run_maintainer prerm "$removal" \
            SYSTEMCTL_TIMER_ACTIVE="${recorded% *}" SYSTEMCTL_TIMER_ENABLED="${recorded#* }" \
            || fail "$removal failed with timer $recorded"
        [ "$(timer_calls)" = "$retired_calls" ] || fail "$removal of timer $recorded: $(timer_calls)"
        [ "$(cat "$timer_state")" = "$recorded" ] || fail "$removal did not record timer $recorded"
        [ "$(file_mode "$timer_state")" = -rw------- ] || fail 'the timer receipt is not private'
        # A second attempt finds the timer off and keeps the first receipt.
        run_maintainer prerm "$removal" || fail "a second $removal failed"
        [ "$(cat "$timer_state")" = "$recorded" ] || fail "a second $removal replaced the timer receipt"
        : > "$systemctl_log"
        run_maintainer postinst "$way_back" || fail "$way_back failed with timer $recorded"
        [ "$(timer_calls)" = "$restored_calls" ] || fail "$way_back of timer $recorded: $(timer_calls)"
        [ ! -e "$timer_state" ] || fail "$way_back kept the timer receipt"
    done
done

# A timer that cannot be given back warns, and the Hub is configured all the same.
for broken in SYSTEMCTL_FAIL_ENABLE_SERVICE SYSTEMCTL_FAIL_START_SERVICE; do
    printf '%s\n' '1 1' > "$timer_state"
    rm -f "$maintainer_state"
    run_maintainer postinst configure "$broken=tesatlas-recording-check.timer" \
        || fail "a timer failure failed the configuration: $broken"
    grep -Fq 'warning: could not' "$test_root/timer-output" || fail "a timer failure has no warning: $broken"
    [ ! -e "$timer_state" ] || fail "a timer failure kept the receipt: $broken"
done
for bad_state in '1' '1 2' '1 1 1' link; do
    rm -f "$timer_state" "$maintainer_state"
    if [ "$bad_state" = link ]; then
        printf '%s\n' '1 1' > "$test_root/linked-state"
        ln -s "$test_root/linked-state" "$timer_state"
    else
        printf '%s\n' "$bad_state" > "$timer_state"
    fi
    : > "$systemctl_log"
    run_maintainer postinst configure || fail "an invalid timer receipt failed the configuration: $bad_state"
    grep -Fq 'is invalid' "$test_root/timer-output" || fail "an invalid timer receipt has no warning: $bad_state"
    [ -z "$(timer_calls)" ] || fail "an invalid timer receipt was acted on: $bad_state"
done
# The timer comes back although the Hub does not.
printf '%s\n' '1 1' > "$timer_state"
printf '%s\n' '1 1 1 0 0 0 0 0 0' > "$maintainer_state"
: > "$systemctl_log"
if run_maintainer postinst abort-remove SYSTEMCTL_ACTIVE=0; then
    fail 'an inactive Hub passed the restore with a timer receipt'
fi
require_log 'start tesatlas-recording-check.timer'
rm -f "$maintainer_state"

# Removal keeps the owner's file and purge deletes it, also without systemd.
for postrm_script in postrm offline-postrm; do
    for action in remove disappear purge; do
        rm -f "$monitor_file"
        cp "$test_root/monitor-original" "$monitor_file"
        /bin/chmod 0600 "$monitor_file"
        printf '%s\n' '1 1' > "$timer_state"
        run_maintainer "$postrm_script" "$action" || fail "$postrm_script $action failed"
        [ ! -e "$timer_state" ] || fail "$postrm_script $action kept the timer receipt"
        if [ "$action" = purge ]; then
            [ ! -e "$monitor_file" ] || fail "$postrm_script purge kept the monitor file"
        else
            assert_monitor_unchanged "$postrm_script $action"
        fi
    done
done
printf '%s\n' '1 1' > "$timer_state"
: > "$systemctl_log"
run_maintainer offline-postinst abort-remove || fail 'abort-remove without systemd failed'
[ ! -e "$timer_state" ] && [ -z "$(timer_calls)" ] || fail 'without systemd the timer receipt was not just dropped'

printf '%s\n' \
    '#!/bin/sh' \
    'mode=${FAKE_ELF_MODE:-good_amd64}' \
    'case "$1" in' \
    '  -h)' \
    '    case "$mode" in' \
    "      good_amd64|good_amd64_static|bad_endian|bad_abi|bad_interpreter|dynamic_without_interpreter|relocatable|shared_object) machine='Advanced Micro Devices X86-64' ;;" \
    "      good_arm64|good_arm64_static) machine='AArch64' ;;" \
    '    esac' \
    '    data="2'"'"'s complement, little endian"' \
    '    [ "$mode" = bad_endian ] && data="2'"'"'s complement, big endian"' \
    '    abi="UNIX - System V"' \
    '    [ "$mode" = bad_abi ] && abi="UNIX - Solaris"' \
    '    type="EXEC (Executable file)"' \
    '    case "$mode" in good_amd64|good_arm64) type="DYN (Position-Independent Executable file)" ;; esac' \
    '    [ "$mode" = relocatable ] && type="REL (Relocatable file)"' \
    '    [ "$mode" = shared_object ] && type="DYN (Shared object file)"' \
    '    printf "  Class: ELF64\\n  Data: %s\\n  OS/ABI: %s\\n  Type: %s\\n  Machine: %s\\n" "$data" "$abi" "$type" "$machine"' \
    '    ;;' \
    '  -l)' \
    '    case "$mode" in' \
    '      good_amd64) printf "Requesting program interpreter: /lib64/ld-linux-x86-64.so.2]\\n" ;;' \
    '      good_arm64) printf "Requesting program interpreter: /lib/ld-linux-aarch64.so.1]\\n" ;;' \
    '      bad_endian|bad_abi) printf "Requesting program interpreter: /lib64/ld-linux-x86-64.so.2]\\n" ;;' \
    '      bad_interpreter) printf "Requesting program interpreter: /bad/loader]\\n" ;;' \
    '    esac' \
    '    ;;' \
    '  -d)' \
    '    [ "$mode" = dynamic_without_interpreter ] && printf " 0x0000000000000001 (NEEDED) Shared library: [libc.so.6]\\n"' \
    '    ;;' \
    'esac' > "$elf_bin/readelf"
chmod 0755 "$elf_bin/readelf"
printf '%s\n' \
    '#!/bin/sh' \
    'set -eu' \
    'mode=' \
    'while [ "$#" -gt 2 ]; do' \
    '  case "$1" in' \
    '    -D) shift ;;' \
    '    -m) mode=$2; shift 2 ;;' \
    '    *) exit 64 ;;' \
    '  esac' \
    'done' \
    'mkdir -p "$(dirname -- "$2")"' \
    'cp "$1" "$2"' \
    '[ -z "$mode" ] || chmod "$mode" "$2"' > "$elf_bin/install"
chmod 0755 "$elf_bin/install"
printf '%s\n' \
    '#!/bin/sh' \
    'set -eu' \
    '[ "$1" = -O ] || { echo "missing -O" >&2; exit 1; }' \
    'shift' \
    '[ -f debian/control ] || { echo "missing debian/control" >&2; exit 1; }' \
    'count=0' \
    'while [ "$#" -gt 0 ]; do' \
    '  [ "$1" = -e ] && [ "$#" -ge 2 ] || { echo "invalid -e arguments" >&2; exit 1; }' \
    '  [ -f "$2" ] || { echo "missing ELF: $2" >&2; exit 1; }' \
    '  count=$((count + 1))' \
    '  shift 2' \
    'done' \
    'printf "%s\\n" "$count" > "${0%/*}/../shlibdeps-count"' \
    'case "${FAKE_SHLIBDEPS_MODE:-good}" in' \
    '  good) printf "%s\\n" "shlibs:Depends=libc6 (>= 2.38), libgcc-s1 (>= 3.0)" ;;' \
    '  static) printf "%s\\n" "shlibs:Depends=" ;;' \
    '  missing) printf "%s\\n" "misc:Depends=ignored" ;;' \
    '  duplicate) printf "%s\\n" "shlibs:Depends=libc6" "shlibs:Depends=libgcc-s1" ;;' \
    '  fail) exit 1 ;;' \
    '  *) exit 64 ;;' \
    'esac' \
    '[ "${FAKE_INTERRUPT_AT:-}" != dpkg-shlibdeps ] || kill -s "$FAKE_INTERRUPT_SIGNAL" "$(cat "$BUILDER_PID_FILE")"' \
    > "$elf_bin/dpkg-shlibdeps"
chmod 0755 "$elf_bin/dpkg-shlibdeps"
printf '%s\n' \
    '#!/bin/sh' \
    'set -eu' \
    '[ "$1" = --root-owner-group ] && shift' \
    '[ "$1" = --build ] && shift' \
    '[ -f "$1/DEBIAN/preinst" ]' \
    '[ -f "$1/DEBIAN/postrm" ]' \
    'grep -Fqx "package_commit=$FAKE_HUB_SOURCE_COMMIT" "$1/DEBIAN/postinst"' \
    'cmp "$EXPECTED_LICENSE" "$1/usr/share/doc/tesatlas-hub/copyright"' \
    'cmp "$EXPECTED_NOTICE" "$1/usr/share/doc/tesatlas-hub/NOTICE"' \
    'cmp "$EXPECTED_THIRD_PARTY_NOTICES" "$1/usr/share/doc/tesatlas-hub/THIRD_PARTY_NOTICES.md"' \
    'cmp "$EXPECTED_PROVENANCE" "$1/usr/share/doc/tesatlas-hub/PROVENANCE.md"' \
    'cmp "$EXPECTED_ADDITIONAL_TERMS" "$1/usr/share/doc/tesatlas-hub/ADDITIONAL_TERMS.md"' \
    'cmp "$EXPECTED_SOURCE_AVAILABILITY" "$1/usr/share/doc/tesatlas-hub/SOURCE_AVAILABILITY.md"' \
    'cmp "$EXPECTED_RELEASE_VERIFICATION" "$1/usr/share/doc/tesatlas-hub/RELEASE_VERIFICATION.md"' \
    'python3 - "$1/usr/share/doc/tesatlas-hub/dependency-legal" <<"PY"' \
    'import os, stat, sys' \
    'directory = sys.argv[1]' \
    'assert stat.S_IMODE(os.stat(directory).st_mode) == 0o755, "dependency legal directory mode"' \
    'for name in os.listdir(directory):' \
    '    assert stat.S_IMODE(os.stat(os.path.join(directory, name)).st_mode) == 0o644, name' \
    'PY' \
    'for legal_component in "$EXPECTED_LEGAL_BUNDLE"/*; do' \
    '  cmp "$legal_component" "$1/usr/share/doc/tesatlas-hub/dependency-legal/$(basename "$legal_component")"' \
    'done' \
    '# The package ships only tesatlas-hub: no sidecar, unit, conffile or lock.' \
    '[ "$(cat "$1/DEBIAN/conffiles")" = "/etc/tesatlas-hub/config.toml" ]' \
    '[ -f "$1/usr/bin/tesatlas-hub" ]' \
    '[ "$(ls "$1/usr/lib/systemd/system" | LC_ALL=C sort | tr "\\n" " ")" = "tesatlas-hub.service tesatlas-recording-check.service tesatlas-recording-check.timer " ]' \
    'for unit in tesatlas-recording-check.service tesatlas-recording-check.timer; do' \
    '  cmp "${EXPECTED_HISTORY_EXAMPLE%/*}/$unit" "$1/usr/lib/systemd/system/$unit"' \
    '  [ "$(ls -l "$1/usr/lib/systemd/system/$unit" | cut -c1-10)" = -rw-r--r-- ]' \
    'done' \
    '[ ! -e "$1/lib" ]' \
    'cmp "$EXPECTED_HISTORY_EXAMPLE" "$1/usr/share/doc/tesatlas-hub/config.history-only.example.toml"' \
    'cmp "$EXPECTED_ADDRESS_EXAMPLE" "$1/usr/share/doc/tesatlas-hub/config.address-lookup.example.toml"' \
    '[ ! -e "$1/usr/lib/tesatlas-hub" ]' \
    '[ ! -e "$1/etc/systemd" ]' \
    '[ "$(ls "$1/etc/tesatlas-hub")" = config.toml ]' \
    '[ "$(ls "$1/usr/share/doc/tesatlas-hub" | LC_ALL=C sort | tr "\\n" " ")" = "ADDITIONAL_TERMS.md NOTICE PROVENANCE.md RELEASE_VERIFICATION.md SOURCE_AVAILABILITY.md THIRD_PARTY_NOTICES.md config.address-lookup.example.toml config.history-only.example.toml copyright dependency-legal " ]' \
    'if (cd "$1" && find . | grep -Eiq "proxy|fleet|sidecar|terminal-failure"); then exit 1; fi' \
    '! grep -Eiq "command-proxy|fleet-telemetry" "$1/usr/lib/systemd/system/tesatlas-hub.service" "$1/DEBIAN/control"' \
    'cp "$1/DEBIAN/control" "$CAPTURED_CONTROL"' \
    'printf "%s\\n" "${FAKE_DEB_CONTENT:-package}" > "$2"' \
    '[ "${FAKE_INTERRUPT_AT:-}" != dpkg-deb ] || kill -s "$FAKE_INTERRUPT_SIGNAL" "$(cat "$BUILDER_PID_FILE")"' \
    > "$elf_bin/dpkg-deb"
chmod 0755 "$elf_bin/dpkg-deb"
# Runs the builder under a known process id, with the default signal handling: a
# shell cannot trap a signal that was ignored when it started, as in a
# background job or under nohup.
cat >"$elf_bin/run-interruptible" <<'PY'
#!/usr/bin/env python3
import os
import signal
import sys

for number in (signal.SIGHUP, signal.SIGINT, signal.SIGTERM):
    signal.signal(number, signal.SIG_DFL)
with open(os.environ["BUILDER_PID_FILE"], "w") as pid_file:
    pid_file.write(str(os.getpid()))
os.execvp(sys.argv[1], sys.argv[1:])
PY
chmod 0755 "$elf_bin/run-interruptible"
strip_log="$test_root/strip.log"
for strip_name in strip x86_64-linux-gnu-strip aarch64-linux-gnu-strip; do
    printf '%s\n' \
        '#!/bin/sh' \
        'printf "%s\\n" "${0##*/} $*" >> "$STRIP_LOG"' > "$elf_bin/$strip_name"
    chmod 0755 "$elf_bin/$strip_name"
done
printf '%s\n' '#!/bin/sh' '[ "${1:-}" = --print-architecture ] && printf "%s\\n" amd64' > "$elf_bin/dpkg"
chmod 0755 "$elf_bin/dpkg"
printf '%s\n' \
    '#!/bin/sh' \
    'case "${1:-}" in' \
    '  --version) printf "%s\n" "tesatlas-hub ${FAKE_HUB_VERSION:-1.0.0}" ;;' \
    '  source) printf "%s/tree/%s\n" "https://github.com/magrathean-uk/tesatlas-hub" "${FAKE_HUB_SOURCE_COMMIT}" ;;' \
    '  *) exit 99 ;;' \
    'esac' \
    '[ "${FAKE_HUB_EXTRA_NEWLINE:-0}" != 1 ] || printf "\n"' \
    '[ "${FAKE_HUB_STDERR:-0}" != 1 ] || printf "%s\n" warning >&2' \
    > "$test_root/fake-binary"
chmod 0755 "$test_root/fake-binary"
package_fixture="$test_root/package-fixture"
mkdir -p "$package_fixture/scripts" "$package_fixture/packaging"
cp "$root/scripts/build-deb.sh" "$package_fixture/scripts/build-deb.sh"
cat >"$package_fixture/scripts/legal-bundle.py" <<'PY'
#!/usr/bin/env python3
import argparse
from pathlib import Path
import sys

parser = argparse.ArgumentParser()
parser.add_argument("--repo")
parser.add_argument("--verify-dir", type=Path, required=True)
args = parser.parse_args()
if not args.verify_dir.is_dir() or args.verify_dir.is_symlink():
    raise SystemExit(1)
base = {"RUST_THIRD_PARTY_NOTICES.generated.md", "rust-dependency-inventory.json",
        "rust-sbom.spdx.json", "legal-bundle-manifest.json"}
if {path.name for path in args.verify_dir.iterdir()} != base:
    raise SystemExit(1)
if any(not path.is_file() or path.is_symlink() for path in args.verify_dir.iterdir()):
    raise SystemExit(1)
PY
chmod 0755 "$package_fixture/scripts/legal-bundle.py"
cp -R "$root/packaging/linux" "$package_fixture/packaging/linux"
mkdir -p "$package_fixture/docs/legal" "$package_fixture/docs/releases"
for package_file in LICENSE NOTICE docs/legal/third-party-notices.md \
    docs/legal/provenance.md docs/legal/additional-terms.md \
    docs/legal/source-availability.md docs/releases/verification.md; do
    cp "$root/$package_file" "$package_fixture/$package_file"
done
package_builder="$package_fixture/scripts/build-deb.sh"
source_commit=0123456789abcdef0123456789abcdef01234567
SOURCE_DATE_EPOCH=1789859251
export SOURCE_DATE_EPOCH
legal_bundle_base="$test_root/legal-bundle-base"
mkdir "$legal_bundle_base"
for legal_component in RUST_THIRD_PARTY_NOTICES.generated.md \
    rust-dependency-inventory.json rust-sbom.spdx.json legal-bundle-manifest.json; do
    printf '%s\n' "$legal_component fixture" >"$legal_bundle_base/$legal_component"
done

for bad_source_date_epoch in unset invalid multiline-before multiline-after too-long; do
    bad_source_date_epoch_output="$test_root/bad-source-date-epoch-$bad_source_date_epoch-output"
    bad_source_date_epoch_package="$test_root/bad-source-date-epoch-$bad_source_date_epoch.deb"
    if (
        cd "$test_root"
        case "$bad_source_date_epoch" in
            unset) unset SOURCE_DATE_EPOCH ;;
            invalid) SOURCE_DATE_EPOCH=not-an-epoch; export SOURCE_DATE_EPOCH ;;
            multiline-before) SOURCE_DATE_EPOCH='not-an-epoch
1789859251'; export SOURCE_DATE_EPOCH ;;
            multiline-after) SOURCE_DATE_EPOCH='1789859251
not-an-epoch'; export SOURCE_DATE_EPOCH ;;
            too-long) SOURCE_DATE_EPOCH=12345678901; export SOURCE_DATE_EPOCH ;;
        esac
        FAKE_HUB_VERSION=1.0.0 FAKE_HUB_SOURCE_COMMIT=$source_commit \
            PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
            sh "$package_builder" --binary fake-binary --version 1.0.0 \
            --source-commit "$source_commit" --commit-count 735 --architecture amd64 \
            --output "$bad_source_date_epoch_package" \
            --legal-bundle "$legal_bundle_base"
    ) >"$bad_source_date_epoch_output" 2>&1; then
        fail "accepted $bad_source_date_epoch SOURCE_DATE_EPOCH"
    else
        bad_source_date_epoch_status=$?
    fi
    [ "$bad_source_date_epoch_status" -eq 65 ] \
        || fail "$bad_source_date_epoch SOURCE_DATE_EPOCH exited $bad_source_date_epoch_status, expected 65"
    [ ! -e "$bad_source_date_epoch_package" ] \
        || fail "$bad_source_date_epoch SOURCE_DATE_EPOCH staged an output package"
    grep -Fq 'SOURCE_DATE_EPOCH must be an explicit Unix timestamp' \
        "$bad_source_date_epoch_output" \
        || fail "$bad_source_date_epoch SOURCE_DATE_EPOCH has no stable diagnostic"
done

run_package() {
    (
        cd "$test_root"
        package_elf_mode=$1
        package_architecture=$2
        package_shlibdeps_mode=${3:-good}
        package_version=${4:-1.0.0}
        set -- --binary fake-binary --version "$package_version" \
            --source-commit "$source_commit" --commit-count 735 \
            --architecture "$package_architecture" --output "$test_root/output.deb" \
            --legal-bundle "$legal_bundle_base"
        FAKE_HUB_VERSION=$package_version FAKE_HUB_SOURCE_COMMIT=$source_commit \
            FAKE_ELF_MODE=$package_elf_mode FAKE_SHLIBDEPS_MODE=$package_shlibdeps_mode \
            CAPTURED_CONTROL="$captured_control" EXPECTED_LICENSE="$root/LICENSE" \
            EXPECTED_NOTICE="$root/NOTICE" EXPECTED_THIRD_PARTY_NOTICES="$root/docs/legal/third-party-notices.md" \
            EXPECTED_PROVENANCE="$root/docs/legal/provenance.md" \
            EXPECTED_ADDITIONAL_TERMS="$root/docs/legal/additional-terms.md" \
            EXPECTED_SOURCE_AVAILABILITY="$root/docs/legal/source-availability.md" \
            EXPECTED_RELEASE_VERIFICATION="$root/docs/releases/verification.md" \
            EXPECTED_LEGAL_BUNDLE="$legal_bundle_base" \
            EXPECTED_HISTORY_EXAMPLE="$root/packaging/linux/config.history-only.example.toml" \
            EXPECTED_ADDRESS_EXAMPLE="$root/packaging/linux/config.address-lookup.example.toml" \
            STRIP_LOG="$strip_log" \
            BUILDER_PID_FILE="$test_root/builder.pid" \
            PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
            run-interruptible sh "$package_builder" "$@"
    ) > "$test_root/package-output" 2>&1
}

ln -s fake-binary "$test_root/fake-binary-link"
if (
    cd "$test_root"
    PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
        sh "$package_builder" --binary fake-binary-link \
        --version 1.0.0 --source-commit "$source_commit" --commit-count 735 \
        --architecture amd64 --output "$test_root/symlink.deb"
) >"$test_root/symlink-output" 2>&1; then
    fail 'symlinked binary accepted'
fi

# The sidecar build options are retired: the builder must refuse them, and
# must not accept a sidecar binary or evidence directory in any form.
for retired_option in --command-proxy-binary --fleet-telemetry-binary \
    --go-proxy-evidence --fleet-telemetry-evidence; do
    retired_status=0
    (
        cd "$test_root"
        PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
            sh "$package_builder" --binary fake-binary \
            --version 1.0.0 --source-commit "$source_commit" --commit-count 735 \
            --architecture amd64 --output "$test_root/retired-option.deb" \
            --legal-bundle "$legal_bundle_base" "$retired_option" fake-binary
    ) >"$test_root/retired-option-output" 2>&1 || retired_status=$?
    [ "$retired_status" -eq 64 ] \
        || fail "retired sidecar option $retired_option exited $retired_status, expected 64"
    [ ! -e "$test_root/retired-option.deb" ] \
        || fail "retired sidecar option $retired_option produced a package"
done
if grep -Eiq 'command-proxy|fleet-telemetry|go-proxy|sidecar' "$root/scripts/build-deb.sh"; then
    fail 'build-deb.sh still mentions the retired sidecars'
fi

: > "$strip_log"
(umask 077; run_package good_amd64 amd64) || fail 'restrictive umask package rejected'
run_package good_amd64 amd64 || fail 'valid amd64 ELF rejected'
grep -Eq '^strip --strip-unneeded .*/usr/bin/tesatlas-hub$' "$strip_log" \
    || fail 'the packaged amd64 binary was not stripped with the native strip'
grep -Fqx "Version: 1.0.0-1+build735.abcdefghijklmnopabcdefghijklmnopabcdefgh" "$captured_control" \
    || fail 'stable semver was not mapped to a Debian revision with the build identity'
grep -Fqx 'Depends: adduser, ca-certificates, systemd (>= 254), libc6 (>= 2.38), libgcc-s1 (>= 3.0)' \
    "$captured_control" || fail 'amd64 shared-library dependencies missing from control'
grep -Fqx 'Recommends: curl' "$captured_control" || fail 'control does not recommend curl'
grep -Fqx 'Description: Self-hosted multi-car vehicle telemetry hub' "$captured_control" \
    || fail 'package description does not describe multi-car support'
: > "$strip_log"
run_package good_arm64 arm64 || fail 'valid dynamic arm64 ELF rejected'
grep -Eq '^aarch64-linux-gnu-strip --strip-unneeded .*/usr/bin/tesatlas-hub$' "$strip_log" \
    || fail 'a foreign-architecture binary was not stripped with its cross strip'
grep -Fqx 'Depends: adduser, ca-certificates, systemd (>= 254), libc6 (>= 2.38), libgcc-s1 (>= 3.0)' \
    "$captured_control" || fail 'arm64 shared-library dependencies missing from control'
run_package good_arm64_static arm64 || fail 'valid static arm64 ELF rejected'
grep -Fqx 'Depends: adduser, ca-certificates, systemd (>= 254)' "$captured_control" \
    || fail 'static arm64 package gained shared-library dependencies'
run_package good_amd64 amd64 good 1.0.0-beta.1 || fail 'valid prerelease rejected'
grep -Fqx "Version: 1.0.0~beta.1-1+build735.abcdefghijklmnopabcdefghijklmnopabcdefgh" "$captured_control" \
    || fail 'prerelease does not sort before the stable Debian package'

# An interrupted build ends with the signal's status. It leaves no package, or
# the earlier one untouched, and no staging directory.
assert_no_staging() {
    [ -z "$(find "$test_root" -maxdepth 1 -name '*tesatlas-hub-deb.*')" ] \
        || fail "$1 left a staging directory"
}
assert_no_staging 'a finished build'
for interrupt in HUP:129 INT:130 TERM:143; do
    interrupt_signal=${interrupt%:*}
    for interrupt_at in dpkg-shlibdeps dpkg-deb; do
        for earlier_package in none kept; do
            interrupt_case="$interrupt_signal during $interrupt_at with earlier package $earlier_package"
            rm -f "$test_root/output.deb"
            [ "$earlier_package" = none ] || printf '%s\n' earlier >"$test_root/output.deb"
            interrupt_status=0
            FAKE_INTERRUPT_AT=$interrupt_at FAKE_INTERRUPT_SIGNAL=$interrupt_signal \
                run_package good_amd64 amd64 || interrupt_status=$?
            [ "$interrupt_status" -eq "${interrupt#*:}" ] \
                || fail "$interrupt_case exited $interrupt_status, expected ${interrupt#*:}"
            if [ "$earlier_package" = none ]; then
                [ ! -e "$test_root/output.deb" ] || fail "$interrupt_case produced a package"
            else
                [ "$(cat "$test_root/output.deb")" = earlier ] \
                    || fail "$interrupt_case changed the earlier package"
            fi
            assert_no_staging "$interrupt_case"
        done
    done
done
# In a POSIX shell such as macOS's sh, an assignment before a function call
# stays set afterwards, and the next build would be interrupted too.
unset FAKE_INTERRUPT_AT FAKE_INTERRUPT_SIGNAL
# A finished build replaces the earlier package of that name.
FAKE_DEB_CONTENT=later run_package good_amd64 amd64 || fail 'a build over an earlier package was refused'
[ "$(cat "$test_root/output.deb")" = later ] || fail 'a finished build did not replace the earlier package'
unset FAKE_DEB_CONTENT
assert_no_staging 'a build over an earlier package'
# As with dpkg-deb, an output that is a directory receives the full file name.
rm -f "$test_root/output.deb"
mkdir "$test_root/output.deb"
run_package good_amd64 amd64 || fail 'an output directory was refused'
[ -f "$test_root/output.deb/tesatlas-hub_1.0.0-1+build735.abcdefghijklmnopabcdefghijklmnopabcdefgh_amd64.deb" ] \
    || fail 'an output directory did not receive a named package'
[ "$(ls -A "$test_root/output.deb" | wc -l)" -eq 1 ] || fail 'an output directory holds more than the package'
rm -rf "$test_root/output.deb"
# The move into place must not replace a device or a pipe, directly or by a link.
mkfifo "$test_root/output-pipe"
for special_output in pipe link; do
    if [ "$special_output" = pipe ]; then
        mv "$test_root/output-pipe" "$test_root/output.deb"
    else
        mv "$test_root/output.deb" "$test_root/output-pipe"
        ln -s output-pipe "$test_root/output.deb"
    fi
    special_status=0
    run_package good_amd64 amd64 || special_status=$?
    [ "$special_status" -eq 65 ] || fail "an output $special_output exited $special_status, expected 65"
    grep -Fq 'output exists and is not a regular file' "$test_root/package-output" \
        || fail "an output $special_output has no stable diagnostic"
    [ -p "$test_root/output.deb" ] || fail "an output $special_output was replaced"
    assert_no_staging "an output $special_output"
done
rm -f "$test_root/output.deb" "$test_root/output-pipe"

# Build identity: the Debian version orders builds by the commit's
# ancestor count (never by the caller's clock) and two different
# builds never compare equal under dpkg, whatever digits the hash holds.
build_version() {
    build_count=$1
    build_commit=$2
    build_flavour=${3:-}
    build_epoch=${4:-1789859251}
    build_status=0
    (
        cd "$test_root"
        SOURCE_DATE_EPOCH=$build_epoch
        export SOURCE_DATE_EPOCH
        set -- --binary fake-binary --version 1.0.0 --source-commit "$build_commit" \
            --architecture amd64 --output-dir "$test_root/build-version" \
            --legal-bundle "$legal_bundle_base"
        [ -z "$build_count" ] || set -- "$@" --commit-count "$build_count"
        [ -z "$build_flavour" ] || set -- "$@" --flavour "$build_flavour"
        FAKE_HUB_VERSION=1.0.0 FAKE_HUB_SOURCE_COMMIT=$build_commit \
            FAKE_ELF_MODE=good_amd64 FAKE_SHLIBDEPS_MODE=good \
            CAPTURED_CONTROL="$captured_control" EXPECTED_LICENSE="$root/LICENSE" \
            EXPECTED_NOTICE="$root/NOTICE" EXPECTED_THIRD_PARTY_NOTICES="$root/docs/legal/third-party-notices.md" \
            EXPECTED_PROVENANCE="$root/docs/legal/provenance.md" \
            EXPECTED_ADDITIONAL_TERMS="$root/docs/legal/additional-terms.md" \
            EXPECTED_SOURCE_AVAILABILITY="$root/docs/legal/source-availability.md" \
            EXPECTED_RELEASE_VERIFICATION="$root/docs/releases/verification.md" \
            EXPECTED_LEGAL_BUNDLE="$legal_bundle_base" \
            EXPECTED_HISTORY_EXAMPLE="$root/packaging/linux/config.history-only.example.toml" \
            EXPECTED_ADDRESS_EXAMPLE="$root/packaging/linux/config.address-lookup.example.toml" \
            STRIP_LOG="$strip_log" PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
            sh "$package_builder" "$@"
    ) >"$test_root/build-version-output" 2>&1 || build_status=$?
    [ "$build_status" -eq 0 ] || return "$build_status"
    sed -n 's/^Version: //p' "$captured_control"
}
commit_a=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
commit_b=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
version_a=$(build_version 700 "$commit_a") || fail 'build A was refused'
version_b=$(build_version 701 "$commit_b") || fail 'build B was refused'
version_a_again=$(build_version 700 "$commit_a") || fail 'build A again was refused'
version_a_sentry=$(build_version 700 "$commit_a" sentry) || fail 'sentry build was refused'
# Hex digit h of the commit becomes the letter at position h of a..p, so the
# hash never holds a digit run for dpkg to compare as a number.
[ "$version_a" = "1.0.0-1+build700.kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk" ] || fail "build A version is $version_a"
[ "$version_a_sentry" = "1.0.0-1+build700.kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk.sentry" ] \
    || fail "sentry build version is $version_a_sentry"
[ "$version_a" = "$version_a_again" ] || fail 'one build identity gave two Debian versions'
[ "$version_a" != "$version_b" ] || fail 'two builds share one Debian version'
# A rollback needs the earlier package file, so the later build has its own name.
for kept_version in "$version_a" "$version_b"; do
    [ -f "$test_root/build-version/tesatlas-hub_${kept_version}_amd64.deb" ] \
        || fail "no package file is named after build $kept_version"
done
[ "$version_a" != "$version_a_sentry" ] || fail 'a flavour build shares the stock version'
# The version does not depend on the caller's clock.
version_a_other_clock=$(build_version 700 "$commit_a" '' 1000) || fail 'build A at another epoch was refused'
[ "$version_a" = "$version_a_other_clock" ] || fail 'SOURCE_DATE_EPOCH changed the Debian version'
if command -v dpkg >/dev/null 2>&1; then
    # A child commit sorts above its parent under any caller epoch, and with a
    # hash that sorts either way.
    version_parent_high_hash=$(build_version 700 ffffffffffffffffffffffffffffffffffffffff '' 1789859251) \
        || fail 'parent build was refused'
    version_child_low_hash=$(build_version 701 0000000000000000000000000000000000000000 '' 1789859251) \
        || fail 'child build was refused'
    version_child_old_clock=$(build_version 701 "$commit_a" '' 1000) || fail 'child build at an old epoch was refused'
    dpkg --compare-versions "$version_child_low_hash" gt "$version_parent_high_hash" \
        || fail 'a child commit with a lower hash does not sort above its parent'
    dpkg --compare-versions "$version_child_old_clock" gt "$version_parent_high_hash" \
        || fail 'a lower caller epoch reversed the upgrade order'
    dpkg --compare-versions "$version_b" gt "$version_a" \
        || fail 'a later build does not sort above an earlier one'
    dpkg --compare-versions "$version_a" lt "$version_b" \
        || fail 'an earlier build does not sort below a later one'
    dpkg --compare-versions "$version_a_sentry" gt "$version_a" \
        || fail 'a flavour build does not sort above its stock build'
    dpkg --compare-versions "$version_a" gt 1.0.0~beta.1-1+build701.llllllllllllllllllllllllllllllllllllllll \
        || fail 'a prerelease sorts above the stable build'
    # The first build of the new scheme sorts above the last one without it.
    dpkg --compare-versions "$version_a" gt 1.0.0-1 \
        || fail 'a build with an identity sorts below the plain package version'
    # Distinct hashes whose digit runs would compare equal as numbers.
    version_digits_one=$(build_version 700 01a002b0000c000000000000000000000000000c) \
        || fail 'digit-run build one was refused'
    version_digits_two=$(build_version 700 001a02b0000c000000000000000000000000000c) \
        || fail 'digit-run build two was refused'
    if dpkg --compare-versions "$version_digits_one" eq "$version_digits_two"; then
        fail 'two distinct hashes compare equal under dpkg'
    fi
    dpkg --compare-versions "$version_digits_two" lt "$version_digits_one" \
        || fail 'hash order is not kept for hashes that differ in a digit run'
    # Two commits that share their first 12 hex digits and the count are still
    # two builds: the whole commit is in the version.
    version_prefix_one=$(build_version 700 aaaaaaaaaaaabbbbbbbbbbbbbbbbbbbbbbbbbbbb) \
        || fail 'same-prefix build one was refused'
    version_prefix_two=$(build_version 700 aaaaaaaaaaaacccccccccccccccccccccccccccc) \
        || fail 'same-prefix build two was refused'
    if dpkg --compare-versions "$version_prefix_one" eq "$version_prefix_two"; then
        fail 'two commits with one 12-hex prefix and one count compare equal under dpkg'
    fi
    dpkg --compare-versions "$version_prefix_two" gt "$version_prefix_one" \
        || fail 'hash order is not kept for commits that share a 12-hex prefix'
    # No two of these distinct builds are equal, and the order is the commit order.
    previous_version=
    for pairwise_prefix in 000000000000 000000000001 000000000010 000000010000 001000000000 \
        010000000000 100000000000 900000000000 a00000000000 f00000000000; do
        pairwise_hash=${pairwise_prefix}0000000000000000000000000000
        pairwise_version=$(build_version 700 "$pairwise_hash") || fail "build $pairwise_hash was refused"
        if [ -n "$previous_version" ]; then
            dpkg --compare-versions "$pairwise_version" gt "$previous_version" \
                || fail "hash $pairwise_hash does not sort above the one before it"
        fi
        previous_version=$pairwise_version
    done
fi
# Same count, different hash: still two versions.
version_same_count=$(build_version 700 "$commit_b") || fail 'same-count build was refused'
[ "$version_same_count" != "$version_a" ] || fail 'same-count builds share one Debian version'
# A flavour is letters only (a digit run would compare as a number) and one line.
flavour_two_lines=$(printf 'sentry\n9')
flavour_other_line=$(printf '9\nsentry')
for bad_flavour in Sentry 1sentry sentry-reporting 'error reporting' abcdefghijklmnopq \
    sentry01 sentry1 "$flavour_two_lines" "$flavour_other_line"; do
    bad_flavour_status=0
    build_version 700 "$commit_a" "$bad_flavour" >/dev/null || bad_flavour_status=$?
    [ "$bad_flavour_status" -ne 0 ] || fail "flavour accepted: $bad_flavour"
    grep -Fq 'flavour must be' "$test_root/build-version-output" \
        || fail "flavour has no stable diagnostic: $bad_flavour"
done
# The count is a plain positive number, and is needed when git cannot give it.
count_two_lines=$(printf '700\n701')
for bad_count in 0 07 x700 -1 7000000000 "$count_two_lines"; do
    bad_count_status=0
    build_version "$bad_count" "$commit_a" >/dev/null || bad_count_status=$?
    [ "$bad_count_status" -eq 65 ] || fail "commit count '$bad_count' exited $bad_count_status, expected 65"
    grep -Fq 'commit count must be' "$test_root/build-version-output" \
        || fail "commit count has no stable diagnostic: $bad_count"
done
bad_count_status=0
build_version '' "$commit_a" >/dev/null || bad_count_status=$?
[ "$bad_count_status" -eq 65 ] || fail "a missing commit count exited $bad_count_status, expected 65"
grep -Fq 'commit count' "$test_root/build-version-output" || fail 'a missing commit count has no diagnostic'
# Version and commit are one line each: a trailing line cannot pass the pattern.
for multiline_field in version commit; do
    multiline_status=0
    (
        cd "$test_root"
        multiline_value=$(printf '1.0.0\nnot-a-version')
        multiline_commit=$source_commit
        if [ "$multiline_field" = commit ]; then
            multiline_value=1.0.0
            multiline_commit=$(printf '%s\nnot-a-commit' "$source_commit")
        fi
        FAKE_HUB_VERSION=1.0.0 FAKE_HUB_SOURCE_COMMIT=$source_commit \
            PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
            sh "$package_builder" --binary fake-binary --version "$multiline_value" \
            --source-commit "$multiline_commit" --commit-count 700 --architecture amd64 \
            --output "$test_root/multiline.deb" --legal-bundle "$legal_bundle_base"
    ) >"$test_root/multiline-output" 2>&1 || multiline_status=$?
    [ "$multiline_status" -eq 65 ] || fail "a multiline $multiline_field exited $multiline_status, expected 65"
    [ ! -e "$test_root/multiline.deb" ] || fail "a multiline $multiline_field produced a package"
done
# In a git checkout the count comes from the ancestor count of the source
# commit; a caller-supplied count that disagrees is refused.
if command -v git >/dev/null 2>&1; then
    git_fixture_run() {
        git -C "$package_fixture" -c user.name=fixture -c user.email=fixture@example.invalid "$@"
    }
    git -C "$package_fixture" -c init.defaultBranch=main init -q
    git_fixture_run commit -q --allow-empty -m first
    git_fixture_run checkout -q -b side
    git_fixture_run commit -q --allow-empty -m side
    git_fixture_run checkout -q main
    git_fixture_run commit -q --allow-empty -m second
    git_fixture_run merge -q --no-ff -m merge side
    git_head=$(git -C "$package_fixture" rev-parse HEAD)
    [ "$(git -C "$package_fixture" rev-list --count HEAD)" = 4 ] || fail 'git fixture history is not what the test expects'
    # The count is every ancestor, not the first-parent chain: a merge commit is
    # always above both its parents, so a build of it is an upgrade from a build
    # of either parent.
    git_count=$(build_version '' "$git_head") || fail 'a build in a git checkout without a count was refused'
    git_code=$(printf '%s' "$git_head" | tr '0123456789abcdef' 'abcdefghijklmnop')
    [ "$git_count" = "1.0.0-1+build4.$git_code" ] \
        || fail "the git ancestor count was not used: $git_count"
    build_version 4 "$git_head" >/dev/null || fail 'the correct commit count was refused in a git checkout'
    wrong_count_status=0
    build_version 3 "$git_head" >/dev/null || wrong_count_status=$?
    [ "$wrong_count_status" -eq 65 ] || fail "a wrong commit count exited $wrong_count_status, expected 65"
    grep -Fq 'commit count does not match' "$test_root/build-version-output" \
        || fail 'a wrong commit count has no stable diagnostic'
    # A branch of three commits, a commit on main, then a real merge: the first
    # parent chain of the merge is shorter than the branch tip, the ancestor
    # count is not.
    git_fixture_run checkout -q -b feature
    git_fixture_run commit -q --allow-empty -m feature-1
    git_fixture_run commit -q --allow-empty -m feature-2
    git_fixture_run commit -q --allow-empty -m feature-3
    git_feature_tip=$(git -C "$package_fixture" rev-parse HEAD)
    git_fixture_run checkout -q main
    git_fixture_run commit -q --allow-empty -m third
    git_fixture_run merge -q --no-ff -m merge-feature feature
    git_merge_head=$(git -C "$package_fixture" rev-parse HEAD)
    version_feature_tip=$(build_version '' "$git_feature_tip") || fail 'the branch tip build was refused'
    version_merge_head=$(build_version '' "$git_merge_head") || fail 'the merge build was refused'
    case "$version_merge_head" in
        1.0.0-1+build9.*) : ;;
        *) fail "the merge build does not carry its ancestor count: $version_merge_head" ;;
    esac
    if command -v dpkg >/dev/null 2>&1; then
        dpkg --compare-versions "$version_merge_head" gt "$version_feature_tip" \
            || fail 'a merge commit built after its branch tip sorts below it'
    fi
    # A shallow checkout cannot tell the count: it is refused unless the caller
    # states the count, and the message says how to fetch the history.
    printf '%s\n' "$git_merge_head" >"$package_fixture/.git/shallow"
    shallow_status=0
    build_version '' "$git_merge_head" >/dev/null || shallow_status=$?
    [ "$shallow_status" -eq 65 ] || fail "a shallow checkout without a count exited $shallow_status, expected 65"
    grep -Fq 'shallow' "$test_root/build-version-output" || fail 'a shallow checkout has no diagnostic'
    grep -Fq 'git fetch --unshallow' "$test_root/build-version-output" \
        || fail 'the shallow diagnostic does not say how to fetch the history'
    version_shallow_stated=$(build_version 9 "$git_merge_head") \
        || fail 'a shallow checkout with a stated count was refused'
    [ "$version_shallow_stated" = "$version_merge_head" ] \
        || fail "a stated count in a shallow checkout changed the version: $version_shallow_stated"
    rm -f "$package_fixture/.git/shallow"
    rm -rf "$package_fixture/.git"
fi
if (
    cd "$test_root"
    FAKE_HUB_VERSION=1.0.0-alpha.2 FAKE_HUB_SOURCE_COMMIT=$source_commit \
        PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
        sh "$package_builder" --binary fake-binary --version 1.0.0-beta.1 \
        --source-commit "$source_commit" --commit-count 735 \
        --architecture amd64 --output "$test_root/version-mismatch.deb" \
        --legal-bundle "$legal_bundle_base"
) >"$test_root/version-mismatch-output" 2>&1; then
    fail 'mismatched Hub binary version accepted'
fi
grep -Fq 'binary version does not match package version' \
    "$test_root/version-mismatch-output" \
    || fail 'mismatched Hub binary version has no stable diagnostic'
if (
    cd "$test_root"
    FAKE_HUB_VERSION=1.0.0 FAKE_HUB_SOURCE_COMMIT=ffffffffffffffffffffffffffffffffffffffff \
        PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
        sh "$package_builder" --binary fake-binary --version 1.0.0 \
        --source-commit "$source_commit" --commit-count 735 --architecture amd64 \
        --output "$test_root/source-mismatch.deb" --legal-bundle "$legal_bundle_base"
) >"$test_root/source-mismatch-output" 2>&1; then
    fail 'mismatched Hub source identity accepted'
fi
grep -Fq 'binary source identity does not match package source commit' \
    "$test_root/source-mismatch-output" \
    || fail 'mismatched Hub source identity has no stable diagnostic'
for noisy_version_variable in FAKE_HUB_EXTRA_NEWLINE FAKE_HUB_STDERR; do
    if (
        cd "$test_root"
        env "$noisy_version_variable=1" FAKE_HUB_VERSION=1.0.0 \
            FAKE_HUB_SOURCE_COMMIT=$source_commit \
            PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
            sh "$package_builder" --binary fake-binary --version 1.0.0 \
            --source-commit "$source_commit" --commit-count 735 \
            --architecture amd64 --output "$test_root/noisy-version.deb" \
            --legal-bundle "$legal_bundle_base"
    ) >"$test_root/noisy-version-output" 2>&1; then
        fail "noisy Hub version output accepted: $noisy_version_variable"
    fi
    grep -Fq 'binary version does not match package version' \
        "$test_root/noisy-version-output" \
        || fail "noisy Hub version output has no stable diagnostic: $noisy_version_variable"
done
# A missing strip tool refuses the build instead of shipping an unstripped binary.
missing_strip_status=0
(
    cd "$test_root"
    FAKE_HUB_VERSION=1.0.0 FAKE_HUB_SOURCE_COMMIT=$source_commit STRIP=tesatlas-no-such-strip \
        PATH="$elf_bin:$PATH" TMPDIR="$test_root" \
        sh "$package_builder" --binary fake-binary --version 1.0.0 \
        --source-commit "$source_commit" --commit-count 735 --architecture amd64 \
        --output "$test_root/missing-strip.deb" --legal-bundle "$legal_bundle_base"
) > "$test_root/missing-strip-output" 2>&1 || missing_strip_status=$?
[ "$missing_strip_status" -eq 69 ] || fail "a missing strip tool exited $missing_strip_status, expected 69"
grep -Fq 'is required to strip' "$test_root/missing-strip-output" \
    || fail 'a missing strip tool has no stable diagnostic'
for mode in bad_endian bad_abi bad_interpreter dynamic_without_interpreter relocatable shared_object; do
    if run_package "$mode" amd64; then
        fail "invalid ELF accepted: $mode"
    fi
done
for mode in missing duplicate fail; do
    if run_package good_amd64 amd64 "$mode"; then
        fail "invalid dpkg-shlibdeps result accepted: $mode"
    fi
done

echo 'test-linux-packaging: PASS'
