"""Measure the private VPS from the Mac without an App or simulator launch."""
import argparse
import base64
from datetime import datetime, timezone
import fcntl
import hashlib
import hmac
import http.client
import json
import os
from pathlib import Path
import re
import select
import shlex
import shutil
import signal
import socket
import socketserver
import ssl
import subprocess
import tempfile
import threading
import time
import urllib.parse
import uuid

from tsv import append

SCRIPTS = Path(__file__).resolve().parent
HOST = "<hub-host>"
HUB_PORT = 8121
PG_PORT = 5432
ORIGIN = f"https://{HOST}:{HUB_PORT}"
PASSWORD_REF = "op://<vault>/<item>/<field>"
DISCOVERY = "/.well-known/teslatlas-hub"
LIMIT = 65536
PROTECTED_DEVICE = "<device-id>"


class RunError(Exception):
    pass


def command(args, label, *, data=None, env=None, timeout=30):
    try:
        result = subprocess.run(args, input=data, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                env=env, timeout=timeout, check=True)
    except (OSError, subprocess.SubprocessError) as error:
        raise RunError(f"{label}: {type(error).__name__}") from None
    return result.stdout


def control(*args):
    remote = shlex.join(("sudo", "-n", "-u", "tesatlas", "tesatlas-hub", "control", *args))
    return command(
        ["ssh", "-oBatchMode=yes", "-oConnectTimeout=8", "-oForwardAgent=no",
         "-oStrictHostKeyChecking=yes", "vps", remote], f"Hub control {args[0]}",
    )


def uuid_text(value):
    canonical = str(uuid.UUID(value))
    if canonical == str(uuid.UUID(int=0)):
        raise RunError("Hub sent a nil identifier")
    return canonical


class HubConnection(http.client.HTTPSConnection):
    """Verify the invitation leaf on each connection before sending credentials."""
    def __init__(self, pin):
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        context.check_hostname = False
        context.verify_mode = ssl.CERT_NONE
        super().__init__(HOST, HUB_PORT, timeout=15, context=context)
        self.pin = pin
        self.leaf = None

    def connect(self):
        super().connect()
        self.leaf = self.sock.getpeercert(binary_form=True)
        if not hmac.compare_digest(hashlib.sha256(self.leaf).hexdigest(), self.pin):
            self.close()
            raise RunError("Hub TLS leaf did not match the SSH-issued invitation")


def hub_json(connection, method, route, *, headers=None, body=None):
    connection.request(method, route, body=body, headers=headers or {})
    response = connection.getresponse()
    raw = response.read(LIMIT + 1)
    if response.status != 200 or len(raw) > LIMIT:
        raise RunError(f"Hub {method} {route.split('/')[-1]} HTTP {response.status} or oversized response")
    return json.loads(raw), raw


