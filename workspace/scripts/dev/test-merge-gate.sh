#!/bin/bash
# Tests for merge-gate. Throwaway fixtures under $TMPDIR only; no Hostman, no Xcode.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/test-merge-gate.XXXXXX")"; trap 'rm -rf "$T"' EXIT
fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
G="$here/merge-gate.sh"
mkdir -p "$T/tree"
printf 'green\ttrue\nredone\tsh -c "echo boom; exit 3"\nredtwo\tfalse\n' > "$T/gates"
export MERGE_GATE_OUT="$T/out"
: > "$T/empty"
out=$("$G" app -C "$T/tree" --baseline "$T/empty" --gates "$T/gates"); rc=$?
check "red gates fail with empty baseline" "[ $rc -eq 1 ] && echo \"$out\" | grep -q 'new red: 2'"
printf "a\tcat\nb\ttrue\n" > "$T/g2"; out2=$("$G" app -C "$T/tree" --baseline "$T/empty" --gates "$T/g2"); check "stdin-reading gate does not swallow later gates" "echo \"$out2\" | grep -q 'gates: 2 '"
check "last lines shown" "echo \"$out\" | grep -q 'boom'"
printf 'redone # backlog row 1\nredtwo  # backlog row 2\n' > "$T/base"
out=$("$G" app -C "$T/tree" --baseline "$T/base" --gates "$T/gates"); rc=$?
check "baselined red passes" "[ $rc -eq 0 ] && echo \"$out\" | grep -q 'merge-gate: PASS'"
printf 'redone\nredtwo\ngreen # was red\n' > "$T/base2"
out=$("$G" hub -C "$T/tree" --baseline "$T/base2" --gates "$T/gates"); rc=$?
check "turned-green baseline entry reported" "[ $rc -eq 0 ] && echo \"$out\" | grep -q 'now green (remove them): green'"
out=$("$G" app -C "$T/tree" --baseline "$T/base" --gates "$T/gates" --only green); check "--only runs one" "echo \"$out\" | grep -q 'gates: 1 '"
check "app gate list" "[ \"$($G app -C $T/tree --list | tr '\n' ' ')\" = 'source-rules direct-distribution-sources ffi-abi build-config release-build-settings hub-port-provenance localizations repo-hygiene core-cargo-check ' ]"
check "hub gate list" "[ \"$($G hub -C $T/tree --list | tr '\n' ' ')\" = 'layout provenance name-policy cargo-check cargo-check-sentry clippy ' ]"
"$G" bogus >/dev/null 2>&1; check "bad kind is usage error" "[ $? -eq 2 ]"
"$G" app -C "$T/nope" >/dev/null 2>&1; check "missing tree is usage error" "[ $? -eq 2 ]"
exit $fail
