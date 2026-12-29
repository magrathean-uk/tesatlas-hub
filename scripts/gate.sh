#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Local Hub gate. Usage: scripts/gate.sh [--dry-run] quick|full
# Local only: never pushes, tags or calls GitHub.
# A check that cannot run on this machine prints a line saying what it needs.
# The complete output of a failed check stays in a log file whose path is printed.
# HUB_GATE_ACCEPT_GROWTH="reason" accepts new name-policy exceptions on this branch.
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
dry=0
mode=
for arg in "$@"; do
    case $arg in
        --dry-run) dry=1 ;;
        quick | full) mode=$arg ;;
        *)
            printf '%s\n' "usage: scripts/gate.sh [--dry-run] quick|full" >&2
            exit 2
            ;;
    esac
done
[ -n "$mode" ] || {
    printf '%s\n' "usage: scripts/gate.sh [--dry-run] quick|full" >&2
    exit 2
}

if [ "$mode" = full ] && [ "$dry" -eq 0 ]; then
    hour=$(date -u +%H)
    case $hour in
        23 | 00 | 01 | 02 | 03 | 04 | 05 | 06) ;;
        *)
            printf '%s\n' "gate: full runs only 23:00 to 07:00 GMT (now ${hour}h GMT)" >&2
            exit 2
            ;;
    esac
fi

# By-day limits: one build at 3 jobs and 3 test threads, nice 12.
export CARGO_BUILD_JOBS=3
export RUST_TEST_THREADS=3
export NICE_LEVEL=12

checks=
expected=0
add() {
    checks="$checks$1|$2|$3|${4-}
"
    expected=$((expected + 1))
}

# Prints the first thing in a list of needs that this machine lacks.
unmet() {
    for need in $1; do
        case $need in
            apple-silicon)
                [ "$(uname -s)-$(uname -m)" = Darwin-arm64 ] \
                    || { printf '%s' 'needs an Apple-silicon Mac'; return; }
                ;;
            gnu-coreutils)
                [ "$(uname -s)" != Darwin ] || { command -v gstat && command -v gln; } >/dev/null 2>&1 \
                    || { printf '%s' 'needs GNU coreutils (gstat, gln)'; return; }
                ;;
            postgresql)
                "$root/scripts/test-history-postgres.sh" --find-postgres >/dev/null 2>&1 \
                    || { printf '%s' 'needs the PostgreSQL server tools and an account other than root'; return; }
                ;;
            no-installed-hub)
                case $(systemctl is-active tesatlas-hub.service 2>/dev/null) in
                    active | activating | deactivating | reloading)
                        printf '%s' 'needs a machine without a running tesatlas-hub.service'; return ;;
                esac
                ;;
            image=*)
                docker image inspect "${need#image=}" >/dev/null 2>&1 \
                    || { printf '%s' "needs Docker with the ${need#image=} image"; return; }
                ;;
            tool=*)
                command -v "${need#tool=}" >/dev/null 2>&1 \
                    || { printf '%s' "needs ${need#tool=}"; return; }
                ;;
            *) printf '%s' "unknown need $need"; return ;;
        esac
    done
}

name_policy="python3 scripts/verify-name-policy.py --strict --branch-base origin/main"
if [ -n "${HUB_GATE_ACCEPT_GROWTH:-}" ]; then
    # shellcheck disable=SC2016  # expanded when the check runs
    name_policy="$name_policy"' --accept-growth "$HUB_GATE_ACCEPT_GROWTH"'
fi

