# Number field click: handoff

Branch `claude/project-thread-3x9w8m` in kopercad, one fix commit on top of main fc6e6a4 (merge commit 820d1de).
Fix: `crates/novo-theme/src/kit/number_field.rs`, after the frame is shown, a primary release inside the frame that is not on the
DragValue focuses the DragValue (egui then starts editing). Guard: test `a_click_on_the_unit_side_of_the_field_starts_typing`
(fails with the fix disabled). QA guards: scenarios 614391 and 614392 (fail on main, pass on the head).
Not a regression from a recent commit: the field frame has always held digits plus unit; the scenarios click x=350 which is the unit side.
Resume: `scripts/qa.sh --only 61439 --size 1366x768`. Evidence goes to /mnt/project-files/qa/pr<N>-<sha8>/.
Reproduce on Linux: apt-get install openbox mesa-vulkan-drivers libxkbcommon-x11-0 (qa.sh names what is missing).
