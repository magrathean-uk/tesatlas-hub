#!/bin/bash
set -euo pipefail
here="$(cd -- "$(dirname -- "$0")" && pwd)"
export PATH="$HOME/dev/machine/bin:$HOME/dev/machine/toolchains/rust/cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export PYTHONDONTWRITEBYTECODE=1
exec nice -n 12 python3 "$here/scorecard/measure.py" "$@"
