## RESULT REPO-05
status: done
summary: Apache texts now say "Apache License 2.0 text, kept verbatim as a release policy" with no copyright claim, in `imported-apache-license-texts` and `imported-fleet-telemetry-apache-text`. The `edge/LICENSE` entry now quotes only what the file says. The SDK archive has its own entry, id `viewer-bundled-sdk-archive`, class `GENERATED` (the schema has that class).
changes: provenance-manifest.json
verification: verify-provenance.py pass; verify-repository-layout.py pass; verify-name-policy.py --strict pass; verify-own-code.py pass; `git diff --name-only d5ca2ef HEAD` lists only provenance-manifest.json; git status clean. Commit 237fbb6.
risks: Entry `canonical-agpl-text` for the root `LICENSE` (line 112) still has the old "modification is not [permitted]" wording. The brief covered only `edge/LICENSE`, so I left it. It needs the same fix, and `LICENSE` is owner-controlled, though this edit touches only the manifest.
questions_for_g: Should I apply the same wording fix to the root `canonical-agpl-text` entry?

### Findings
- `imported-apache-license-texts` licensing: "Apache License 2.0 text, kept verbatim as a release policy. It is the licence the packages are released under, not Magrathean-authored text."
- `imported-fleet-telemetry-apache-text` licensing: "Apache License 2.0 text, kept verbatim as a release policy; the upstream sidecar is Apache-2.0 and distributors must ship this text."
- `imported-edge-agpl-text` licensing: "GNU Affero General Public License version 3 text. The file states: Copyright (C) 2007 Free Software Foundation, Inc.; everyone is permitted to copy and distribute verbatim copies of this license document, but changing it is not allowed."
- New entry: id `viewer-bundled-sdk-archive`, class `GENERATED`.
  - Origin: the project's own `@teslatlas/sdk`, source commit `2afc5f99ab1a58662570c695618512d4e8e975d8` as recorded in `viewer/artifacts/teslatlas-sdk.json`.
  - Licensing: embeds `package/LICENSE`, the Apache-2.0 text.
  - Treatment: "Preserved as imported; not rebuilt or edited here."
