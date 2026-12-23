# Schema 2.2 and fleet-parity implementation plan

Status: planning only. Nothing in this document is release proof or a claim
that the current schema 2.1 product preserves every TeslaMate field.

## Why schema 2.2 is required

The reviewed TeslaMate loss contract contains 17 field/value domains that the
current pack schema does not preserve directly:

- cars: `display_priority`, `inserted_at`, `updated_at`;
- drives: `start_km`, `end_km`;
- global settings: ten fields;
- `addresses.raw`; and
- state values outside `online`, `offline`, and `asleep`.

Schema 2.1 fingerprints two drive facts, intentionally excludes
`addresses.raw`, and reports the remaining fourteen as unsupported/lost. It
must not be described as all-field TeslaMate preservation.

The 17-domain ledger is also not automatically a complete inventory of every
column ever shipped by TeslaMate. Before any literal “all TeslaMate data” claim,
freeze an upstream-versioned schema inventory and reconcile it with this
contract.

## Recommended architecture

Keep signed per-vehicle histories. Add two new signed concepts rather than
replacing all vehicle lineages with one account-wide lineage:

1. schema-2.2 full/delta vehicle packs; and
2. one complete-only signed fleet root referencing every vehicle head and one
   source-metadata pack.

The fleet root contains:

- source/fleet identity and generation;
- ordered vehicle entries;
- Hub vehicle UUID and source car ID;
- display name and priority;
- the referenced vehicle lineage base/head/sequence/digest; and
- the referenced source-metadata digest.

Publish a new fleet root only when every eligible source car has a valid
referenced lineage. A sequential partial import may remain retryable, but it
must never publish a misleading complete-fleet result.

## Physical schema additions

Per-vehicle packs:

```text
cars.display_priority             INTEGER NOT NULL
cars.source_inserted_at_us        INTEGER NOT NULL
cars.source_updated_at_us         INTEGER NOT NULL
drives.start_km                   REAL NULL
drives.end_km                     REAL NULL
states.state                      bounded exact source text
```

Use microseconds for source timestamps. Preserve unknown state text after
strict UTF-8, length, and control-character validation. Normal app UI maps an
unknown value to a safe Unknown/Unavailable category; analytics must not count
it as online.

The source-metadata pack contains exactly one global settings row, source
provenance, and machine-verifiable field/row receipts. Source URLs are inert
data: `base_url` and `grafana_url` must never become Hub endpoints, links, or
network inputs.

## Product ownership rules

| Source fact | App behavior |
| --- | --- |
| Car priority | Orders onboarding and vehicle picker by priority then source ID |
| Car source timestamps | Diagnostics/provenance only |
| Drive start/end odometer | Visible in drive details when present |
| Length/temperature units | Initial defaults only while the user has not overridden units |
| Pressure unit | Preserve; do not apply until the app owns a real pressure preference |
| Preferred range | Preserve; do not silently reinterpret analytics |
| Language/theme | Preserve but never override iOS/app-owned choices |
| Source URLs | Preserve inertly and never execute/open |
| Unknown state | Preserve exact text; present a safe category and lower confidence |

## `addresses.raw` decision

Two honest policies are possible:

- Privacy-first: retain a canonical semantic-JSON digest and byte count, do not
  copy the payload to the phone, and report 16/17 exact plus one digest-only.
- Full semantic preservation: retain bounded canonical JSON in a private signed
  metadata pack. It remains non-display, non-behavioral, excluded from normal
  exports, and never becomes a URL or network input.

The owner’s explicit ALL-data wording points toward the second policy, but that
choice must be stated in the frozen 2.2 contract. JSONB semantic equality can
be preserved; original whitespace and key order cannot.

## Fleet onboarding contract

Pairing still reuses one Hub bearer and requires no new Tesla API key.

1. Fetch and verify the signed fleet inventory.
2. Display `N vehicles found`, ordered by source priority.
3. Import all N vehicles by default.
4. Let the user select only the initially displayed vehicle; selection must not
   exclude other histories.
5. Stage every referenced lineage and metadata pack into a fresh database.
6. Verify signatures, identities, counts, receipts, and the fleet head.
7. Activate the complete fleet atomically.
8. Preserve the old mirror unchanged on interruption or failure.

Completion requires:

```text
N_source_eligible
= N_signed_fleet_entries
= N_imported_distinct_cars
= N_local_vehicle_lineage_receipts

failed = 0
missing = 0
```

Disabled TeslaMate cars remain included; disabled stops future collection, not
history preservation. The legacy one-vehicle profile upgrades with the same
pairing/bearer identity and receives an Add remaining vehicles path rather than
requiring a new pairing link.

Sequentially invoking the current one-vehicle finalizer is not valid: it
replaces the mirror and loses previously imported cars.

## Compatibility and migration

- Add explicit schema `2.2`; never widen 2.1 layouts in place.
- New clients advertise `2.2, 2.1`.
- Keep existing vehicle/2.1 routes byte-compatible during transition.
- Add a separate fleet capability/endpoint.
- Store schema-keyed lineage variants so 2.1 and 2.2 coexist for one client
  transition.
- New fleet onboarding requires 2.2 and must not silently downgrade.
- App local database moves from v24 to v25 with per-vehicle checkpoints and
  atomic fleet activation.
- Local annotations, costs, overrides, and preferences survive fleet replace.

Current Hub storage has one lineage schema per vehicle. Dual-schema storage is
a prerequisite, not an optional polish item.

## Exact proof denominator

For the scoped reviewed contract:

- reviewed field/value domains: 17;
- privacy-first result: 16 exact, 1 digest-only;
- full semantic raw-address result: 17 exact;
- required field receipt rows: exactly 17.

Prove separately per vehicle: car, completed drives, positions, completed
charging processes, charge samples, referenced addresses, referenced
geofences, states, and completed updates. Open drives, charges, and updates
must be counted explicitly as open/deferred, not omitted from the denominator.
Global settings must prove exactly one source row.

## MyTeslaMate boundary

MTM cannot be given the TeslaMate database denominator. Its API exposes a
different subset over a bounded rolling window. The defensible MTM promise is:

> All supported API-exposed records for every visible vehicle within the
> declared import window, with pagination, time-window, vehicle, and domain
> receipts.

MTM cannot manufacture lifetime states, updates, or fields its API does not
expose. Keep that contract separate from TeslaMate database parity.

## Required focused proof

Hub:

- every reviewed field change affects receipts/fingerprints;
- exact car provenance and drive odometer round trips;
- unknown states survive full and delta packs;
- both raw-address policies are explicit and bounded;
- fleet roots are complete-only for zero, one, multiple, duplicate-priority,
  disabled, and one-failed-car cases;
- 2.1 and 2.2 negotiation remains exact.

App core:

- strict 2.2 physical schema and receipt rejection;
- multi-car staging into one fresh mirror;
- cross-car identity/foreign-key collision rejection;
- interruption/tamper leaves the old mirror intact;
- unknown state is not counted as online;
- v24-to-v25 migration preserves app-owned data.

Swift/onboarding:

- same-bearer legacy-profile fleet upgrade;
- ordered multi-car inventory and import-all default;
- selected initial vehicle does not reduce the imported denominator;
- crash-resume without repeated pairing or duplicate packs;
- exact N/N completion;
- vehicle switching after relaunch;
- source unit defaults respect user overrides;
- source language/theme/URLs are never applied.

Use one compact two-car fixture with duplicate priorities, all 17 domains, an
unknown state, open lifecycle records, and both raw-address policies before
making any live-source parity claim.
