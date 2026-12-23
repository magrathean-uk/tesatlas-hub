# Versioning, discovery, and capabilities

This document defines how the retained contracts identify and version
themselves: the current-Hub HTTP profile `hub-http-v1@1.3.0` (with its retained predecessor `1.2.0` and the
additive `1.4.0`) and the Hub sync profiles `hub-sync-v1@1.3.0` through `1.9.0`. The earlier `hub-http-v1` `1.0.0`
and `1.1.0` profiles, the earlier sync profiles and the root `tesatlas-v1`
contract with its version-negotiation headers were retired and are no longer in
this package. See [`current-hub.md`](current-hub.md) and
[`hub-sync.md`](hub-sync.md).

## Discovery

A Hub publishes `GET /.well-known/teslatlas-hub` over HTTPS and returns the
document defined by `profiles/hub-http-v1/1.3.0/discovery.schema.json` as
`application/json`. The document is public metadata: it contains a stable Hub
identity, protocol support, the `profile` identity the Hub is held to,
capabilities, and attributions. It must not contain credentials, provider
tokens, vehicle identifiers, VINs, or user data.

The advertised `profile` member is the profile identity, for example
`hub-http-v1@1.3.0`. A client binds its expectations to that identity and not
to the Hub's product version: the `version` member is the product version and
is not a wire revision.

`teslatlas-hub` is the protocol's well-known suffix. It is not represented as
an IANA registration by this repository. General Internet deployment must
complete the RFC 8615 registration process; private and development deployments
use this specification as the suffix definition.

## What a current Hub serves

Discovery names `hub-http-v1@1.3.0` only. A client selects every other revision
with a header that it sends exactly once: `x-teslatlas-http-profile` for HTTP and
`x-teslatlas-sync-profile` for sync. A sync manifest request also sends
`x-teslatlas-supported-schemas: 2.1,2.2`.

| Profile | Selected on | Served |
| --- | --- | --- |
| `hub-http-v1@1.3.0` | nothing to select | Always |
| `hub-http-v1@1.4.0` | the drives list and a single drive | Always; adds `elevation_coverage` |
| `hub-sync-v1@1.3.0` | manifest | The legacy and lineage 2.1 path |
| `hub-sync-v1@1.4.0` | manifest | PhysicalV3 checkpoints and changed sets, for a vehicle with a published physical head |
| `hub-sync-v1@1.5.0` | manifest | The live overlay, while the Hub refreshes its history from a saved source |
| `hub-sync-v1@1.6.0` | discovery | The pack bundle route, named by `sync.pack_bundle` |
| `hub-sync-v1@1.7.0` | discovery | The live wait route, named by `sync.live_wait`; includes `1.6.0` |
| `hub-sync-v1@1.8.0` | manifest | Refused for every history that holds more than the three root rows, so a client does not select it |
| `hub-sync-v1@1.9.0` | manifest | Stable chunks, once the Hub has built them for the head |

A manifest selector that the Hub cannot serve gets an empty `406`. The patch
revisions correct a profile and have no selector of their own. The profile files
of sync `1.5.0` to `1.9.0` carry the status `candidate`: it records that client
acceptance is open, not that no Hub serves them. [`hub-sync.md`](hub-sync.md)
describes selection and fallback.

## Protocol versions

The protocol uses semantic versions `MAJOR.MINOR.PATCH`.

- A major version may remove or incompatibly change wire behaviour.
- A minor version only adds optional capabilities, fields, resources, or
  stricter server guarantees. Existing fields retain their meaning.
- A patch version clarifies text or fixes a contract defect without changing a
  valid request or response.

The [HTTP readiness correction](current-hub.md#readiness-correction)
`hub-http-v1@1.3.1` records a reason already emitted on `GET /readyz`.
It pins the 1.3.0 manifest and supplies a replacement readiness schema,
status-specific OpenAPI responses and test vectors. Use the existing 1.3.0
discovery identity and runner. No additional wire selector is required.

The served current-Hub HTTP profile is `hub-http-v1@1.3.0`. HTTP `1.2.0` is
retired as an advertised revision; its frozen bytes and aliases are retained.
Its additive policy is
part of the profile: clients ignore unknown object fields and unknown
capability tokens, and servers may add optional fields and tokens within 1.x.
Adding an optional field, token or route is a new minor profile. Removing or
retyping a field, changing an enum value, or changing a route's status set is a
new major profile.

A profile is a directory, and its identity is bound to the bytes of that
directory by its `SHA256SUMS` file. The checksum file lists exactly the files of
the profile, and the profile's generator and the conformance runner both refuse
a directory whose files differ from it. A changed byte is therefore a new
profile, never a silent edit of an existing one. Distribute and bind the
complete directory.

The Hub sync profiles follow the same rule and are each bound by their own
`SHA256SUMS`: served `hub-sync-v1@1.3.0` defines changes-since, no-op, key discovery
and signed prepared map months, served `hub-sync-v1@1.4.0` adds schema 2.2 PhysicalV3
changed sets and typed delta packs, and the candidates add a live overlay (`1.5.0`),
a pack bundle (`1.6.0`), a live wait (`1.7.0`) and stable chunks (`1.8.0`, `1.9.0`). These are protocol profiles, not claims that a particular Hub
or SDK release has shipped.

The [1.3.1 correction](hub-sync.md#standalone-get-no-op-state) describes
the existing schema 2.2 GET no-op state. Distribute it alongside the digest-bound
1.3.0 directory. Keep the 1.3.0 wire selector and POST receipt unchanged.

## Capabilities

Clients use only capabilities advertised by discovery. A capability token
matches `^[a-z0-9.]{1,64}$`, and a Hub advertises a token only when it serves
the routes behind it. Capability tokens are additive within a major profile
version.

Two tokens are outside that pattern because they contain an underscore:
`sync.pack_bundle` and `sync.live_wait`. A Hub names them only in the discovery
document of a request that selects `hub-sync-v1@1.6.0` or `1.7.0`, so a client that
selects either must accept underscores. See
[Checking discovery with a Sync selector](hub-sync.md#checking-discovery-with-a-sync-selector).

Unknown fields and unknown capabilities are ignored unless a schema explicitly
forbids them.

## Deprecation and removal

A stable capability, route or field is removed only by a new major profile;
until then it keeps its meaning. A profile retired from this package is deleted
from it. Text that still names a retired identity either records the
predecessor of a retained, digest-bound profile or states that the identity was
retired.

## Normative references

- RFC 8615, Well-Known Uniform Resource Identifiers
- Semantic Versioning 2.0.0
