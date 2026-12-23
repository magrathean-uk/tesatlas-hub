## RESULT INV-hub-secrets
status: done
summary: Both gitleaks scans (HEAD 734fc0a, --redact) found no real credential. History gave 35 findings and the working tree gave 24.
summary: One item is uncertain: a self-signed loopback test key in the SDK fixtures.
summary: Notes are in .plan/work/INV-hub-secrets/notes.md. Redacted JSON reports sit beside it: git-history.json and worktree.json.
changes: none in the repo. Files written only under .plan/work/INV-hub-secrets/: git-history.json, worktree.json, notes.md.
verification: gitleaks detect --redact --no-banner (35 leaks, 483 commits scanned); gitleaks detect --no-git --redact --no-banner (24 leaks); git branch -r --contains for 5 commits; openssl key/cert match check (pass).
risks: 8 of 491 commits are not in the scanned count, reason unchecked.
risks: Nothing outside this repo was checked for trusting localhost-cert.pem.
questions_for_g: none
### Findings
No real credential in either scan. Counts per class (history / working tree):
- real credential 0 / 0
- test fixture 7 / 3
- documentation example 0 / 0
- generated hash or id 24 / 18
- raw diagnostic or phone data 0 / 0
- false positive 4 / 3
- Totals: 35 / 24.
- Hashes and ids are `*_sha256`, `key_set_id` and schema or openapi digest fields in protocol/profiles/hub-sync-v1, protocol/docs/development, sdk-typescript/protocol/lock.json and archived review JSON.
- Test fixtures are dummy strings at protocol/tests/test_fixtures.py:168,174, accessToken placeholders at src/application/main/tests.rs:2007,2013 (src/main.rs:4572,4578 in older commits), and the PEM below.
- False positives: scripts/test_finalize_container_runtime_evidence.py:207 writes only a `BEGIN PRIVATE KEY` header with no key body; GOAL_PROMPT.md:13, PLAN.md:139 and PROGRESS.md:3 are prose.
Uncertain list, one item:
- File: sdk-typescript/tests/fixtures/tls/localhost-key.pem:1, rule private-key, first commit d9b204721 (2026-09-19).
- Remote: on origin/main only, not on origin/security-review.
- Evidence it is a test key: README.md:3 in the same directory says it is a loopback unit-test input only. The cert is CN=localhost, SAN localhost and 127.0.0.1, and the key matches it (hash compare, key not printed). Only a *.test.ts file references the path (inferred: nothing shipped uses it).
- It unlocks impersonating localhost in SDK unit tests, and nothing else unless some store trusts that cert (not determinable from the repo).
- Recommended action: allowlist the path in a gitleaks config. No rotation and no removal. If anything outside the repo trusts localhost-cert.pem, regenerate the pair and remove that trust.
- Unknown: whether a global pre-commit config already allowlists it (hook not inspected). Fingerprint-grep the other Teslatlas repos and lab trust stores to settle the trust question.
- Other recommendation: add one path or regex allowlist for the sha256 and key_set_id fields (24 / 18 findings) so future scans stay readable.
