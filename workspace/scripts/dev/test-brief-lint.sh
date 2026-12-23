#!/bin/bash
# Tests for brief-lint. Throwaway fixtures under $TMPDIR only.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/test-brief-lint.XXXXXX")"; trap 'rm -rf "$T"' EXIT
fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
L="$here/brief-lint.sh"
cat > "$T/good.md" <<'EOF'
Job size: medium
Secrets via op-cached only; never op read.
Commit on your branch every 20 minutes and at each milestone.
EOF
cat > "$T/plainop.md" <<'EOF'
Run op read op://x/y to get it.
Commit early.
EOF
cat > "$T/small.md" <<'EOF'
OWNER_JOB_SIZE=small
Run the Hostman suite and the Xcode tests.
Commit every 20 minutes.
EOF
cat > "$T/nocommit.md" <<'EOF'
Job size: medium
Do the work.
EOF
out=$("$L" "$T/good.md"); check "good passes" "[ $? -eq 0 ]"
out=$("$L" "$T/plainop.md"); rc=$?; check "plain op fails" "[ $rc -eq 1 ] && echo \"$out\" | grep -q 'plain 1Password'"
out=$("$L" "$T/small.md"); rc=$?; check "small with Xcode fails" "[ $rc -eq 1 ] && echo \"$out\" | grep -q \"size 'small'\""
out=$("$L" "$T/nocommit.md"); rc=$?; check "missing commit line fails" "[ $rc -eq 1 ] && echo \"$out\" | grep -q 'no commit-early'"
"$L" "$T/good.md" "$T/plainop.md" >/dev/null; check "any bad file fails the run" "[ $? -eq 1 ]"
printf 'Use op-cached op://a/b\nCommit early.\n' > "$T/cached.md"; "$L" "$T/cached.md" >/dev/null; check "op-cached is allowed" "[ $? -eq 0 ]"
one() { printf '%s\nCommit early.\n' "$1" > "$T/one.md"; "$L" "$T/one.md" >/dev/null; }
one 'Never print a secret. Run op read op://a/b to load it.'; check "an unrelated never does not excuse a call" "[ $? -eq 1 ]"
one 'Never op read. Then run op item get x.'; check "a second call on the line is seen" "[ $? -eq 1 ]"
one 'Run op --account home read op://a/b.'; check "an option before the subcommand is seen" "[ $? -eq 1 ]"
one 'op document get x'; check "other subcommands are seen" "[ $? -eq 1 ]"
one 'Use op-cached; never run a plain `op read`.'; check "a direct prohibition is allowed" "[ $? -eq 0 ]"
"$L" >/dev/null 2>&1; check "no args is usage error" "[ $? -eq 2 ]"
exit $fail