# name|directory (relative to root)|command|needs (skipped when one is missing)
add layout . "python3 scripts/verify-repository-layout.py"
add provenance . "python3 scripts/verify-provenance.py"
add name-policy . "$name_policy"
add own-code . "python3 scripts/verify-own-code.py"
add gitleaks . "gitleaks git --no-banner --redact ."
add cargo-check . "cargo check --locked"
add clippy . "cargo clippy --locked --all-targets -- -D warnings"
add compute-tests . "cargo test --locked -p tesatlas-compute"
add protocol-check protocol "tools/check"
add sdk-protocol sdk-typescript "npm run protocol:check"
add sdk-typecheck sdk-typescript "npm run build && npm run typecheck"
add sdk-tests sdk-typescript "npm test"
if [ "$mode" = full ]; then
    add cargo-test . "cargo test --locked"
    add history-postgres . "scripts/test-history-postgres.sh" "postgresql"
    add switch-journey . "cargo test --locked --test switch_to_recording_journey -- --ignored" "postgresql no-installed-hub"
    add audit . "scripts/audit-dependencies.sh"
    # The interop fixture is behind a feature that the plain commands leave off.
    add interop-clippy . "cargo clippy --locked --features interop-fixture --test interop_fixture --example interop_fixture -- -D warnings"
    add interop-tests . "cargo test --locked --features interop-fixture --test interop_fixture --example interop_fixture"
    add interop-launcher . "python3 -B tools/interop/test_fixture.py"
    # The repository checks' own tests.
    add layout-tests . "scripts/test-repository-layout.sh"
    add provenance-tests . "scripts/test-provenance.sh"
    add name-policy-tests . "scripts/test-name-policy.sh"
    add candidate-manifest-tests . "python3 -B scripts/test_candidate_source_manifest.py"
    add gate-tests . "python3 -B scripts/test-gate-scratch.py"
    # Packages and release evidence.
    add debian-scripts . "scripts/test-linux-packaging.sh"
    add debian-imports-swap . "scripts/test-linux-imports-swap.sh" "image=debian:13"
    add docker-packaging . "scripts/test-docker-packaging.sh" "gnu-coreutils"
    add docker-routing . "scripts/test-docker-packaging-routing.sh"
    add docker-volume-init . "scripts/test-docker-volume-init.sh" "gnu-coreutils"
    add docker-archive-tests . "python3 -B scripts/test_canonicalize_docker_archive.py"
    add container-evidence-tests . "python3 -B scripts/test_finalize_container_runtime_evidence.py"
    add tree-mtime-tests . "python3 -B scripts/test_normalize_tree_mtimes.py"
    add legal-bundle-tests . "scripts/test-legal-bundle.sh"
    add release-evidence-tests . "scripts/test-release-evidence-closure.sh"
    add rust-source-evidence-tests . "scripts/test-rust-source-evidence.sh"
    add mac-ui-compare-tests . "python3 -B scripts/test_compare_macos_ui.py"
    # The parked integration and the Mac app.
    add home-assistant home-assistant "tools/gate.sh" "tool=uv"
    add mac-app . "scripts/test-macos-appkit.sh" "apple-silicon tool=xcodegen"
fi

if [ "$dry" -eq 1 ]; then
    printf '%s' "$checks" | while IFS='|' read -r name dir cmd needs; do
        [ -n "$name" ] || continue
        reason=$(unmet "$needs")
        if [ -n "$reason" ]; then
            printf '%s\n' "would skip $name: $reason"
        else
            printf '%s\n' "would run $name: (cd $dir && nice -n 12 $cmd)"
        fi
    done
    exit 0
fi

# Workspace that owns the heavy-build lock and the toolchain environment.
# Beside a worktree there is none, so the main checkout's parent is tried too.
workspace=
common=$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || common=$root/.git
main_parent=$(dirname -- "$(dirname -- "$common")")
for base in "$root/.." "$main_parent" "${TESATLAS_WORKSPACE:-}" "${TESLATLAS_WORKSPACE:-}"; do # rename:keep
    if [ -n "$base" ] && [ -x "$base/scripts/dev/with-heavy-build-lock.sh" ] && [ -r "$base/scripts/dev/env.sh" ]; then
        workspace=$(CDPATH='' cd -- "$base" && pwd)
        break
    fi
done
[ -n "$workspace" ] || {
    printf '%s\n' "gate: workspace scripts/dev (heavy-build lock, env.sh) not found; set TESATLAS_WORKSPACE, for example to the workspace folder of this checkout" >&2
    exit 2
}
export TESATLAS_WORKSPACE="$workspace"

# Heavy-build lock: re-run this script under the workspace lock so no other
# gate or workspace build overlaps (non-blocking; exit 75 when held).
if [ -z "${HUB_GATE_LOCKED:-}" ]; then
    HUB_GATE_LOCKED=1 exec "$workspace/scripts/dev/with-heavy-build-lock.sh" "$0" "$@"
