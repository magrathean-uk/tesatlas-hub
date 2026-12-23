## RESULT M08-T11
status: done
summary: <lab-vm> was booted in a heavy slot. One `admin` password login installed the Mac key, then key-only SSH passed (macOS 13.7.4, 22H420). <lab-guest> passed key SSH as `admin` in an earlier round (macOS 27.2, 26B123). Both were shut down from inside, and `./vm-tart list` shows both stopped. Notes are written and the two README rows added.
changes: .plan/work/M08-T11/notes.md, .plan/work/M08-T11/progress.md; lab README (outside the repo): `/Volumes/4TB/dev/lab/VM/README.md`, Guests table rows `<lab-vm>` and `<lab-guest>` only
verification: key SSH `whoami` and `sw_vers` on <lab-vm>: pass; <lab-guest> (earlier round, recorded in notes.md): pass; `./vm-tart list` shows both stopped: pass
risks: The `<lab-vm>` and `<lab-guest>` accounts are `admin` only, with no `owner`, so the lab login standard does not apply to them. Their addresses change with each start.
questions_for_g: none
