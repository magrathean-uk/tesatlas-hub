## RESULT REV-TOOL-PC
status: done
summary: verdict: changes-required
reviewed: 8131fe6ef8c00bf759a1da3472ce22b3cb9b083365f6fe01f23bf032a9301bdb
Selftest passes 247/247 with the session TMPDIR. I ran audit-only probes against synthetic labs; the macOS tools themselves read fenced files in four exclusion and option forms the runner wrongly passes, and the remaining gaps follow from the code paths cited.
G1 does not exempt outside tokens or outside reads. G3 fences stay in their own area. PENDING hides no log the round glob matches. None of the 46 audited logs contains the missed shapes, so the DEC-056 counts stand.
Five blocking false negatives and seven non-blocking items, with line numbers, are in .plan/work/REV-TOOL-PC/findings.md; probe outcomes are in evidence.md.
changes: added findings.md, evidence.md, probe.py to probe5.py and selftest-run, selftest-run2 (run-job output) in .plan/work/REV-TOOL-PC/; no runner, disposition, log or git changes; runner hash unchanged after the review
verification: part-check.sh selftest with session TMPDIR: pass 247/247; selftest under run-job's default TMPDIR inside the workspace: fail 228/247, caused only by the workspace fence token in the fixture path; audit-only independence probes on synthetic labs: run, results in evidence.md; checks of real find, ls, grep and rg on the fixture: run
risks: audited logs include `diff -ruN <base-pristine>/hub <mirror>/hub` in E2, K, S and M and `git ls-files` in V2 and M, which the new rule does not cover (item 7) and which needs a coordinator ruling; the area-12 fallback writer under DEC-013 is Claude, and Claude Grep and Glob calls are unaudited directory reads (item 5); the area's spec and local writer-logs are writable by its writer, so only the coordinator's steps (empty check, spec sha256 cecc7aad, which matches now) protect G1 to G4 (item 9)
questions_for_g: none
### Findings
1. Blocking (lines 588-602, 1380): rg and grep exclusions are matched on path components at or above the search root. `rg -g '!hub'` and `-g '!src'` with root hub/src, and `grep --exclude-dir=<ancestor name>`, count as covering; real rg and grep read the fenced files.
2. Blocking (lines 1764, 1893): with `find -d`, `-prune` has no effect, but the runner still trusts it; macOS find printed every fenced file.
3. Blocking (lines 1746-1756, 1386-1400): git grep with a tree-ish and no `--` (`HEAD`), with `--max-depth N`, or with `:!x`, `'*.rs'` or `:/` pathspecs passes with no hit.
4. Blocking (lines 831-833, 1576): option parsing defeats the check. ag's `-t`, `-f` and `-r` are parsed with rg's options (RG_VAL); `fd --search-path` and `--base-directory` are not used as roots; `grep -d recurse` is not seen as recursive; BSD `ls -I` takes no value but is parsed as taking one.
5. Blocking (lines 2021-2030): Claude Grep and Glob calls over a directory or the cwd are not directory reads. This is the L06 shape in the Claude log format.
6. Non-blocking (lines 1323, 1373): with an unknown cwd, relative directory operands are skipped silently instead of unverifiable, and rg exclusions fall back to the search root as their base.
7. Non-blocking: diff -r, cp -R, tar, rsync, du -a, git ls-files and zip -r are outside the rule, and real logs contain diff -ruN over hub trees; needs a scope ruling.
8. Non-blocking (line 1344): a directory search of an own path does not look inside it, so a file there that matches an area `fence|` regex is classified own-area. This breaks the documented rule that area fences take precedence.
9. Non-blocking (lines 3460-3468): the runner trusts local writer-logs and the spec, both writable by the writer; a central rollout under another depth or name is ignored while PENDING still reports.
10. Non-blocking (lines 1330, 1346): directory reads use the current disk state; a missing root passes silently, and a symlink to a fenced directory is matched only by its own name.
11. Non-blocking: missing selftest cases for items 1-5, rollout and Claude Bash directory reads, the historic lab path mapping in `disk_path`, unknown cwd, item 8, and a misplaced central rollout; the selftest fails 19 cases when TMPDIR is inside the workspace.
12. Non-blocking: part-checklist.md does not describe the TOOL-PC-01 directory-read rule, and its "60 cases" text is out of date.
