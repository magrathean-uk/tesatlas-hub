# Addresses to update before the next release

Every address in this repository that points to the product site must use its
present form before the next release. The product page is
`https://magrathean.uk/solutions/tesatlas/`. The addresses below were checked on
23 December 2026.

| Former | Current |
| --- | --- |
| `https://teslatlas.eu/` | `https://magrathean.uk/solutions/tesatlas/` |
| `https://teslatlas.eu/privacy/`, for the Hub | `https://magrathean.uk/solutions/tesatlas/hub/privacy/` |
| `https://teslatlas.eu/privacy/`, for the App | `https://magrathean.uk/solutions/tesatlas/app/privacy/` |
| `https://teslatlas.eu/terms/`, for the App | `https://magrathean.uk/solutions/tesatlas/app/terms/` |

## Still to do

- `docs/legal/privacy.md`, line 26: the privacy notice link. The Mac build copies
  this page into the app. It is legal text, so the owner approves the change.

Delete this file when that link is updated, together with its entries in
`provenance-manifest.json` and `scripts/verify-repository-layout.py`.

## Leave as they are

- `docs/legal/changelog.md`: a dated record.
- `scripts/fleet-telemetry-evidence.py` and `scripts/go-proxy-evidence.py`: SPDX
  document namespaces. They are identifiers, not links, and changing them is a
  separate decision.
