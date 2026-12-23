#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Regenerate fuzz/seeds/<target>/ for the Hub fuzz harnesses.

Seeds are synthesised from the repository's own fixtures (fixtures/delta-v2, fixtures/lineage_manifest_v2.json,
fixtures/source-corpus) and the wire layout documented in src/api/protocol.rs. No real household or vehicle data.
Deterministic: running it twice gives identical files. The seeds are not tracked (several are binary and the
repository name-policy gate wants a digest pin for every tracked binary), fuzz/build.sh regenerates them.
    python3 -I fuzz/tools/gen_seeds.py [OUTPUT_DIR]      # default: fuzz/seeds, run from anywhere
"""
import hashlib
import hmac
import json
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SEEDS = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "fuzz" / "seeds"
CURSOR_KEY = bytes([0x5A] * 32)  # same constant as fuzz_targets/protocol_manifest.rs
MAX = 60 * 1024


def put(target: str, name: str, data: bytes) -> None:
    assert len(data) < 64 * 1024, (target, name, len(data))
    out = SEEDS / target
    out.mkdir(parents=True, exist_ok=True)
    (out / name).write_bytes(data)


def uuid_bytes(text: str) -> bytes:
    return bytes.fromhex(text.replace("-", ""))


def cursor(proto, schema, installation, account, vehicle, generation, sequence) -> str:
    payload = (
        b"TSPC" + bytes([1])
        + struct.pack(">HHHH", *proto, *schema)
        + uuid_bytes(installation) + uuid_bytes(account) + uuid_bytes(vehicle)
        + struct.pack(">QQ", generation, sequence)
    )
    assert len(payload) == 77
    tag = hmac.new(CURSOR_KEY, payload, hashlib.sha256).digest()
    return f"tsp1.{payload.hex()}.{tag.hex()}"


def main() -> int:
    lineage = json.loads((ROOT / "fixtures/delta-v2/manifest.json").read_text())
    lineage_small = json.loads((ROOT / "fixtures/lineage_manifest_v2.json").read_text())
    base_pack = lineage["base"]["packs"][0]
    inst, acct, veh = lineage["installation_id"], lineage["account_id"], lineage["vehicle_id"]
    seq = base_pack["sequence"]["to_inclusive"]
    cur = cursor((1, 0), (2, 1), inst, acct, veh, 1, seq)

    def j(value) -> bytes:
        return json.dumps(value, indent=2).encode()

    # ---- protocol_manifest: selector byte then JSON ----
    full = {
        "protocol": {"major": 1, "minor": 0},
        "schema": {"major": 2, "minor": 1},
        "installation_id": inst, "account_id": acct, "vehicle_id": veh,
        "generation": 1, "snapshot_id": base_pack["snapshot_id"], "mode": "full_snapshot",
        "base_sequence": seq, "head_sequence": seq, "chunk_count": 1,
        "total_compressed_bytes": base_pack["compressed_bytes"],
        "total_uncompressed_bytes": base_pack["uncompressed_bytes"],
        "total_rows": base_pack["row_count"], "chunks": [base_pack], "terminal_cursor": cur,
    }
    put("protocol_manifest", "000-sync-full", b"\x00" + j(full))
    bad = dict(full, chunk_count=2)
    put("protocol_manifest", "001-sync-bad-count", b"\x00" + j(bad))
    bad = dict(full, terminal_cursor=cur[:-1] + ("0" if cur[-1] != "0" else "1"))
    put("protocol_manifest", "002-sync-bad-tag", b"\x00" + j(bad))
    inc = dict(full, mode="incremental", base_sequence=seq - 1)
    inc["chunks"] = [dict(base_pack, sequence={"from_exclusive": seq - 1, "to_inclusive": seq})]
    put("protocol_manifest", "003-sync-incremental", b"\x00" + j(inc))
    put("protocol_manifest", "004-sync-empty-object", b"\x00{}")
    put("protocol_manifest", "010-lineage-delta-v2", b"\x01" + j(lineage))
    put("protocol_manifest", "011-lineage-small", b"\x01" + j(lineage_small))
    bad = json.loads(json.dumps(lineage))
    bad["base"]["digest"] = bad["base"]["digest"].upper()
    put("protocol_manifest", "012-lineage-uppercase-digest", b"\x01" + j(bad))
    bad = json.loads(json.dumps(lineage))
    bad["generation"] = 0
    put("protocol_manifest", "013-lineage-zero-generation", b"\x01" + j(bad))
    put("protocol_manifest", "020-pack", b"\x02" + j(base_pack))
    bad = dict(base_pack, relative_path="/v1/packs/sha256/../x.sqlite.zst")
    put("protocol_manifest", "021-pack-bad-path", b"\x02" + j(bad))
    bad = dict(base_pack, uncompressed_bytes=base_pack["compressed_bytes"] * 65)
    put("protocol_manifest", "022-pack-expansion", b"\x02" + j(bad))
    bad = dict(base_pack, tables=["car", "car"])
    put("protocol_manifest", "023-pack-duplicate-table", b"\x02" + j(bad))
    put("protocol_manifest", "030-cursor-json", b"\x03" + json.dumps(cur).encode())
    put("protocol_manifest", "031-cursor-claims", b"\x03" + struct.pack("<8x") + uuid_bytes(inst)[::-1]
        + uuid_bytes(acct)[::-1] + uuid_bytes(veh)[::-1] + struct.pack("<QQ", 1, 7))
    put("protocol_manifest", "032-cursor-wrong-prefix", b"\x03" + json.dumps(cur.replace("tsp1", "tsp2", 1)).encode())
    put("protocol_manifest", "040-digest", b"\x04" + base_pack["sha256"].encode())
    put("protocol_manifest", "041-digest-json", b"\x04" + json.dumps(base_pack["sha256"]).encode())

    # ---- transport_pack_verify ----
    # raw mode: selector bit0 clear; (selector >> 1) % 4: 0 -> 1.0, 1 -> 2.0, 2 -> 2.1, 3 -> 2.2.
    packs_dir = ROOT / "fixtures/delta-v2/v1/packs/sha256"
    for index, path in enumerate(sorted(packs_dir.glob("*.sqlite.zst"))):
        raw = path.read_bytes()
        put("transport_pack_verify", f"00{index}-fixture-pack-2.1", bytes([4]) + struct.pack("<I", 61440) + raw)
    first = sorted(packs_dir.glob("*.sqlite.zst"))[0].read_bytes()
    put("transport_pack_verify", "010-fixture-wrong-schema", bytes([6]) + struct.pack("<I", 61440) + first)
    put("transport_pack_verify", "011-fixture-wrong-size", bytes([4]) + struct.pack("<I", 61441) + first)
    put("transport_pack_verify", "012-fixture-truncated", bytes([4]) + struct.pack("<I", 61440) + first[:-5])
    put("transport_pack_verify", "013-fixture-bitflip", bytes([4]) + struct.pack("<I", 61440) + first[:100] + bytes([first[100] ^ 1]) + first[101:])
    put("transport_pack_verify", "014-empty-frame", bytes([4]) + struct.pack("<I", 4096) + bytes.fromhex("28b52ffd00580100"))
    put("transport_pack_verify", "015-zstd-magic-only", bytes([4]) + struct.pack("<I", 4096) + bytes.fromhex("28b52ffd"))
    # built mode: selector bit0 set; bits 3-4 page size code, bits 5-7 compression level, bits 1-2 schema.
    sqlite_like = b"SQLite format 3\0" + bytes(84) + b"tesatlas fixture page body " * 40
    for index, selector in enumerate([1, 3, 5, 7, 0x09, 0x0B, 0x15, 0x2F, 0x41, 0x6D]):
        put("transport_pack_verify", f"02{index}-built-{selector:02x}", bytes([selector]) + sqlite_like * (1 + index % 3))

    # ---- updates_logical: selector then stream ----
    header = b"teslatlas-updates-logical-row-v1\n"

    def row(id_, car, start, end, version):
        out = struct.pack(">ihq", id_, car, start)
        out += b"\x00" if end is None else b"\x01" + struct.pack(">q", end)
        if version is None:
            out += b"\x00"
        else:
            enc = version.encode()
            out += b"\x01" + struct.pack(">I", len(enc)) + enc
        return out

    rows = [
        row(1, -32768, 1000, 2000, "2024.8.9"),
        row(2, -32768, 3000, None, None),
        row(3, -32768, 4000, 5000, ""),
        row(4, -32768, 6000, 7000, "βe\u00e9 \U0001F697"),
    ]
    put("updates_logical", "000-empty-stream", b"\x00" + header)
    put("updates_logical", "001-one-row", b"\x00" + header + rows[0])
    put("updates_logical", "002-four-rows", b"\x00" + header + b"".join(rows))
    put("updates_logical", "003-unsorted", b"\x00" + header + rows[2] + rows[0])
    put("updates_logical", "004-rows-no-header", b"\x01" + b"".join(rows))
    put("updates_logical", "005-bad-tag", b"\x00" + header + rows[0][:14] + b"\x02" + rows[0][15:])
    put("updates_logical", "006-version-overrun", b"\x00" + header + row(9, 1, 1, None, None)[:-1] + b"\x01\xff\xff\xff\xff")
    put("updates_logical", "007-truncated", b"\x00" + header + rows[0][:-3])
    put("updates_logical", "008-bad-utf8", b"\x00" + header + row(9, 1, 1, None, None)[:-1] + b"\x01\x00\x00\x00\x02\xff\xfe")
    put("updates_logical", "010-structured-a", b"\x02" + bytes(range(0, 160)))
    put("updates_logical", "011-structured-b", b"\x03" + hashlib.sha256(b"seed").digest() * 8)
    put("updates_logical", "012-structured-c", b"\x02" + b"".join(rows))

    # ---- text_parsers ----
    fixture = (ROOT / "fixtures/source-corpus/v1/updates-lossless-selected-car.sql").read_bytes()
    put("text_parsers", "000-copy-pinned-fixture", b"\x00" + fixture)
    marker = b"COPY updates (id, car_id, start_date, end_date, version) FROM stdin WITH (FORMAT csv, NULL '\\N');\n"
    body = fixture.split(marker, 1)[1].split(b"\n\\.\n", 1)[0]
    put("text_parsers", "001-copy-rows-envelope", b"\x01" + body)
    put("text_parsers", "002-copy-one-row", b"\x01-1,-32768,2024-05-06 07:08:09.123456,\\N,\"1.2.3\"")
    put("text_parsers", "003-copy-null-start", b"\x01" + b"5,-32768,\\N,\\N,\\N")
    put("text_parsers", "004-copy-infinity", b"\x01" + b"5,-32768,-infinity,infinity,x")
    put("text_parsers", "005-copy-quoted-comma", b"\x01" + b'7,-32768,2000-01-01 00:00:00,2000-01-01 00:00:01,"a,""b"",c"')
    put("text_parsers", "006-copy-wrong-car", b"\x01" + b"7,5,2000-01-01 00:00:00,\\N,\\N")
    put("text_parsers", "007-copy-no-commit", b"\x00" + fixture.replace(b"COMMIT;\n", b""))
    put("text_parsers", "010-fields-simple", b"\x02a,b,\\N,\"c\"\"d\",e\\,f")
    put("text_parsers", "011-fields-unterminated", b"\x02\"abc")
    put("text_parsers", "020-ts-simple", b"\x032024-05-06 07:08:09.123456")
    put("text_parsers", "021-ts-epoch", b"\x032000-01-01 00:00:00")
    put("text_parsers", "022-ts-infinity", b"\x03-infinity")
    put("text_parsers", "023-ts-bad-fraction", b"\x032024-05-06 07:08:09.1234567")
    put("text_parsers", "024-ts-leap", b"\x032024-02-29 23:59:59")
    put("text_parsers", "025-ts-year-max", b"\x032147483647-12-31 23:59:59")
    value = "1700000000000,55,12345.6,80,12,90,1.5,1.5,10,D,200,190,90"
    frame = {"msg_type": "data:update", "tag": "123456789", "value": value}
    put("text_parsers", "030-stream-frame", b"\x04" + json.dumps(frame).encode())
    put("text_parsers", "031-stream-extra-members", b"\x04" + json.dumps(dict(frame, timestamp=1, extra=[1, 2])).encode())
    put("text_parsers", "032-stream-short", b"\x04" + json.dumps(dict(frame, value="1,2,3")).encode())
    put("text_parsers", "033-stream-wrong-type", b"\x04" + json.dumps(dict(frame, msg_type="control:hello")).encode())
    put("text_parsers", "034-stream-bad-numbers", b"\x04" + json.dumps(dict(frame, value="1700000000000,x,,nan,1e999,9,a,b,c,\u00e9,,,")).encode())
    put("text_parsers", "035-stream-empty-shift", b"\x04" + json.dumps(dict(frame, value="1700000000000,1,2,3,4,5,6,7,8,,10,11,12")).encode())
    put("text_parsers", "036-stream-not-object", b"\x04[1,2,3]")
    for index, header in enumerate(["bytes=0-499", "bytes=500-", "bytes=-100", "bytes=0-0", "bytes=9-4",
                                    "bytes=0-1,5-6", "items=0-1", "bytes=+1-2", "bytes= 1-2",
                                    "bytes=18446744073709551615-", "bytes=-0", "bytes="]):
        put("text_parsers", f"04{index:x}-range", b"\x05" + struct.pack("<Q", 1_000_000) + header.encode())
    return 0


if __name__ == "__main__":
    sys.exit(main())
