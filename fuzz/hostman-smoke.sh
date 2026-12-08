#!/usr/bin/env bash
# 60 second smoke of every Hub fuzz target on the box, two CPUs per target, one after the other.
# Needs `hostman-build.sh` to have run. Writes $FZ/logs/smoke-hub-<target>.log and a summary
# $FZ/logs/smoke-hub.tsv (target, runs, exec/s, cov, ft, rss_mb, crashes).
#
#   ~/dev/records/hostman/bin/hostman-run fuzz-teslatlas -- bash fuzz/hostman-smoke.sh
#
# Environment: FZ (default /work/fuzz-teslatlas), CPUS (default 0-1), SECS (default 60).
set -euo pipefail

FZ=${FZ:-/work/fuzz-teslatlas}
CPUS=${CPUS:-0-1}
SECS=${SECS:-60}
TABLE=$FZ/campaign-hub.tsv
SUMMARY=$FZ/logs/smoke-hub.tsv
mkdir -p "$FZ/logs"
: > "$SUMMARY"

while IFS=$'\t' read -r target _workers max_len timeout_s rss_mb; do
  case "$target" in ''|'#'*) continue ;; esac
  mkdir -p "$FZ/corpus/$target" "$FZ/crashes/$target"
  log=$FZ/logs/smoke-hub-$target.log
  set +e
  taskset -c "$CPUS" "$FZ/bin/$target" "$FZ/corpus/$target" "$FZ/seeds/$target" \
    -max_total_time="$SECS" -max_len="$max_len" -timeout="$timeout_s" -rss_limit_mb="$rss_mb" \
    -dict="$FZ/dicts/$target.dict" -artifact_prefix="$FZ/crashes/$target/" > "$log" 2>&1
  status=$?
  set -e
  done_line=$(grep -E '^#[0-9]+[[:space:]]+DONE' "$log" | tail -n 1 || true)
  runs=$(printf '%s' "$done_line" | sed -n 's/^#\([0-9]*\).*/\1/p')
  cov=$(printf '%s' "$done_line" | sed -n 's/.*cov: \([0-9]*\).*/\1/p')
  ft=$(printf '%s' "$done_line" | sed -n 's/.*ft: \([0-9]*\).*/\1/p')
  eps=$(printf '%s' "$done_line" | sed -n 's/.*exec\/s: \([0-9]*\).*/\1/p')
  rss=$(printf '%s' "$done_line" | sed -n 's/.*rss: \([0-9]*\)Mb.*/\1/p')
  crashes=$(find "$FZ/crashes/$target" -maxdepth 1 -type f \( -name 'crash-*' -o -name 'oom-*' -o -name 'timeout-*' -o -name 'leak-*' -o -name 'slow-unit-*' \) | wc -l | tr -d ' ')
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\texit=%s\n' "$target" "${runs:--}" "${eps:--}" "${cov:--}" "${ft:--}" "${rss:--}" "$crashes" "$status" | tee -a "$SUMMARY"
done < "$TABLE"
echo "summary in $SUMMARY"