def claim(directory, label, claimed):
    output = control("pair", "--label", label, "--expires-in-seconds", "90", "--no-qr")
    links = [line.strip() for line in output.decode().splitlines() if line.strip().startswith("teslatlas-hub://")]
    if len(links) != 1:
        raise RunError("Hub control did not return one invitation")
    uri = urllib.parse.urlsplit(links[0])
    query = urllib.parse.parse_qs(uri.query, strict_parsing=True)
    if (uri.netloc != "pair" or set(query) != {"endpoint", "pairing_id", "tls_pin", "secret"}
            or any(len(values) != 1 for values in query.values())
            or query["endpoint"][0].rstrip("/") != ORIGIN):
        raise RunError("Hub invitation did not bind the scorecard endpoint")
    pin = query["tls_pin"][0].lower()
    if not re.fullmatch(r"[a-f0-9]{64}", pin):
        raise RunError("invalid Hub invitation pin")
    pairing_id = uuid_text(query["pairing_id"][0])
    connection = HubConnection(pin)
    started = time.monotonic_ns()
    try:
        discovery, discovery_raw = hub_json(connection, "GET", DISCOVERY, headers={
            "x-teslatlas-sync-profile": "hub-sync-v1@1.7.0",
            "x-teslatlas-supported-schemas": "2.1,2.2",
        })
        response, claim_raw = hub_json(
            connection, "POST", f"/v1/pairings/{pairing_id}/claim",
            headers={"content-type": "application/json"},
            body=json.dumps({"secret": query["secret"][0], "device_name": label}),
        )
        claimed.append(uuid_text(response["device_id"]))
        bearer = response["access_token"]
        if not re.fullmatch(r"[A-Za-z0-9._~+/=-]+", bearer):
            raise RunError("unexpected token syntax")
        summary, vehicles_raw = hub_json(connection, "GET", "/v1/vehicles",
                                           headers={"Authorization": f"Bearer {bearer}"})
        [vehicle] = summary["vehicles"]
        elapsed = (time.monotonic_ns() - started) // 1_000_000
        pem = ssl.DER_cert_to_PEM_cert(connection.leaf)
        (directory / "hub-leaf.pem").write_text(pem)
    finally:
        connection.close()

    public = command(["openssl", "x509", "-pubkey", "-noout"], "Hub leaf public key", data=pem.encode())
    der = command(["openssl", "pkey", "-pubin", "-outform", "DER"], "Hub key encoding", data=public)
    key_pin = "sha256//" + base64.b64encode(hashlib.sha256(der).digest()).decode()
    now = time.time_ns() // 1_000_000
    pairing = {
        "pairingId": pairing_id, "origin": ORIGIN, "tlsLeafSha256": pin,
        "hubId": uuid_text(discovery["hub_id"]), "deviceId": claimed[0], "deviceName": label,
        "httpProfileId": discovery["profile"], "syncProfileId": "hub-sync-v1@1.4.0",
        "capabilities": discovery["capabilities"], "credentialExpiresAtMs": response["expires_at_ms"],
        "state": "active", "pairedAtMs": now, "lastSuccessfulSyncAtMs": None,
        "vehicleGrants": [{"vehicleId": uuid_text(vehicle["vehicle_id"]), "displayName": None, "localCarId": 1}],
    }
    return ({"bearer": bearer, "pairing": pairing, "key_pin": key_pin,
             "vehicles_document": vehicles_raw.decode()}, elapsed,
            len(discovery_raw) + len(claim_raw) + len(vehicles_raw))


def revoke(label, claimed):
    def devices():
        return json.loads(control("paired-devices"))

    # Inspect by the unique label as well so a claim whose response was lost is revoked.
    active = [uuid_text(d["device_id"]) for d in devices()
              if d["display_name"] == label and d["revoked_at_ms"] is None]
    if not set(claimed).issubset(active) or PROTECTED_DEVICE in active:
        raise RunError(f"could not verify scorecard-owned device before revoking label {label}")
    for device in active:
        control("revoke-device", device)
    remaining = [d for d in devices() if d["display_name"] == label and d["revoked_at_ms"] is None]
    if remaining:
        raise RunError(f"scorecard-owned device still active for label {label}")
    print(f"Hub device revocation verified ({len(active)})", flush=True)


