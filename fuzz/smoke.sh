#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# 60 second smoke of every Hub fuzz target, two CPUs per target, one after the other.
# Needs `fuzz/build.sh` to have run. Writes $FZ/logs/smoke-hub-<target>.log and a summary
# $FZ/logs/smoke-hub.tsv (target, runs, exec/s, cov, ft, rss_mb, crashes of this run, exit status).
# Exits 1 when a target is missing, stops with an error or does not finish its run.
#
# Environment: FZ (default target/fuzz-campaign in this checkout), CPUS (default 0-1), SECS (default 60).
set -euo pipefail

REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
FZ=${FZ:-$REPO/target/fuzz-campaign}
CPUS=${CPUS:-0-1}
SECS=${SECS:-60}
TABLE=$FZ/campaign-hub.tsv
SUMMARY=$FZ/logs/smoke-hub.tsv
[ -f "$TABLE" ] || { echo "smoke.sh: no $TABLE; run fuzz/build.sh first" >&2; exit 1; }
mkdir -p "$FZ/logs"
: > "$SUMMARY"
started=$FZ/logs/.smoke-started
targets=0
failed=

while IFS=$'\t' read -r target _workers max_len timeout_s rss_mb; do
  case "$target" in ''|'#'*) continue ;; esac
  targets=$((targets + 1))
  mkdir -p "$FZ/corpus/$target" "$FZ/crashes/$target"
  log=$FZ/logs/smoke-hub-$target.log
  : > "$started"
  set +e
  taskset -c "$CPUS" "$FZ/bin/$target" "$FZ/corpus/$target" "$FZ/seeds/$target" \
    -max_total_time="$SECS" -max_len="$max_len" -timeout="$timeout_s" -rss_limit_mb="$rss_mb" \
    -dict="$FZ/dicts/$target.dict" -artifact_prefix="$FZ/crashes/$target/" > "$log" 2>&1 < /dev/null
  status=$?
  set -e
  done_line=$(grep -E '^#[0-9]+[[:space:]]+DONE' "$log" | tail -n 1 || true)
  runs=$(printf '%s' "$done_line" | sed -n 's/^#\([0-9]*\).*/\1/p')
  cov=$(printf '%s' "$done_line" | sed -n 's/.*cov: \([0-9]*\).*/\1/p')
  ft=$(printf '%s' "$done_line" | sed -n 's/.*ft: \([0-9]*\).*/\1/p')
  eps=$(printf '%s' "$done_line" | sed -n 's/.*exec\/s: \([0-9]*\).*/\1/p')
  rss=$(printf '%s' "$done_line" | sed -n 's/.*rss: \([0-9]*\)Mb.*/\1/p')
  # Files of earlier runs stay in the folder and are not this run's.
  crashes=$(find "$FZ/crashes/$target" -maxdepth 1 -type f -newer "$started" \( -name 'crash-*' -o -name 'oom-*' -o -name 'timeout-*' -o -name 'leak-*' -o -name 'slow-unit-*' \) | wc -l | tr -d ' ')
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\texit=%s\n' "$target" "${runs:--}" "${eps:--}" "${cov:--}" "${ft:--}" "${rss:--}" "$crashes" "$status" | tee -a "$SUMMARY"
  if [ "$status" -ne 0 ] || [ -z "$done_line" ]; then failed="$failed $target"; fi
done < "$TABLE"
rm -f "$started"
echo "summary in $SUMMARY"
[ "$targets" -gt 0 ] || { echo "smoke.sh: $TABLE names no target" >&2; exit 1; }
[ -z "$failed" ] || { echo "smoke.sh: failed:$failed (logs in $FZ/logs)" >&2; exit 1; }
