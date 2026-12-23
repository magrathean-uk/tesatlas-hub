# Set up the Tesatlas workspace on a Mac

The private parent contains the programme plan, guidance and shared scripts. The App and Hub have independent Git histories. The parent ignores both directories.

## Existing workspace

Check the [handover](../../.plan/STATE.md) and each Git root first. For the current recorder work, check the maintained repositories named `tesatlas-hub` and `tesatlas` alongside this parent. Nested `hub/` and `app/` can be older independent snapshots. Keep each checkout intact and use the matching product guide. A planning checkout alone cannot identify a build.

## Fresh checkout

Use a vacant directory. If a checkout already exists, check its status and origin before deciding whether it needs an update. Preserve local edits, branches and stashes.

```bash
mkdir -p ~/dev/source
cd ~/dev/source
git clone "${WORKSPACE_URL:?Set WORKSPACE_URL to the approved private parent clone URL}" teslatlas-service
cd teslatlas-service
scripts/clone-children.sh
```

The local name `teslatlas-service` keeps the existing workspace scripts compatible. Use `--shallow` for a first look only. Check the parent URL against the current project record before cloning. A full clone is the default and is useful for history comparisons. The script skips existing Git checkouts and stops at other occupied destinations. It never updates an existing checkout.

| Directory | Repository | First check |
| --- | --- | --- |
| `.` | Private programme workspace | [Workspace guide](../../AGENTS.md) |
| `app/` | `magrathean-uk/tesatlas` | [App guide](../../app/AGENTS.md) |
| `hub/` | `magrathean-uk/tesatlas-hub` | [Hub guide](../../hub/AGENTS.md) |

Confirm that each path reports its own Git root. Check the remote owner and repository in each checkout. The Hub includes its compute, protocol and client packages. Do not clone the old package repositories into the parent.

```bash
for dir in . app hub
do
  git -C "$dir" rev-parse --show-toplevel
  git -C "$dir" status --short --branch
done
```

Read [the current state](../../.plan/STATE.md) before choosing a task. Keep local databases, device records, worktrees and build products outside these repositories. Preserve existing fixtures. Use synthetic data for verification. A checkout needs no live service connection.
