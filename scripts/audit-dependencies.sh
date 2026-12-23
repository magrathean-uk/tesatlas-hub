#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Checks every tracked Cargo.lock against the RustSec advisory database.
#
#   scripts/audit-dependencies.sh           # offline, with the database already on this machine
#   scripts/audit-dependencies.sh --fetch   # update the database first (network)
#
# Needs cargo-audit (cargo install cargo-audit --locked). A database whose newest commit is more
# than AUDIT_MAX_AGE_DAYS (7) days old is refused, because an audit against it proves little.

set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cargo=${CARGO:-cargo}
database=${CARGO_HOME:-$HOME/.cargo}/advisory-db
max_age_days=${AUDIT_MAX_AGE_DAYS:-7}

die() {
    printf '%s\n' "audit-dependencies: $*" >&2
    exit 1
}

fetch=0
case "$#:${1-}" in
    0:) ;;
    1:--fetch) fetch=1 ;;
    *) printf '%s\n' 'usage: scripts/audit-dependencies.sh [--fetch]' >&2; exit 64 ;;
esac
case "$max_age_days" in
    ''|*[!0-9]*) die 'AUDIT_MAX_AGE_DAYS must be a number of days' ;;
esac

cd "$root"

python3 "$root/scripts/verify-provenance.py" --repo "$root"

if [ "$fetch" -eq 1 ]; then
    # cargo-audit has no command that only updates the database. The findings of this run are
    # repeated below, and the date check catches an update that failed.
    "$cargo" audit --db "$database" --file Cargo.lock >/dev/null || true
fi

[ -e "$database/.git" ] \
    || die 'there is no advisory database on this machine; run scripts/audit-dependencies.sh --fetch'
database_time=$(git -C "$database" log -1 --format=%ct) \
    || die 'cannot read the date of the advisory database'
database_date=$(git -C "$database" log -1 --date=short --format=%cd)
age_days=$(( ($(date +%s) - database_time) / 86400 ))
printf '%s\n' "advisory database of $database_date, $age_days days old"
[ "$age_days" -le "$max_age_days" ] \
    || die "the advisory database is older than $max_age_days days; run scripts/audit-dependencies.sh --fetch"

lock_files=$(git ls-files -- '*Cargo.lock')
[ -n "$lock_files" ] || die 'no Cargo.lock is tracked'
failed=
for lock_file in $lock_files; do
    printf '%s\n' "auditing $lock_file"
    "$cargo" audit --no-fetch --db "$database" --file "$lock_file" || failed="$failed $lock_file"
done
[ -z "$failed" ] || die "advisories found in:$failed"
printf '%s\n' 'dependency audit passed'
