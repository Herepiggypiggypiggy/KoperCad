Parts window docked at the side: table and detail heights follow the window height and text size. Code head 7fd1714854582f707bc22e2128fef14114ef5aa1 (only qa/scenarios/INDEX.md differs from the evidence run's tree).
Clean main baseline: origin/main 6f828e9 (Restructure lane 7), crates swapped into the work tree, so main/report.md prints the head's work-tree sha.

- Guard: unit test parts::tests::docked_heights_follow_the_window_height_and_the_text_size (fn docked_heights does not exist on main, so the test cannot pass there). At 1366x768 the heights are the old 240 / 420 / 300; at 1920x1080 the table and detail are taller.
- Scenarios 20918, 20919 (docked detail below the table) and 20914, 20915 (toolbar wraps): PASS at 1366x768 and 1920x1080 on both main and the head. They are regression runs; the change is visible only in the 1920x1080 pictures (taller table and detail).
Pictures: project mount qa/pr-shell-partsheights-7fd17148/ (shots-head, main/shots).
