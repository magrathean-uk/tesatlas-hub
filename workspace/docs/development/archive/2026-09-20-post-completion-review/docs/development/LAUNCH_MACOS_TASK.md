# Launch the macOS implementation task

Prepared 2026-09-20 after the owner explicitly requested a separate implementation
task and asked to retain the current task for on-demand check-ins only.

Creation was not possible from this session: no create_thread capability is
available, and Computer Use refuses access to the Codex app. No replacement task,
native goal, automation or implementation was started.

## New task settings

- Project/workspace: /Users/owner/dev/source/teslatlas-service
- Model: GPT-5.6 Sol
- Reasoning: High
- Mode: ordinary execution with the goal below
- Suggested title: Teslatlas — macOS working product
- Use the existing workspace, not a new worktree.

## Paste this into the new task

~~~text
/goal Execute the macOS-first working-product directive in /Users/owner/dev/source/teslatlas-service/docs/development/GOAL_PROMPT.md. Read that full directive and WORKSPACE_AUTHORITY.md, AGENTS.md, MASTER_PLAN.md and NEXT_PHASE_PLAN.md before acting. This message sends and activates the saved goal; implement MAC-0 through MAC-5 rather than producing another plan.

You are the sole implementation coordinator. Use GPT-5.6 Sol / High for coordination and integration, Sol / Medium for routine implementation, Sol / High for independent technical review, and Luna / Low or Medium for bounded research. Use a small useful team of subagents with explicit ownership. Work in the existing six independent main checkouts and preserve the uncommitted planning edits.

Start with current runtime ownership, disk space and the native Mac Hub baseline, then integrate Edge, Protocol, TS Node/browser, Swift and Home Assistant in its supported Mac-hosted runtime. Follow the saved scope, data-access and safety boundaries. Packaging/distribution and old-platform floors remain deferred; app/, Viewer and paused architectures remain excluded.

The original planning task is the owner's on-demand check-in point. Continue implementation autonomously in this task and maintain accurate workspace status/evidence. Do not create monitoring automations, scheduled wakeups or unsolicited cross-task updates. The planning task will inspect progress only when the owner asks. Put required input requests and execution updates in this implementation task.
~~~
