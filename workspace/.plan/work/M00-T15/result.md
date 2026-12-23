## RESULT M00-T15
status: done
summary: The cause was in the test, not the runtime. Under the routed `PYTHONPYCACHEPREFIX`, `module.__cached__` points into a prefix tree that doesn't exist yet, and the `cached_code` case called `cache.parent.mkdir()` without `parents=True`. It now uses `mkdir(parents=True, exist_ok=True)`. The runtime's rejection of unadmitted cached bytecode still triggers and still matches "unadmitted cached bytecode". No test was weakened, skipped or deleted, and no routing variable was unset.
changes: tests/test_matrix_live.py (one line)
verification: `uv run --locked pytest tests/test_matrix_live.py` with the routed prefix set: pass, 72 passed. `env -u PYTHONPYCACHEPREFIX uv run --locked pytest tests/test_matrix_live.py -k unadmitted`, run only to check the unrouted case still works: pass, 3 passed. `git status --porcelain` is empty.
risks: none
questions_for_g: none
