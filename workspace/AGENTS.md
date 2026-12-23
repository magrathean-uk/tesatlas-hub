# Tesatlas programme workspace

This folder stores programme decisions, plans and shared documentation. It is part of the public Hub repository, whose root is one level up. The App is a separate private repository. In these documents, `hub/` means the repository root and `app/` means a private App checkout, which is not here. Identify the repository that owns a change before editing it.

Everything here is public. Never add credentials, host names, account names, private addresses, vehicle data, private App material or unpublished security findings. Keep the placeholders in angle brackets: do not restore or guess the values behind them. Lab images, device records and build caches stay outside every repository.

The programme's rules apply as follows:

- For an interface change, name the producer, consumer and fixture that establishes compatibility. Use synthetic data. Preserve existing behaviour in parked components unless the task explicitly changes it.
- For implementation checks, use the test entry point of the repository that owns the code. For a documentation change, check the referenced path and revision in each affected repository, and record each revision separately at handover. Scope independent review to a frozen change.
- A successful fixture run does not establish deployment or device acceptance. Keep account selection, production actions and distribution outside project instructions.
- Files in `.plan/work/` and in `archive/` folders are dated records. The `AGENTS.md` files inside archives are records too, not instructions.
- The scripts were written for the old workspace layout, with `app/` and `hub/` inside it. Check their paths before running one.
- App skills are kept with the App. Follow the App's guidance when using them.
