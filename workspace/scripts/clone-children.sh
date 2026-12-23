#!/usr/bin/env bash
# Clone missing Tesatlas checkouts. Existing checkouts are never updated.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
org="https://github.com/magrathean-uk"

case "$#:${1:-}" in
  0:) set -- ;;
  1:--shallow) set -- --depth 1 ;;
  *) echo "Usage: scripts/clone-children.sh [--shallow]" >&2; exit 2 ;;
esac

for entry in app:tesatlas hub:tesatlas-hub; do
  dir="${entry%%:*}"
  repo="${entry#*:}"
  dest="$root/$dir"
  if [[ -L "$dest" || -L "$dest/.git" ]]; then
    echo "Check the link at $dir before continuing." >&2
    exit 1
  fi
  if [[ -e "$dest" ]]; then
    if [[ -d "$dest" && -e "$dest/.git" ]] &&
       [[ "$(git -C "$dest" rev-parse --show-toplevel)" == "$dest" ]]; then
      echo "skip  $dir (existing checkout)"
      continue
    fi
    echo "Check the existing $dir path before continuing." >&2
    exit 1
  fi
  echo "clone $repo -> $dir"
  git clone "$@" "$org/$repo.git" "$dest"
done
