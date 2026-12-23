# Storage retention after cleanup

Updated 2026-09-22.

The owner authorized removal of Teslatlas build outputs, candidates, test artifacts,
runtime fixtures, recovery copies, downloaded lab toolchains and Teslatlas-owned
VMs. `/Users/owner/dev/teslatlas-lab` was removed. Regenerable build and dependency
directories in the workspace were also removed.

Preserved material:

- all six source repositories and their Git histories;
- `repository-roots/` live Git storage;
- `fixtures/teslamate-postgres/`;
- the excluded `app/` tree and its pre-existing recovery archives;
- unrelated user files and the excluded Viewer source work.

Source-controlled historical reports remain for provenance, but links to deleted
external paths are archival references only. No local artifact or receipt is
retained as current acceptance evidence.
