#!/bin/sh
# Local gate for the Home Assistant package (home-assistant/ in the hub).
# Usage: tools/gate.sh [--dry-run]
set -eu

repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"

dry=0
case "${1-}" in
  "") ;;
  --dry-run) dry=1 ;;
  *) echo "usage: tools/gate.sh [--dry-run]" >&2; exit 2 ;;
esac

step() {
  echo "gate: $*"
  [ "$dry" -eq 1 ] || "$@"
}

compat_check() {
  python3 -I - "$repo" <<'PY'
import hashlib, json, pathlib, sys
repo = pathlib.Path(sys.argv[1])
data = json.loads((repo / "compatibility/hub.json").read_text(encoding="utf-8"))
want = data["profile"]["sha256"]
sums = repo / "custom_components/tesatlas_hub/profile/hub-http-v1" / data["profile"]["revision"] / "SHA256SUMS"
got = hashlib.sha256(sums.read_bytes()).hexdigest()
if got != want:
    sys.exit(f"profile hash mismatch: hub.json {want}, bundled {got}")
PY
}

step uv run --isolated --locked pytest
step uv run --isolated --locked --no-default-groups --group floor pytest
step uv run --isolated --locked ruff check .
echo "gate: compatibility/hub.json profile hash"
[ "$dry" -eq 1 ] || compat_check
echo "gate: ok"
