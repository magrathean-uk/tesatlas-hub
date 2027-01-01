#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Guest-side helper of the package journeys, scripts/test-linux-*.sh (Python 3 standard library only).

  journey-probe.py pair  URI HOST PORT STATE   claim a pairing link, keep the bearer and pin in STATE
  journey-probe.py snap  STATE                 print session IDs with their position and sample IDs as JSON
  journey-probe.py list  STATE                 print every drive and charge whole, with the number of its
                                               positions or samples, as one JSON line
  journey-probe.py db    DATA_DIR              print row counts, schema hash and drive/charge IDs of hub.sqlite

The API talks HTTPS to the Hub's private-LAN listener and accepts only the certificate whose
SHA-256 is the pin from the pairing link, as the phone app does.
"""
import hashlib
import http.client
import json
import shutil
import sqlite3
import ssl
import sys
import tempfile
import time
import urllib.parse
from pathlib import Path


def connect(host, port, pin):
    context = ssl.create_default_context()
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    connection = http.client.HTTPSConnection(host, port, context=context, timeout=20)
    connection.connect()
    leaf = hashlib.sha256(connection.sock.getpeercert(binary_form=True)).hexdigest()
    if leaf != pin:
        raise SystemExit("certificate pin mismatch: %s != %s" % (leaf, pin))
    return connection


def call(state, method, path, body=None, bearer=True):
    connection = connect(state["host"], state["port"], state["pin"])
    headers = {"Content-Type": "application/json"}
    if bearer:
        headers["Authorization"] = "Bearer " + state["bearer"]
    payload = None if body is None else json.dumps(body)
    connection.request(method, path, body=payload, headers=headers)
    response = connection.getresponse()
    data = response.read()
    try:
        return response.status, json.loads(data)
    except ValueError:
        return response.status, data[:200].decode("utf-8", "replace")


def pair(uri, host, port, state_file):
    query = urllib.parse.parse_qs(urllib.parse.urlparse(uri).query)
    state = {"host": host, "port": int(port), "pin": query["tls_pin"][0]}
    status, claim = call(
        state, "POST", "/v1/pairings/%s/claim" % query["pairing_id"][0],
        {"secret": query["secret"][0], "device_name": "journey-probe"}, bearer=False)
    if status != 200 or not isinstance(claim, dict):
        raise SystemExit("claim failed: HTTP %s %s" % (status, claim))
    token = None
    for key in ("bearer", "token", "access_token", "device_token", "device_bearer"):
        if isinstance(claim.get(key), str):
            token = claim[key]
            break
    if token is None:
        raise SystemExit("claim carries no bearer; keys: %s" % sorted(claim))
    state["bearer"] = token
    Path(state_file).write_text(json.dumps(state))
    print("claimed: HTTP %s, pin ok" % status)


def items(state, path):
    found, cursor = [], None
    deadline = time.monotonic() + 10
    retries = 0
    while True:
        suffix = "?limit=200" + ("&cursor=" + urllib.parse.quote(cursor) if cursor else "")
        status, body = call(state, "GET", path + suffix)
        # A new parent can be visible just before the saved route. Retry
        # only the pending page, preserving both the cursor and the limit.
        if (status == 503 and path.endswith("/positions")
                and body.get("error", {}).get("code") == "service_unavailable"
                and body["error"].get("message") == "drive positions are temporarily unavailable"
                and time.monotonic() < deadline):
            retries += 1
            time.sleep(0.1)
            continue
        if status != 200:
            raise SystemExit("GET %s: HTTP %s %s" % (path, status, body))
        found += body["items"]
        cursor = body.get("next_cursor")
        if not cursor:
            if retries:
                print("route ready after %d temporary responses" % retries, file=sys.stderr)
            return found


def pages(state, path):
    return sorted(item["id"] for item in items(state, path))


def snap(state_file):
    state = json.loads(Path(state_file).read_text())
    status, listing = call(state, "GET", "/v1/vehicles")
    if status != 200:
        raise SystemExit("GET /v1/vehicles: HTTP %s %s" % (status, listing))
    vehicles = []
    for vehicle in listing["vehicles"]:
        base = "/v1/vehicles/%s" % vehicle["vehicle_id"]
        drives = pages(state, base + "/drives")
        charges = pages(state, base + "/charges")
        vehicles.append({
            "name": vehicle.get("display_name"),
            "drives": drives,
            "charges": charges,
            "positions": [pages(state, base + "/drives/%s/positions" % d) for d in drives],
            "samples": [pages(state, base + "/charges/%s/samples" % c) for c in charges],
        })
    print(json.dumps({"vehicles": vehicles}, sort_keys=True))


def whole(state_file):
    state = json.loads(Path(state_file).read_text())
    status, listing = call(state, "GET", "/v1/vehicles")
    if status != 200:
        raise SystemExit("GET /v1/vehicles: HTTP %s %s" % (status, listing))
    view = {"cars": [vehicle["vehicle_id"] for vehicle in listing["vehicles"]], "drives": [], "charges": []}
    for car in view["cars"]:
        base = "/v1/vehicles/%s" % car
        for drive in items(state, base + "/drives"):
            drive["positions"] = len(items(state, base + "/drives/%s/positions" % drive["id"]))
            view["drives"].append(drive)
        for charge in items(state, base + "/charges"):
            charge["samples"] = len(items(state, base + "/charges/%s/samples" % charge["id"]))
            view["charges"].append(charge)
    print(json.dumps(view, sort_keys=True))


def database(data_dir):
    scratch = Path(tempfile.mkdtemp(prefix="probe-db."))
    try:
        for source in Path(data_dir).glob("hub.sqlite*"):
            shutil.copy(source, scratch / source.name)
        connection = sqlite3.connect(str(scratch / "hub.sqlite"))
        tables = [row[0] for row in connection.execute(
            "select name from sqlite_master where type='table' and name not like 'sqlite_%' order by name")]
        counts = {name: connection.execute('select count(*) from "%s"' % name).fetchone()[0] for name in tables}
        schema = hashlib.sha256()
        for row in connection.execute("select type, name, sql from sqlite_master order by type, name"):
            schema.update(repr(row).encode())
        ids = {}
        for name in tables:
            if name in ("materialised_drives", "materialised_charges"):
                columns = [row[1] for row in connection.execute('pragma table_info("%s")' % name)]
                key = "drive_id" if name == "materialised_drives" else "charge_id"
                assert key in columns and "vehicle_id" in columns, (name, columns)
                ids[name] = sorted(
                    "%s/%s" % row
                    for row in connection.execute('select "vehicle_id", "%s" from "%s"' % (key, name)))
        print(json.dumps({
            "user_version": connection.execute("pragma user_version").fetchone()[0],
            "integrity": connection.execute("pragma integrity_check").fetchone()[0],
            "schema_sha256": schema.hexdigest(),
            "tables": len(tables),
            "counts": counts,
            "ids": ids,
        }, sort_keys=True))
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    command = sys.argv[1] if len(sys.argv) > 1 else ""
    if command == "pair" and len(sys.argv) == 6:
        pair(*sys.argv[2:])
    elif command == "snap" and len(sys.argv) == 3:
        snap(sys.argv[2])
    elif command == "list" and len(sys.argv) == 3:
        whole(sys.argv[2])
    elif command == "db" and len(sys.argv) == 3:
        database(sys.argv[2])
    else:
        raise SystemExit(__doc__)
