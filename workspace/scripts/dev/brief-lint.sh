#!/bin/bash
# brief-lint.sh BRIEF...
# Fails (exit 1) on: any plain "op" subcommand without "never" directly before it ("never plain op read");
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
      rest=$0; seen=""
      # Options, with or without a value, may stand between op and its subcommand.
      while (match(rest, /(^|[^A-Za-z0-9_-])op( +--?[A-Za-z][A-Za-z-]*([= ][^ ]+)?)* +(account|connect|document|environment|events-api|group|inject|item|plugin|read|run|service-account|signin|signout|update|user|vault|whoami)([^A-Za-z0-9_-]|$)/)) {
        before=tolower(seen substr(rest, 1, RSTART - (substr(rest, RSTART, 2) == "op")))
        if (before !~ /(^|[^a-z])never( (use|run|call))?( (a )?plain)?[ `"*]+$/) { printf "%d: %s\n", NR, $0; break }
        seen=seen substr(rest, 1, RSTART + RLENGTH - 1); rest=substr(rest, RSTART + RLENGTH)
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
