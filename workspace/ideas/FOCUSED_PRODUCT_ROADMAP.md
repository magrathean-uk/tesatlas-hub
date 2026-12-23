# Focused product roadmap

## Decision

Keep and explore seven HM-inspired product directions only. Build them from
Teslatlas facts, never HM implementation:

1. Trust-labelled Rewind.
2. Charging habits with up to five saved places.
3. Deep session explorer.
4. Conditions explorer.
5. Journey Albums as visual production: PDF, charts, maps, and share cards.
6. Metric-coloured replay.
7. Read-only Shortcut polish — real actions in Apple’s Shortcuts app.

Feature work proceeds from the owner's app-only checkpoint. It consumes current
local-mirror facts and must not change Hub source, protocol, schema, or tokens.

## One product, one factual spine

```mermaid
flowchart LR
    source["Existing read-only source history"] --> mirror["Verified local mirror"]
    mirror --> facts["Versioned local facts"]
    facts --> rewind["Trust-labelled Rewind"]
    facts --> habits["Charging habits"]
    facts --> session["Deep session explorer"]
    facts --> conditions["Conditions explorer"]
    facts --> albums["Journey Albums + PDF"]
    facts --> replay["Metric-coloured replay"]
    facts --> shortcuts["Shortcuts app actions"]
```

Every displayed result carries `source`, `vehicle`, `period`, `generation`,
and an availability state: exact, derived, partial, unavailable, or stale.
Unknown is never zero.

## The selected work

| Feature | First useful release | Essential proof |
|---|---|---|
| Trust-labelled Rewind | One private monthly/yearly story. | Same mirror generation gives the same cards and a visible coverage receipt. |
| Charging habits | AC/DC mix, SoC/time patterns, top places, known-cost coverage. | No mixed currency; every total declares session and cost coverage. |
| Deep session explorer | One coherent drive/charge detail path. | Every chart/map gap is visible; all notable facts link to their input session. |
| Conditions explorer | Speed × temperature heatmap and repeated-route comparisons. | Cohort-size and quality gates suppress weak claims. |
| Journey Albums | User-selected drives/charges, visuals, local PDF export. | Album never changes imported history; PDF has an explicit redaction preview. |
| Metric-coloured replay | Route / speed / power / elevation toggle. | Missing/generated samples render as neutral broken segments. |
| Shortcuts app polish | Query local history and current cache safely. | Results name the source/car and data age; no wake, command, or secret exposure. |

## 1. Trust-labelled Rewind

Make a factual period story, not a vanity slideshow. It includes:

- car and inclusive period;
- mirror generation, calculation time, input/exclusion counts;
- distance, drive count, active days, and longest drive;
- energy/efficiency with quality state;
- charging energy, AC/DC mix, known cost plus coverage;
- favourite saved place/charger only after privacy filtering;
- one conditions fact only if its evidence gate passes;
- a redacted local share image after user confirmation.

HM evidence establishes period-based Rewind and its product fields, not an
implementation: periods and slide categories (`hm/recovered/main_reflection_types.swift`, former lines 5473–5506)
and the claimed aggregates (former lines 5508–5642).
Teslatlas already owns signed completed history and a quality-aware local
presentation layer. The cleanroom rule: calculate once from the mirror,
version the formula, and display the receipt.

## 2. Charging habits and five saved places

The question is: **where, when, how, and how confidently did charging happen?**

### Saved place model

Allow **at most five** saved places per `(source, vehicle)`, using `Home`,
`Work`, `School`, or custom presets in any mix. A place is a local privacy and
charging classification rule, not an imported TeslaMate edit.

| Field | Rule |
|---|---|
| Identity | Random local ID; scoped to source + vehicle. |
| Name/kind | Home, Work, School, or custom; user editable. |
| Geometry | Local encrypted centre + radius; validate 25–5,000 m. |
| Classification | Charge is assigned only when its recorded position falls inside. |
| Privacy | Every label is private by default; a custom label may itself contain an address and needs explicit per-field export approval. |
| Overlap | Ask user to resolve. Never silently choose the nearest place. |
| Deletion | Removes the local rule only; history becomes unassigned, not rewritten. |

The habits screen has AC/DC energy/time/session count, start/end SoC histogram,
time-of-week heatmap, top places by visits/energy/known spend, and monthly
known-cost coverage. It never combines currencies or treats a manual override
as a source invoice.

```mermaid
flowchart TD
    raw["Completed charge sessions"] --> local["Local charge aggregate"]
    places["Up to 5 local saved places"] --> classify["Opt-in place classification"]
    local --> classify
    classify --> mix["AC / DC mix"]
    classify --> pattern["SoC and time pattern"]
    classify --> placeRank["Visits / energy / known spend"]
    local --> cost["Known cost + coverage"]
    cost --> complete{"Coverage complete?"}
    complete -- yes --> total["Total and rate"]
    complete -- no --> honest["Known value + denominator"]
```

## 3. Deep session explorer

Make the existing drive, charge, route, replay, and telemetry foundations feel
like one tool:

1. list and compact factual summary;
2. route with explicit sampling breaks;
3. replay and time-aligned telemetry;
4. charge curve / SoC / power / temperature;
5. provenance-linked fact cards.

