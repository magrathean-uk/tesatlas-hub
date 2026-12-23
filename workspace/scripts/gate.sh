#!/usr/bin/env bash
# Workspace local gate. Usage: scripts/gate.sh syntax|governance|all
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
  python3 "$HOME/.claude/skills/plan/scripts/percent.py" --repo . --check || bad "plan check"
}

# absent STRING FILE: rg exit 1 = absent (ok); 0 = present (fail); other = rg error (fail)
absent() {
  rg -q -F -e "$1" "$2"
  case $? in 1) ;; 0) bad "$2 contains forbidden string: $1" ;; *) bad "rg error on $2" ;; esac
}
# present STRING FILE...: at least one alternative must match
present() {
  local file="$1" s rc; shift
  for s in "$@"; do
    rg -q -F -e "$s" "$file"; rc=$?
    [ "$rc" -eq 0 ] && return 0
    [ "$rc" -eq 1 ] || { bad "rg error on $file"; return; }
  done
  bad "$file lacks required string: $*"
}

gate_governance() {
  [ -f .plan/archive/MASTER_PLAN.md ] || bad ".plan/archive/MASTER_PLAN.md missing"
  [ ! -e docs/development/MASTER_PLAN.md ] || bad "docs/development/MASTER_PLAN.md still present"
  local f
  for f in AGENTS.md CLAUDE.md; do
    [ -f "$f" ] || { bad "$f missing"; continue; }
    present "$f" ".plan/STATE.md"
    absent "only plan and status record" "$f"
    absent "Do not create status" "$f"
  done
  if [ -f AGENTS.md ]; then
    present AGENTS.md "No vehicle commands"
    present AGENTS.md "1Password"
    present AGENTS.md "23:00 to 07:00 GMT"
    present AGENTS.md "30 GiB"
    present AGENTS.md "clean-room" "Clean-side"
    present AGENTS.md "never edit them"
  fi
}

case "${1:-}" in
  syntax) gate_syntax ;;
  governance) gate_governance ;;
  all) gate_syntax; gate_governance ;;
  *) echo "usage: $0 syntax|governance|all" >&2; exit 2 ;;
esac
[ "$fail" -eq 0 ] && echo "gate ${1}: PASS"
exit "$fail"
