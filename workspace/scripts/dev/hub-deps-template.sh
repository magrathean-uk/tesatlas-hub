#!/bin/bash
# Hub dependency template (TOOL-BUILD-02). One shared, read-mostly directory under
# $CLEAN_DEVELOPMENT_BUILD_ROOT/cargo-deps-template-hub that holds only registry and git
# dependency artefacts (deps/, .fingerprint/ and build/ entries of packages with a
# registry or git source). It never holds a fingerprint, dep-info or output of a path
# package (workspace members or any other path dependency): their names carry no
# worktree path, so sharing them lets one worktree reuse another worktree's build.
# run-worktree.sh seeds a Hub worktree's own target/ from it once, when target/ is absent.
#
# Usage:
#   scripts/dev/hub-deps-template.sh refresh HUB_DIR  replace the template with the registry/git
#                                                     artefacts of HUB_DIR/target (explicit only)
#   scripts/dev/hub-deps-template.sh seed HUB_DIR     create HUB_DIR/target from the template if
#                                                     absent (called by run-worktree.sh)
#   scripts/dev/hub-deps-template.sh status           print the template's manifest
#   scripts/dev/hub-deps-template.sh clear            remove the template (rebuildable)
# External storage mode only; internal mode keeps plain per-worktree targets, no template.
set -euo pipefail
tpl_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
usage() {
  echo "Usage: scripts/dev/hub-deps-template.sh refresh HUB_DIR | seed HUB_DIR | status | clear" >&2
  exit 2
}
[[ $# -ge 1 ]] || usage
tpl_cmd="$1"; shift
case "$tpl_cmd" in
  refresh|seed) [[ $# -eq 1 ]] || usage ;;
  status|clear) [[ $# -eq 0 ]] || usage ;;
  *) usage ;;
esac
source "$tpl_script_dir/env.sh"
if [[ "${CLEAN_DEV_MODE:-}" != external ]]; then
  echo "hub-deps-template: external storage mode only (internal mode uses plain per-worktree targets)" >&2
  exit 2
fi
tpl_build_root="${CLEAN_DEVELOPMENT_BUILD_ROOT:-}"
if [[ -z "$tpl_build_root" || "$tpl_build_root" != /* || "/$tpl_build_root/" == */../* ]]; then
  echo "hub-deps-template: CLEAN_DEVELOPMENT_BUILD_ROOT must be an absolute routed path" >&2
  exit 2
fi
tpl_root="${tpl_build_root%/}/cargo-deps-template-hub"
tpl_tree="$tpl_root/tree"
tpl_manifest="$tpl_root/MANIFEST.json"
tpl_lock="$tpl_root/lock"
tpl_have_lock=0
tpl_staging=""

tpl_cleanup() {
  if [[ -n "$tpl_staging" && -e "$tpl_staging" ]]; then rm -rf "$tpl_staging"; fi
  if [[ $tpl_have_lock -eq 1 ]]; then rm -f "$tpl_lock/pid"; rmdir "$tpl_lock" 2>/dev/null || true; fi
}
trap tpl_cleanup EXIT

# Take the template lock: one writer or one seeder at a time. Waits up to $1 seconds;
# a lock whose recorded process is gone is taken over. Returns 1 when still busy.
tpl_lock_take() {
  local waited=0 pid
  mkdir -p "$tpl_root"
  while ! mkdir "$tpl_lock" 2>/dev/null; do
    pid="$(cat "$tpl_lock/pid" 2>/dev/null || true)"
    if [[ -n "$pid" ]] && ! kill -0 "$pid" 2>/dev/null; then
      rm -f "$tpl_lock/pid"; rmdir "$tpl_lock" 2>/dev/null || true
      continue
    fi
    if (( waited >= $1 )); then return 1; fi
    sleep 1; waited=$((waited + 1))
  done
  tpl_have_lock=1
  echo $$ > "$tpl_lock/pid"
}

# Same-volume copy: APFS clone (cp -c) where supported, an ordinary copy otherwise.
tpl_copy_tree() {
  cp -c -R -p "$1" "$2" 2>/dev/null && return 0
  rm -rf "$2"
  cp -R -p "$1" "$2"
}

tpl_on_lab_device() {
  python3 -I - "$1" "$TESLATLAS_LAB" "$HOME" <<'PY'
import os, sys
path, lab, home = sys.argv[1:]
while not os.path.lexists(path):
    path = os.path.dirname(path)
dev = os.stat(os.path.realpath(path)).st_dev
lab_dev = os.stat(os.path.realpath(lab)).st_dev
raise SystemExit(0 if dev == lab_dev and dev != os.stat(home).st_dev else 1)
PY
}

if ! tpl_on_lab_device "$tpl_root"; then
  echo "hub-deps-template: $tpl_root is not on the external lab device" >&2
  exit 2
fi

case "$tpl_cmd" in
status)
  if [[ -f "$tpl_manifest" && -d "$tpl_tree" ]]; then cat "$tpl_manifest"; else echo "no template at $tpl_root"; fi
  ;;

clear)
  if [[ ! -e "$tpl_root" ]]; then echo "no template at $tpl_root"; exit 0; fi
  tpl_lock_take 600 || { echo "hub-deps-template: template busy" >&2; exit 75; }
  rm -rf "$tpl_tree" "$tpl_manifest" "$tpl_root/staging"
  echo "cleared $tpl_root"
  ;;

seed)
  hub="$1"
  [[ "$hub" == /* && -f "$hub/Cargo.toml" ]] || { echo "hub-deps-template: seed needs an absolute Cargo worktree" >&2; exit 2; }
  [[ -e "$hub/target" || -L "$hub/target" ]] && exit 0
  [[ -f "$tpl_manifest" && -d "$tpl_tree" ]] || exit 0
  if ! tpl_lock_take 600; then
    echo "hub-deps-template: template busy; $hub/target starts empty" >&2
    exit 0
  fi
  [[ -f "$tpl_manifest" && -d "$tpl_tree" ]] || exit 0
  mkdir -p "$tpl_root/staging"
  tpl_staging="$tpl_root/staging/seed-$$"
  if ! tpl_copy_tree "$tpl_tree" "$tpl_staging"; then
    echo "hub-deps-template: seeding failed; $hub/target starts empty" >&2
    exit 0
  fi
  # Rename into place only if target/ is still absent (same volume, so atomic).
  if [[ ! -e "$hub/target" && ! -L "$hub/target" ]] && mv "$tpl_staging" "$hub/target"; then
    tpl_staging=""
    echo "hub-deps-template: seeded $hub/target with registry and git dependency artefacts" >&2
  fi
  ;;

refresh)
  hub="$1"
  [[ "$hub" == /* && "/$hub/" != */../* ]] || { echo "hub-deps-template: HUB_DIR must be absolute with no .." >&2; exit 2; }
  hub="$(cd "$hub" && pwd -P)"
  for f in Cargo.toml Cargo.lock; do
    [[ -f "$hub/$f" && ! -L "$hub/$f" ]] || { echo "hub-deps-template: $hub/$f must be a regular file" >&2; exit 2; }
  done
  [[ -d "$hub/target" && ! -L "$hub/target" ]] || { echo "hub-deps-template: $hub/target does not exist (build there first)" >&2; exit 2; }
  tpl_on_lab_device "$hub/target" || { echo "hub-deps-template: $hub/target is not on the external lab device" >&2; exit 2; }
  tpl_lock_take 600 || { echo "hub-deps-template: template busy" >&2; exit 75; }
  mkdir -p "$tpl_root/staging"
  tpl_staging="$tpl_root/staging/refresh-$$"
  mkdir "$tpl_staging"
  # Package sources from Cargo itself: a package with no source is a path package.
  (cd "$hub" && cargo metadata --format-version 1 --offline --locked) > "$tpl_staging/metadata.json"
  rustc_v="$(cd "$hub" && rustc -V)"
  python3 -I - "$hub" "$tpl_staging" "$rustc_v" <<'PY'
import hashlib, json, os, re, subprocess, sys
hub, staging, rustc_v = sys.argv[1:]
with open(os.path.join(staging, 'metadata.json')) as handle:
    meta = json.load(handle)
os.unlink(os.path.join(staging, 'metadata.json'))
include, exclude, path_packages = set(), set(), []
for pkg in meta['packages']:
    names = {pkg['name'], pkg['name'].replace('-', '_')}
    for target in pkg['targets']:
        names |= {target['name'], target['name'].replace('-', '_')}
    if pkg.get('source') is None:
        exclude |= names
        path_packages.append(pkg['name'])
    else:
        include |= names
# Cargo artefact entry: <name>-<16 hex metadata hash>[.<suffix>], deps files may carry lib.
entry_re = re.compile(r'^([A-Za-z0-9_-]+)-([0-9a-f]{16})(\..*)?$')
def keep(entry):
    m = entry_re.match(entry)
    if not m:
        return False
    stems = {m.group(1)}
    if m.group(1).startswith('lib'):
        stems.add(m.group(1)[3:])
    # Any overlap with a path package name excludes the entry, even if a registry
    # package shares the name: the template must never hold a path package's artefact.
    return not (stems & exclude) and bool(stems & include)
src = os.path.join(hub, 'target')
tree = os.path.join(staging, 'tree')
os.mkdir(tree)
def clone(paths, dest):
    for i in range(0, len(paths), 200):
        batch = paths[i:i + 200]
        if subprocess.run(['cp', '-c', '-R', '-p', *batch, dest], stderr=subprocess.DEVNULL).returncode != 0:
            subprocess.run(['cp', '-R', '-p', *batch, dest], check=True)
copied = skipped = 0
profiles = []
for dirpath, dirnames, _ in os.walk(src):
    rel = os.path.relpath(dirpath, src)
    depth = 0 if rel == '.' else rel.count('/') + 1
    if '.fingerprint' in dirnames and depth >= 1:
        profiles.append(rel)
        dirnames[:] = []
        continue
    if depth >= 2:
        dirnames[:] = []
for prof in profiles:
    for sub in ('deps', '.fingerprint', 'build'):
        sdir = os.path.join(src, prof, sub)
        if not os.path.isdir(sdir):
            continue
        ddir = os.path.join(tree, prof, sub)
        os.makedirs(ddir)
        kept = []
        for entry in sorted(os.listdir(sdir)):
            if keep(entry) and not os.path.islink(os.path.join(sdir, entry)):
                kept.append(os.path.join(sdir, entry))
            else:
                skipped += 1
        clone(kept, ddir)
        copied += len(kept)
# Independent check of the copied tree: no entry may name a path package.
for dirpath, dirnames, filenames in os.walk(tree):
    rel = os.path.relpath(dirpath, tree).split('/')
    if rel[-1] in ('deps', '.fingerprint', 'build'):
        for entry in dirnames + filenames:
            if not keep(entry):
                raise SystemExit('hub-deps-template: refusing, path package entry in template: ' + entry)
        dirnames[:] = []
with open(os.path.join(hub, 'Cargo.lock'), 'rb') as handle:
    lock_sha = hashlib.sha256(handle.read()).hexdigest()
manifest = {'source': hub, 'cargoLockSha256': lock_sha, 'rustc': rustc_v, 'profiles': profiles,
            'entriesCopied': copied, 'entriesSkipped': skipped,
            'pathPackagesExcluded': sorted(path_packages)}
with open(os.path.join(staging, 'MANIFEST.json'), 'w') as handle:
    json.dump(manifest, handle, indent=2)
    handle.write('\n')
print('hub-deps-template: %d registry/git entries copied, %d skipped, %d path packages excluded'
      % (copied, skipped, len(path_packages)), file=sys.stderr)
PY
  # Swap in the new template, then remove the old one (both owned by this tool).
  rm -f "$tpl_manifest"
  if [[ -d "$tpl_tree" ]]; then mv "$tpl_tree" "$tpl_staging/old-tree"; fi
  mv "$tpl_staging/tree" "$tpl_tree"
  mv "$tpl_staging/MANIFEST.json" "$tpl_manifest"
  echo "hub-deps-template: refreshed $tpl_root from $hub" >&2
  ;;
esac