fi

# Same environment as scripts/dev/run.sh: pinned Rust toolchain, rustup proxies
# first on PATH, no incremental builds, internal-mode debug settings. Checks
# still run in this checkout.
. "$workspace/scripts/dev/env.sh" || {
    printf '%s\n' "gate: could not load $workspace/scripts/dev/env.sh" >&2
    exit 2
}

# SDK checks use the pinned Node/npm copy named by sdk-typescript/.node-version.
node_version=$(cat "$root/sdk-typescript/.node-version" 2>/dev/null)
case $node_version in
    [0-9]*.[0-9]*.[0-9]*) ;;
    *)
        printf '%s\n' "gate: invalid sdk-typescript/.node-version" >&2
        exit 2
        ;;
esac
node_bin="${DEVMACHINE:-${DEV:-}/machine}/toolchains/node-pinned/v$node_version/bin"
# Without the pinned copy, the Node on PATH serves when it is the named version.
if [ ! -x "$node_bin/node" ] && [ "$(node --version 2>/dev/null)" = "v$node_version" ]; then
    node_bin=$(dirname -- "$(command -v node)")
fi
if [ ! -x "$node_bin/node" ] || [ ! -x "$node_bin/npm" ]; then
    printf '%s\n' "gate: pinned Node toolchain unavailable at $node_bin" >&2
    exit 2
fi

load=$(uptime | sed 's/.*load averages*: *//' | awk '{print int($1)}')
if [ "${load:-0}" -gt 100 ]; then
    printf '%s\n' "gate: 1-minute load average $load is above 100" >&2
    exit 2
fi

# Sums the counts of every test binary in a cargo log, so ignored tests show.
test_counts() {
    # The unfiltered cargo-test run includes reports from tests that run themselves again.
    awk -v check="$2" '/^test result:/ {
        if (check == "cargo-test" && /; [1-9][0-9]* filtered out/) next
        seen = 1
        for (i = 1; i < NF; i++) {
            if ($(i + 1) ~ /^passed/) passed += $i
            if ($(i + 1) ~ /^failed/) failed += $i
            if ($(i + 1) ~ /^ignored/) ignored += $i
        }
    }
    END { if (seen) printf " (%d passed, %d failed, %d ignored)", passed, failed, ignored }' "$1"
}

failed=0
logs=$(mktemp -d "${TMPDIR:-/tmp}/hub-gate.XXXXXX") || exit 2
clean_up() {
    if [ "$failed" -gt 0 ]; then rm -f "$logs/checks"; else rm -rf "$logs"; fi
}
trap clean_up EXIT
trap 'exit 130' HUP INT TERM
printf '%s' "$checks" >"$logs/checks" || {
    printf '%s\n' "gate: cannot write check list" >&2
    exit 2
}
ran=0
skipped=0
while IFS='|' read -r name dir cmd needs <&3; do
    [ -n "$name" ] || continue
    reason=$(unmet "$needs")
    if [ -n "$reason" ]; then
        skipped=$((skipped + 1))
        printf '%s\n' "$name: skipped ($reason)"
        continue
    fi
    log=$logs/$name.log
    (
        cd "$root/$dir" || exit 2
        case $dir in sdk-typescript) PATH="$node_bin:$PATH" ;; esac
        eval "nice -n 12 $cmd"
    ) >"$log" 2>&1 </dev/null
    code=$?
    ran=$((ran + 1))
    printf '%s\n' "$name: exit $code$(test_counts "$log" "$name")"
    if [ "$code" -eq 0 ]; then
        rm -f "$log"
    else
        failed=$((failed + 1))
        tail -n 20 "$log" >&2
        printf '%s\n' "gate: complete output of $name: $log" >&2
    fi
done 3<"$logs/checks"
printf '%s\n' "gate: $((ran - failed)) passed, $failed failed, $skipped skipped"
if [ $((ran + skipped)) -ne "$expected" ]; then
    printf '%s\n' "gate: incomplete check list ($((ran + skipped)) of $expected)" >&2
    exit 2
fi
[ "$failed" -eq 0 ]
