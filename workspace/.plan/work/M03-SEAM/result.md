## RESULT M03-SEAM
status: blocked
summary: Stopped: superseded by M03-SEAM-R3. Its brief marks this job-2 run as started by mistake and makes R3 the only revision round; R3 has been running since 13:13. No new design was written; design.md is unchanged (byte-identical to design-v1.md).
Evidence for R3 is in .plan/work/M03-SEAM/notes.md: VAL finding 1 confirmed (the App holds drive and charge ids as 32-bit integers); the App keeps one mirror per source and vehicle, so Hub ids need only be unique per vehicle; a Hub id range from 2^30 is one option that needs no App changes.
changes: .plan/work/M03-SEAM/progress.md, .plan/work/M03-SEAM/notes.md, .plan/work/M03-SEAM/design-job1.md (a byte copy of v1 made by this run; safe to ignore or trash)
verification: none run (read-only). Read REV-M03-T10, design v1, VAL-M03-SEAM and the R3 brief; checked transaction_helpers.rs:440-545, window/state.rs:7-8, projection.rs:1140-1160, authority.rs:110-125 at f73f835 and the App's hub/apply.rs:620-700, hub/scope.rs:1 and teslatlas_core.h:851
risks: Two design files in this folder (design.md, design-job1.md) could be mistaken for R3's output; R3 writes to .plan/work/M03-SEAM-R3/design.md
questions_for_g: none
