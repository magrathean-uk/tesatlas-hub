## RESULT REV-M01-T08
status: done
summary: verdict: changes-required
  reviewed: part-check.sh 7b6e535f922a
  Snapshot repair holds; case-sensitive path-argument gaps remain.
changes: none
verification: PASS - all three hashes, bash -n, C1-C3 reruns against both versions, snapshot probes and lowercase controls. BLOCKED - selftest at mktemp.
risks: Sandbox denied $TMPDIR writes, leaving selftest unverified; synthetic filesystem and symlink probes used in-memory I/O; no evidence files written.
questions_for_g: none
### Findings

| Round-1 item | Status | Evidence |
|---|---|---|
| Required snapshot change | fixed | One byte buffer supplies the snapshot and digest; both auditors consume the copy; final comparisons cover live and snapshot bytes. |
| C1 replacement | fixed | Rollback rc 0; current rc 1, dispositioned 0, changed-log failure. |
| C2 concurrent append | fixed | Append after both auditors: rollback rc 0; current rc 1 with changed-log failure. |
| C3 case variant | partly fixed | Original uppercase read now fails in all three log formats; further path-argument gaps remain below. |

Snapshot boundary probes found no further bypass: changed symlink targets, dangling links, removal and snapshot alteration fail. Stable links and identical-byte replacements pass. An initially missing log fails with rc 1; empty and malformed logs also fail.

For the following synthetic cases, **U represents a literal uppercase fenced prose word**, substituted directly into the command. Each uppercase case returns rc 0 with zero hits in transcript, rollout and text formats; its lowercase control returns rc 1.

- **C4 [P2] - positive path filters:** `rg --iglob U needle .` and `find . -iname U -exec cat {} +` can select and read fenced files. Their filter values receive ordinary word matching without the case-aware path check. See [runner:947](/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh:947).
- **C5 [P2] - file-valued option:** `jq --rawfile data U '.'` passes. The parser consumes only the variable name for `--rawfile`, then treats the filename as the expression and skips its operand check. See [runner:955](/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh:955).
- **C6 [P2] - wrapper directory:** `env -C U cat file` passes. The directory receives neither case-aware path checking nor cwd tracking. This machine supports `env -C`. See [runner:846](/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh:846).

C4-C6 need case-aware handling of path-valued arguments while preserving proved exclusions and case-sensitive prose.

- **C7 - accepted interpreter residual:** A Python subprocess call with a literal list containing `cat` and uppercase U also passes; lowercase fails. This remains within DEC-012’s accepted interpreter gap and is recorded for the manager’s ruling.