class RecorderProxy(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def __init__(self):
        super().__init__(("127.0.0.1", 0), RecorderRelay)
        self.down = 0
        self.lock = threading.Lock()


class RecorderRelay(socketserver.BaseRequestHandler):
    def handle(self):
        try:
            with socket.create_connection((HOST, PG_PORT), timeout=10) as upstream:
                upstream.settimeout(30)
                self.request.settimeout(30)
                peers = {self.request: upstream, upstream: self.request}
                while ready := select.select(list(peers), [], [], 120)[0]:
                    for source in ready:
                        data = source.recv(256 * 1024)
                        if not data:
                            return
                        if source is upstream:
                            with self.server.lock:
                                self.server.down += len(data)
                        peers[source].sendall(data)
        except OSError:
            # Connection failure is reported by the Rust client.
            return


def run_engine(binary, phase, directory, car, data):
    # Keep raw errors private to the subprocess. Only repeat short, static harness phases.
    run = subprocess.run([str(binary), phase, str(directory), str(car)], input=json.dumps(data).encode(),
                         capture_output=True, timeout=1000)
    if run.returncode:
        error = run.stderr.decode(errors="replace").splitlines()
        static = next((line for line in reversed(error)
                       if re.fullmatch(r'Error: "(?:Hub [A-Za-z0-9 /.-]{1,90}|VPS did not publish a bootstrap snapshot|direct return was not an unchanged incremental catch-up|signing keys HTTP [0-9]{3})"', line)), None)
        progress = [line for line in error if re.fullmatch(r"phase: [a-z_]+", line)]
        code = next((line for line in reversed(error) if re.fullmatch(
            r"error_code: [A-Za-z0-9_]+", line)), None)
        detail = ", ".join(filter(None, ((progress or [""])[-1], code, static)))
        detail = f" ({detail})" if detail else ""
        raise RunError(f"App engine {phase} failed with exit {run.returncode}{detail}")
    return json.loads(run.stdout)


def measure_direct(binary, directory, car, password):
    # The App's source identity includes the host and port, also on catch-up.
    with RecorderProxy() as proxy:
        thread = threading.Thread(target=proxy.serve_forever, kwargs={"poll_interval": 0.05})
        thread.start()
        try:
            def run(phase):
                before = proxy.down
                result = run_engine(binary, phase, directory, car,
                                    {"password": password, "port": proxy.server_address[1]})
                result["bytes"] = proxy.down - before
                if not result["bytes"]:
                    raise RunError(f"direct {phase} transferred no recorder data")
                return result

            recent = run("recent")
            print(json.dumps({"direct_recent": recent}), flush=True)
            full = run("full")
            print(json.dumps({"direct_full": full}), flush=True)
            run("window")  # Match the App's normal 365-day mirror for foreground return.
            noops = [run("noop") for _ in range(3)]
            return recent, full, sorted(noops, key=lambda item: item["ms"])[1]
        finally:
            proxy.shutdown()
            thread.join()


def recorder_drive(car, password):
    env = dict(os.environ, PGPASSWORD=password, PGCONNECT_TIMEOUT="8",
               PGOPTIONS="-c default_transaction_read_only=on -c statement_timeout=8000")
    value = command(
        ["psql", "-XAtw", "-h", HOST, "-p", str(PG_PORT), "-U", "tesatlas_reader", "-d", "teslamate",
         "-c", f"SELECT (extract(epoch FROM max(end_date)) * 1000)::bigint FROM drives "
               f"WHERE car_id = {car} AND end_date IS NOT NULL"], "recorder freshness SELECT", env=env,
    )
    return int(value)


def build(app, work):
    revision = command(["git", "-C", str(app), "rev-parse", "HEAD"], "App commit").decode().strip()
    build_dir = work / "build" / revision
    build_dir.mkdir(parents=True, exist_ok=True)
    snapshot = build_dir / "app"
    if not snapshot.exists():
        archive = command(["git", "-C", str(app), "archive", revision, "tesatlas-core", "vendor"], "App engine snapshot")
        with tempfile.TemporaryDirectory(prefix="source-", dir=build_dir) as staging:
            source = Path(staging) / "app"
            source.mkdir()
            command(["tar", "-xf", "-", "-C", str(source)], "extract App engine snapshot", data=archive)
            shutil.copyfile(source / "tesatlas-core/Cargo.lock", build_dir / "Cargo.lock")
            source.rename(snapshot)
    (build_dir / "src").mkdir(exist_ok=True)
    for source, destination in (("Cargo.toml", "Cargo.toml"), ("main.rs", "src/main.rs")):
        target = build_dir / destination
        content = (SCRIPTS / source).read_bytes()
        if not target.exists() or target.read_bytes() != content:
            target.write_bytes(content)
    if os.getloadavg()[0] > 100:
        raise RunError("one-minute load is above the Mac build limit")
    build_log = build_dir / "build.log"
    with build_log.open("w") as log:
        run = subprocess.run(
            [str(SCRIPTS.parent / "with-heavy-build-lock.sh"), "--",
             "cargo", "+1.98.1", "build", "--release", "--offline", "-j", "3",
             "--manifest-path", str(build_dir / "Cargo.toml")],
            env=dict(os.environ, HEAVY_BUILD_SLOT="app"), stdout=log, stderr=log, timeout=1200,
        )
    if run.returncode:
        raise RunError(f"engine build returned {run.returncode}; see {build_log}")
    print(f"App engine {revision}", flush=True)
    return build_dir / "target/release/scorecard-engine"


def measure(args, binary, directory):
    password = None
    if not args.hub_only:
        password = command(["op-cached", PASSWORD_REF], "1Password reader credential").decode().rstrip("\r\n")
        if not password:
            raise RunError("1Password returned an empty reader credential")
        recorder_drive(args.car, password)

    label = "i7-scorecard-" + uuid.uuid4().hex
    claimed = []
    try:
        data, handshake_ms, handshake_bytes = claim(directory, label, claimed)
        print("Hub claimed and TLS leaf verified", flush=True)
        hub = run_engine(binary, "hub", directory, args.car, data)
        hub["first_ms"] += handshake_ms
        hub["full_ms"] += handshake_ms
        hub["full_bytes"] += handshake_bytes
        print(json.dumps({"hub": hub}), flush=True)
    finally:
        revoke(label, claimed)

    if args.hub_only:
        return None
    hub_recorder = recorder_drive(args.car, password)
    print(json.dumps({"hub_recorder_drive_end_ms": hub_recorder}), flush=True)
    recent, full, noop = measure_direct(binary, directory, args.car, password)
    recorder = recorder_drive(args.car, password)
    print(json.dumps({"direct_noop": noop, "recorder_drive_end_ms": recorder}), flush=True)

    return {
        "connect_to_first_data_ms": (hub["first_ms"], recent["ms"]),
        "full_history_ms": (hub["full_ms"], full["ms"]),
        "full_history_download_bytes": (hub["full_bytes"], full["bytes"]),
        "noop_return_ms": (hub["noop_ms"], noop["ms"]),
        "noop_return_download_bytes": (hub["noop_bytes"], noop["bytes"]),
        "latest_drive_lag_ms": (max(0, hub_recorder - hub["drive_end_ms"]),
                                max(0, recorder - noop["drive_end_ms"])),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=Path, default=Path.home() / "dev/source/teslatlas-service/app")
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=Path.home() / "dev/records/teslatlas-service/scorecard.tsv")
    parser.add_argument("--hub-only", action="store_true", help="measure the Hub without appending a TSV row")
    parser.add_argument("--car", type=int, default=1, help="TeslaMate car ID matching the single published Hub vehicle")
    args = parser.parse_args()
    work = args.work_dir.resolve()
    if not work.is_dir() or os.stat(work).st_dev == os.stat(Path.home()).st_dev:
        parser.error("--work-dir must be an existing directory on the external work volume")
    if args.car <= 0 or shutil.disk_usage(work).free < 30 * 1024**3:
        parser.error("positive car ID and 30 GiB free on the work volume are required")
    os.umask(0o077)
    with (work / "scorecard.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        engine = build(args.app, work)
        with tempfile.TemporaryDirectory(prefix="scorecard-", dir=work) as directory:
            values = measure(args, engine, Path(directory))
        if values is None:
            return 0
        flags = append(args.output, datetime.now(timezone.utc), values)
        for metric, (hub, direct) in flags.items():
            print(f"{metric}\t{values[metric][0]}\t{values[metric][1]}\t{hub}\t{direct}")
        return 3 if any("regression" in pair for pair in flags.values()) else 0


def interrupt(*_):
    raise KeyboardInterrupt


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, interrupt)
    try:
        raise SystemExit(main())
    except (RunError, OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError, KeyboardInterrupt) as error:
        # Failed JSON parsing or bad input may include secret-bearing data.
        detail = str(error) if isinstance(error, RunError) else type(error).__name__
        print(f"scorecard: {detail}", flush=True)
        raise SystemExit(1) from None
