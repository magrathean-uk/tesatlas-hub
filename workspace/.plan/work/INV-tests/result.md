## RESULT INV-tests
status: done
summary: Test, lint, pre-commit and lab-gate inventory is in place, with no GitHub workflows; hub, app, HA and SDK test frameworks confirmed by config and marker counts. Nothing was run beyond `clean-development doctor` and cheap reads; no suite or build executed.
changes: none
verification: `clean-development doctor` (core ok; warnings only); `ls`/`wc`/`head` reads of scripts/dev, lab tool dirs, configs; rg counts for test markers and scripts; no tests, builds or lint run.
risks: Test counts are raw matches, not de-duplicated, and include helpers and vendor code. Lifecycle registration failure from session start is not visible in `doctor` output.
questions_for_g: Re-register clean-development lifecycle (failed at session start, not shown by doctor)? That is machine configuration, so it needs your call. Doctor cache and dot-folder warnings also need your decision; deletions go through your yes.
### Findings
(see the six groups above: exists, works, broken, dead candidates, contradictions, open questions)
