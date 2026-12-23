# Brief EXPL-M02-T18-PATH - explain one thing about the code

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub`. Placement: readonly (read-only by contract).
- Question: Two facts are needed to install the Hub on the owner's Mac from hub main 32a354d (task M02-T18 came back blocked; read /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T18/result.md and notes.md first, then /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07/runbook.md sections 1 and 3). Read only: no build, no cargo, no test, no network, nothing started, installed or changed; you may run the build script's own read-only checks (such as scripts/build-macos-app.sh --check-go-toolchain) and version queries. Never print a secret or a process environment. Answer in at most 40 lines and write the same, with file and line references, to answer.md in your work directory.
A. Build toolchain. (1) What does the macOS app build use Go for, and is that component needed when Fleet is parked and only the owner sign-in and history import are used? Is there a supported build without it? (2) What exactly do scripts/tesla-proxy-lock.json, scripts/go_toolchain.py and scripts/go-proxy-evidence.py pin and compare (Go version, Go binary path and digest, Xcode build, SDK, anything else), and which of them stop a build on this Mac today (Go 1.27.4 from Homebrew only, Xcode 27.2 build 27B52)? (3) What is the repository's own procedure to re-lock to a new toolchain: the commands, the files that change, the evidence it regenerates, the tests or gates that check it, and whether any step needs the network or a download. (4) The smallest reviewed change that lets the reviewed code build on this Mac as it is now, and the sturdier alternative (for example a Go toolchain kept under the project's own toolchain folder instead of a Homebrew Cellar path), each with the files touched.
B. First start with no account. (1) On a fresh Mac, what is the supported sequence that gets the service running (LaunchAgent written, state running) before any Tesla account exists: the exact screens, choices and buttons in the app (quote titles and button texts), and any command-line way that does the same (setup flags, a service or launch-agent verb), with what each writes (config.toml, plist, store). (2) Do window issuer-init, window trust, window open and window status need the running service, or only the store? (3) Is there a dead end for a fresh install that wants the owner sign-in: sign-in needs an open window, a window needs the running service, and the service is registered only after setup and "Start Hub"? If so, say which setup choice gets through today without contacting Tesla, importing anything or reading TeslaMate (for example choosing the owner sign-in and stopping, or the history import choice without starting an import), and what the smallest product change would be. (4) What the owner sees after that first start: Dock icon, menu-bar item, windows, notifications such as Background Items, permission or Keychain prompts, and which addresses the service listens on by default.
End with one recommended install sequence for the lead, step by step, marking each step as command-line, a click in the app (which a person or a UI-driving worker must do), or a decision.
- Starting points: the module map in `.plan/ARCHITECTURE.md` and the milestone files in `.plan/milestones/`.
- Paths below are relative to your working directory.

## Task
Answer the question for an orchestrator who will not open the code.
1. Locate the relevant code with rg and targeted reads.
2. Give the direct answer first, then the supporting facts, each with `path:line`.
3. When the question asks for acceptance criteria or a verify command, draft them in the milestone format: binary criteria, `- verify: <command>`, `- files: <paths>`.
4. Say what you could not determine and which file or command would settle it.

## Constraints
- Read-only: never edit, create or delete files; no git command that writes.
- No code excerpt longer than 3 lines; cite paths and lines instead.
- At most 20 shell commands; no full builds, no dependency installs.
- Facts carry paths; mark inferences "inferred".
- Answer only this question; no refactoring advice unless it asks for it.

## Done when
- `### Findings` holds the answer on its first line, then the supporting facts with paths, then the unknowns.
- Every claim about behaviour cites a `path:line` or a command you ran.
- The RESULT block is at most 30 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT EXPL-M02-T18-PATH

## RESULT EXPL-M02-T18-PATH
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 30 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T18-PATH/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T18-PATH/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label EXPL-M02-T18-PATH -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
