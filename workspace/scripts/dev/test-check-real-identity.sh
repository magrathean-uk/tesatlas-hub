#!/bin/bash
# Tests for check-real-identity.py with a stand-in psql, an invented car and throwaway repositories.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/test-real-identity.XXXXXX")"; trap 'rm -rf "$T"' EXIT
fail=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: expected $2 got $3"; fail=1; fi; }
run() { python3 -I -B "$here/check-real-identity.py" "$T/repo" "$@" >"$T/out" 2>&1; }
g() { git -C "$T/repo" -c user.email=t@t -c user.name=t -c commit.gpgsign=false -c core.hooksPath=/dev/null "$@"; }
vin=SYNTHETIC00000001
printf '#!/bin/sh\ncat "%s"\n' "$T/cars" > "$T/psql"; chmod +x "$T/psql"
export PSQL="$T/psql"
printf '%s\t12345678\t87654321\tExample Car\n' "$vin" > "$T/cars"
git init -q --bare "$T/origin.git"; git init -q "$T/repo"
echo clean > "$T/repo/a"; g add a; g commit -qm first
g remote add origin "$T/origin.git"; g push -q origin HEAD:main; g fetch -q origin

run; check "clean repository passes" 0 $?
check "pattern count is shown" 1 "$(grep -c '4 pattern(s), 0 file(s)' "$T/out")"
echo "id 12_345_678" > "$T/repo/a"; run; check "value in a tracked file is found" 1 $?
check "the value itself is not printed" 0 "$(grep -c '12_345_678' "$T/out")"
run --exclude a; check "excluded file is left out" 0 $?
echo "$vin" > "$T/repo/b"; echo clean > "$T/repo/a"; g add b; g commit -qm second; g rm -q b; g commit -qm third
run; check "value committed and removed again is found" 1 $?
check "it is named as an unpushed commit" 1 "$(grep -c '^b (unpushed commit): vin$' "$T/out")"
g push -q origin HEAD:main; g fetch -q origin; run; check "commits that origin holds are not read again" 0 $?
g commit -q --allow-empty -m "for Example Car"; run; check "value in a commit message is found" 1 $?
g reset -q --hard HEAD~1
rm "$T/repo/a"; run; check "unreadable file is not a clean result" 2 $?
check "unreadable file is named" 1 "$(grep -c '^a: could not be read$' "$T/out")"
g checkout -q -- a
: > "$T/cars"; run; check "empty database copy is refused" 2 $?
printf 'SHORT\t1\t2\tExample Car\n' > "$T/cars"; run; check "database copy without a VIN is refused" 2 $?
check "the refusal says why" 1 "$(grep -c 'no VIN' "$T/out")"
printf '#!/bin/sh\nexit 2\n' > "$T/psql"; run; check "unreachable database is refused" 2 $?
check "the refusal has a message" 1 "$(grep -c 'unreachable' "$T/out")"
PSQL="$T/absent" run; check "missing psql is refused" 2 $?
exit $fail
