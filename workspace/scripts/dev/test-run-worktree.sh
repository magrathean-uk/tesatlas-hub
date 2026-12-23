#!/bin/bash
# Tests run-worktree.sh target selection and the Hub dependency template.
# Part 1 uses a throwaway fake worktree and runs only `sh -c 'echo ...'`.
# Part 2 (stale artefacts, TOOL-BUILD-02) builds three throwaway copies of a tiny Cargo
# workspace with the same package name and different source text, one after the other
# through the wrapper, then re-runs each with no edit: each must still run its own code.
# Part 3 fills a throwaway dependency template from one copy and seeds a fourth from it.
# No Hub build. Throwaway worktrees sit under $CLEAN_DEV_WORK/worktrees/hub/ (the only place
# the wrapper accepts); the build root (template, any shared target) is a throwaway
# directory under $TMPDIR, so the real template and builds area are never touched.
# RUN_WORKTREE=/path/to/run-worktree.sh tests another copy of the wrapper (for example the
# one from 3b50bfa, which fails part 2).
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
R="${RUN_WORKTREE:-$here/run-worktree.sh}"
T="$here/hub-deps-template.sh"
if [[ -z "${DEV_ENV_LOADED:-}" && -r "$HOME/dev/machine/env.zsh" ]]; then . "$HOME/dev/machine/env.zsh"; fi
: "${CLEAN_DEV_WORK:?CLEAN_DEV_WORK not set}" "${TMPDIR:?TMPDIR not set}"
base="$CLEAN_DEV_WORK/worktrees/hub"
wt="$base/test-run-worktree-$$"
ha="$wt/home-assistant"
scratch="${TMPDIR%/}/test-run-worktree-$$"
export CLEAN_DEVELOPMENT_BUILD_ROOT="$scratch/builds"
fail=0
probes=()
cleanup() {
    rm -f "$wt/Cargo.toml" "$wt/.clean-development.json" "$ha/pyproject.toml" "$ha/.clean-development.json"
    rmdir "$ha" "$wt" 2>/dev/null
    local p
    for p in "${probes[@]+"${probes[@]}"}"; do
        case "$p" in "$base"/test-run-worktree-$$-*) rm -rf "$p" ;; esac
    done
    case "$scratch" in "${TMPDIR%/}"/test-run-worktree-*) rm -rf "$scratch" ;; esac
}
trap cleanup EXIT
mkdir -p "$ha" "$CLEAN_DEVELOPMENT_BUILD_ROOT" || exit 2
for d in "$wt" "$ha"; do printf '{"schemaVersion":2}\n' > "$d/.clean-development.json"; done
: > "$wt/Cargo.toml"; : > "$ha/pyproject.toml"
unset CARGO_TARGET_DIR
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: expected [$2] got [$3]"; fail=1; fi; }
show() { "$R" "$@" sh -c 'echo "${CARGO_TARGET_DIR-unset}"' 2>/dev/null; }

echo "# part 1: target selection"
check "hub worktree sets no CARGO_TARGET_DIR (own target/)" "unset" "$(show "$wt")"
check "no template: hub worktree target/ stays absent" "absent" "$([ -e "$wt/target" ] && echo present || echo absent)"
check "explicit CARGO_TARGET_DIR is honoured" "$wt/target" "$(CARGO_TARGET_DIR="$wt/target" show "$wt")"
check "explicit relative target is kept as given" "tgt" "$(CARGO_TARGET_DIR=tgt show "$wt")"
check "home-assistant directory is unchanged" "unset" "$(show "$ha")"
CARGO_TARGET_DIR="$wt/../x/../y" "$R" "$wt" true >/dev/null 2>&1; check "explicit target with .. still refused" 2 $?
CLEAN_DEV_MODE=internal "$R" "$wt" true >/dev/null 2>&1; check "internal mode still refused" 2 $?
check "internal mode runs nothing" "" "$(CLEAN_DEV_MODE=internal show "$wt")"
"$R" "$base/does-not-exist-$$" true >/dev/null 2>&1; check "non-hub directory refused" 2 $?
CLEAN_DEV_MODE=internal "$T" status >/dev/null 2>&1; check "template refused in internal mode" 2 $?
CLEAN_DEVELOPMENT_BUILD_ROOT=relative/path "$T" status >/dev/null 2>&1; check "template refuses a non-absolute build root" 2 $?

