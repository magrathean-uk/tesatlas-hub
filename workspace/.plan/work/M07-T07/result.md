## RESULT M07-T07
status: done
summary: Journey 6 ran on a lab Hub (release build of hub fadcafc, fresh synthetic fixture store, 127.0.0.1:21445). 77 of 77 steps PASS on the final run.
summary: Node reference client (car A) and the Home Assistant CurrentHubClient (car B) paired with different grants, synced, rotated with grace, and car B was revoked while car A kept working; cross-car digest is 404.
summary: Release binary sha256 e62b51c91bdb5e1e633c8904315f7e1764373351c7e08c05a45504c4efdef11c is ready for M03-T02 reuse at fadcafc.
changes: .plan/work/M07-T07/receipt.md; evidence under ~/dev/machine/records/teslatlas/hub-evidence/M07-T07/ (store, raw, driver, bin, hub-job, secrets, exploratory-1..3). No git writes, nothing deleted.
verification: `test -s .plan/work/M07-T07/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M07-T07 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700` pass; journey driver 77/77 pass; Hub stopped cleanly (exit 0, port free).
risks: Grace-window expiry and max-lifetime rotate not exercised (no clock control); HA core and its harness not run, only the production client adapter; car B has no observation or physical head in the fixture.
questions_for_g: none
