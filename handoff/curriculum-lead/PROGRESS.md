# Curriculum Lead: progress

- 2026-12-09: four LEA-101 lessons written (EN+NL), claims tests, QA walks at 1366x768 and 1920x1080, walkthrough page, draft PR.
- 2026-12-14: laptop walk fixes. Do it for me ignores a click within 1.2 s of a step opening (Next auto-advance race). first-wires: three numbered rings (notes cap at 3). first-parts step 6 teaches tap Q (name field + library), ticks on new signal `place_opened`. first-supply: PE ring points above the pin. No "Save changes?" when changing or restarting a lesson while a lesson sample is open (replay harness keeps the old question via `keep_save_prompt`). Evidence: /mnt/project-files/curriculum-lead/walkthrough-02/.
- 2026-12-14/15: lessons 5-8 written (first-live, first-predict, first-fault, first-control). Walk fixes: lesson 4 card lost while an example builds on a worker thread (`learn.awaiting_project`, scenario 28108); push buttons are held, not clicked; hidden-fault chip says FAULT IN THE PLANT; Done card shows the summary and a next-lesson button. Rule pass against PIPELINE.md (W1 to W24 in its section 10): one action per step (lessons 2, 3, 8 split), reading steps use `pause` plus `manual`, courses wired (paths lea-101, 102, 103, 106, 108), `finished.json` for lesson 8. Head 12bee63.

## 2026-12-15 afternoon: walk findings and lessons 9-12
- Merged the square-wire branch (PR 2883) into 2688, applied the y+24 walk patch, moved rings of lessons 5, 7 and 9 (W27).
- Fixed the writer-owned rows of /mnt/project-files/handoff/lesson-walk-literal/FINDINGS.md (L8 N feed order W29, L3 PE ring W31, hold then let go W30, hidden fault chip W32, jargon W34, Esc wording W33, inspector names W35).
- New rules W28-W35 in docs/learning/PIPELINE.md section 10. W28: a build is requested only when every finding of the last walk is fixed and `example_drawings` passes.
- Lessons 9 first-overload, 10 first-copy (LEA-103), 11 first-strip, 12 first-cable (new path lea-104). QA walks 28109-28112.
- App change: the masked-fault status chip reads DEFECTS CARD and its hover no longer names the fault.
