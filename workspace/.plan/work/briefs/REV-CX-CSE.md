# Brief REV-CX-CSE - review: a charge recorded from the middle reports only its own energy

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/CHARGE-SEGMENT-ENERGY-cse frozen at 05d5c753; the change is `git diff db395b0f..05d5c753` (src/runtime/lifecycle/ and a new test file). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/CHARGE-SEGMENT-ENERGY.md. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md. Real case it acts on: G's Hub recorded 9.5 kWh for a window in which 8.90 kWh were added, because the record began mid-session with a starting counter of 0. The lead's lane passed check, clippy, charge_segment_energy_ 5, lifecycle 386, handback 59, live_delta_ 5.
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure. Answer in particular:
1. Can a charge now be under-counted: a real plug-in that starts inside a window, a session the car resets mid-record, or a charge that continues across a hand-back and a restart?
2. Do two records of one physical session (split by a window end) sum to the session's total, never more and never less?
3. Does anything else that reads the starting counter (cost, session fee, sync rows, 1.4 clients) change meaning?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-CSE/findings.md with verdict approve or changes required.
