# Set up the Tesatlas repositories

There are two repositories. The Hub, `magrathean-uk/tesatlas-hub`, is public and contains this folder and the Compute, Protocol, TypeScript and Home Assistant packages. The App, `magrathean-uk/tesatlas`, is private. Do not clone the former package repositories or the former private workspace.

## Existing checkouts

Check the [handover](../../.plan/STATE.md) for the revisions, then the Git root, remote and pending edits of each checkout. A machine that held the former workspace can still have older `hub/` and `app/` clones inside it. Leave them as they are and work in the two repositories below.

## Fresh checkout

Use a vacant directory. Preserve local edits, branches and stashes of any checkout that already exists.

```bash
mkdir -p ~/dev/source
cd ~/dev/source
git clone https://github.com/magrathean-uk/tesatlas-hub.git
git clone https://github.com/magrathean-uk/tesatlas.git   # needs access to the private App
```

A full clone is useful for comparisons with older revisions. The script `scripts/clone-children.sh` creates the former nested layout. Do not use it.

| Directory | Repository | First check |
| --- | --- | --- |
| `tesatlas-hub/` | Public Hub | [Hub guide](../../../AGENTS.md) |
| `tesatlas-hub/workspace/` | This folder, part of the Hub repository | [Workspace guide](../../AGENTS.md) |
| `tesatlas/` | Private App | `AGENTS.md` in that repository |

```bash
for dir in tesatlas-hub tesatlas
do
  git -C "$dir" rev-parse --show-toplevel
  git -C "$dir" status --short --branch
done
```

Read [the current state](../../.plan/STATE.md) before choosing a task. Keep local databases, device records, worktrees and build products outside these repositories. Preserve existing fixtures. Use synthetic data for verification. A checkout needs no live service connection.
