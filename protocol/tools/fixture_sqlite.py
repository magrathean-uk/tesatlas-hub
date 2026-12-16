"""SQLite writer used for exact regeneration of the existing Sync fixtures."""
import argparse
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

WRITER = "3.53.1"
ARCHIVE_SHA256 = "36ad6e7f38540a3b21a2ac36340833f0a9e426bc1c752751c3ba669466827eae"


def require_writer():
    # SQLite writes this version into the database header, which contributes
    # to the compressed file digest and all the receipts derived from it.
    if sqlite3.sqlite_version != WRITER:
        raise SystemExit(
            f"Exact Sync fixture generation requires SQLite {WRITER}, found {sqlite3.sqlite_version}. "
            "See the fixture writer instructions in the Protocol README."
        )


def build_linux(archive, destination):
    if not sys.platform.startswith("linux"):
        raise SystemExit("The fixture library build is for Linux. Use the Protocol container on other hosts.")
    data = archive.read_bytes()
    if sha256(data).hexdigest() != ARCHIVE_SHA256:
        raise SystemExit("Expected the published SQLite 3.53.1 amalgamation ZIP (SHA-256 mismatch).")
    destination.mkdir(parents=True, exist_ok=False)
    with TemporaryDirectory(dir=destination) as directory:
        source = Path(directory) / "sqlite3.c"
        library = Path(directory) / "libsqlite3.so.0"
        with ZipFile(BytesIO(data)) as package:
            source.write_bytes(package.read("sqlite-amalgamation-3530100/sqlite3.c"))
        subprocess.run([
            "cc", "-O1", "-fPIC", "-shared", "-Wl,-soname,libsqlite3.so.0", "-DSQLITE_THREADSAFE=1",
            "-DSQLITE_ENABLE_COLUMN_METADATA", "-DSQLITE_ENABLE_FTS5", "-DSQLITE_ENABLE_RTREE",
            "-DSQLITE_ENABLE_DBSTAT_VTAB", str(source), "-o", str(library), "-lm", "-ldl", "-lpthread",
        ], check=True)
        library.replace(destination / library.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Build the pinned Linux SQLite writer in a private tools directory.")
    parser.add_argument("archive", type=Path, help="sqlite-amalgamation-3530100.zip")
    parser.add_argument("destination", type=Path, help="isolated library directory outside the repository")
    inputs = parser.parse_args()
    build_linux(inputs.archive, inputs.destination)
