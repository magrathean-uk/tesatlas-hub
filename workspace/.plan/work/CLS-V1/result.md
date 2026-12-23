## RESULT CLS-V1
status: done
summary: r13 rollout hash matches `audit-rollouts-r13.sha256`. The runner flagged 214 records (468 real, 55 unverifiable hits): 211 classed ruled and 3 resolved-safe, giving 240 keys. Keys per ruling: DEC-019 / DEC-020 item 3 111, DEC-020 item 3 78, DEC-019 22, resolved-safe 29. Old dispositions sha256 0a0cea3cb52e09bab166244c0e81a9bee6e75afe63ad85cb9d68b92d61a32b10, new 3185f2ff5f740c4aca5c650fab2c22531c4d32050eb1fcc34669051ac3e53c41. V1.json sha256 5394d62d191b969b8609b44ddeafeecb7b221ebe8f369dd7bc73364d267eae9e. Merged entries 5,788 to 6,028, and a prefix check confirms the existing 5,788 are unchanged.
changes: `M2-prep/dispositions/V1.json` (4,025 to 4,239 records), `M2-prep/part-check-dispositions.json`, runner log dirs; in `.plan/work/CLS-V1/`: `part-check-dispositions.before-r7.json`, `classify7.py`, `build7.py`, `summary.md`
verification: selftest 368 of 368 PASS; audit-only E, K, S, M, V1 and V2 each CLEAN, 0 open
risks: none
questions_for_g: none
