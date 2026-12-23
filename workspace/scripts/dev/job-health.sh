#!/bin/bash
# job-health.sh [--day YYYY-MM-DD] [--leaks]
# Reads run-job receipts (.done) under $JOBS_ROOT/teslatlas-* and prints agent runs, clean runs, cap hits
# (exit=124), refusals, run hours and the cap-hit rate. --leaks lists booted simulators with no live run-job,
# worktrees missing from their repo's worktree list, and DerivedData named after finished jobs and no live one.
# Report only: this script never deletes or stops anything. Exit 2 when a folder or the simulator list is missing.
# Folders: JOBS_ROOT, WORKTREES_ROOT, DERIVED_ROOT. Test hook: SIMCTL_BOOTED_CMD.
set -uo pipefail
JOBS_ROOT="${JOBS_ROOT:-/Volumes/4TB/dev/work/jobs}"
WORKTREES_ROOT="${WORKTREES_ROOT:-/Volumes/4TB/dev/work/worktrees}"
DERIVED_ROOT="${DERIVED_ROOT:-${XCODE_DERIVED_DATA_PATH:-/Volumes/4TB/dev/machine/cache/builds/DerivedData}}"
SIMCTL_BOOTED_CMD="${SIMCTL_BOOTED_CMD:-xcrun simctl list devices booted}"
day=""; leaks=0
while [ $# -gt 0 ]; do
  case "$1" in
    --day) day="${2:-}"; shift 2 || { echo "job-health: --day needs a date" >&2; exit 2; } ;;
    --leaks) leaks=1; shift ;;
    -h|--help) sed -n 2,7p "$0"; exit 0 ;;
    *) echo "usage: job-health.sh [--day YYYY-MM-DD] [--leaks]" >&2; exit 2 ;;
  esac
done
case "$day" in ""|[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]) ;; *) echo "job-health: bad --day '$day'" >&2; exit 2 ;; esac

# A missing folder must not read as a day without problems.
need_dir() { [ -d "$2" ] || { echo "job-health: $1 is missing: $2" >&2; exit 2; }; }
need_dir JOBS_ROOT "$JOBS_ROOT"
if [ "$leaks" -eq 1 ]; then
  need_dir WORKTREES_ROOT "$WORKTREES_ROOT"; need_dir DERIVED_ROOT "$DERIVED_ROOT"
  booted=$(eval "$SIMCTL_BOOTED_CMD") || { echo "job-health: cannot list the booted simulators" >&2; exit 2; }
fi

