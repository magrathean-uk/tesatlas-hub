# M08-T37 repair (the one repair round after the Tier A review)

Same worktree and branch (task/M08-T37-t37, now at 3305c522). Read DAY-RULES.md (lane label
tesatlas-M08-T37; all rules apply) and the original brief .plan/work/briefs/M08-T37-start.md.

Fix the three findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T37/findings.md:
1. Only Wake, Flash Lights and Honk Horn may execute (DEC-248). Enforce the allowlist at the
   service execution boundary (fleet_setup.rs Legacy executor) as well as at CLI admission and
   the socket; every other action gets a fixed refusal line. Fix the test that expects ten
   actions and docs/guides/cli.md.
2. Never let a provider response reach output unscrubbed: restrict the returned wake state to
   known safe values (or scrub it with ProviderSecrets as the vehicle-state read does). Add a
   test with a synthetic reflected token.
3. A sent command whose response is lost must not be reported as a rejection: report it as
   unknown/possibly sent, with the receipt saying so.

Develop with cargo check; then through the lane: clippy -D warnings, the focused tests the
review names plus cli_admission, the four gates. Commit with pathspecs; update notes.md; RESULT.
No Tesla traffic, no `security`, never cargo fmt.
