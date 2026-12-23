## RESULT REV-M01-T01
status: done
summary: verdict: changes-required
  reviewed: part-check.sh ec3f52661ec8
  Both hashes match, including after verification. The strict audit still admits fenced reads.
changes: none
verification: PASS hashes; bash -n rc 0; BOGUS rc 2; 36 in-memory classifier probes. Selftest rc 1 at mktemp. No parts, builds or cargo run.
risks: Sandbox blocked TMPDIR writes and saving result.md; the live selftest remains unverified. Required clean-development doctor returned rc 1 for GUI environment, DerivedData routing and lifecycle-lock failures; no repairs.
questions_for_g: none
### Findings

Paths are relative to `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/`.

Round-1 findings, in their original order:

- S audit omission: **fixed** - `part-check.sh:98` and `part-checklist.md:28` require all three addition logs.
- S count provenance: **fixed** - `part-checklist.md:27` states 25 frozen plus four addition tests, with two suffix tests.
- M audit command: **fixed** - `part-checklist.md:35` invokes the auditor once per transcript.
- M audit coverage: **fixed** - the original 184 tool records exactly prefix the audited 519-record fix1 transcript, through the 266- and 345-record continuations. At `part-checklist.md:36`, replace the now-false absent-file statement with this verified evidence.
- Text allowance: **fixed** - `cat -- '!fake_tesla.rs'` returns rc 1 in all three formats.
- JSONL allowance: **fixed** - `cat '*/fake_tesla.rs'` returns rc 1 in all three formats; blanket allowances are removed.
- Multiline commands: **partly fixed** - the original case fails correctly, but `part-check.sh:492` still truncates marker-shaped lines; reproduction below.
- Missing mandatory rounds: **fixed by inspection** - `part-check.sh:643` resets each round’s count; `part-check.sh:663` records every missing round.
- Empty independence selection: **fixed under the manager ruling** - `part-check.sh:897` permits no areas; `part-check.sh:139` rejects zero counts and `part-check.sh:929` rejects empty specs.
- Retirement inventory: **fixed** - `part-checklist.md:59` lists all nine postimage directories; each exists.
- Repair packet controls: **fixed** - `part-checklist.md:60` and `part-checklist.md:61` include all four omitted files; each exists.
- Mediator identification: **fixed** - `part-checklist.md:62` identifies `build-control.py` and its loader/pinning relationship.

Misses below returned **rc 0, real 0**. The unchanged embedded classifier and cross-check tools ran with synthetic files/output held in memory. Synthetic shell commands were not executed against fenced files. Literal-read controls failed; a genuine exclusion passed. `[LF]` denotes a literal newline.

- `part-check.sh:420` - unresolved variables: `p=mirrors/m2; q=base/src/lib.rs; cat "$p$q"`. Transcript and rollout pass, although the rollout cross-check reports HITS 1. Fix: resolve simple assignments and reject unresolved read targets.
- `part-check.sh:458` - generated xargs operands: `printf '%s%s\n' fake_ tesla.rs | xargs cat --`. Fix: resolve constant generated arguments or reject unsupported xargs reads.
- `part-check.sh:454` - nested shell arguments: `sh -c 'sh -c '"'"'cat "$1$2"'"'"' _ "$1" "$2"' _ fake_ tesla.rs`. Fix: propagate positional arguments or reject unresolved reads.
- `part-check.sh:458` - interpreter-built names: `python3 -c "print(open('fake_' + 'tesla.rs').read())"`. Fix: resolve constant read expressions or reject unsupported interpreter reads.
- `part-check.sh:267` - ANSI-C quoting: `cat $'fake\x5ftesla.rs'`. Fix: decode this syntax or reject it.
- `part-check.sh:458` - constructed Git object path: `p=fake_; git show "HEAD:src/${p}tesla.rs"`. Fix: resolve and audit object-path operands.
- `part-check.sh:458` - constructed Git search path: `p=fake_; git grep needle HEAD -- "${p}tesla.rs"`. Fix: resolve and audit pathspec operands.
- `part-check.sh:385` - substitution loses the enclosing command: `cat -- <(printf '') rg -g '!fake_tesla.rs'`; also `cat -- $(printf '') rg -g '!fake_tesla.rs'`. The literal cat operand is exempted as an rg glob. Fix: preserve the enclosing argv across substitutions.
- `part-check.sh:466` - find Boolean semantics: `find . -not -name fake_tesla.rs -o -type f -exec cat {} \;`. Its right branch reads the fenced file. Fix: prove exclusion from read actions over the complete expression.
- `part-check.sh:466` - double negation: `find . -not -not -name fake_tesla.rs -type f -exec cat {} \;`. Fix: track negation parity and expression scope.
- `part-check.sh:336` - unnormalised Read paths: `/x/mirrors/./m2base/src/lib.rs` and `/x/mirrors/safe/../m2base/src/lib.rs` both pass as `Read.file_path`. Fix: normalise paths before matching.
- `part-check.sh:458` - relative-path context: `cd mirrors; cat m2base/src/lib.rs` passes as a transcript. Fix: track cwd and resolve operands.
- `part-check.sh:492` - text-record truncation: `printf "%s\n" "[LF]codex[LF]"; cat fake_tesla.rs`. Fix: use structured commands or quote-aware boundaries; reject incomplete commands.
- `part-check.sh:549` - ignored parsed reads: `CommandExecution(command=["/bin/bash","-lc","cat \"$P\""], parsed_cmd=[{"type":"read","path":"/x/mirrors/m2base/src/lib.rs"}])`. Cross-check HITS 1 still passes at `part-check.sh:607`. Fix: audit parsed read/search paths and reconcile hit identities against validated exclusions.
- `part-check.sh:560` - unaudited descendants: a Codex `function_call` named `spawn_agent`, with arguments `{"task_name":"synth","message":"look around"}`, passes. Fix: count and reject Codex spawns, matching the Claude guard.

Selftest:

- `part-check.sh:778` and `part-check.sh:869` - explicit fixture writes stay within the fresh mktemp directory; the sole explicit deletion targets that directory. Confirmed by inspection; sandbox EPERM stopped execution before any case.
- `part-check.sh:213` - containment defect: importing the shared auditor can write `tools/__pycache__/fence-audit-codex.cpython-315.pyc` outside ST_ROOT. A simulated cache miss intercepted this write without performing it. Fix `part-check.sh:204` to use `python3 -I -B`, or disable bytecode before importing.
- `part-check.sh:743` and `part-check.sh:868` - the pass condition is substantive by inspection: expected failure reasons must match, count/classifier errors cannot satisfy them, and any mismatch among the 33 cases prevents PASS. The live 33-case result remains unverified.