# One line per receipt: exit, ended, admission, running_seconds, agent(0/1), path
rows=$(find "$JOBS_ROOT" -path "$JOBS_ROOT/teslatlas-*" -maxdepth 4 -name .done -type f 2>/dev/null | while IFS= read -r f; do
  d=$(dirname "$f")
  agent=0
  grep -qE '^admission=' "$f" && agent=1
  [ -r "$d/cmd.txt" ] && grep -qE '(^|[ /])(claude(-[0-9]+)?|codex2?) ' "$d/cmd.txt" && agent=1
  awk -v agent="$agent" -v path="$d" -F= '
    $1=="exit"{e=$2} $1=="ended"{n=$2} $1=="admission"{a=$2} $1=="running_seconds"{r=$2} $1=="queue_seconds"{q=$2}
    END{printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\n", e, n, (a==""?"-":a), (r==""?0:r), agent, (q==""?0:q), path}' "$f"
done)
filtered=$(printf '%s\n' "$rows" | awk -F'\t' -v day="$day" 'NF>=7 && $5==1 && (day=="" || substr($2,1,10)==day)')
echo "job-health ($( [ -n "$day" ] && echo "day $day" || echo "all days" ); root $JOBS_ROOT)"
printf '%s\n' "$filtered" | awk -F'\t' '
  NF<7 {next}
  { runs++; if ($3!="-" && $3!="admitted") refused++
    else { if ($1==0) clean++; else if ($1==124) cap++; else other++; secs+=$4; qsecs+=$6 } }
  END{
    printf "agent runs:   %d\n", runs
    printf "clean (0):    %d\n", clean
    printf "cap hits(124):%d\n", cap
    printf "other fails:  %d\n", other
    printf "refusals:     %d\n", refused
    printf "run hours:    %.2f\n", secs/3600
    printf "queue hours:  %.2f\n", qsecs/3600
    admitted = runs-refused
    printf "cap-hit rate: %.1f %% (%d / %d admitted)\n", (admitted>0 ? 100*cap/admitted : 0), cap, admitted }'

[ "$leaks" -eq 1 ] || exit 0
echo
echo "leaks (report only, nothing deleted)"
# live run-jobs: pgid file present, no .done, process group alive
live=$(find "$JOBS_ROOT" -path "$JOBS_ROOT/teslatlas-*" -maxdepth 4 -name pgid -type f 2>/dev/null | while IFS= read -r p; do
  d=$(dirname "$p"); [ -e "$d/.done" ] && continue
  pg=$(tr -dc 0-9 < "$p"); [ -n "$pg" ] || continue
  { kill -0 "$pg" 2>/dev/null || [ -n "$(ps -o pid= -g "$pg" 2>/dev/null | head -1)" ]; } && echo "$d"
done)
key() { b=$(basename "$1"); case "$b" in job|job[0-9]|build|run) b=$(basename "$(dirname "$1")") ;; esac; printf '%s' "$b" | tr 'A-Z' 'a-z'; }
echo "live run-jobs: $(printf '%s\n' "$live" | grep -c .)"
echo "-- booted simulators with no live run-job"
n=0
while IFS= read -r line; do
  case "$line" in *"(Booted)"*) ;; *) continue ;; esac
  name=$(printf '%s' "$line" | sed -E 's/^ +//; s/ \([0-9A-Fa-f-]{36}\).*$//')
  lname=$(printf '%s' "$name" | tr 'A-Z' 'a-z'); owned=0
  while IFS= read -r l; do [ -n "$l" ] || continue; k=$(key "$l"); case "$lname" in *"$k"*) owned=1 ;; esac; done <<EOF
$live
EOF
  [ "$owned" -eq 0 ] && { echo "  LEAK simulator: $name"; n=$((n+1)); }
done <<EOF
$booted
EOF
[ "$n" -eq 0 ] && echo "  none"
echo "-- worktrees not in their repo's worktree list"
n=0
for kind in app hub ws; do
  base="$WORKTREES_ROOT/$kind"; [ -d "$base" ] || continue
  for w in "$base"/*/; do
    [ -d "$w" ] || continue; w="${w%/}"
    real=$(cd "$w" && pwd -P)
    # Ask the worktree itself: it knows its repository, wherever that is checked out.
    known=$(git -C "$w" worktree list --porcelain 2>/dev/null | sed -n 's/^worktree //p')
    if ! printf '%s\n' "$known" | grep -qxF -e "$w" -e "$real"; then
      echo "  LEAK worktree: $w"; n=$((n+1))
    fi
  done
done
[ "$n" -eq 0 ] && echo "  none"
echo "-- DerivedData named after finished jobs"
n=0
fin=$(find "$JOBS_ROOT" -path "$JOBS_ROOT/teslatlas-*" -maxdepth 4 -name .done -type f 2>/dev/null | while IFS= read -r f; do key "$(dirname "$f")"; echo; done | awk 'length($0)>=6' | sort -u)
live_keys=$(printf '%s\n' "$live" | while IFS= read -r l; do [ -n "$l" ] || continue; key "$l"; echo; done)
# Prints the first of the job names $2 that the folder name $1 contains.
named_after() {
  while IFS= read -r k; do [ -n "$k" ] || continue
    case "$1" in *"$k"*) printf '%s' "$k"; return ;; esac
  done <<EOF
$2
EOF
}
for dd in "$DERIVED_ROOT"/*/; do
  [ -d "$dd" ] || continue; nm=$(basename "$dd" | tr 'A-Z' 'a-z')
  # A finished job's name can be the beginning of a live one, so a live match wins.
  [ -z "$(named_after "$nm" "$live_keys")" ] || continue
  k=$(named_after "$nm" "$fin"); [ -n "$k" ] || continue
  echo "  LEAK DerivedData: $dd (finished job $k, $(du -sh "$dd" 2>/dev/null | cut -f1))"; n=$((n+1))
done
[ "$n" -eq 0 ] && echo "  none"
exit 0