# A tiny workspace: member `probe` prints its tag. With a cached registry copy of cfg-if
# it also depends on cfg-if, so part 3 can show a dependency artefact being reused.
cfg_if=""
if ls "${CARGO_HOME:?}"/registry/cache/*/cfg-if-1.0.*.crate >/dev/null 2>&1; then cfg_if='cfg-if = "1"'; fi
make_probe() { # $1 tag; prints the workspace path
    local d="$base/test-run-worktree-$$-$1"
    mkdir -p "$d/probe/src"
    printf '[workspace]\nmembers = ["probe"]\nresolver = "2"\n' > "$d/Cargo.toml"
    printf '[package]\nname = "probe"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n%s\n' "$cfg_if" > "$d/probe/Cargo.toml"
    printf 'fn main() {\n    println!("%s");\n}\n' "$1" > "$d/probe/src/main.rs"
    printf '{"schemaVersion":2}\n' > "$d/.clean-development.json"
    if [ -n "$cfg_if" ] && [ -f "$base/test-run-worktree-$$-a/Cargo.lock" ]; then
        cp "$base/test-run-worktree-$$-a/Cargo.lock" "$d/Cargo.lock"
    fi
    echo "$d"
}
run_probe() { "$R" "$1" cargo run -q --offline -p probe 2>/dev/null; }

echo "# part 2: no worktree reuses another worktree's workspace build"
a="$(make_probe a)"; probes+=("$a")
check "first copy runs its own code" "a" "$(run_probe "$a")"
sleep 1
b="$(make_probe b)"; probes+=("$b")
check "second copy (built later) runs its own code" "b" "$(run_probe "$b")"
check "first copy re-run with no edit still runs its own code" "a" "$(run_probe "$a")"
check "second copy re-run with no edit still runs its own code" "b" "$(run_probe "$b")"

echo "# part 3: dependency template holds no workspace artefacts and seeds a new worktree"
tpl="$CLEAN_DEVELOPMENT_BUILD_ROOT/cargo-deps-template-hub"
"$T" refresh "$a" >/dev/null 2>&1; check "template refresh from the first copy" 0 $?
check "template has no artefact of the workspace member" "" "$(find "$tpl/tree" -iname '*probe*' 2>/dev/null | head -1)"
check "template manifest lists the excluded path package" "probe" \
    "$(python3 -I -c 'import json,sys; print(",".join(json.load(open(sys.argv[1]))["pathPackagesExcluded"]))' "$tpl/MANIFEST.json" 2>/dev/null)"
if [ -n "$cfg_if" ]; then
    check "template holds the cfg-if dependency" "yes" "$(ls "$tpl"/tree/debug/.fingerprint | grep -q '^cfg-if-' && echo yes || echo no)"
fi
c="$(make_probe c)"; probes+=("$c")
first_build="$("$R" "$c" cargo build --offline -v -p probe 2>&1)"
check "seeded third copy has its own target/ directory" "dir" "$([ -d "$c/target" ] && [ ! -L "$c/target" ] && echo dir || echo other)"
if [ -n "$cfg_if" ]; then
    check "seeded third copy reused cfg-if from the template on its first build" "Fresh" \
        "$(printf '%s\n' "$first_build" | grep -q 'Compiling cfg-if' && echo Compiling || { printf '%s\n' "$first_build" | grep -q 'Fresh cfg-if' && echo Fresh || echo missing; })"
fi
check "seeded third copy compiled its own workspace member" "yes" "$(printf '%s\n' "$first_build" | grep -q 'Compiling probe' && echo yes || echo no)"
check "seeded third copy runs its own code" "c" "$(run_probe "$c")"
check "first copy still runs its own code after the template refresh" "a" "$(run_probe "$a")"
check "second copy still runs its own code" "b" "$(run_probe "$b")"
"$T" clear >/dev/null 2>&1; check "template clear" 0 $?
check "template cleared" "absent" "$([ -e "$tpl/tree" ] && echo present || echo absent)"
exit $fail
