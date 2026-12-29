# Tesatlas programme workspace

This folder holds the programme's plans, decisions and shared documents for the Tesatlas Hub, its packages and the App. It is not product documentation and is not part of any build, package or release. To work without it, see [Check out the product files only](../docs/guides/build-from-source.md#check-out-the-product-files-only).

It was moved here in December 2026 from a separate private repository. Its older Git history is not included. Private values were replaced with placeholders such as `<build-host>`, so some links, paths and scripts no longer work as written.

Start here:

1. [Handover](.plan/STATE.md): the state on 25 December 2026.
2. [Master plan](.plan/master-plan.md) and [architecture](.plan/ARCHITECTURE.md): the current work and the product contract.
3. [Decisions](.plan/DECISIONS.md): the rulings in force, the open holds and what is reserved for the owner.
4. [Release sequence](.plan/roadmap-20261217.md), [milestones](.plan/milestones/) and [backlog](.plan/BACKLOG.md): dated, each with a note on what still applies.
5. [Shared documents](docs/development/), [ideas](ideas/README.md) and [scripts](scripts/).

The maintained source is this repository, one level up, and the private App. In older documents `hub/` and `app/` mean those two. The former separate repositories for Compute, Edge, Home Assistant, Protocol, the SDKs and the Viewer are not needed: what is still maintained lives in the package folders of this repository.

Task folders in `.plan/work/` and everything under an `archive/` folder are dated records, not instructions. For the Hub itself, read the [Hub documentation](../docs/index.md).
