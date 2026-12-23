#!/bin/bash
# Run a command in a Hub checkout with the pinned toolchain, at low priority.
# Usage: scripts/dev/run.sh PRODUCT COMMAND [ARG ...]
# PRODUCT is hub, hub-protocol, hub-sdk-typescript or hub-home-assistant.
# The checkout is the one that holds the current folder, or the one HUB_CHECKOUT names. Its path and
# commit go to standard error first, so that a result can be tied to the source it came from.
set -euo pipefail
dev_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$dev_script_dir/env.sh"
if [[ $# -lt 2 ]]; then
  echo "Usage: scripts/dev/run.sh PRODUCT COMMAND [ARG ...]" >&2
  exit 2
fi
dev_product="$1"
shift
case "$dev_product" in
  hub) dev_dir="." ;;
  hub-protocol) dev_dir="protocol" ;;
  hub-sdk-typescript) dev_dir="sdk-typescript" ;;
  hub-home-assistant) dev_dir="home-assistant" ;;
  *) echo "run.sh: unknown product: $dev_product" >&2; exit 2 ;;
esac
dev_checkout="$(git -C "${HUB_CHECKOUT:-.}" rev-parse --show-toplevel 2>/dev/null)" || dev_checkout=""
if [[ -z "$dev_checkout" ]] || ! grep -qx 'name = "tesatlas-hub"' "$dev_checkout/Cargo.toml" 2>/dev/null; then
  echo "run.sh: ${HUB_CHECKOUT:-the current folder} is not in a Hub checkout; change into one or set HUB_CHECKOUT" >&2
  exit 2
fi
dev_commit="$(git -C "$dev_checkout" rev-parse --short=12 HEAD)"
[[ -z "$(git -C "$dev_checkout" status --porcelain)" ]] || dev_commit="$dev_commit with uncommitted changes"
echo "run.sh: $dev_product in $dev_checkout at $dev_commit" >&2
# The Hub's Mac build scripts write packages, scratch files and Xcode data outside the checkout.
export TESATLAS_LAB="${TESATLAS_LAB:-${TESLATLAS_LAB:-$HOME/.local/state/tesatlas}}"
export TESATLAS_DERIVED_DATA="${TESATLAS_DERIVED_DATA:-${XCODE_DERIVED_DATA_PATH:-$TESATLAS_LAB/derived-data}/tesatlas/$dev_product}"
(umask 077; mkdir -p "$TESATLAS_LAB/tmp")
cd "$dev_checkout/$dev_dir"
if [[ "$dev_product" == "hub-sdk-typescript" ]]; then
  dev_node_version="$(< .node-version)"
  if [[ ! "$dev_node_version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "run.sh: invalid SDK Node version in .node-version" >&2
    exit 2
  fi
  # A pinned copy wins; otherwise the Node on PATH must be the version that the SDK names.
  dev_node_bin="${DEVMACHINE:-$HOME/dev/machine}/toolchains/node-pinned/v$dev_node_version/bin"
  if [[ -x "$dev_node_bin/node" && -x "$dev_node_bin/npm" ]]; then
    export PATH="$dev_node_bin:$PATH"
  elif [[ "$(node --version 2>/dev/null || true)" != "v$dev_node_version" ]]; then
    echo "run.sh: the SDK needs Node $dev_node_version, on PATH or in $dev_node_bin" >&2
    exit 2
  fi
fi
exec nice -n 12 "$@"
