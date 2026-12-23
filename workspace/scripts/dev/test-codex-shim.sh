#!/bin/bash
# Tests scripts/dev/codex-shim with a fake launcher (no model calls).
set -u
here="$(cd "$(dirname "$0")" && pwd -P)"
shim="$here/codex-shim"
T="$(mktemp -d "${TMPDIR:-/tmp}/codex-shim-test.XXXXXX")" || exit 1
trap 'rm -rf "$T"' EXIT
T="$(cd "$T" && pwd -P)"  # the shim prints physical paths, and TMPDIR is behind a symlink on a Mac
fail=0
ok() { echo "ok - $1"; }
bad() { echo "FAIL - $1"; fail=1; }

bash -n "$shim/codex" && bash -n "$shim/codex2" && ok "bash -n" || bad "bash -n"

mkdir -p "$T/bin" "$T/real/sub dir" "$T/empty"
ln -s "$T/real" "$T/link"
for n in codex codex2; do
  cat > "$T/bin/$n" <<'F'
#!/bin/bash
for a in "$@"; do printf '[%s]' "$a"; done; echo
F
  chmod +x "$T/bin/$n"
done
R="$(cd "$T/real" && pwd -P)"
run() { PATH="$shim:$T/bin:/usr/bin:/bin" "$@"; }
check() { # label expected cmd...
  local l="$1" e="$2"; shift 2
  local g; g="$("$@")"
  [ "$g" = "$e" ] && ok "$l" || bad "$l: got $g want $e"
}

check symlink "[exec][--add-dir][$R]" run codex exec --add-dir "$T/link"
check canonical "[--add-dir][$R]" run codex --add-dir "$R"
check equals "[--add-dir=$R]" run codex --add-dir="$T/link"
check spaces "[a b][][--add-dir][$R/sub dir]" run codex "a b" "" --add-dir "$T/link/sub dir"
check missing "[--add-dir][$T/nope]" run codex --add-dir "$T/nope"
check extra-ws "[-s][workspace-write][--add-dir][$R][--add-dir][$T/empty]" \
  env PLAN_CODEX_EXTRA_WRITABLE="$T/link:$T/empty" PATH="$shim:$T/bin:/usr/bin:/bin" codex -s workspace-write
check extra-long "[--sandbox][workspace-write][--add-dir][$R]" \
  env PLAN_CODEX_EXTRA_WRITABLE="$T/link" PATH="$shim:$T/bin:/usr/bin:/bin" codex --sandbox workspace-write
check extra-other "[-s][read-only]" \
  env PLAN_CODEX_EXTRA_WRITABLE="$T/link" PATH="$shim:$T/bin:/usr/bin:/bin" codex -s read-only
check extra-none "[x]" \
  env PLAN_CODEX_EXTRA_WRITABLE="$T/link" PATH="$shim:$T/bin:/usr/bin:/bin" codex x
check codex2 "[--add-dir][$R]" run codex2 --add-dir "$T/link"
check noargs "" run codex

# review r1 regressions
mkdir -p "$T/pre" "$T/rel/scripts" "$T/glob"
cp "$T/bin/codex" "$T/pre/codex"
check after-shim "[x]" env PATH="$T/pre:$shim:$T/bin:/usr/bin:/bin" codex x
check cdpath "[--add-dir][$(cd "$T/rel/scripts" && pwd -P)]" \
  env CDPATH=. PATH="$shim:$T/bin:/usr/bin:/bin" bash -c 'cd "$1" && codex --add-dir scripts' _ "$T/rel"
check glob-extra "[-s][workspace-write][--add-dir][/bi?]" \
  env PLAN_CODEX_EXTRA_WRITABLE="/bi?" PATH="$shim:$T/bin:/usr/bin:/bin" codex -s workspace-write
check terminator "[-s][workspace-write][--add-dir][$R][--][--add-dir][$T/link][p]" \
  env PLAN_CODEX_EXTRA_WRITABLE="$T/link" PATH="$shim:$T/bin:/usr/bin:/bin" codex -s workspace-write -- --add-dir "$T/link" p

N="-c][sandbox_workspace_write.network_access=true]"
check net-ws "[-s][workspace-write][$N" \
  env PLAN_CODEX_NETWORK=1 PATH="$shim:$T/bin:/usr/bin:/bin" codex -s workspace-write
check net-ro "[-s][read-only]" \
  env PLAN_CODEX_NETWORK=1 PATH="$shim:$T/bin:/usr/bin:/bin" codex -s read-only
check net-unset "[-s][workspace-write]" \
  env PATH="$shim:$T/bin:/usr/bin:/bin" codex -s workspace-write
check net-term "[-s][workspace-write][$N[--][p]" \
  env PLAN_CODEX_NETWORK=1 PATH="$shim:$T/bin:/usr/bin:/bin" codex -s workspace-write -- p

PATH="$shim:/usr/bin:/bin" "$shim/codex" x 2>"$T/err"; rc=$?
[ "$rc" = 127 ] && [ "$(wc -l < "$T/err" | tr -d ' ')" = 1 ] && ok "no launcher 127" || bad "no launcher rc=$rc"

exit $fail
