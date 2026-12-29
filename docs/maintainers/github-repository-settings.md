# GitHub repository settings

GitHub is source storage for Tesatlas Hub. Do not add build, test, release or
security automation without an explicit owner request. Current distribution is
source-only; existing tags are historical snapshots. See
[Source publishing and local builds](../releases/releasing.md).

## Repository presentation

The landing page is `.github/README.md`, also referenced by `Cargo.toml`.
Keep documentation under `docs/` and preserve `CITATION.cff` for citation metadata.
The layout gate forbids tracked root Markdown and tool-specific configuration.
Local agent guidance is separate from tracked public documentation.

A suitable About description is:

> Self-hosted vehicle telemetry collector and local Tesatlas sync hub, written in Rust.

Website: [magrathean.uk/solutions/tesatlas](https://magrathean.uk/solutions/tesatlas/).
Suggested topics: `vehicle-telemetry`, `self-hosted`, `rust`, `sqlite`, `data-import`,
`docker`, `debian`.

## Review remote settings separately

Check the live repository before stating which controls are enabled. Source files
do not establish private vulnerability reporting, branch protection, required reviews,
secret scanning, dependency alerts or merge settings. Do not advertise automated
checks when validation was performed locally.

`CODEOWNERS` identifies review ownership. The contribution and security policies
supply the rights process and private reporting route. Keep executed agreements,
signatures and identity records outside the public repository.

Keep private vulnerability reporting switched on. The security policy sends
reporters to its **Report a vulnerability** button.

Changes to remote settings, tags or publication require a separate authorised
operation. Documentation changes do not apply them.
