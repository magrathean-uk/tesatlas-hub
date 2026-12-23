#!/bin/bash
# Run a command in a clean-writer Hub or Plan Creator (hub, or its home-assistant/ directory) worktree using the inherited routed environment.
# Equivalent of the lab's run-mirror.sh for CLEAN_DEV_WORK/worktrees/teslatlas-hub/<task>.
# The caller separately applies the heavy-build lock, guarded run and memory watchdog.
# This script applies nice -n 15 exactly once to the command and sets or unsets no routing
# variable; every storage check happens before the command starts. Each Hub worktree builds
# in its own HUB_DIR/target (or a caller's CARGO_TARGET_DIR): a shared target let one
# worktree reuse another worktree's build of the workspace crates (TOOL-BUILD-02). The only
# thing it may create is HUB_DIR/target, once, when it is absent and no CARGO_TARGET_DIR is
# set: hub-deps-template.sh seeds it from the registry/git dependency template, if one exists.
# Usage: scripts/dev/run-worktree.sh HUB_DIR COMMAND [ARG ...]
set -euo pipefail
dev_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ $# -lt 2 ]]; then
  echo "Usage: scripts/dev/run-worktree.sh HUB_DIR COMMAND [ARG ...]" >&2
  exit 2
fi
dev_hub_dir="$1"
shift
source "$dev_script_dir/env.sh"
if [[ "${CLEAN_DEV_MODE:-}" != external ]]; then
  echo "run-worktree: CLEAN_DEV_MODE must be external (mount the 4TB)" >&2
  exit 2
fi
if [[ -z "${CLEAN_DEV_WORK:-}" || -z "${TESLATLAS_LAB:-}" ]]; then
  echo "run-worktree: CLEAN_DEV_WORK and TESLATLAS_LAB must come from the routed environment" >&2
  exit 2
fi
# Path, shape and physical-storage checks. Read-only; prints the resolved HUB_DIR.
# Prints two lines: the resolved HUB_DIR and 'seed' when its absent target/ may be seeded.
dev_resolved="$(python3 -I - "$dev_hub_dir" "$CLEAN_DEV_WORK" "$TESLATLAS_LAB" "$HOME" "${CARGO_TARGET_DIR:-}" <<'PY'
import json, os, sys
hub, work, lab, home, target = sys.argv[1:]
def refuse(message):
    print('run-worktree: ' + message, file=sys.stderr)
    raise SystemExit(2)
def volume_of(path):
    while not os.path.ismount(path):
        parent = os.path.dirname(path)
        if parent == path:
            return path
        path = parent
    return path
def nearest(path):
    while not os.path.lexists(path):
        path = os.path.dirname(path)
    return path
if not os.path.isabs(hub) or not os.path.isabs(work) or not os.path.isabs(lab):
    refuse('HUB_DIR, CLEAN_DEV_WORK and TESLATLAS_LAB must be absolute paths')
if '..' in hub.split('/'):
    refuse('HUB_DIR must not contain parent (..) components')
if '..' in target.split('/'):
    refuse('CARGO_TARGET_DIR must not contain parent (..) components')
hub = os.path.normpath(hub)
wt_base = os.path.join(os.path.normpath(work), 'worktrees')
# Accepted worktree roots and the project file each must carry. teslatlas-hub is the
# original clean-writer root; hub is the Plan Creator root. Home Assistant is the
# home-assistant/ directory inside a hub worktree (marker pyproject.toml).
roots = (('teslatlas-hub', 'Cargo.toml'), ('hub', 'Cargo.toml'))
if not os.path.isdir(hub):
    refuse('HUB_DIR is not a directory')
real = os.path.realpath(hub)
root_lexical = marker = root = None
for rname, rmarker in roots:
    cand = os.path.join(wt_base, rname)
    if os.path.isdir(cand) and real.startswith(os.path.realpath(cand) + '/'):
        root_lexical, marker, root = cand, rmarker, os.path.realpath(cand)
        break
if root is None:
    refuse('HUB_DIR must be inside one of: ' + ', '.join(os.path.join(wt_base, r[0]) for r in roots))
rest = real[len(root) + 1:]
if rest.split('/')[-1] == 'home-assistant' and len(rest.split('/')) == 2:
    marker = 'pyproject.toml'
if hub != real and hub != os.path.join(root_lexical, rest):
    refuse('HUB_DIR must not contain symlinked components')
for name in (marker, '.clean-development.json'):
    p = os.path.join(real, name)
    if os.path.islink(p) or not os.path.isfile(p):
        refuse('not a Hub worktree: ' + name + ' must be a regular file')
try:
    with open(os.path.join(real, '.clean-development.json')) as handle:
        schema = json.load(handle).get('schemaVersion')
except (OSError, ValueError, AttributeError):
    schema = None
if schema != 2:
    refuse('.clean-development.json must be schemaVersion 2')
# Physical storage: lab on a mounted non-root volume that is not the home disk;
# worktree and Cargo target on that same device. Nothing is created.
if not os.path.isdir(lab):
    refuse('external lab is not mounted: ' + lab)
lab = os.path.realpath(lab)
lab_volume = volume_of(lab)
home_dev = os.stat(home).st_dev
lab_dev = os.stat(lab).st_dev
if lab_volume == os.path.sep or lab_dev == home_dev:
    refuse('lab is on internal or unmounted storage')
if volume_of(real) != lab_volume or os.stat(real).st_dev != lab_dev:
    refuse('worktree is not on the external lab device')
seed = ''
if target:
    target_path = os.path.normpath(target if os.path.isabs(target) else os.path.join(real, target))
else:
    # The target/ of this worktree, never shared with another worktree.
    target_path = os.path.join(real, 'target')
    if marker == 'Cargo.toml' and not os.path.lexists(target_path):
        seed = 'seed'
anchor = os.path.realpath(nearest(target_path))
if not os.path.exists(anchor):
    refuse('Cargo target path is a dangling symlink')
if volume_of(anchor) != lab_volume or os.stat(anchor).st_dev != lab_dev:
    refuse('Cargo target is not on the external lab device')
print(real)
print(seed)
PY
)"
dev_hub_real="${dev_resolved%%$'\n'*}"
dev_seed=""
[[ "$dev_resolved" == *$'\n'* ]] && dev_seed="${dev_resolved#*$'\n'}"
if [[ "$dev_seed" == seed ]]; then
  # Registry/git dependency artefacts only; no template, a busy one or a failed copy
  # leaves target/ absent and Cargo builds everything in it.
  nice -n 15 "$dev_script_dir/hub-deps-template.sh" seed "$dev_hub_real" || true
fi
export CLEAN_DEVELOPMENT="${CLEAN_DEVELOPMENT:-${DEVMACHINE:-$HOME/dev/machine}/bin/clean-development}"
if [[ ! -x "$CLEAN_DEVELOPMENT" ]]; then
  echo "run-worktree: clean-development is not executable at $CLEAN_DEVELOPMENT" >&2
  exit 2
fi
cd "$dev_hub_real"
exec nice -n 15 "$@"
