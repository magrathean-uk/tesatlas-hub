#!/usr/bin/env python3
"""Fail if a repository's tracked files contain the household car's real identity.

Reads the identity (VIN, EID, VID, display name) from the private loopback copy of the
source database (127.0.0.1:<port>, role and database teslamate) and never prints it.
Digit identities also match with Rust digit separators (1_234_567). Prints only the paths
and field names that matched. Usage: check-real-identity.py REPO [--exclude PATH ...]
Exit 0 clean, 1 hits, 2 the private copy is unreachable.
"""
import os, re, subprocess, sys

PSQL = "/opt/homebrew/opt/postgresql@18/bin/psql"


def identity():
    sql = "select coalesce(vin,''), coalesce(eid::text,''), coalesce(vid::text,''), coalesce(name,'') from cars"
    run = subprocess.run([PSQL, "-h", "127.0.0.1", "-p", "54329", "-U", "teslamate", "-d", "teslamate",
                          "-X", "-A", "-t", "-F", "\t", "-c", sql], capture_output=True, text=True)
    if run.returncode != 0:
        sys.exit(2)
    pats = []
    for line in run.stdout.splitlines():
        vin, eid, vid, name = (line.split("\t") + ["", "", "", ""])[:4]
        if len(vin) == 17:
            pats.append(("vin", re.compile(re.escape(vin))))
        for field, digits in (("eid", eid), ("vid", vid)):
            if len(digits) >= 6:
                pats.append((field, re.compile("_?".join(map(re.escape, digits)))))
        if len(name) >= 3:
            pats.append(("name", re.compile(r"(?<![A-Za-z])" + re.escape(name) + r"(?![A-Za-z])")))
    return pats


def main(argv):
    if not argv:
        sys.exit("usage: check-real-identity.py REPO [--exclude PATH ...]")
    repo, excluded = argv[0], set()
    rest = argv[1:]
    while rest:
        if rest[0] == "--exclude" and len(rest) > 1:
            excluded.add(rest[1]); rest = rest[2:]
        else:
            sys.exit("unknown argument")
    pats = identity()
    files = subprocess.run(["git", "-C", repo, "ls-files", "-z"], capture_output=True, check=True).stdout.split(b"\0")
    hits = 0
    for raw in files:
        rel = raw.decode()
        if not rel or rel in excluded:
            continue
        try:
            text = open(os.path.join(repo, rel), "rb").read().decode("utf-8", "ignore")
        except OSError:
            continue
        found = sorted({field for field, pat in pats if pat.search(text)})
        if found:
            hits += 1
            print(f"{rel}: {', '.join(found)}")
    print(f"real-identity check: {hits} file(s) with hits")
    sys.exit(1 if hits else 0)


if __name__ == "__main__":
    main(sys.argv[1:])
