#!/bin/bash
# merge-gate.sh app|hub [-C TREE] [--baseline FILE] [--only NAME[,NAME]] [--list] [--gates FILE]
# Runs the gate set in a checkout before a push and prints one summary line per gate.
# hub: the quick checks that the checkout's own scripts/gate.sh lists, plus two that it leaves out: the
#      Sentry build and check-real-identity.py. -C defaults to the Hub checkout that holds this script.
# app: the static gates and the core's Rust check; -C must name an App checkout.
# Baseline: one gate name per line, "name  # backlog note"; a red gate in the baseline does not fail the run.
# Baselined gates that turned green are printed (shrink the file).
# The last line is PASS when every gate is green or baselined, PARTIAL when the gates that ran are but some
# were left out (they are named), or FAIL. Exit 0 for PASS and PARTIAL, 1 for FAIL, 2 when nothing could run.
# Rust checks run here: start this script through with-heavy-build-lock.sh when another build may be running.
# Test hook: --gates FILE replaces the gate list ("name<TAB>command" per line, run in the tree).
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
kind="${1:-}"; [ $# -gt 0 ] && shift
case "$kind" in app|hub) ;; *) echo "usage: merge-gate.sh app|hub [-C TREE] [--baseline FILE] [--only NAMES] [--list] [--gates FILE]" >&2; exit 2 ;; esac
tree=""; baseline=""; only=""; list=0; gatesfile=""
while [ $# -gt 0 ]; do
  case "$1" in
    -C|--baseline|--only|--gates) [ -n "${2:-}" ] || { echo "merge-gate: $1 needs a value" >&2; exit 2; } ;;
  esac
  case "$1" in
    -C) tree="$2"; shift 2 ;;
    --baseline) baseline="$2"; shift 2 ;;
    --only) only="$2"; shift 2 ;;
    --gates) gatesfile="$2"; shift 2 ;;
    --list) list=1; shift ;;
    *) echo "merge-gate: unknown argument $1" >&2; exit 2 ;;
  esac
done
if [ -z "$tree" ]; then
  [ "$kind" = hub ] || { echo "merge-gate: name the App checkout with -C" >&2; exit 2; }
  tree="$here/../../.."
fi
[ -d "$tree" ] || { echo "merge-gate: no such tree $tree" >&2; exit 2; }
tree="$(cd "$tree" && pwd)"
[ -n "$baseline" ] || baseline="$here/merge-gate.$kind.baseline"
. "$here/env.sh"  # pinned toolchain and build limits
skipped=""
if [ -n "$gatesfile" ]; then
  gates=$(cat "$gatesfile") || { echo "merge-gate: cannot read the gate list $gatesfile" >&2; exit 2; }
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
    core-cargo-check "cd tesatlas-core && nice -n 12 cargo check --locked --all-targets")
else
  # The Hub's own gate holds the list, so a check added there also runs here.
  plan=$(cd "$tree" && scripts/gate.sh --dry-run quick) || { echo "merge-gate: $tree/scripts/gate.sh does not list its checks" >&2; exit 2; }
  gates=$(printf '%s\n' "$plan" | sed -n "s/^would run \([^:]*\): \(.*\)\$/\1	\2/p")
  [ -n "$gates" ] || { echo "merge-gate: $tree/scripts/gate.sh lists no checks" >&2; exit 2; }
  skipped=$(printf '%s\n' "$plan" | sed -n 's/^would skip \([^:]*\):.*$/ \1/p' | tr -d '\n')
  gates="$gates
$(printf '%s\t%s\n' \
    cargo-check-sentry 'nice -n 12 cargo check --locked --features sentry' \
    real-identity "python3 -I -B $(printf '%q' "$here/check-real-identity.py") .")"
fi
names=$(printf '%s\n' "$gates" | cut -f1)
if [ "$list" -eq 1 ]; then printf '%s\n' "$names"; exit 0; fi
while IFS= read -r name; do
  [ -z "$name" ] || printf '%s\n' "$names" | grep -qxF -e "$name" || { echo "merge-gate: no gate is named $name" >&2; exit 2; }
done <<EOF
$(printf '%s' "$only" | tr ',' '\n')
EOF
base=""
[ -r "$baseline" ] && base=$(sed -e 's/#.*//' -e 's/[[:space:]]*$//' -e 's/^[[:space:]]*//' "$baseline" | grep -v '^$')
commit=$(git -C "$tree" rev-parse --short=12 HEAD 2>/dev/null) || commit="no commit"
[ -z "$(git -C "$tree" status --porcelain 2>/dev/null)" ] || commit="$commit with uncommitted changes"
out="${MERGE_GATE_OUT:-$(mktemp -d "${TMPDIR:-/tmp}/merge-gate.XXXXXX")}"; mkdir -p "$out"
echo "merge-gate $kind  tree=$tree  commit=$commit  baseline=$baseline  logs=$out"
fail=0; turned=""; baselined_red=0; n=0
while IFS=$'\t' read -r name cmd; do
  [ -n "$name" ] || continue
  if [ -n "$only" ]; then case ",$only," in *",$name,"*) ;; *) skipped="$skipped $name"; continue ;; esac; fi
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
if [ $n -eq 0 ]; then echo "merge-gate: no gate ran" >&2; exit 2; fi
if [ $fail -ne 0 ]; then echo "merge-gate: FAIL $kind at $commit"; exit 1; fi
if [ -n "$skipped" ]; then echo "merge-gate: PARTIAL $kind at $commit, not run:$skipped"; exit 0; fi
echo "merge-gate: PASS $kind at $commit"
