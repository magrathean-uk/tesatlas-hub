#!/usr/bin/env python3
"""Fail if a repository, or a commit that origin lacks, contains the household car's real identity.

Reads the identity (VIN, EID, VID, display name) from the private loopback copy of the
source database (127.0.0.1:<port>, role and database teslamate) and never prints it.
Digit identities also match with Rust digit separators (1_234_567). Reads the tracked files,
and every file version and message of the commits on HEAD that no origin branch holds: a value
that was committed and removed again would still be pushed. Prints only the paths and field
names that matched. merge-gate.sh hub runs it. PSQL names another psql program.
Usage: check-real-identity.py REPO [--exclude PATH ...]
Exit 0 clean, 1 hits, 2 the check could not be made completely.
"""
import os, re, subprocess, sys

PSQL = os.environ.get("PSQL") or "/opt/homebrew/opt/postgresql@18/bin/psql"


def refuse(message):
    print(f"real-identity check: {message}", file=sys.stderr)
    sys.exit(2)


def identity():
    sql = "select coalesce(vin,''), coalesce(eid::text,''), coalesce(vid::text,''), coalesce(name,'') from cars"
    try:
        run = subprocess.run([PSQL, "-h", "127.0.0.1", "-p", "54329", "-U", "teslamate", "-d", "teslamate", "-w",
                              "-X", "-A", "-t", "-F", "\t", "-c", sql], capture_output=True, text=True)
    except OSError:
        refuse("psql is not installed; nothing was checked")
    if run.returncode != 0:
        refuse("the private database copy is unreachable; nothing was checked")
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
    if not any(field == "vin" for field, _ in pats):
        refuse("the private database copy holds no VIN to look for; nothing was checked")
    return pats


def git(repo, *args):
    try:
        run = subprocess.run(["git", "-C", repo, *args], capture_output=True)
    except OSError:
        refuse("git is not installed")
    if run.returncode != 0:
        refuse(f"git {args[0]} failed; is this a repository with a commit?")
    return run.stdout


def tracked_files(repo):
    """Path and content of each tracked file as it is in the working folder; None if unreadable."""
    for raw in git(repo, "ls-files", "-z").split(b"\0"):
        if not raw:
            continue
        path = os.path.join(os.fsencode(repo), raw)
        try:
            if os.path.islink(path):
                data = os.readlink(path)
            else:
                with open(path, "rb") as handle:
                    data = handle.read()
        except OSError:
            data = None
        yield os.fsdecode(raw), data


def unpushed(repo):
    """Path and content of each file version, and the messages, of the commits that origin lacks."""
    yield "(commit messages)", git(repo, "log", "--format=%B", "HEAD", "--not", "--remotes=origin")
    listed = git(repo, "rev-list", "--objects", "HEAD", "--not", "--remotes=origin").splitlines()
    with subprocess.Popen(["git", "-C", repo, "cat-file", "--batch"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as reader:
        for line in listed:
            name, _, path = line.partition(b" ")
            reader.stdin.write(name + b"\n")
            reader.stdin.flush()
            header = reader.stdout.readline().split()
            if len(header) != 3:
                refuse("git could not read a commit that is to be pushed")
            data = reader.stdout.read(int(header[2]) + 1)
            if header[1] == b"blob":
                yield os.fsdecode(path), data


def main(argv):
    if not argv:
        refuse("usage: check-real-identity.py REPO [--exclude PATH ...]")
    repo, excluded = argv[0], set()
    rest = argv[1:]
    while rest:
        if rest[0] == "--exclude" and len(rest) > 1:
            excluded.add(rest[1]); rest = rest[2:]
        else:
            refuse("unknown argument")
    pats = identity()
    hits = unread = 0
    for note, source in (("", tracked_files(repo)), (" (unpushed commit)", unpushed(repo))):
        for rel, data in source:
            if rel in excluded:
                continue
            if data is None:
                unread += 1
                print(f"{rel}: could not be read")
                continue
            text = data.decode("utf-8", "ignore")
            found = sorted({field for field, pat in pats if pat.search(text)})
            if found:
                hits += 1
                print(f"{rel}{note}: {', '.join(found)}")
    print(f"real-identity check: {len(pats)} pattern(s), {hits} file(s) with hits, {unread} unreadable")
    sys.exit(1 if hits else 2 if unread else 0)


if __name__ == "__main__":
    main(sys.argv[1:])
