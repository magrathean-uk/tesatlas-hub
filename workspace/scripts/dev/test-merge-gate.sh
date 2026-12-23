#!/bin/bash
# Tests for merge-gate. Throwaway fixtures under $TMPDIR only; no build is started.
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
out=$("$G" app -C "$T/tree" --baseline "$T/base" --gates "$T/gates" --only green); check "--only runs one and says what it left out" "echo \"$out\" | grep -q 'gates: 1 ' && echo \"$out\" | grep -q 'merge-gate: PARTIAL .*not run: redone redtwo$' && ! echo \"$out\" | grep -q PASS"
"$G" app -C "$T/tree" --gates "$T/gates" --only gren >/dev/null 2>&1; check "unknown --only name is refused" "[ $? -eq 2 ]"
"$G" app -C "$T/tree" --gates "$T/missing" >/dev/null 2>&1; check "unreadable gate list is refused" "[ $? -eq 2 ]"
out=$("$G" app -C "$T/tree" --gates "$T/empty" 2>&1); rc=$?; check "a run without a gate is no pass" "[ $rc -eq 2 ] && ! echo \"$out\" | grep -q PASS"
for o in -C --baseline --only --gates; do perl -e 'alarm shift; exec @ARGV or die' 10 "$G" hub "$o" >/dev/null 2>&1; check "$o without a value is usage error" "[ $? -eq 2 ]"; done
git -C "$T/tree" init -q; git -C "$T/tree" -c user.email=t@t -c user.name=t -c commit.gpgsign=false -c core.hooksPath=/dev/null commit -q --allow-empty -m i
sha=$(git -C "$T/tree" rev-parse --short=12 HEAD); : > "$T/tree/new"
out=$("$G" app -C "$T/tree" --baseline "$T/base" --gates "$T/gates"); check "verdict names the commit and pending edits" "echo \"$out\" | grep -q 'PASS app at $sha with uncommitted changes'"
check "app gate list" "[ \"$($G app -C $T/tree --list | tr '\n' ' ')\" = 'source-rules direct-distribution-sources ffi-abi build-config release-build-settings hub-port-provenance localizations repo-hygiene core-cargo-check ' ]"
hub=" $("$G" hub --list | tr '\n' ' ') "
for g in layout provenance name-policy own-code gitleaks clippy protocol-check sdk-tests cargo-check-sentry real-identity; do check "hub list has $g" "case \"$hub\" in *\" $g \"*) true ;; *) false ;; esac"; done
mkdir -p "$T/hub/scripts"; printf '#!/bin/sh\necho "would run one: (cd . && true)"\necho "would skip two: needs a tool"\n' > "$T/hub/scripts/gate.sh"; chmod +x "$T/hub/scripts/gate.sh"
out=$("$G" hub -C "$T/hub" --only one); check "a check that the Hub gate skips is named" "echo \"$out\" | grep -q 'PARTIAL .*not run: two cargo-check-sentry real-identity'"
"$G" hub -C "$T/tree" >/dev/null 2>&1; check "a tree without a Hub gate is refused" "[ $? -eq 2 ]"
"$G" app >/dev/null 2>&1; check "the App checkout must be named" "[ $? -eq 2 ]"
"$G" bogus >/dev/null 2>&1; check "bad kind is usage error" "[ $? -eq 2 ]"
"$G" app -C "$T/nope" >/dev/null 2>&1; check "missing tree is usage error" "[ $? -eq 2 ]"
exit $fail
