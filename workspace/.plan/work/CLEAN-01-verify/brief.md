# Brief CLEAN-01-verify - verify deletion candidates

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`. Placement: inplace (detached worktree; read-only by contract).
- Candidates: /Users/owner/dev/source/teslatlas-service/.plan/work/INV-dead/result.md (a file listing candidate paths with evidence, or the paths themselves).
- Build entry points and ownership: `.plan/ARCHITECTURE.md`, plus the repository's build and CI configuration.
- A relative input path missing from your working directory is read from `/Users/owner/dev/source/teslatlas-service/<path>`.

## Task
For each candidate path check the five evidence classes, then grade it:
1. Static references: rg the repository (excluding the candidate itself and `.git`) for its file name, module name, exported symbols and import paths; imports and re-exports.
2. Dynamic loading and string references: string-built paths, globs, reflection, lazy or conditional imports, plugin registries, config keys that name it.
3. Build, CI and deploy configuration: package manifests, Makefiles, CMake, Xcode projects, bundler configs, CI workflows, Dockerfiles, deploy scripts.
4. Docs: READMEs, docs and comments that link or describe it.
5. External consumers: published packages (exports, entry points, packaged file lists), deploy manifests, public APIs, URLs or CLIs other systems may call.
6. Supporting evidence only: the last-touch commit (`git log -1 --format=%h -- <path>`); where a cheap single-target build or test exists, run it against a scratch copy under `$TMPDIR` with the candidate removed from the copy, never in the worktree, and remove the scratch copy afterwards. Otherwise write "no cheap check".
7. Verdict per path, exactly one of:
   - `safe`: all five classes checked and nothing found; one line of evidence.
   - `likely safe (unchecked: <classes>)`: nothing found in the classes you checked; names each class you could not check (for example external consumers).
   - `referenced (<where>)`: the `path:line` of each reference, or the manifest or consumer that uses it.

## Constraints
- Read-only in the repository: never delete, move or edit tracked files; no git command that writes.
- Scratch work only in a directory you create under `$TMPDIR`; leave nothing else behind.
- When unsure whether a hit is a real reference, the verdict is `referenced (uncertain: <reason>)`; a class you could not check makes the path `likely safe`, never `safe`.
- Do not widen the list: report new candidates you notice as one line each under open points.
- No dependency installs, no network calls.

## Done when
- Up to 40 candidates: `### Findings` has one line per candidate: path, verdict, evidence. Above 40: the per-path lines go to `/Users/owner/dev/source/teslatlas-service/.plan/work/CLEAN-01-verify/evidence.md`, and `### Findings` holds the counts plus one line for every likely safe, referenced and uncertain path.
- The summary gives the counts of safe, likely safe, referenced and uncertain.
- The verification line lists the rg patterns and any build or test command with pass or fail.
- The RESULT block is at most 60 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CLEAN-01-verify

## RESULT CLEAN-01-verify
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CLEAN-01-verify/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
