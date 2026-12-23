## RESULT REV-M00-T18
status: done
summary:
verdict: changes-required
reviewed: 038b22b798028f7e16e131681cef4b00aa55a04a
Four correctness gaps affect launcher selection and writable-root handling.
changes: none
verification: `bash scripts/dev/test-codex-shim.sh && scripts/gate.sh syntax` blocked by sandbox; first failing line: `mktemp: mkdtemp failed on /Volumes/4TB/machine/cache/scratch/c-0cf06575177d/tmp/codex-shim-test.0JKM90: Operation not permitted`. Separately, `scripts/gate.sh syntax`, Bash 3.2 syntax checks and `git diff --check main...HEAD` passed; read-only probes reproduced the findings.
risks: Full fake-launcher verification remains blocked by sandbox; merge.sh --verify remains the gate.
questions_for_g: none
### Findings
Criteria checklist:
- NOT MET: launcher selection after the shim's physical PATH entry, scripts/dev/codex-shim/codex:16.
- NOT MET: reliable physical-path resolution, scripts/dev/codex-shim/codex:34.
- MET by inspection/probes: both add-dir forms, spaces, empty arguments, ordinary missing directories and zero-argument Bash 3.2 execution, scripts/dev/codex-shim/codex:40.
- NOT MET: literal extra writable roots and effective injection around `--`, scripts/dev/codex-shim/codex:57.
- MET by inspection: workspace-write detection, one-line exit-127 error and relative codex2 symlink, scripts/dev/codex-shim/codex:28; scripts/dev/codex-shim/codex2:1.
- MET: required explanation and invocation instructions, scripts/dev/codex-shim/codex:2.
- MET structurally; runtime UNTESTABLE: fake launcher, specified cases, syntax checks and temporary-directory cleanup, scripts/dev/test-codex-shim.sh:6.
- DoD: workspace syntax and plan gate passed; no other milestone DoD closure is claimed.
- Scope: all three changed paths match the files line and umbrella ownership row; no unexplained paths.
- Security/maintenance: no secrets, dependencies, unsafe deserialisation or excessive file modes added; shell expansion and argument-boundary defects require correction below.

Required changes:
1. scripts/dev/codex-shim/codex:16: Search starts at the beginning of PATH and accepts launchers before the shim. A read-only probe selected `/opt/homebrew/bin/bash` before the shim instead of `/bin/bash` after it. Begin accepting candidates only after encountering the shim's physical directory; add a regression case.
2. scripts/dev/codex-shim/codex:34: With `CDPATH=.`, resolving relative `scripts` returns the absolute path twice, separated by a newline, because both `cd` and `pwd` print it. Neutralise CDPATH locally for directory resolution and launcher-directory comparisons; test relative roots with CDPATH set.
3. scripts/dev/codex-shim/codex:57: Unquoted colon-list expansion also performs pathname expansion. A probe with `/bi?` injected `/bin`, changing the requested writable root. Parse colon-separated entries without globbing, including the PATH loop at line 16; test literal wildcard characters.
4. scripts/dev/codex-shim/codex:59: Extra flags are appended after an existing `--`; the probe `-s workspace-write -- prompt` placed `--add-dir /bin` among positional operands. Insert injected options before the terminator and preserve subsequent operands without interpreting them as options; add a regression case.

Non-blocking suggestions: none.
