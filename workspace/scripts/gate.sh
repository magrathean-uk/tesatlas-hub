#!/usr/bin/env bash
# Workspace local gate. Usage: scripts/gate.sh syntax|governance|all
# syntax: every shell script parses. governance: every relative link in the current pages resolves.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1
fail=0
bad() { echo "FAIL: $*" >&2; fail=1; }

gate_syntax() {
  local f n=0
  while IFS= read -r f; do
    n=$((n + 1))
    bash -n "$f" || bad "bash -n $f"
  done < <(find scripts -type f -name '*.sh' | sort)
  [ "$n" -gt 0 ] || bad "no shell scripts found"
}

gate_governance() {
  local f link target
  for f in README.md AGENTS.md .plan/STATE.md; do
    [ -f "$f" ] || { bad "$f missing"; continue; }
    while IFS= read -r link; do
      case "$link" in \#*|[a-z]*:*) continue ;; esac
      target="$(dirname "$f")/${link%%#*}"
      [ -e "$target" ] || bad "$f links to $link, which is missing"
    done < <(grep -oE '\]\([^) ]+\)' "$f" | sed -e 's/^](//' -e 's/)$//')
  done
}

case "${1:-}" in
  syntax) gate_syntax ;;
  governance) gate_governance ;;
  all) gate_syntax; gate_governance ;;
  *) echo "usage: $0 syntax|governance|all" >&2; exit 2 ;;
esac
[ "$fail" -eq 0 ] && echo "gate ${1}: PASS"
exit "$fail"
