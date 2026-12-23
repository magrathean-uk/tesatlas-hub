## RESULT M03-T21
status: partial
summary: Stopped after the design, as the brief directs when a sync wire-format change is needed. No code changes; hub branch head stays 8cb9a7c.
  Finding 2 (answered, not fixed): the frozen thp 2.2 charges table has charger_power NOT NULL with no NaN marker, and energy added and ideal range can only be absent as NaN, which the format contract forbids (model.rs). A lossless fix needs a wire-format or collection change.
  Finding 1 (answered, not fixed): the physical head comes only from an import's raw stage, which is not kept, and the seam is applied only by import publication. Making a window current at handback needs the handback path (collection window or lifecycle), which is outside the files line. Design is in .plan/work/M03-T21/design-r4.md.
changes: none (only .plan/work/M03-T21/design-r4.md and progress.md written; hub worktree created at the brief's path)
verification: none (stopped after design; block verify not run; git status in the hub worktree and the workspace worktree: clean)
risks: Until finding 1 is designed in, a 1.4 client is refused after a first window, and after later windows it is served the previous planned head, until an import runs.
  Hub charge samples lacking power, energy or ideal range stay left out of 1.4 packs, with a warning count.
questions_for_g: Finding 2: allow these fields to be empty in a new 1.4 data format (an App change, recommended), have the Hub store only complete charge samples, or accept the omission as a stated format limit?
  Finding 1: may the next round touch the window-close path (src/collection/window or src/runtime/lifecycle) and move seam application from import time to window close, which changes the M03-T19 design?
