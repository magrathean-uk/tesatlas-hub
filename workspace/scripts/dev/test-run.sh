#!/bin/bash
# Tests for run.sh: it runs in the checkout the caller stands in, says which one, and refuses any other folder.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/test-run.XXXXXX")"; trap 'rm -rf "$T"' EXIT
T="$(cd "$T" && pwd -P)"
fail=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: expected $2 got $3"; fail=1; fi; }
unset HUB_CHECKOUT DEVMACHINE TESATLAS_LAB TESLATLAS_LAB TESATLAS_DERIVED_DATA XCODE_DERIVED_DATA_PATH
export HOME="$T/home"
mkdir -p "$HOME" "$T/hub/protocol" "$T/hub/sdk-typescript" "$T/other"
printf '[package]\nname = "tesatlas-hub"\n' > "$T/hub/Cargo.toml"
echo 0.0.1 > "$T/hub/sdk-typescript/.node-version"
git -C "$T/hub" init -q; git -C "$T/hub" add .
git -C "$T/hub" -c user.email=t@t -c user.name=t -c commit.gpgsign=false -c core.hooksPath=/dev/null commit -q -m i
sha="$(git -C "$T/hub" rev-parse --short=12 HEAD)"
cd "$T/hub/sdk-typescript" || exit 2
check "runs in the product folder of the current checkout" "$T/hub/protocol" "$("$here/run.sh" hub-protocol pwd 2>"$T/err")"
check "names the checkout and commit" "run.sh: hub-protocol in $T/hub at $sha" "$(cat "$T/err")"
"$here/run.sh" hub-sdk-typescript true >/dev/null 2>&1; check "another Node version is refused" 2 $?
"$here/run.sh" hub sh -c 'exit 7' 2>/dev/null; check "exit code passes through" 7 $?
cd "$T/other" || exit 2
"$here/run.sh" hub true >/dev/null 2>&1; check "a folder outside a Hub checkout is refused" 2 $?
check "HUB_CHECKOUT names the checkout" "$T/hub" "$(HUB_CHECKOUT="$T/hub" "$here/run.sh" hub pwd 2>/dev/null)"
exit $fail
