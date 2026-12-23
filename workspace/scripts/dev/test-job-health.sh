#!/bin/bash
# Tests for job-health. Throwaway fixtures under $TMPDIR only.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/test-job-health.XXXXXX")"; trap 'rm -rf "$T"' EXIT
fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
H="$here/job-health.sh"
export JOBS_ROOT="$T/jobs" WORKTREES_ROOT="$T/wt" DERIVED_ROOT="$T/dd"
mkdir -p "$JOBS_ROOT/teslatlas-x/ok" "$JOBS_ROOT/teslatlas-x/cap" "$JOBS_ROOT/teslatlas-x/ref" "$JOBS_ROOT/teslatlas-x/other-day" "$JOBS_ROOT/teslatlas-x/livejob" "$JOBS_ROOT/teslatlas-x/finishedjob"
printf 'exit=0\nended=2026-12-09T10:00:00Z\nadmission=admitted\nrunning_seconds=3600\nqueue_seconds=10\n' > "$JOBS_ROOT/teslatlas-x/ok/.done"
printf 'exit=124\nended=2026-12-09T11:00:00Z\nadmission=admitted\nrunning_seconds=7200\n' > "$JOBS_ROOT/teslatlas-x/cap/.done"
printf 'exit=125\nended=2026-12-09T12:00:00Z\nadmission=refused\n' > "$JOBS_ROOT/teslatlas-x/ref/.done"
printf 'exit=0\nended=2026-12-08T12:00:00Z\nadmission=admitted\nrunning_seconds=1800\n' > "$JOBS_ROOT/teslatlas-x/other-day/.done"
printf 'exit=0\nended=2026-12-09T13:00:00Z\n' > "$JOBS_ROOT/teslatlas-x/finishedjob/.done"   # not an agent run
out=$("$H" --day 2026-12-09)
check "agent runs 3" "echo \"$out\" | grep -q 'agent runs:   3'"
check "cap hit 1" "echo \"$out\" | grep -q 'cap hits(124):1'"
check "refusal 1" "echo \"$out\" | grep -q 'refusals:     1'"
check "run hours 3.00" "echo \"$out\" | grep -q 'run hours:    3.00'"
check "rate 50 percent" "echo \"$out\" | grep -q 'cap-hit rate: 50.0 %'"
out=$("$H"); check "all days counts 4" "echo \"$out\" | grep -q 'agent runs:   4'"
# leaks: a live job (sleeping process group), a simulator with and without owner, an unlisted worktree
sleep 60 >/dev/null 2>&1 & pid=$!
echo $pid > "$JOBS_ROOT/teslatlas-x/livejob/pgid"
mkdir -p "$T/ws" "$T/wt/app/stray" "$T/wt/app/listed" "$T/dd/Foo-finishedjob-deadbeef"
git -C "$T/ws" init -q . 2>/dev/null; mkdir -p "$T/ws/app"; git -C "$T/ws/app" init -q . 2>/dev/null
git -C "$T/ws/app" -c user.email=t@t -c user.name=t -c commit.gpgsign=false -c core.hooksPath=/dev/null commit -q --allow-empty -m i
git -C "$T/ws/app" worktree add -q "$T/wt/app/listed" -b listed
mkdir -p "$T/dd/Foo-livejob-cafe" "$T/dd/Foo-livejob-2-cafe" "$JOBS_ROOT/teslatlas-x/livejo"
printf 'exit=0\nended=2026-12-09T13:00:00Z\n' > "$JOBS_ROOT/teslatlas-x/livejo/.done"   # its name begins the live one's
printf 'exit=0\nended=2026-12-09T13:00:00Z\nadmission=admitted\n' > "$JOBS_ROOT/teslatlas-x/finishedjob/.done"
export SIMCTL_BOOTED_CMD="printf '%s\n' '    sim-for-livejob-1 (96DDF140-BD3E-494B-8D7B-6BE93C509A10) (Booted) ' '    orphan-sim (96DDF140-BD3E-494B-8D7B-6BE93C509A11) (Booted) '"
out=$("$H" --leaks); kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "orphan simulator reported" "echo \"$out\" | grep -q 'LEAK simulator: orphan-sim'"
check "owned simulator not reported" "! echo \"$out\" | grep -q 'LEAK simulator: sim-for-livejob'"
check "stray worktree reported" "echo \"$out\" | grep -q 'LEAK worktree: .*stray'"
check "listed worktree not reported" "! echo \"$out\" | grep -q 'LEAK worktree: .*listed'"
check "DerivedData of finished job reported" "echo \"$out\" | grep -q 'LEAK DerivedData: .*Foo-finishedjob'"
check "DerivedData of live job not reported" "! echo \"$out\" | grep -q 'LEAK DerivedData: .*Foo-livejob'"
check "nothing deleted" "[ -d \"$T/wt/app/stray\" ] && [ -d \"$T/dd/Foo-finishedjob-deadbeef\" ]"
SIMCTL_BOOTED_CMD=false "$H" --leaks >/dev/null 2>&1; check "failing simulator list is refused" "[ $? -eq 2 ]"
JOBS_ROOT="$T/absent" "$H" >/dev/null 2>&1; check "missing jobs folder is refused" "[ $? -eq 2 ]"
WORKTREES_ROOT="$T/absent" "$H" --leaks >/dev/null 2>&1; check "missing worktrees folder is refused" "[ $? -eq 2 ]"
"$H" --day garbage >/dev/null 2>&1; check "bad day is usage error" "[ $? -eq 2 ]"
exit $fail
