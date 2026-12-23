# Contributing to the workspace

Choose the affected product before making a change. Each product has its own contribution and licensing rules. This folder holds shared guidance, plans and development helpers. It is part of the Hub repository, whose own [contribution guide](../.github/CONTRIBUTING.md) applies to a pull request.

## Work locally

Read [AGENTS.md](AGENTS.md), the [handover](.plan/STATE.md), the [decisions](.plan/DECISIONS.md), the relevant [plan](.plan/master-plan.md) section and the product’s own instructions. Confirm the checkout in the [environment guide](docs/development/ENVIRONMENT.md). Preserve existing work. Start with focused checks, then cover the acceptance conditions for the change.

## Make the result reviewable

State the behaviour changed, repo@sha, the checks actually run, the exact artefact and target, and the remaining limits. Keep private data out of diffs, logs and screenshots. Do not replace current evidence with a historical receipt or a successful build.

Update the [handover](.plan/STATE.md) with each affected revision and remaining work. Keep dated results reproducible. Check current authority before any external action. Make a short local commit per reviewed batch. Keep signing and distribution separate from local verification. Leave CI workflows, GitHub Releases, pushed tags and publishing machinery unchanged.

## Documentation and rights

Keep product explanations in product documentation and shared operating rules here. Preserve complete legal texts, attribution and earlier grants. Follow [licensing boundaries](docs/licensing.md) when moving material between projects. Security-sensitive reports follow [SECURITY.md](SECURITY.md).
