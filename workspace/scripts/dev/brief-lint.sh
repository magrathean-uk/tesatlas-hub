#!/bin/bash
# brief-lint.sh BRIEF...
# Fails (exit 1) on: plain "op read|op item|op inject|op run" not preceded by "never" on the line;
# a "small" job size with Xcode/simulator/Hostman suite words; a brief with no commit-early line.
# Prints why, with file and line. Secrets belong behind op-cached.
set -uo pipefail
[ $# -ge 1 ] || { echo "usage: brief-lint.sh BRIEF..." >&2; exit 2; }
rc=0
for f in "$@"; do
  [ -r "$f" ] || { echo "$f: unreadable"; rc=1; continue; }
  bad=0
  # 1. plain op use
  hits=$(awk '{
      line=$0; low=tolower(line)
      if (match(line, /(^|[^A-Za-z0-9_-])op (read|item|inject|run)([^A-Za-z0-9_-]|$)/)) {
        before=tolower(substr(line,1,RSTART))
        if (before !~ /never/) printf "%d: %s\n", NR, line
      } }' "$f")
  if [ -n "$hits" ]; then
    bad=1; echo "$f: plain 1Password CLI (use op-cached; dev-tripwire refuses these):"
    printf '%s\n' "$hits" | sed 's/^/    line /'
  fi
  # 2. small size with heavy words
  if grep -qiE '(JOB_SIZE|job size|size)[=: ]+`?small\b' "$f"; then
    heavy=$(grep -niE '\b(xcode|xcodebuild|simulator|simctl|hostman|hostman-run|full suite|swift test)\b' "$f" | head -5)
    if [ -n "$heavy" ]; then
      bad=1; echo "$f: size 'small' but the brief uses Xcode/simulator/Hostman suite work (use medium):"
      printf '%s\n' "$heavy" | sed 's/^/    line /'
    fi
  fi
  # 3. commit early line
  if ! grep -qiE 'commit.*(every +[0-9]+ *(min|minute)|early|each (step|slice|milestone))|(every +[0-9]+ *(min|minute)|early).*commit' "$f"; then
    bad=1; echo "$f: no commit-early line (add: commit on your branch every 20 minutes and at each milestone)"
  fi
  [ "$bad" -eq 0 ] && echo "$f: ok" || rc=1
done
exit $rc
