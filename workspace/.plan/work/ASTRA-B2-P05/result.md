## RESULT ASTRA-B2-P05
status: done
summary: Second reading of part 05 written to .plan/work/ASTRA-INTAKE/b2/part-05.md (70 lines, outside the hub repo). All four pull requests land; #89 and #107 downgraded to low. #107 conflicts on text with #96 in src/collection/collector/tick.rs, so land #96 first and rebase #107. Issues #85 and #86 are real, low, fix before 1.0. The one owner question is a rule the lead sets; draft included.
changes: .plan/work/ASTRA-INTAKE/b2/part-05.md (workspace plan directory); .plan/work/ASTRA-B2-P05/progress.md
verification: none (read-only; nothing built or run; proofs read as code; bot reviews empty: Copilot declined for quota, Devin found nothing)
risks: #107's new test uses real time and may be flaky on macOS, so run it 20 times on the Mac; #103 now records a coverage gap for each collector restart, so window coverage figures may drop slightly; the 8 KiB token-size claim for #89 rests on the old code comment, not a measured Tesla token
questions_for_g: none
### Findings
| PR | severity (Astra/mine) | verdict | reason |
| --- | --- | --- | --- |
| #89 | medium/low | land | Stream encoder refuses tokens of 8-16 KiB that the store admits; one shared constant fixes it |
| #103 | medium/medium | land | Asynchronous collector exits restart every poll with no backoff or gap; fix adds capped backoff and records the gap |
| #107 | medium/low | land | Backlogged drains delay ready work and the stop deadline; fair alternation; land #96 first, then rebase |
| #112 | low/low | land | Accepted counted before delivery; now counted after, QueueFull named at info level |
Issues: #85 real, low, fix before 1.0 (after #107); #86 real, low, fix before 1.0. P05-F07 not filed, no action.
Question: stream-connect cap is a lead rule: no cap for 1.0, revisit at 20 cars or on real 429/503 at stream connect. Scheduler in-flight question goes to the Part 04 reader.
