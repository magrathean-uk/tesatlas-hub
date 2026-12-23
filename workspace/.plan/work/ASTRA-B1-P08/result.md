## RESULT ASTRA-B1-P08
status: done
summary: All three PRs land. #27 and #43 fix real defects that are still on main at 259bf7dd: nothing under src/api, Cargo.toml or Cargo.lock changed after deb0b194. #41 is accurate docs. Issue #10 is fixed by #43 before the install on the owner's Mac; #29 is a docs fix before 1.0; #16 goes to the backlog; #35 is not a defect. The three owner questions are already answered: two are rules the lead sets, and the third (trimming public fields later) is the owner's privacy call.
changes: .plan/work/ASTRA-INTAKE/b1/part-08.md (workspace plan, 67 lines); .plan/work/ASTRA-B1-P08/progress.md
verification: none (read-only; code reading only; cited lines at deb0b194 spot-checked)
risks: #27 adds one fresh read-only SQLite open per 64 KiB frame, at most 256 per 16 MiB physical pack; time a full pack download on the Mac. #43 closes idle HTTP/1 connections after 30 s and pings idle HTTP/2 connections; check the phone, the Mac app and the serving check after idle on the Mac. #43 conflicts lightly with task/M08-T22-serve-start-check in serve_with_cursor_key_at, so rebuild after the merge.
questions_for_g: none
### Findings
| PR | Severity (label / mine) | Verdict | Reason |
|---|---|---|---|
| #27 | high / medium | land | A pack download keeps going after its bearer is revoked (src/api/server.rs:2664-2707). The fix checks the bearer again before each frame and stops the download on refusal; cost is bounded. |
| #43 | high / medium | land | None of the four listeners had an HTTP/1 header deadline or a connection cap (src/api/server.rs:1240-1313; hyper's deadline needs a timer). The fix arms hyper's own 30 s deadline, adds HTTP/2 keep-alive pings and caps each listener at 128 connections. |
| #41 | low / low | land | Docs only, and accurate against src/api/server.rs:493-527 and 899-904. It has no PROOFS line because prove.sh takes only lib, bin, test or appkit specs; it lands on the gates alone. |
Issues: #10 fix before the owner's Mac install, through #43 (severity is medium, not high). #16 backlog: the secret is 256 bits, and a limiter would let any LAN peer block pairing. #29 fix before 1.0 (docs/guides/configuration.md:80-81). #35 not a defect; kept as a backlog proposal.
PROOFS
27 a32a85242e6c9d67d3429d7338dc81702fd24d8b b9d00c2148b1e2fca29ed119ac14e3f5722604bc lib=pack_stream_stops_when_its_bearer_loses_access lib=verified_pack_body_preserves_selected_bytes lib=stalled_pack_body_releases_global_and_device_slots lib=tls_router_requires_a_paired_device_and_claims_once
43 42be3300dd1db6eee0308198ba591f938ea9292a fcee8b7c4eb5d34642fce3ac8199b1e8c3c06711 lib=http_connection_policy_ lib=tls_router_requires_a_paired_device_and_claims_once lib=fleet_telemetry_ingress_is_token_gated_and_separately_bounded lib=exposes_health_and_capabilities
