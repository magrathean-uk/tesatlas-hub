# Tesatlas programme workspace

This folder stores programme decisions, plans and shared documentation. It is part of the public Hub repository, whose root is one level up. The App is a separate private repository. In these documents, `hub/` means the repository root and `app/` means a private App checkout, which is not here. Identify the repository that owns a change before editing it.

Everything here is public. Never add credentials, host names, account names, private addresses, vehicle data, private App material or unpublished security findings. Keep the placeholders in angle brackets: do not restore or guess the values behind them. Lab images, device records and build caches stay outside every repository.

Start here, in this order: the [handover](.plan/STATE.md) for the current state and revisions, the [plan](.plan/master-plan.md) for the order of work, and the [decisions](.plan/DECISIONS.md) for the rulings in force, the open holds and what is reserved for the owner.

## Rules that a task must not break

- **Do not open, copy, translate or adapt TeslaMate source, in any language.** The Hub is the owner's own work. TeslaMate's documented behaviour, its database schema and its public interfaces are fair inputs. `scripts/verify-own-code.py` finds attribution markers only, so it cannot show that somebody read the source.
- **Send no vehicle command and open no public listener.** TeslaMate stays the only recorder and the refresh owner until the owner approves a switch.
- **Describe a drive or a charge by a record number or a count**, never by its real time, date or place. Refer to servers by their role.

## How to work

- For an interface change, name the producer, consumer and fixture that establishes compatibility. Use synthetic data. Preserve existing behaviour in parked components unless the task explicitly changes it.
- For implementation checks, use the test entry point of the repository that owns the code. For a documentation change, check the referenced path and revision in each affected repository, and record each revision separately at handover. Scope independent review to a frozen change.
- A successful fixture run does not establish deployment or device acceptance. Keep account selection, production actions and distribution outside project instructions.
- Files in `.plan/work/`, `ideas/` and `archive/` folders are dated records. The fifteen `AGENTS.md` files inside the archives are records too: their scope, models and permissions no longer apply.
- The scripts in `scripts/dev` work on the Hub checkout you stand in; `merge-gate.sh app` needs the App checkout named with `-C`.
- App skills are kept with the App. Follow the App's guidance when using them.

## Done

The checks for the change have passed and are reported with the exact revision. [STATE.md](.plan/STATE.md) names the new revision and what remains, a new ruling is in [DECISIONS.md](.plan/DECISIONS.md), and a page that the change made wrong is corrected in the same change.
