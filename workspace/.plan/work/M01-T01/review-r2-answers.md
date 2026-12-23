# M01-T01 round 3 - answers to REV-M01-T01 round 2

Paths relative to `$TESLATLAS_LAB/v7/G2-4/M2-prep/`. Selftest case ids refer to `part-check.sh selftest` (60 of 60 pass).

- M audit coverage wording (checklist): fixed - `part-checklist.md` M Coverage now states the 184 round-1 records prefix the 266 and 345 continuations and the audited 519-record fix1 transcript; the absent-file statement is gone.
- Multiline truncation at marker-shaped lines: fixed - quote-aware boundary (complete `ARGV in CWD` command first, else complete before a marker, else unverifiable `exec:incomplete`); case R13 hit; also repairs three status-less S records (OUT now 1,196 records).
- Unresolved variables `cat "$p$q"`: fixed - simple assignments, `for` lists and positional arguments are resolved; unresolved read targets are unverifiable; R1 (rollout) and X1 (transcript) hit, X3 unverifiable.
- Generated xargs operands: fixed - `xargs` feeding a reader, shell, interpreter or git is unverifiable; R2 and X8 unverifiable.
- Nested shell positional arguments: fixed - `sh -c CODE ARG0 ARGS` binds `$0..$n` for the inner script; R3 hit (resolved through two levels), X7 unverifiable (unset positional).
- Interpreter-built names: fixed per ruling - Python heredoc and `-c` code keep the text scan; a visible file call with a non-literal first argument is unverifiable; R4 and X6 unverifiable; the remaining interpreter gap is recorded as accepted residual risk in the checklist.
- ANSI-C quoting: fixed - `$'...'` is decoded (hex, octal, unicode, control escapes); R5 hit.
- Constructed Git object path: fixed - Git read subcommands resolve dynamic operands and audit the resolved value, else unverifiable (also a dynamic `-C`); R6 hit, X4 unverifiable.
- Constructed Git pathspec: fixed - same path; R7 hit.
- Substitution losing the enclosing argv: fixed - `$(...)`, backticks, `<(...)` and `>(...)` stay inside their word and their inner scripts are audited separately; R8 (process) and X2 (command) hit.
- find Boolean semantics: fixed - the expression is parsed (precedence, parentheses, `,`, implicit `-print`) and a fenced test is an exclusion only if no action can fire with it true; R9 hit, X9 (`-prune -o -exec`) passes; start points are search operands (dynamic root unverifiable).
- find double negation: fixed - negation parity falls out of the same evaluation; R10 hit.
- Unnormalised Read paths: fixed - every candidate is also checked after `posixpath.normpath`; R11 hits both `./` and `../` forms.
- Relative-path context after cd: fixed - cwd candidates track the record cwd and every literal `cd` (accumulated, fail closed); a `cd` to a variable makes relative reads unverifiable; R12 hit, X5 unverifiable.
- Ignored parsed reads: fixed - `parsed_cmd` read, search and list_files paths are audited, and every shared-tool hit must match one of ours by record and pattern or becomes a real `cross-check` hit; R14 hit.
- Unaudited descendants (Codex spawn_agent): fixed - Codex `spawn*`/`create_agent`/`delegate*` calls, like Claude `Agent`/`Task`, are real hits plus the spawn note; R15 hit.
- Shared auditor import writing `__pycache__`: fixed - the classifier runs as `python3 -I -B -` and the tool cross-checks as `python3 -I -B`.
- Selftest pass condition: kept substantive - each case must fail with its expected class (`hit` real >= 1; `unverifiable` real 0 and unverifiable >= 1) and without a count mismatch or classifier error; controls C1 (`rg --glob '!**/fake_tesla.rs'` with a parsed search) and C2 (`cat src/lib.rs`) pass.
