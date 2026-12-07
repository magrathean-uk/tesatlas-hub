#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Fail unless a rendered Compose model keeps the Hub's security and role topology.

  check-docker-compose-render.py            core render:   docker compose config --format json
  check-docker-compose-render.py history    history render: docker compose --profile history config --format json
  check-docker-compose-render.py history-lan   the same with packaging/docker/compose.history-lan.yaml
"""

import json
import sys


mode = sys.argv[1] if len(sys.argv) > 1 else "core"
assert mode in ("core", "history", "history-lan"), mode
model = json.load(sys.stdin)
services = model.get("services")
assert isinstance(services, dict)


def mounts(service):
    return {v["target"]: v for v in service.get("volumes", [])}


def tmpfs_megabytes(service):
    (entry,) = [t for t in service["tmpfs"] if t.startswith("/tmp:")]
    options = dict(o.split("=", 1) for o in entry.split(":", 1)[1].split(",") if "=" in o)
    size = options["size"]
    assert size.endswith("m"), size
    return int(size[:-1])


def secure_runtime(service):
    assert service["user"] == "10001:10001"
    assert service["read_only"] is True
    assert service["cap_drop"] == ["ALL"]
    assert "no-new-privileges:true" in service["security_opt"]
    # The Hub needs about 65 MiB of start-up scratch space; 64m crash-looped.
    assert tmpfs_megabytes(service) >= 128
    # The image user has no home and the root filesystem is read-only.
    assert service["environment"]["HOME"] == "/var/lib/tesatlas-hub"
    machine_id = mounts(service)["/etc/machine-id"]
    assert machine_id["type"] == "bind" and machine_id["read_only"] is True
    # Compose omits create_host_path when it is false: a missing file must fail the
    # start, not become an empty directory named /etc/machine-id.
    assert machine_id.get("bind", {}).get("create_host_path") in (None, False)


def initializer(service, volume):
    assert service.get("entrypoint") == ["/usr/local/libexec/tesatlas-hub-initialize-volume"]
    assert service.get("command") in (None, [])
    assert service["user"] == "0:0"
    assert service["read_only"] is True
    assert service["cap_drop"] == ["ALL"]
    assert service["cap_add"] == ["CHOWN", "FOWNER", "DAC_OVERRIDE"]
    assert service["restart"] == "no"
    assert list(mounts(service)) == ["/var/lib/tesatlas-hub"]
    assert mounts(service)["/var/lib/tesatlas-hub"]["source"] == volume


def completion_ordered(service, name):
    dependency = service.get("depends_on", {}).get(name)
    assert isinstance(dependency, dict)
    assert dependency.get("condition") == "service_completed_successfully"
    assert dependency.get("required", True) is True


core_names = {"hub", "volume-init"}
history_names = {"hub-history", "volume-init-history"}
assert set(services) == (core_names if mode == "core" else core_names | history_names), set(services)

hub = services["hub"]
completion_ordered(hub, "volume-init")
assert services["volume-init"].get("profiles") in (None, [])
initializer(services["volume-init"], "hub-data")
assert model["volumes"]["hub-data"]["name"] == "tesatlas-hub-data"
secure_runtime(hub)
assert hub["ports"] == [
    {"mode": "ingress", "host_ip": "127.0.0.1", "target": 8443, "published": "8443", "protocol": "tcp"}
]
assert mounts(hub)["/var/lib/tesatlas-hub"]["source"] == "hub-data"

if mode != "core":
    history = services["hub-history"]
    completion_ordered(history, "volume-init-history")
    assert services["volume-init-history"].get("profiles") == ["history"]
    assert history.get("profiles") == ["history"]
    initializer(services["volume-init-history"], "hub-history-data")
    assert model["volumes"]["hub-history-data"]["name"] == "tesatlas-hub-history-data"
    secure_runtime(history)
    # Never share a data volume between the two Hub roles.
    assert mounts(history)["/var/lib/tesatlas-hub"]["source"] == "hub-history-data"
    assert "/etc/tesatlas-hub/tls" not in mounts(history)
    config = mounts(history)["/etc/tesatlas-hub/config.toml"]
    assert config["read_only"] is True
    secrets = {s["source"]: s for s in history["secrets"]}
    assert secrets["recorder_password"]["target"] == "recorder-password"
    assert history["healthcheck"]["test"][:2] == ["CMD", "/usr/local/bin/tesatlas-hub"]
    assert history["healthcheck"]["test"][-2:] == ["control", "paired-devices"]
    networks = model["networks"]
    assert networks["recorder"]["external"] is True
    assert "ipv4_address" not in (history["networks"].get("recorder") or {})
    if mode == "history":
        assert set(history["networks"]) == {"api", "recorder"}
        assert history["networks"]["api"]["ipv4_address"]
        assert networks["api"]["name"] == "tesatlas-hub-api"
        (pool,) = networks["api"]["ipam"]["config"]
        assert pool["subnet"]
        (port,) = history["ports"]
        # Published ports are NAT to the bridge address: loopback unless set.
        assert port["target"] == 8443 and port["protocol"] == "tcp"
        assert port["host_ip"] == "127.0.0.1"
    else:
        # LAN overlay: the Hub owns one private address on a macvlan network and
        # publishes nothing; the bridge network is not used.
        assert set(history["networks"]) == {"lan", "recorder"}
        assert history["networks"]["lan"]["ipv4_address"]
        assert not history.get("ports")
        assert networks["lan"]["driver"] == "macvlan"
        assert networks["lan"]["driver_opts"]["parent"]
print("rendered Compose topology passed (%s)" % mode)
