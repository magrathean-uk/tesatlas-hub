## RESULT M09-T06
status: done
summary: Updated take-over guidance to the repaired behaviour. New head ed8709050715d9ddc139d2f023d8e0a29d90ee11. Worktree clean.
changes: docs/architecture/security-model.md, docs/operations/collection-windows.md, docs/guides/collection-paths.md, docs/releases/migration.md, docs/releases/changelog.md
verification: Final-commit PASS: verify-name-policy.py --strict ("uncovered": 0), verify-repository-layout.py, verify-provenance.py, acceptance verify search (no matches), obsolete car wording search (no matches), git diff --check.
risks: none
questions_for_g: none
### Findings
Items 1 to 6 are documented in docs/releases/migration.md under:
1. Car setup and import-first refusal: “Import using the Mac app”; “Command-line take-over”.
2. Already stopped source and continued stop: “Before you start”.
3. Ordinary sign-in fallback without restart: “If the take-over cannot finish”.
4. Safe repeats and different-login refusal: “If the take-over cannot finish”; “Command-line take-over”.
5. Four refresh states and return advice: “Going back to the source application”.
6. Resume without re-importing and password re-entry: “Resuming after an interruption”.
Fleet sections and naming exceptions are unchanged.
