# Owned synthetic Hub fixture

This directory provides a deterministic, private synthetic fixture for native
Hub interoperability checks. It does not collect real telemetry or use Tesla
credentials. Passing the fixture does not establish migration preservation,
packaged client behaviour, sync ingestion correctness, Linux execution, or the
full platform matrix.

The launcher imports the native-evidence helper from
`protocol/conformance/hub_native_evidence.py` in this repository. Run Hub
commands from the Hub root. Build the binary and harness:

```sh
cargo build --locked --bin tesatlas-hub --example interop_fixture --features interop-fixture
```

The fixture's own tests need the same feature, which `cargo test` leaves off:

```sh
cargo test --locked --features interop-fixture --test interop_fixture --example interop_fixture
python3 -B tools/interop/test_fixture.py
```

Create an owner-only (`0600`) JSON config in a private directory. Replace these
paths and the digest with your actual binaries and exported profile;
`output_dir` must not exist:

```json
{
  "binary": "/absolute/build/tesatlas-hub",
  "seed_binary": "/absolute/build/examples/interop_fixture",
  "output_dir": "/private/new-fixture",
  "lifetime_seconds": 3600,
  "native_http": true,
  "profile_id": "hub-http-v1@1.3.0",
  "profile_path": "/absolute/hub/protocol/profiles/hub-http-v1/1.3.0",
  "profile_sha256": "SHA256 of the exact SHA256SUMS file bytes"
}
```

```sh
python3 tools/interop/fixture.py --config /private/config.json
```

The config binds the Hub binary, seed harness, fresh output directory, profile
ID and path, profile checksum, and optional loopback port. The launcher stages
and hashes both executables, creates a supported one-use pairing invitation,
starts the TLS server and writes a private `ready.json` launch record. Wait for
the launcher to print its ready notification before running a reader.

For the full HTTP run, use `"native_http": true` as shown above. Only the
default scenario supports this option. The launcher anchors the two readings
to the current time unless an explicit `current_at_ms` is supplied. It adds
query rows for positions, charges and samples, plus a third car with enough
data to exercise all four 1 MiB page boundaries. One device pairs before that
car exists. A separate device rotates 25 hours in the synthetic past.
The runner checks the resulting grant and grace boundaries on the running Hub.
The extra query rows do not establish a history import or pack equivalence.

Omit `native_http` for the original two-car client scenario, the viewer or the
physical Sync fixture. Use a fresh private output directory per run.

For the default two-car scenario on a Linux release build, set optional
`current_at_ms` to the current Unix time in milliseconds minus 60,000 immediately
before launching. This keeps the first and second synthetic observations within
the real server's freshness window. The second reading is exactly 60 seconds
later. The private scenario file and its checksum cover the selected timestamps.
All historical drive and charge times stay fixed. Omit the key to reproduce the
original dated fixture. Other scenarios reject it.

The seed writes an owner-private marker, `hub/fixture-summary-clock-ms`, in the
fixture root; only a source run in development mode `fixture` reads it, to serve
the current summary at the fixture's own measurement time (the newest seeded
observation), and production never does.

In native HTTP mode the launcher also writes the private
[1.3.0 descriptor](../../protocol/docs/guides/conformance.md) to
`conformance.json`. It holds single-use credentials. Keep it and
`http-inputs.json` in the owner-only run directory. Run the following command
from `protocol/` in another terminal while the launcher is running.

```sh
./conformance/run --profile hub-http-v1@1.3.0 \
  --config /private/new-fixture/conformance.json --timeout-seconds 600 --json
```

Or, from the Hub root, save the redacted `hub-http-v1@1.3.0` summary of a
complete native run:

```sh
python3 tools/interop/smoke.py \
  --descriptor /private/new-fixture/conformance.json \
  --output /private/acceptance.json
```

Each complete run consumes the invitation and changes the scenario. Start a
fresh fixture for another complete run. The launcher stays attached until its
lifetime limit, SIGINT or SIGTERM, then stops only its own child and retains
evidence.

The descriptor's later-observation marker drives the synthetic scenario. The
launcher alone invokes the staged harness. Dynamic-entity checks are available
only with the `interop-fixture` feature and use the exact private fixture root:

```sh
/absolute/build/examples/interop_fixture --expose-dynamic /private/new-fixture
/absolute/build/examples/interop_fixture --retire-dynamic /private/new-fixture
/absolute/build/examples/interop_fixture --restore-dynamic /private/new-fixture
```

A device is granted only the vehicles that are active when its invitation is
claimed. A client that paired before `--expose-dynamic`, or while the dynamic
vehicle was retired, is never granted it and sees a 404 for it, even after
`--restore-dynamic`. Pair the client while the dynamic vehicle is exposed.

Keep invitations, pairing URIs, bearer values, claim secrets, and opaque cursors
out of logs and diagnostics. The `1.3.0` runner checks the descriptor's profile
binding, certificate and optional TLS pin, and `smoke.py` issues a receipt only
for a complete run in which every check passed. Check for 13 offline checks
and 59 native cases. Keep the private launch and stopped records alongside the
receipt for binary identity and process ownership.
