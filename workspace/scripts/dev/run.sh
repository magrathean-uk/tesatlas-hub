#!/bin/bash
set -euo pipefail
dev_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
dev_workspace="$(cd "$dev_script_dir/../.." && pwd)"
source "$dev_script_dir/env.sh"
if [[ $# -lt 2 ]]; then
  echo "Usage: scripts/dev/run.sh PRODUCT COMMAND [ARG ...]" >&2
  exit 2
fi
dev_product="$1"
shift
# Product -> checkout directory. hub/ is one Cargo workspace that holds Protocol
# the TypeScript client and Home Assistant; the old sibling checkouts are archived stale copies.
case "$dev_product" in
  hub) dev_dir="hub" ;;
  hub-protocol) dev_dir="hub/protocol" ;;
  hub-sdk-typescript) dev_dir="hub/sdk-typescript" ;;
  hub-home-assistant) dev_dir="hub/home-assistant" ;;
  teslatlas-home-assistant) echo "teslatlas-home-assistant is an archived stale copy; use product hub-home-assistant" >&2; exit 2 ;;
  teslatlas-compute) echo "teslatlas-compute is a frozen mirror; use product hub with cargo -p teslatlas-compute" >&2; exit 2 ;;
  teslatlas-protocol) echo "teslatlas-protocol is a frozen mirror; use product hub-protocol" >&2; exit 2 ;;
  teslatlas-sdk-typescript) echo "teslatlas-sdk-typescript is a frozen mirror; use product hub-sdk-typescript" >&2; exit 2 ;;
  teslatlas-edge) echo "teslatlas-edge is retired from active scope; its source lives in hub/edge" >&2; exit 2 ;;
  teslatlas-sdk-swift) echo "teslatlas-sdk-swift is retired from active scope; its source lives in hub/sdk-swift" >&2; exit 2 ;;
  teslatlas-viewer) echo "teslatlas-viewer is excluded; its source lives in hub/viewer" >&2; exit 2 ;;
  *) echo "Unknown or excluded product: $dev_product" >&2; exit 2 ;;
esac
if [[ ! -x "$CLEAN_DEVELOPMENT" ]]; then
  echo "clean-development is not installed at $CLEAN_DEVELOPMENT (run its setup first)" >&2
  exit 2
fi
mkdir -p "$TESLATLAS_LAB/tmp"
# Xcode derived data follows env.zsh's XCODE_DERIVED_DATA_PATH (the selected
# cache root's builds/DerivedData), never the lab.
export TESLATLAS_DERIVED_DATA="${XCODE_DERIVED_DATA_PATH:?Load ~/dev/machine/env.zsh}/teslatlas/$dev_product"
cd "$dev_workspace/$dev_dir"
if [[ "$dev_product" == "hub-sdk-typescript" ]]; then
  dev_node_version="$(< .node-version)"
  if [[ ! "$dev_node_version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Invalid SDK Node version in .node-version" >&2
    exit 2
  fi
  # Pinned copy (npm version fixed by the SDK devEngines); the shared ~/dev/machine/toolchains/node is auto-updated.
  dev_node_bin="${DEVMACHINE:-${DEV:?Load ~/dev/machine/env.zsh}/machine}/toolchains/node-pinned/v$dev_node_version/bin"
  if [[ ! -x "$dev_node_bin/node" || ! -x "$dev_node_bin/npm" ]]; then
    echo "SDK Node toolchain unavailable at $dev_node_bin; install it under ~/dev/machine/toolchains/node-pinned." >&2
    exit 2
  fi
  export PATH="$dev_node_bin:$PATH"
fi
# clean-development 0.7.0 retired the `run` shim (it added no policy); routing
# comes from env.zsh (loaded by env.sh), so the command runs directly.
# Low scheduling priority: the owner uses this Mac while builds run (owner, 2026-10-22).
exec nice -n 12 "$@"
