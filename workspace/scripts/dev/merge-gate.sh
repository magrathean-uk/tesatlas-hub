#!/bin/bash
# merge-gate.sh app|hub [-C TREE] [--baseline FILE] [--only NAME[,NAME]] [--list] [--gates FILE]
# Runs the static gate set plus the Rust check from the right tree and prints one summary line per gate.
# Baseline: one gate name per line, "name  # backlog note"; a red gate in the baseline does not fail the run.
# Exit 0 only when every gate is green or baselined; baselined gates that turned green are printed (shrink the file).
# Default tree: the app/ or hub/ main checkout of the workspace; -C passes a worktree.
# Rust runs on Hostman from the tree root (hostman-run), never on the Mac.
# Test hook: --gates FILE replaces the gate list ("name<TAB>command" per line, run in the tree).
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
WS_ROOT="${WS_ROOT:-$HOME/dev/source/teslatlas-service}"
HOSTMAN="${HOSTMAN_RUN:-/Users/owner/dev/records/hostman/bin/hostman-run}"
kind="${1:-}"; [ $# -gt 0 ] && shift
case "$kind" in app|hub) ;; *) echo "usage: merge-gate.sh app|hub [-C TREE] [--baseline FILE] [--only NAMES] [--list] [--gates FILE]" >&2; exit 2 ;; esac
tree=""; baseline=""; only=""; list=0; gatesfile=""
while [ $# -gt 0 ]; do
  case "$1" in
    -C) tree="${2:-}"; shift 2 ;;
    --baseline) baseline="${2:-}"; shift 2 ;;
    --only) only="${2:-}"; shift 2 ;;
    --gates) gatesfile="${2:-}"; shift 2 ;;
    --list) list=1; shift ;;
    *) echo "merge-gate: unknown argument $1" >&2; exit 2 ;;
  esac
done
[ -n "$tree" ] || tree="$WS_ROOT/$kind"
[ -d "$tree" ] || { echo "merge-gate: no such tree $tree" >&2; exit 2; }
tree="$(cd "$tree" && pwd)"
[ -n "$baseline" ] || baseline="$here/merge-gate.$kind.baseline"
proj="tesatlas-gate-$kind"
hm() { # hm 'remote command' : run on Hostman from the tree root
  printf '%q -- ' "$proj" >/dev/null
  "$HOSTMAN" "$proj" -- bash -c "$1"
}
RT='RUSTUP_TOOLCHAIN=1.98.1'
if [ -n "$gatesfile" ]; then
  gates=$(cat "$gatesfile")
elif [ "$kind" = app ]; then
  gates=$(printf '%s\t%s\n' \
    source-rules 'Scripts/check-source-rules.sh' \
    direct-distribution-sources 'python3 Scripts/check-direct-distribution-sources.py .' \
    ffi-abi 'python3 Scripts/check_ffi_abi_contract.py' \
    build-config 'python3 Scripts/check-build-config-contract.py' \
    release-build-settings 'python3 Scripts/check-release-build-settings.py . --platform ios' \
    hub-port-provenance 'python3 Scripts/check-hub-port-provenance.py' \
    localizations 'python3 Scripts/lint-localizations.py' \
    repo-hygiene 'python3 Scripts/check-repo-hygiene.py' \
    core-cargo-check "$HOSTMAN $proj -- bash -c 'cd tesatlas-core && $RT cargo check --locked --all-targets'")
else
  gates=$(printf '%s\t%s\n' \
    layout 'python3 scripts/verify-repository-layout.py' \
    provenance 'python3 scripts/verify-provenance.py' \
    name-policy 'python3 scripts/verify-name-policy.py --strict' \
    cargo-check "$HOSTMAN $proj -- bash -c '$RT cargo check --locked --all-targets'" \
    cargo-check-sentry "$HOSTMAN $proj -- bash -c '$RT cargo check --locked --features sentry'" \
    clippy "$HOSTMAN $proj -- bash -c '$RT cargo clippy --locked --all-targets -- -D warnings'")
fi
if [ "$list" -eq 1 ]; then printf '%s\n' "$gates" | cut -f1; exit 0; fi
base=""
[ -r "$baseline" ] && base=$(sed -e 's/#.*//' -e 's/[[:space:]]*$//' -e 's/^[[:space:]]*//' "$baseline" | grep -v '^$')
out="${MERGE_GATE_OUT:-$(mktemp -d "${TMPDIR:-/tmp}/merge-gate.XXXXXX")}"; mkdir -p "$out"
echo "merge-gate $kind  tree=$tree  baseline=$baseline  logs=$out"
fail=0; turned=""; baselined_red=0; n=0
while IFS=$'\t' read -r name cmd; do
  [ -n "$name" ] || continue
  if [ -n "$only" ]; then case ",$only," in *",$name,"*) ;; *) continue ;; esac; fi
  n=$((n+1))
  ( cd "$tree" && bash -c "$cmd" < /dev/null ) > "$out/$name.log" 2>&1; rc=$?
  inbase=0; printf '%s\n' "$base" | grep -qxF "$name" && inbase=1
  if [ $rc -eq 0 ]; then st=green; [ $inbase -eq 1 ] && turned="$turned $name"
  elif [ $inbase -eq 1 ]; then st="red (baseline)"; baselined_red=$((baselined_red+1))
  else st=RED; fail=$((fail+1)); fi
  printf '%-28s exit=%-3s %s\n' "$name" "$rc" "$st"
  if [ $rc -ne 0 ]; then tail -n 3 "$out/$name.log" | sed 's/^/    | /'; fi
done <<EOF
$gates
EOF
echo "gates: $n  new red: $fail  baselined red: $baselined_red"
[ -n "$turned" ] && echo "baseline entries now green (remove them):$turned"
if [ $fail -eq 0 ]; then echo "merge-gate: PASS"; exit 0; fi
echo "merge-gate: FAIL"; exit 1