No hidden interpolation across a long sample gap. No false conclusion from a
missing sample. The current local mirror schema already stores drives,
positions, charges, and charge samples, but the snapshot contract must expose
them without collapsing nulls: [local schema](../app/teslatlas-core/src/db/schema/current_schema_base.rs).

## 4. Conditions explorer

Promote Teslatlas’s existing quality-aware Efficiency Lab into a clear answer:
“under which conditions did consumption change?”

- speed × temperature heatmap;
- grade as a disclosed distance-weighted dimension;
- repeated-route comparison with source sessions;
- deterministic observations only when sample, distance, and confidence gates
  pass.

This deliberately excludes an opaque personal score and remote AI dependency.
HM’s recovered types indicate a temperature/speed analytics surface; Teslatlas
already has the more important part: quality-aware data handling.

## 5. Journey Albums = visual production

An Album is local user context: selected drives, optional charges, title, notes,
tags, and a visual treatment. It is not a replacement source of truth.

### Outputs

| Output | Use | Default privacy |
|---|---|---|
| Album canvas | Edit/review on device. | Exact route/address visible only in-app. |
| Share card | One redacted image per chosen story card. | No exact route/address. |
| PDF report | Durable printable journey story with charts and captions. | Redaction preview required. |
| Data receipt | JSON/CSV-style attached evidence summary. | IDs, coverage, formulas; no credentials. |

### PDF production pipeline

Use native vector/text PDF rendering for narrative/charts and a deterministic
route silhouette. Do not fetch map tiles while exporting. A user-selected local
image is included only after re-encoding and metadata stripping.
[`UIGraphicsPDFRenderer`](https://developer.apple.com/documentation/uikit/uigraphicspdfrenderer)
is the rendering primitive; [`PDFKit`](https://developer.apple.com/documentation/pdfkit)
handles preview, search, and later annotation. No cloud render path.

```mermaid
flowchart LR
    selection["Album selection"] --> freeze["Freeze mirror generation + redaction policy"]
    freeze --> facts["Deterministic aggregates + chart series"]
    facts --> compose["PDF page compositor"]
    compose --> preview["On-device PDF preview"]
    preview --> approve{"User approves redaction?"}
    approve -- no --> policy["Adjust redaction"]
    policy --> freeze
    approve -- yes --> share["Share / save PDF"]
    facts --> receipt["Evidence receipt"]
```

Suggested PDF pages: cover/route, timeline, distance/energy chart, charge
timeline and costs, conditions comparison, user notes/photos if chosen, and
the final data receipt. Attach `source`, `vehicle`, period, mirror generation,
formula versions, coverage denominators, and redaction mode. A changed mirror
generation produces a new report; an old report remains reproducible.

## 6. Metric-coloured replay

One selector: `route`, `speed`, `power`, or `elevation`.

- exact sample → coloured segment;
- gap/generated/uncertain sample → neutral broken segment;
- tap → replay time and chart cursor;
- bounded sample count → respects current map work governor.

HM offers a useful interaction pattern with speed/power/elevation variants;
Teslatlas already has a replay model and route foundations. Reimplement the
interaction with its own visuals and local data contract.

## 7. Read-only Shortcuts app polish

Yes: this means actions in Apple’s **Shortcuts app**, built with the existing
App Intents stack — not deep links and not a background remote-control API.

First actions:

1. Last drive summary.
2. Last charge summary.
3. Find drives/charges by date range.
4. Charging habit summary for a saved place.
5. Rewind summary for a chosen period.

Each action selects a `source + vehicle`, reports data age/coverage, and reads
only the verified local mirror/cache. Location requires foreground confirmation.
No lock, climate, wake, drive, or other command action belongs here. Apple’s
[App Intents framework](https://developer.apple.com/documentation/appintents)
is the platform integration point.

## App-only build order

```mermaid
flowchart TD
    gate["App checkpoint + Luna/max + baseline"] --> facts["Snapshot-scoped facts + private vault"]
    facts --> session["Deep session explorer"]
    facts --> conditions["Conditions explorer"]
    session --> replay["Metric-coloured replay"]
    facts --> habits["Charging habits + saved places"]
    facts --> rewind["Trust-labelled Rewind"]
    habits --> shortcuts["Shortcuts app polish"]
    rewind --> shortcuts
    session --> albums["Journey Albums + PDF"]
    conditions --> albums
    replay --> albums
```

## Evidence → finding → path

| Evidence | Finding | Cleanroom path |
|---|---|---|
| HM Rewind metadata lists period, slide, drive, charging, place, and monthly fields. | A period story is a coherent product shape. | Trust-labelled Rewind with receipt and redaction. |
| The current local mirror stores completed drive/position/charge data. | P0 analytics need no new remote API. | Calculate locally from one snapshot-scoped fact bundle. |
| HM App Intents expose structured drive/charge questions. | Shortcuts are useful for bounded read-only questions. | Extend existing App Intents, with freshness and source scope. |
| Apple provides native PDF rendering and PDF preview APIs. | PDF production can stay on device. | Vector-first PDF compositor with redaction preview. |

## Non-negotiables

- No HM code, strings, layouts, client API, or binary-derived algorithm.
- No Hub source, protocol, schema, endpoint, token, or signing change.
- No hidden location/address in an image, PDF, notification, or Shortcut.
- No mutation of imported facts by saved places, albums, or annotations.
- No new cloud dependence for analytics or visual production.
